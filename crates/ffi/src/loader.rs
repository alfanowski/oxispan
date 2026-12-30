//! The child process that loads an app's library for `oxispan dev`.
//!
//! The tool starts itself again with a hidden argument; that child calls
//! [`run`], which duplicates the original standard input and output for the
//! framed messages, sends the app's own output to standard error, loads the
//! app library and speaks the same C boundary a renderer does.
//!
//! This module is behind the `loader` feature, which no app enables.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs::File;
use std::io::{self, BufReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::{Handle, Show, Take};

/// The largest payload of one message between the tool and this child.
pub const MESSAGE_LIMIT: usize = 16 * 1024 * 1024;

/// Tool to child: begin the core from these kept bytes.
pub const START: u8 = 0;
/// Tool to child: an event for the current core.
pub const EVENT: u8 = 1;
/// Tool to child: ask for the kept bytes; payload is a request number.
pub const SAVE: u8 = 2;
/// Tool to child: ask for a contract's fingerprint; request number and name.
pub const CONTRACT: u8 = 3;

/// Child to tool: a batch from the core.
pub const BATCH: u8 = 0;
/// Child to tool: kept bytes; request number and then the bytes.
pub const SAVED: u8 = 1;
/// Child to tool: no kept bytes arrived in time; payload is the request number.
pub const NO_SAVE: u8 = 2;
/// Child to tool: a contract's fingerprint, or none; request number and flag.
pub const CONTRACT_VALUE: u8 = 3;
/// Child to tool: the library is loaded and its symbols are resolved.
pub const READY: u8 = 4;
/// Child to tool: the library could not be loaded; payload is the reason.
pub const LOAD_FAILED: u8 = 5;

/// Writes one framed message.
///
/// # Errors
///
/// When the payload is too large or the stream cannot be written.
pub fn write_message(out: &mut impl Write, kind: u8, payload: &[u8]) -> io::Result<()> {
    if payload.len() > MESSAGE_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the message is over the limit",
        ));
    }
    let length = u32::try_from(payload.len()).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "the message is over the limit")
    })?;
    out.write_all(&length.to_le_bytes())?;
    out.write_all(&[kind])?;
    out.write_all(payload)
}

/// Reads one framed message, or `None` when the stream ended before a length.
///
/// # Errors
///
/// When the payload is over [`MESSAGE_LIMIT`] or the stream is cut short.
pub fn read_message(input: &mut impl Read) -> io::Result<Option<(u8, Vec<u8>)>> {
    let mut length = [0_u8; 4];
    match input.read_exact(&mut length) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let length = u32::from_le_bytes(length) as usize;
    if length > MESSAGE_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the message is over the limit",
        ));
    }
    let mut kind = [0_u8; 1];
    input.read_exact(&mut kind)?;
    let mut payload = vec![0_u8; length];
    input.read_exact(&mut payload)?;
    Ok(Some((kind[0], payload)))
}

type Start = unsafe extern "C" fn(*mut c_void, Show, *const u8, usize) -> *mut Handle;
type Dispatch = unsafe extern "C" fn(*const Handle, *const u8, usize);
type Save = unsafe extern "C" fn(*const Handle, *mut c_void, Option<Take>);
type Stop = unsafe extern "C" fn(*mut Handle);
type Contract = unsafe extern "C" fn() -> u64;

#[cfg_attr(target_os = "linux", link(name = "dl"))]
unsafe extern "C" {
    fn dlopen(path: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlclose(library: *mut c_void) -> c_int;
    fn dlerror() -> *mut c_char;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn dup2(old: c_int, new: c_int) -> c_int;
}

#[cfg(target_os = "macos")]
const NOW_LOCAL: c_int = 0x2 | 0x4;
#[cfg(not(target_os = "macos"))]
const NOW_LOCAL: c_int = 0x2;

// Darwin (macOS and iOS) and Linux number this command differently.
#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "tvos",
    target_os = "watchos"
))]
const F_DUPFD_CLOEXEC: c_int = 67;
#[cfg(target_os = "linux")]
const F_DUPFD_CLOEXEC: c_int = 1030;

fn last_error() -> io::Error {
    io::Error::last_os_error()
}

fn duplicate(fd: c_int) -> io::Result<File> {
    // SAFETY: fd is open in this process and fcntl only reads its table.
    let copy = unsafe { fcntl(fd, F_DUPFD_CLOEXEC, 0) };
    if copy < 0 {
        return Err(last_error());
    }
    // SAFETY: the new descriptor belongs to this File and no other owner exists.
    Ok(unsafe { File::from_raw_fd(copy) })
}

fn load_error() -> io::Error {
    // SAFETY: reads the thread's current dlerror pointer, or null.
    let pointer = unsafe { dlerror() };
    if pointer.is_null() {
        return io::Error::other("the loader gave no reason");
    }
    // SAFETY: dlerror returns a null-terminated string owned by the loader.
    let message = unsafe { CStr::from_ptr(pointer) }.to_string_lossy();
    io::Error::other(message.into_owned())
}

fn symbol(library: *mut c_void, name: &str) -> io::Result<*mut c_void> {
    let name = CString::new(name).expect("a symbol name");
    // SAFETY: the library is open and name is a C string.
    let pointer = unsafe {
        dlerror();
        dlsym(library, name.as_ptr())
    };
    if pointer.is_null() {
        return Err(load_error());
    }
    Ok(pointer)
}

struct Symbols {
    library: *mut c_void,
    start: Start,
    dispatch: Dispatch,
    save: Save,
    stop: Stop,
}

impl Symbols {
    fn open(path: &Path) -> io::Result<Self> {
        use std::os::unix::ffi::OsStrExt;
        let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidInput, "the library path has a NUL")
        })?;
        // SAFETY: path is a valid null-terminated string for this call.
        let library = unsafe { dlopen(path.as_ptr(), NOW_LOCAL) };
        if library.is_null() {
            return Err(load_error());
        }
        let result = (|| {
            // SAFETY: the library is open and each call names an exported symbol.
            let start: Start = unsafe { std::mem::transmute(symbol(library, "oxispan_start")?) };
            // SAFETY: as above.
            let dispatch: Dispatch =
                unsafe { std::mem::transmute(symbol(library, "oxispan_dispatch")?) };
            // SAFETY: as above.
            let save: Save = unsafe { std::mem::transmute(symbol(library, "oxispan_save")?) };
            // SAFETY: as above.
            let stop: Stop = unsafe { std::mem::transmute(symbol(library, "oxispan_stop")?) };
            Ok(Self {
                library,
                start,
                dispatch,
                save,
                stop,
            })
        })();
        if result.is_err() {
            // SAFETY: nothing from the library is held when opening fails.
            unsafe { dlclose(library) };
        }
        result
    }

    fn contract(&self, name: &str) -> Option<u64> {
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return None;
        }
        let pointer = symbol(self.library, &format!("oxispan_contract_{name}")).ok()?;
        // SAFETY: component! exports this symbol with this signature.
        let fingerprint: Contract = unsafe { std::mem::transmute(pointer) };
        // SAFETY: the symbol comes from the app's component! declaration.
        Some(unsafe { fingerprint() })
    }
}

struct Shown {
    writer: Arc<Mutex<File>>,
}

unsafe extern "C" fn show(context: *mut c_void, bytes: *const u8, length: usize) {
    if bytes.is_null() {
        // SAFETY: the last call gives the context back once.
        drop(unsafe { Box::from_raw(context.cast::<Shown>()) });
        return;
    }
    // SAFETY: the context lives until the last call, and bytes is readable for length during it.
    let shown = unsafe { &*context.cast::<Shown>() };
    // SAFETY: the boundary promises readable bytes for this call.
    let payload = unsafe { std::slice::from_raw_parts(bytes, length) };
    let mut out = shown
        .writer
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if write_message(&mut *out, BATCH, payload).is_ok() {
        let _ = out.flush();
    }
}

unsafe extern "C" fn take(context: *mut c_void, bytes: *const u8, length: usize) {
    // SAFETY: the caller lends a slot for this call only.
    let slot = unsafe { &mut *context.cast::<Option<Vec<u8>>>() };
    // SAFETY: the boundary promises readable bytes for this call.
    *slot = Some(unsafe { std::slice::from_raw_parts(bytes, length) }.to_vec());
}

fn reply(writer: &Arc<Mutex<File>>, kind: u8, payload: &[u8]) -> io::Result<()> {
    let mut out = writer
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    write_message(&mut *out, kind, payload)?;
    out.flush()
}

fn request_number(payload: &[u8]) -> io::Result<u64> {
    let bytes: [u8; 8] = payload
        .get(..8)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "a request number is missing"))?
        .try_into()
        .expect("eight bytes");
    Ok(u64::from_le_bytes(bytes))
}

fn save(
    runtime: *mut Handle,
    symbols: &Symbols,
    writer: &Arc<Mutex<File>>,
    payload: &[u8],
) -> io::Result<()> {
    let request = request_number(payload)?;
    let mut saved: Option<Vec<u8>> = None;
    // SAFETY: runtime is live, the slot lives through the call, and save is
    // called from the main thread, never from show.
    unsafe { (symbols.save)(runtime, (&raw mut saved).cast(), Some(take)) };
    let mut reply_payload = request.to_le_bytes().to_vec();
    match saved {
        Some(bytes) => {
            reply_payload.extend_from_slice(&bytes);
            reply(writer, SAVED, &reply_payload)
        }
        None => reply(writer, NO_SAVE, &reply_payload),
    }
}

fn contract(symbols: &Symbols, writer: &Arc<Mutex<File>>, payload: &[u8]) -> io::Result<()> {
    let request = request_number(payload)?;
    let name = std::str::from_utf8(&payload[8..]).unwrap_or("");
    let value = symbols.contract(name);
    let mut reply_payload = request.to_le_bytes().to_vec();
    reply_payload.push(u8::from(value.is_some()));
    if let Some(fingerprint) = value {
        reply_payload.extend_from_slice(&fingerprint.to_le_bytes());
    }
    reply(writer, CONTRACT_VALUE, &reply_payload)
}

fn stop(runtime: &mut Option<*mut Handle>, symbols: &Symbols) {
    if let Some(runtime) = runtime.take() {
        // SAFETY: the runtime came from start and is stopped once.
        unsafe { (symbols.stop)(runtime) };
    }
}

/// Loads the library, tells the tool it is ready, then runs the core until
/// stopped or the tool goes away.
///
/// # Errors
///
/// When the streams cannot be prepared, a message is malformed, or the core
/// fails after it started.
pub fn run(library: &Path) -> io::Result<()> {
    // Keep the framing descriptors from the app's own children. The copies
    // live in File values and are close-on-exec; the app only sees fds 0..2.
    let input = duplicate(0)?;
    let output = duplicate(1)?;
    // An app that prints must not put its words among the frames: its stdout
    // goes to stderr, where the person at the terminal reads it.
    // SAFETY: fd 2 is standard error for this child.
    if unsafe { dup2(2, 1) } < 0 {
        return Err(last_error());
    }
    let null = File::open("/dev/null")?;
    // SAFETY: fd 0 is standard input for this child, and null stays open for the call.
    if unsafe { dup2(null.as_raw_fd(), 0) } < 0 {
        return Err(last_error());
    }
    drop(null);

    let writer = Arc::new(Mutex::new(output));
    let mut input = BufReader::new(input);
    let symbols = match Symbols::open(library) {
        Ok(symbols) => symbols,
        Err(error) => {
            let _ = reply(&writer, LOAD_FAILED, error.to_string().as_bytes());
            return Ok(());
        }
    };
    reply(&writer, READY, &[])?;

    let mut runtime: Option<*mut Handle> = None;
    loop {
        let message = read_message(&mut input);
        let (kind, payload) = match message {
            Ok(Some(message)) => message,
            Ok(None) => break,
            Err(error) => {
                stop(&mut runtime, &symbols);
                return Err(error);
            }
        };
        let handled = match kind {
            CONTRACT => contract(&symbols, &writer, &payload),
            START => {
                if runtime.is_some() {
                    Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "the core has already started",
                    ))
                } else {
                    let (pointer, length) = if payload.is_empty() {
                        (std::ptr::null(), 0)
                    } else {
                        (payload.as_ptr(), payload.len())
                    };
                    let context = Box::into_raw(Box::new(Shown {
                        writer: Arc::clone(&writer),
                    }));
                    // SAFETY: show accepts the context on another thread until
                    // its last call, and payload lives through this call, which
                    // copies the kept bytes before returning.
                    runtime =
                        Some(unsafe { (symbols.start)(context.cast(), show, pointer, length) });
                    Ok(())
                }
            }
            EVENT => match runtime {
                Some(runtime) => {
                    // SAFETY: the runtime is live and the payload is the event bytes.
                    unsafe { (symbols.dispatch)(runtime, payload.as_ptr(), payload.len()) };
                    Ok(())
                }
                None => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "an event arrived before the start",
                )),
            },
            SAVE => match runtime {
                Some(runtime) => save(runtime, &symbols, &writer, &payload),
                None => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "a save arrived before the start",
                )),
            },
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "an unknown message for the core",
            )),
        };
        if let Err(error) = handled {
            stop(&mut runtime, &symbols);
            return Err(error);
        }
    }
    stop(&mut runtime, &symbols);
    Ok(())
}
