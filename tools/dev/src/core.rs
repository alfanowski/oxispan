//! The parent's side of the child process that holds a core.

use std::collections::HashMap;
use std::io::{self, BufReader, Write as _};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ferrux_ffi::loader::{
    BATCH, CONTRACT, CONTRACT_VALUE, EVENT, NO_SAVE, SAVE, SAVED, START, STOP, read_message,
    write_message,
};

use crate::message::Message;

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
    stdin: Mutex<ChildStdin>,
    child: Arc<Mutex<Child>>,
    next_request: AtomicU64,
    batches: Arc<AtomicU64>,
    waiters: Arc<Mutex<HashMap<u64, Sender<Reply>>>>,
}

impl Core {
    /// Starts the child, which loads `library`, and hands it `kept` to begin.
    ///
    /// # Errors
    ///
    /// When the child cannot be started or its start message cannot be written.
    pub(crate) fn spawn(
        id: u64,
        library: &Path,
        kept: &[u8],
        tx: Sender<Message>,
    ) -> io::Result<Self> {
        let executable = std::env::current_exe()?;
        let mut child = Command::new(executable)
            .arg("__core")
            .arg(library)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let pid = child.id();
        let Some(stdin) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("the child has no input"));
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("the child has no output"));
        };
        let child = Arc::new(Mutex::new(child));
        let waiters = Arc::new(Mutex::new(HashMap::new()));
        let batches = Arc::new(AtomicU64::new(0));
        let core = Self {
            id,
            stdin: Mutex::new(stdin),
            child: Arc::clone(&child),
            next_request: AtomicU64::new(1),
            batches: Arc::clone(&batches),
            waiters: Arc::clone(&waiters),
        };
        let reader_child = Arc::clone(&child);
        let reader_waiters = Arc::clone(&waiters);
        let reader_batches = Arc::clone(&batches);
        thread::Builder::new()
            .name(format!("core-{id}"))
            .spawn(move || {
                read(
                    id,
                    pid,
                    stdout,
                    &tx,
                    &reader_child,
                    &reader_waiters,
                    &reader_batches,
                );
            })?;
        if core.send(START, kept).is_err() {
            return Err(io::Error::other("the child would not take its start"));
        }
        Ok(core)
    }

    /// The core's generation number.
    pub(crate) const fn id(&self) -> u64 {
        self.id
    }

    /// How many batch frames this core has shown.
    pub(crate) fn batches(&self) -> u64 {
        self.batches.load(Ordering::SeqCst)
    }

    /// Hands over an event, already moved back to this core's ids.
    pub(crate) fn dispatch(&self, event: &[u8]) {
        let _ = self.send(EVENT, event);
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

    fn send(&self, kind: u8, payload: &[u8]) -> io::Result<()> {
        let mut stdin = self
            .stdin
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        write_message(&mut *stdin, kind, payload)?;
        stdin.flush()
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
        if self.send(kind, &payload).is_err() {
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

    /// Stops the child, killing it if it will not leave by itself.
    pub(crate) fn shutdown(&self) {
        let _ = self.send(STOP, &[]);
        let deadline = Instant::now() + Duration::from_millis(500);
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
        let mut child = self
            .child
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if matches!(child.try_wait(), Ok(None)) {
            let _ = child.kill();
        }
        let _ = child.wait();
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn read(
    id: u64,
    pid: u32,
    stdout: std::process::ChildStdout,
    tx: &Sender<Message>,
    child: &Arc<Mutex<Child>>,
    waiters: &Arc<Mutex<HashMap<u64, Sender<Reply>>>>,
    batches: &Arc<AtomicU64>,
) {
    let mut input = BufReader::new(stdout);
    let mut failure = None;
    loop {
        match read_message(&mut input) {
            Ok(Some((BATCH, bytes))) => {
                batches.fetch_add(1, Ordering::SeqCst);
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
    let status = exit_status(child);
    let reason = match failure {
        Some(error) => format!("{error}; {status}"),
        None => status,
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
