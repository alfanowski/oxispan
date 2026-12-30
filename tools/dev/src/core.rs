//! The parent's side of the child process that loads and holds a core.

use std::collections::HashMap;
use std::io::{self, BufReader, ErrorKind, Write as _};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use oxispan_ffi::loader::{
    BATCH, CONTRACT, CONTRACT_VALUE, EVENT, LOAD_FAILED, NO_SAVE, READY, SAVE, SAVED, START,
    read_message, write_message,
};

use crate::session::Message;

/// What a core gets to leave by itself.
const STOP_LIMIT: Duration = Duration::from_millis(500);
/// Messages waiting for a core. One that lets them pile up has stopped reading.
const QUEUE_LIMIT: usize = 64;
pub(crate) const SAVE_PATIENCE: Duration = Duration::from_millis(1500);

enum Reply {
    Saved(Option<Vec<u8>>),
    Contract(Option<u64>),
}

pub(crate) enum Answer {
    Found(u64),
    Missing,
    Silent,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A child holding a core. Dropping it closes the input, gives the child a
/// moment to leave and then kills it.
pub(crate) struct Core {
    pub(crate) id: u64,
    pub(crate) spawned: Instant,
    frames: Option<SyncSender<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    writer: Option<JoinHandle<()>>,
    reader: Option<JoinHandle<()>>,
    child: Arc<Mutex<Child>>,
    next_request: AtomicU64,
    waiters: Arc<Mutex<HashMap<u64, Sender<Reply>>>>,
}

impl Core {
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
        let stdout = child.stdout.take().expect("piped output");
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
            .spawn(move || read(id, pid, stdout, &tx, &reader_child, &reader_waiters))?;
        Ok(Self {
            id,
            spawned: Instant::now(),
            frames: Some(frames),
            stop,
            writer: Some(writer),
            reader: Some(reader),
            child,
            next_request: AtomicU64::new(1),
            waiters,
        })
    }

    pub(crate) fn start(&self, kept: &[u8]) -> bool {
        self.send_frame(START, kept)
    }

    pub(crate) fn dispatch(&self, event: &[u8]) -> bool {
        self.send_frame(EVENT, event)
    }

    pub(crate) fn save(&self, patience: Duration) -> Option<Vec<u8>> {
        match self.request(SAVE, &[], patience) {
            Some(Reply::Saved(bytes)) => bytes,
            _ => None,
        }
    }

    pub(crate) fn contract(&self, name: &str, patience: Duration) -> Answer {
        match self.request(CONTRACT, name.as_bytes(), patience) {
            Some(Reply::Contract(Some(fingerprint))) => Answer::Found(fingerprint),
            Some(Reply::Contract(None)) => Answer::Missing,
            _ => Answer::Silent,
        }
    }

    fn send_frame(&self, kind: u8, payload: &[u8]) -> bool {
        let mut bytes = Vec::with_capacity(9 + payload.len());
        if write_message(&mut bytes, kind, payload).is_err() {
            return false;
        }
        self.frames
            .as_ref()
            .is_some_and(|frames| frames.try_send(bytes).is_ok())
    }

    fn request(&self, kind: u8, extra: &[u8], patience: Duration) -> Option<Reply> {
        let request = self.next_request.fetch_add(1, Ordering::Relaxed);
        let (answer, waiter) = mpsc::channel();
        lock(&self.waiters).insert(request, answer);
        let mut payload = Vec::with_capacity(8 + extra.len());
        payload.extend_from_slice(&request.to_le_bytes());
        payload.extend_from_slice(extra);
        let reply = if self.send_frame(kind, &payload) {
            waiter.recv_timeout(patience).ok()
        } else {
            None
        };
        lock(&self.waiters).remove(&request);
        reply
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        drop(self.frames.take());
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
        let deadline = Instant::now() + STOP_LIMIT;
        while Instant::now() < deadline && matches!(lock(&self.child).try_wait(), Ok(None)) {
            thread::sleep(Duration::from_millis(2));
        }
        let mut child = lock(&self.child);
        if matches!(child.try_wait(), Ok(None)) {
            let _ = child.kill();
        }
        let _ = child.wait();
        drop(child);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

fn write_loop(mut output: UnixStream, inbox: &mpsc::Receiver<Vec<u8>>, stop: &AtomicBool) {
    while let Ok(frame) = inbox.recv() {
        if stop.load(Ordering::Relaxed) || write_all(&mut output, &frame, stop).is_err() {
            break;
        }
    }
    // Dropping the stream closes the child's input, which tells it to stop.
}

/// By hand, since a write that blocks could not be told to stop.
fn write_all(output: &mut UnixStream, mut bytes: &[u8], stop: &AtomicBool) -> io::Result<()> {
    while !bytes.is_empty() && !stop.load(Ordering::Relaxed) {
        match output.write(bytes) {
            Ok(0) => return Err(ErrorKind::WriteZero.into()),
            Ok(count) => bytes = &bytes[count..],
            Err(error)
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
            {
                thread::sleep(Duration::from_micros(100));
            }
            Err(error) => return Err(error),
        }
    }
    if bytes.is_empty() {
        Ok(())
    } else {
        Err(ErrorKind::Interrupted.into())
    }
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
        let message = match read_message(&mut input) {
            Ok(Some((READY, _))) => Message::CoreReady(id),
            Ok(Some((BATCH, bytes))) => Message::CoreBatch(id, bytes),
            Ok(Some((kind @ (SAVED | NO_SAVE), payload))) if payload.len() >= 8 => {
                let saved = (kind == SAVED).then(|| payload[8..].to_vec());
                deliver(waiters, request_number(&payload), Reply::Saved(saved));
                continue;
            }
            Ok(Some((CONTRACT_VALUE, payload))) if payload.len() >= 9 => {
                let value = if payload[8] == 0 {
                    None
                } else {
                    payload
                        .get(9..17)
                        .map(|bytes| u64::from_le_bytes(bytes.try_into().expect("eight bytes")))
                };
                deliver(waiters, request_number(&payload), Reply::Contract(value));
                continue;
            }
            Ok(Some((LOAD_FAILED, payload))) => {
                load_failure = Some(String::from_utf8_lossy(&payload).into_owned());
                break;
            }
            Ok(Some(_)) => continue,
            Ok(None) => break,
            Err(error) => {
                failure = Some(error.to_string());
                break;
            }
        };
        if tx.send(message).is_err() {
            break;
        }
    }
    let reason = match (load_failure, failure) {
        (Some(reason), _) => reason,
        (None, Some(error)) => format!("{error}; {}", exit_status(child)),
        (None, None) => exit_status(child),
    };
    lock(waiters).clear();
    let _ = tx.send(Message::CoreDied(id, pid, reason));
}

fn request_number(payload: &[u8]) -> u64 {
    u64::from_le_bytes(payload[..8].try_into().expect("eight bytes"))
}

fn deliver(waiters: &Mutex<HashMap<u64, Sender<Reply>>>, request: u64, reply: Reply) {
    if let Some(answer) = lock(waiters).remove(&request) {
        let _ = answer.send(reply);
    }
}

fn exit_status(child: &Mutex<Child>) -> String {
    for _ in 0..250 {
        match lock(child).try_wait() {
            Ok(Some(status)) => return status.to_string(),
            Ok(None) => thread::sleep(Duration::from_millis(2)),
            Err(error) => return error.to_string(),
        }
    }
    "closed its output".to_owned()
}
