//! The parent's side of the child process that loads and holds a core.

use std::collections::HashMap;
use std::io::{self, BufReader, Write as _};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ferrux_ffi::loader::{
    BATCH, CONTRACT, CONTRACT_VALUE, EVENT, LOAD_FAILED, NO_SAVE, READY, SAVE, SAVED, START,
    read_message, write_message,
};

use crate::message::Message;

/// How long a child gets to leave after its input pipe is closed.
const STOP_LIMIT: Duration = Duration::from_millis(500);
/// How many frames may wait for a core that is not reading its input.
const QUEUE_LIMIT: usize = 64;

/// What the library says about one component contract.
pub(crate) enum ContractAnswer {
    /// Its fingerprint.
    Found(u64),
    /// The library does not export one.
    Missing,
    /// The core did not answer.
    Silent,
}

enum Reply {
    Saved(Option<Vec<u8>>),
    Contract(Option<u64>),
}

/// One child process and the core it holds.
pub(crate) struct Core {
    id: u64,
    frames: Mutex<Option<SyncSender<Vec<u8>>>>,
    stop: Arc<AtomicBool>,
    writer: Option<JoinHandle<()>>,
    reader: Option<JoinHandle<()>>,
    child: Arc<Mutex<Child>>,
    next_request: AtomicU64,
    waiters: Arc<Mutex<HashMap<u64, Sender<Reply>>>>,
}

impl Core {
    /// Starts the child for `library`; it loads the library and reports ready
    /// through `Message::CoreReady`.
    ///
    /// # Errors
    ///
    /// When the child cannot be started.
    pub(crate) fn spawn(id: u64, library: &Path, tx: Sender<Message>) -> io::Result<Self> {
        let executable = std::env::current_exe()?;
        let (parent_input, child_input) = UnixStream::pair()?;
        parent_input.set_nonblocking(true)?;
        let input: OwnedFd = child_input.into();
        let mut child = Command::new(executable)
            .arg("__core")
            .arg(library)
            .stdin(Stdio::from(input))
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let pid = child.id();
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("the child has no output"));
        };
        let child = Arc::new(Mutex::new(child));
        let waiters = Arc::new(Mutex::new(HashMap::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (frames, inbox) = mpsc::sync_channel::<Vec<u8>>(QUEUE_LIMIT);
        let writer_stop = Arc::clone(&stop);
        let writer = thread::Builder::new()
            .name(format!("core-{id}-write"))
            .spawn(move || write_loop(parent_input, &inbox, &writer_stop))?;
        let reader_child = Arc::clone(&child);
        let reader_waiters = Arc::clone(&waiters);
        let reader = thread::Builder::new()
            .name(format!("core-{id}"))
            .spawn(move || {
                read(id, pid, stdout, &tx, &reader_child, &reader_waiters);
            })?;
        Ok(Self {
            id,
            frames: Mutex::new(Some(frames)),
            stop,
            writer: Some(writer),
            reader: Some(reader),
            child,
            next_request: AtomicU64::new(1),
            waiters,
        })
    }

    /// The core's generation number.
    pub(crate) const fn id(&self) -> u64 {
        self.id
    }

    /// Tells the loaded library to start its core from `kept`.
    pub(crate) fn start(&self, kept: &[u8]) -> bool {
        self.send_frame(START, kept)
    }

    /// Hands over an event, already moved back to this core's ids.
    pub(crate) fn dispatch(&self, event: &[u8]) -> bool {
        self.send_frame(EVENT, event)
    }

    /// Asks the core for its kept bytes, waiting at most `patience`.
    pub(crate) fn save(&self, patience: Duration) -> Option<Vec<u8>> {
        match self.request(SAVE, &[], patience) {
            Some(Reply::Saved(bytes)) => bytes,
            _ => None,
        }
    }

    /// Asks the library for a contract's fingerprint.
    pub(crate) fn contract(&self, name: &str, patience: Duration) -> ContractAnswer {
        match self.request(CONTRACT, name.as_bytes(), patience) {
            Some(Reply::Contract(Some(fingerprint))) => ContractAnswer::Found(fingerprint),
            Some(Reply::Contract(None)) => ContractAnswer::Missing,
            _ => ContractAnswer::Silent,
        }
    }

    fn send_frame(&self, kind: u8, payload: &[u8]) -> bool {
        let mut bytes = Vec::with_capacity(9 + payload.len());
        if write_message(&mut bytes, kind, payload).is_err() {
            return false;
        }
        let guard = self
            .frames
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(frames) = guard.as_ref() else {
            return false;
        };
        frames.try_send(bytes).is_ok()
    }

    fn request(&self, kind: u8, extra: &[u8], patience: Duration) -> Option<Reply> {
        let request = self.next_request.fetch_add(1, Ordering::Relaxed);
        let (answer, waiter) = mpsc::channel();
        self.waiters
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(request, answer);
        let mut payload = Vec::with_capacity(8 + extra.len());
        payload.extend_from_slice(&request.to_le_bytes());
        payload.extend_from_slice(extra);
        if !self.send_frame(kind, &payload) {
            self.waiters
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&request);
            return None;
        }
        let reply = waiter.recv_timeout(patience).ok();
        if reply.is_none() {
            self.waiters
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&request);
        }
        reply
    }

    /// Closes the child's input, waits a little for it to leave, then kills it.
    pub(crate) fn shutdown(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let sender = self
            .frames
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        drop(sender);
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
        let deadline = Instant::now() + STOP_LIMIT;
        loop {
            let exited = {
                let mut child = self
                    .child
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                !matches!(child.try_wait(), Ok(None))
            };
            if exited || Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        {
            let mut child = self
                .child
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if matches!(child.try_wait(), Ok(None)) {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn write_loop(mut output: UnixStream, inbox: &mpsc::Receiver<Vec<u8>>, stop: &AtomicBool) {
    while let Ok(frame) = inbox.recv() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if write_all(&mut output, &frame, stop).is_err() {
            break;
        }
    }
    // Dropping the stream closes the child's input, which tells it to stop.
}

fn write_all(output: &mut UnixStream, mut bytes: &[u8], stop: &AtomicBool) -> io::Result<()> {
    while !bytes.is_empty() {
        if stop.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        match output.write(bytes) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(count) => bytes = &bytes[count..],
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                thread::sleep(Duration::from_micros(100));
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn read(
    id: u64,
    pid: u32,
    stdout: std::process::ChildStdout,
    tx: &Sender<Message>,
    child: &Arc<Mutex<Child>>,
    waiters: &Arc<Mutex<HashMap<u64, Sender<Reply>>>>,
) {
    let mut input = BufReader::new(stdout);
    let mut failure = None;
    let mut load_failure = None;
    loop {
        match read_message(&mut input) {
            Ok(Some((READY, _))) => {
                if tx.send(Message::CoreReady { core_id: id }).is_err() {
                    break;
                }
            }
            Ok(Some((LOAD_FAILED, payload))) => {
                load_failure = Some(String::from_utf8_lossy(&payload).into_owned());
                break;
            }
            Ok(Some((BATCH, bytes))) => {
                if tx.send(Message::CoreBatch { core_id: id, bytes }).is_err() {
                    break;
                }
            }
            Ok(Some((SAVED, payload))) if payload.len() >= 8 => {
                let request = request_number(&payload);
                let bytes = payload[8..].to_vec();
                deliver(waiters, request, Reply::Saved(Some(bytes)));
            }
            Ok(Some((NO_SAVE, payload))) if payload.len() >= 8 => {
                deliver(waiters, request_number(&payload), Reply::Saved(None));
            }
            Ok(Some((CONTRACT_VALUE, payload))) if payload.len() >= 9 => {
                let request = request_number(&payload);
                let value = match (payload[8], payload.get(9..17)) {
                    (0, _) => None,
                    (_, Some(bytes)) => {
                        Some(u64::from_le_bytes(bytes.try_into().expect("eight bytes")))
                    }
                    _ => None,
                };
                deliver(waiters, request, Reply::Contract(value));
            }
            Ok(Some(_)) => {}
            Ok(None) => break,
            Err(error) => {
                failure = Some(error.to_string());
                break;
            }
        }
    }
    let reason = match (load_failure, failure) {
        (Some(reason), _) => reason,
        (None, Some(error)) => format!("{error}; {}", exit_status(child)),
        (None, None) => exit_status(child),
    };
    waiters
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
    let _ = tx.send(Message::CoreDied {
        core_id: id,
        pid,
        reason,
    });
}

fn request_number(payload: &[u8]) -> u64 {
    u64::from_le_bytes(payload[..8].try_into().expect("eight bytes"))
}

fn deliver(waiters: &Mutex<HashMap<u64, Sender<Reply>>>, request: u64, reply: Reply) {
    if let Some(answer) = waiters
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&request)
    {
        let _ = answer.send(reply);
    }
}

fn exit_status(child: &Mutex<Child>) -> String {
    for _ in 0..250 {
        let status = {
            let mut child = child
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match child.try_wait() {
                Ok(status) => status,
                Err(error) => return error.to_string(),
            }
        };
        if let Some(status) = status {
            return status.to_string();
        }
        thread::sleep(Duration::from_millis(2));
    }
    "closed its output".to_owned()
}
