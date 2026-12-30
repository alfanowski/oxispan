#![allow(
    dead_code,
    reason = "each test binary uses its own part of the harness"
)]

//! A copy of the repository for a test, and the tool, its logs and a headless
//! renderer talking to it over the real socket.

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use oxispan_headless::Headless;
use oxispan_protocol::{Batch, Event, Kind, WIRE_VERSION};

pub(crate) const FRAME_LIMIT: usize = 16 * 1024 * 1024;
pub(crate) const WAIT: Duration = Duration::from_secs(60);

static NEXT: AtomicU64 = AtomicU64::new(0);

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a destination directory");
    for entry in fs::read_dir(from).expect("a directory to copy") {
        let entry = entry.expect("an entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("a file kind").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("a copied file");
        }
    }
}

/// A whole copy of the workspace's Rust sources in a temporary directory.
pub(crate) struct Workspace {
    pub(crate) root: PathBuf,
    target: PathBuf,
}

impl Workspace {
    pub(crate) fn new(name: &str) -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("oxispan-dev-{name}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("a scratch workspace");
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("the repository root");
        for name in ["Cargo.toml", "Cargo.lock"] {
            fs::copy(source.join(name), root.join(name)).expect("a workspace file");
        }
        for name in ["crates", "examples", "tools"] {
            copy_tree(&source.join(name), &root.join(name));
        }
        let target = root.join("target");
        Self { root, target }
    }

    pub(crate) fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).expect("a source file")
    }

    pub(crate) fn write(&self, path: &str, text: &str) {
        fs::write(self.root.join(path), text).expect("writes a source file");
    }

    pub(crate) fn add_app(&self, name: &str, source: &str) {
        let dir = self.root.join("examples").join(name);
        fs::create_dir_all(dir.join("src")).expect("an app directory");
        fs::write(
            dir.join("Cargo.toml"),
            format!(
                "[package]\nname = \"{name}\"\ndescription = \"A dev test app.\"\nversion.workspace = true\nedition.workspace = true\nrust-version.workspace = true\nauthors.workspace = true\nlicense.workspace = true\nrepository.workspace = true\npublish.workspace = true\n\n[lints]\nworkspace = true\n\n[lib]\ncrate-type = [\"rlib\", \"staticlib\"]\n\n[dependencies]\noxispan-ffi.workspace = true\noxispan-protocol.workspace = true\noxispan.workspace = true\n"
            ),
        )
        .expect("the app manifest");
        fs::write(dir.join("src").join("lib.rs"), source).expect("the app source");
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[derive(Clone)]
pub(crate) struct LogLine {
    pub(crate) at: Instant,
    pub(crate) text: String,
}

pub(crate) struct Logs {
    pub(crate) lines: Vec<LogLine>,
    cursor: usize,
    rx: Receiver<LogLine>,
    thread: Option<JoinHandle<()>>,
}

impl Logs {
    fn new(stderr: std::process::ChildStderr) -> Self {
        let (tx, rx) = mpsc::channel();
        let thread = thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines() {
                let Ok(text) = line else { break };
                if tx
                    .send(LogLine {
                        at: Instant::now(),
                        text,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            lines: Vec::new(),
            cursor: 0,
            rx,
            thread: Some(thread),
        }
    }

    /// The next line from the current cursor that contains `needle`.
    pub(crate) fn wait_for(&mut self, needle: &str, timeout: Duration) -> LogLine {
        let deadline = Instant::now() + timeout;
        loop {
            while self.cursor < self.lines.len() {
                let line = self.lines[self.cursor].clone();
                self.cursor += 1;
                if line.text.contains(needle) {
                    return line;
                }
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(
                !remaining.is_zero(),
                "no log line contains {needle:?}; recent lines:\n{}",
                self.tail()
            );
            match self.rx.recv_timeout(remaining) {
                Ok(line) => self.lines.push(line),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    panic!(
                        "timed out waiting for a log line containing {needle:?}; recent lines:\n{}",
                        self.tail()
                    );
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    panic!(
                        "the tool closed its log before {needle:?}; recent lines:\n{}",
                        self.tail()
                    );
                }
            }
        }
    }

    pub(crate) fn tail(&self) -> String {
        self.lines
            .iter()
            .rev()
            .take(20)
            .rev()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub(crate) struct Tool {
    pub(crate) work: Workspace,
    pub(crate) pid: u32,
    child: Option<Child>,
    pub(crate) logs: Logs,
    pub(crate) port: u16,
    pub(crate) secret: String,
}

impl Tool {
    pub(crate) fn launch(name: &str) -> Self {
        Self::launch_with(name, "notes", |_| Vec::new())
    }

    pub(crate) fn launch_app(name: &str, app: &str) -> Self {
        Self::launch_with(name, app, |_| Vec::new())
    }

    pub(crate) fn launch_with(
        name: &str,
        app: &str,
        setup: impl FnOnce(&Workspace) -> Vec<(String, String)>,
    ) -> Self {
        let work = Workspace::new(name);
        let env = setup(&work);
        let mut child = Command::new(env!("CARGO_BIN_EXE_oxispan-dev"))
            .arg(app)
            .current_dir(&work.root)
            .env("CARGO_TARGET_DIR", &work.target)
            .env("CARGO_BUILD_JOBS", "2")
            .env("CARGO_TERM_COLOR", "never") // The tests read what cargo says; CI asks for colours.
            .envs(env)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the tool starts");
        let pid = child.id();
        let logs = Logs::new(child.stderr.take().expect("the tool's error pipe"));
        let mut tool = Self {
            work,
            pid,
            child: Some(child),
            logs,
            port: 0,
            secret: String::new(),
        };
        let line = tool.logs.wait_for(
            "oxispan dev: listening on 127.0.0.1:",
            Duration::from_secs(180),
        );
        let rest = line
            .text
            .split("oxispan dev: listening on 127.0.0.1:")
            .nth(1)
            .expect("the endpoint");
        let (port, secret) = rest.split_once(" secret ").expect("a port and secret");
        tool.port = port.parse().expect("a port");
        secret.trim().clone_into(&mut tool.secret);
        tool
    }

    pub(crate) fn connect(&self) -> Screen {
        Screen::connect(self.port, &self.secret)
    }

    pub(crate) fn connect_contracts(&self, contracts: &[(&str, u64)]) -> Screen {
        Screen::connect_contracts(self.port, &self.secret, contracts)
    }

    pub(crate) fn wait_ready(&mut self, timeout: Duration) {
        self.logs.wait_for("oxispan dev: built in ", timeout);
        self.logs.wait_for("oxispan dev: core ready in ", timeout);
    }

    /// The pid of the core child right now.
    pub(crate) fn core_pid(&self) -> u32 {
        let table = process_table();
        table
            .iter()
            .filter(|process| process.parent == self.pid && process.command.contains("__core"))
            .map(|process| process.pid)
            .max()
            .unwrap_or_else(|| panic!("no core child of {}; table: {table:?}", self.pid))
    }

    pub(crate) fn kill(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(thread) = self.logs.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Tool {
    fn drop(&mut self) {
        self.kill();
    }
}

#[derive(Debug)]
struct Process {
    pid: u32,
    parent: u32,
    command: String,
}

fn process_table() -> Vec<Process> {
    let output = Command::new("ps")
        .args(["-axo", "pid=,ppid=,command="])
        .output()
        .expect("ps runs");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let pid = parts.next()?.parse().ok()?;
            let parent = parts.next()?.parse().ok()?;
            let command = parts.collect::<Vec<_>>().join(" ");
            Some(Process {
                pid,
                parent,
                command,
            })
        })
        .collect()
}

pub(crate) fn kill_pid(pid: u32) {
    let _ = Command::new("kill")
        .args(["-9", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

pub(crate) fn stop_pid(pid: u32) {
    let _ = Command::new("kill")
        .args(["-STOP", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn hex(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub(crate) fn secret_bytes(hex: &str) -> Vec<u8> {
    let hex: String = hex.chars().filter(char::is_ascii_hexdigit).collect();
    assert_eq!(hex.len(), 64, "a 32-byte secret");
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("two hex digits"))
        .collect()
}

pub(crate) struct Client {
    pub(crate) stream: TcpStream,
}

impl Client {
    pub(crate) fn connect(port: u16) -> Self {
        let stream = TcpStream::connect(("127.0.0.1", port)).expect("connects to the tool");
        let _ = stream.set_nodelay(true);
        Self { stream }
    }

    pub(crate) fn send(&mut self, bytes: &[u8]) {
        let length = u32::try_from(bytes.len()).expect("a frame length");
        self.stream
            .write_all(&length.to_le_bytes())
            .expect("writes a length");
        self.stream.write_all(bytes).expect("writes a frame");
        self.stream.flush().expect("flushes");
    }

    pub(crate) fn send_bytes(&mut self, bytes: &[u8]) {
        self.stream.write_all(bytes).expect("writes bytes");
        self.stream.flush().expect("flushes");
    }

    pub(crate) fn send_hello(&mut self, secret: &str, version: u8, contracts: &[(&str, u64)]) {
        let mut bytes = secret_bytes(secret);
        bytes.push(version);
        bytes.extend_from_slice(
            &u16::try_from(contracts.len())
                .expect("few contracts")
                .to_le_bytes(),
        );
        for (name, fingerprint) in contracts {
            bytes.extend_from_slice(
                &u16::try_from(name.len())
                    .expect("a short name")
                    .to_le_bytes(),
            );
            bytes.extend_from_slice(name.as_bytes());
            bytes.extend_from_slice(&fingerprint.to_le_bytes());
        }
        self.stream.write_all(&bytes).expect("writes the hello");
        self.stream.flush().expect("flushes the hello");
    }

    pub(crate) fn read_frame(&mut self, timeout: Duration) -> io::Result<Vec<u8>> {
        let _ = self.stream.set_read_timeout(Some(timeout));
        let mut length = [0_u8; 4];
        self.stream.read_exact(&mut length)?;
        let length = u32::from_le_bytes(length) as usize;
        assert!(
            length > 0 && length <= FRAME_LIMIT,
            "a frame of {length} bytes"
        );
        let mut bytes = vec![0_u8; length];
        self.stream.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    pub(crate) fn expect_closed(&mut self, timeout: Duration) {
        let _ = self.stream.set_read_timeout(Some(timeout));
        let mut byte = [0_u8; 1];
        match self.stream.read(&mut byte) {
            Ok(0) => {}
            Ok(n) => panic!("the tool sent {n} bytes instead of closing: {byte:?}"),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
                ) => {}
            Err(error) => panic!("the connection was not closed: {error}"),
        }
    }
}

pub(crate) struct Screen {
    pub(crate) client: Client,
    pub(crate) tree: Headless,
}

impl Screen {
    pub(crate) fn connect(port: u16, secret: &str) -> Self {
        Self::connect_contracts(port, secret, &[])
    }

    pub(crate) fn connect_contracts(port: u16, secret: &str, contracts: &[(&str, u64)]) -> Self {
        let mut client = Client::connect(port);
        client.send_hello(secret, WIRE_VERSION, contracts);
        let answer = client
            .read_frame(Duration::from_secs(10))
            .expect("the answer to the hello");
        assert_eq!(
            answer,
            vec![0],
            "the tool accepts the hello with one byte 0"
        );
        Self {
            client,
            tree: Headless::new(),
        }
    }

    pub(crate) fn send_event(&mut self, event: &Event) {
        self.client.send(&event.encode());
    }

    pub(crate) fn read_batch(&mut self, timeout: Duration) -> io::Result<Batch> {
        let bytes = self.client.read_frame(timeout)?;
        let batch = Batch::decode(&bytes).expect("a batch from the tool");
        self.tree.apply(&batch).expect("a valid batch");
        Ok(batch)
    }

    pub(crate) fn read_batch_ok(&mut self, timeout: Duration) -> Batch {
        match self.read_batch(timeout) {
            Ok(batch) => batch,
            Err(error) => panic!("no batch: {error}\n{}", self.tree),
        }
    }

    pub(crate) fn wait_for<F: Fn(&Headless) -> bool>(
        &mut self,
        what: &str,
        timeout: Duration,
        ready: F,
    ) -> usize {
        let deadline = Instant::now() + timeout;
        let mut count = 0;
        loop {
            if ready(&self.tree) {
                return count;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(!remaining.is_zero(), "no {what}; tree:\n{}", self.tree);
            match self.read_batch(remaining) {
                Ok(_) => count += 1,
                Err(error) => panic!("no {what}: {error}\n{}", self.tree),
            }
        }
    }

    pub(crate) fn wait_notes(&mut self) -> usize {
        self.wait_for("the notes", WAIT, |tree| {
            tree.find(Kind::Row, "Shopping list").is_some()
        })
    }

    pub(crate) fn open_sheet_half(&mut self) {
        let add = self.tree.find(Kind::Action, "Add").expect("Add");
        self.send_event(&Event::Activated { id: add });
        self.wait_for("the sheet", Duration::from_secs(5), |tree| {
            tree.find(Kind::Sheet, "").is_some()
        });
        let field = self.tree.find(Kind::Field, "Name").expect("Name");
        let edit = self.tree.type_text(field, "Half");
        self.send_event(&edit);
        let mut read = false;
        loop {
            let timeout = if read {
                Duration::from_millis(150)
            } else {
                Duration::from_secs(5)
            };
            match self.read_batch(timeout) {
                Ok(_) => read = true,
                Err(error)
                    if read
                        && matches!(
                            error.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                {
                    break;
                }
                Err(error) => panic!("no answer to the half name: {error}\n{}", self.tree),
            }
        }
        assert!(half_is_there(&self.tree), "{}", self.tree);
    }
}

pub(crate) fn half_is_there(tree: &Headless) -> bool {
    tree.find(Kind::Row, "Shopping list").is_some()
        && tree.find(Kind::Sheet, "").is_some()
        && tree
            .find(Kind::Field, "Name")
            .is_some_and(|id| tree.view(id).expect("the field").text() == "Half")
}

pub(crate) fn has_page(tree: &Headless, title: &str) -> bool {
    tree.find(Kind::Page, title).is_some()
}

pub(crate) fn wrong_secret_hex() -> String {
    let bytes = vec![0_u8; 32];
    String::from_utf8(hex(&bytes)).expect("hex is UTF-8")
}
