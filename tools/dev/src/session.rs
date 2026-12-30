//! One development session: builds, cores, saves and the renderer socket.

use std::fs;
use std::io;
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use ferrux_headless::Headless;
use ferrux_protocol::{Batch, Event, WIRE_VERSION};

use crate::compile;
use crate::core::{ContractAnswer, Core};
use crate::depinfo;
use crate::frame::{self, LIMIT};
use crate::hello::{self, Greeting};
use crate::ids::IdSpace;
use crate::message::Message;
use crate::net::{self, Decision, NetEvent};
use crate::secret::Secret;
use crate::splice;
use crate::watch::{PERIOD, Watch};

const SAVE_PATIENCE: Duration = Duration::from_millis(1500);
const CONTRACT_PATIENCE: Duration = Duration::from_millis(1000);

struct ActiveCore {
    handle: Core,
    origin: u64,
    last_local: u64,
    saved_batches: u64,
    moved: bool,
}

struct Awaiting {
    handle: Core,
    spawned: Instant,
}

struct Build {
    generation: u64,
}

enum Connection {
    Free,
    Pending { id: u64, writer: TcpStream },
    Active { id: u64, writer: TcpStream },
}

struct Session {
    app: String,
    tx: Sender<Message>,
    listener: TcpListener,
    secret: Secret,
    next_core: u64,
    next_connection: u64,
    next_build: u64,
    core: Option<ActiveCore>,
    awaiting: Option<Awaiting>,
    ids: IdSpace,
    last_sequence: u64,
    last_saved: Option<Vec<u8>>,
    headless: Headless,
    history: Vec<Vec<u8>>,
    connection: Connection,
    build: Option<Build>,
    rebuild_after_build: bool,
    watch: Watch,
    next_poll: Instant,
}

impl Session {
    fn spawn_core(&mut self, library: &Path, kept: &[u8]) -> io::Result<()> {
        self.ids.restart();
        let id = self.next_core;
        self.next_core += 1;
        let handle = Core::spawn(id, library, kept, self.tx.clone())?;
        self.awaiting = Some(Awaiting {
            handle,
            spawned: Instant::now(),
        });
        Ok(())
    }

    fn start_build(&mut self) {
        if self.build.is_some() {
            self.rebuild_after_build = true;
            return;
        }
        eprintln!("ferrux dev: change noticed");
        let generation = self.next_build;
        self.next_build += 1;
        let app = self.app.clone();
        let tx = self.tx.clone();
        let spawned = thread::Builder::new().name("build".into()).spawn(move || {
            let started = Instant::now();
            let result = compile::build(&app);
            let duration = started.elapsed();
            let _ = tx.send(Message::Built {
                generation,
                result,
                duration,
            });
        });
        if let Err(error) = spawned {
            eprintln!("ferrux dev: cannot start the build thread: {error}");
            return;
        }
        self.build = Some(Build { generation });
        let saved = self
            .core
            .as_ref()
            .and_then(|active| active.handle.save(SAVE_PATIENCE));
        let answered = saved.is_some();
        if let Some(bytes) = saved {
            self.last_saved = Some(bytes);
        }
        if let Some(active) = self.core.as_mut() {
            active.moved = !answered;
            active.saved_batches = active.handle.batches();
        }
    }

    fn handle_built(
        &mut self,
        generation: u64,
        result: Result<compile::Built, ()>,
        duration: Duration,
    ) {
        let Some(job) = self.build.take() else {
            return;
        };
        if job.generation != generation {
            self.build = Some(job);
            return;
        }
        let Ok(library) = result else {
            eprintln!("ferrux dev: build failed; the old app is still running");
            if self.rebuild_after_build {
                self.rebuild_after_build = false;
                self.start_build();
            }
            return;
        };
        if self.watch.changed() {
            self.rebuild_after_build = true;
        }
        match fs::read_to_string(&library.dep_info) {
            Ok(text) => self.watch.replace(depinfo::parse(&text)),
            Err(error) => eprintln!(
                "ferrux dev: cannot read {}: {error}",
                library.dep_info.display()
            ),
        }
        if self.watch.changed() {
            self.rebuild_after_build = true;
        }
        eprintln!("ferrux dev: built in {} ms", duration.as_millis());

        let needs_save = self
            .core
            .as_ref()
            .is_some_and(|active| active.moved || active.handle.batches() > active.saved_batches);
        if needs_save {
            let saved = self
                .core
                .as_ref()
                .and_then(|active| active.handle.save(SAVE_PATIENCE));
            if let Some(bytes) = saved {
                self.last_saved = Some(bytes);
            }
        }
        if let Some(active) = self.core.as_mut() {
            active.moved = false;
        }
        if let Some(active) = self.core.take() {
            active.handle.shutdown();
        }
        let kept = self.last_saved.clone().unwrap_or_default();
        if let Err(error) = self.spawn_core(&library.library, &kept) {
            eprintln!("ferrux dev: cannot start the core: {error}");
            if self.rebuild_after_build {
                self.rebuild_after_build = false;
                self.start_build();
            }
        }
    }

    fn handle_core_died(&mut self, core_id: u64, pid: u32, reason: &str) {
        if self
            .awaiting
            .as_ref()
            .is_some_and(|awaiting| awaiting.handle.id() == core_id)
        {
            let awaiting = self.awaiting.take().expect("the awaited core");
            eprintln!("ferrux dev: the core stopped ({reason}) at process {pid}");
            drop(awaiting);
            if self.rebuild_after_build {
                self.rebuild_after_build = false;
                self.start_build();
            }
            return;
        }
        if self
            .core
            .as_ref()
            .is_some_and(|active| active.handle.id() == core_id)
        {
            let active = self.core.take().expect("the active core");
            eprintln!("ferrux dev: the core stopped ({reason}) at process {pid}");
            drop(active);
        }
    }

    fn handle_core_batch(&mut self, core_id: u64, bytes: &[u8]) -> Result<(), String> {
        let batch = Batch::decode(bytes)
            .map_err(|error| format!("the core sent a batch that cannot be read: {error}"))?;
        if self
            .awaiting
            .as_ref()
            .is_some_and(|awaiting| awaiting.handle.id() == core_id)
        {
            let awaiting = self.awaiting.take().expect("the awaited core");
            if batch.sequence != 1 {
                return Err("the first batch of a core is not numbered 1".into());
            }
            let shifted = self.ids.admit(&batch).map_err(|error| error.to_string())?;
            let origin = self.last_sequence;
            let sequence = origin
                .checked_add(1)
                .ok_or_else(|| "the batch sequence ran out".to_owned())?;
            let spliced = splice::splice(&self.headless, shifted, sequence);
            self.headless
                .apply(&spliced)
                .map_err(|violation| format!("the splice broke the protocol: {violation}"))?;
            self.last_sequence = sequence;
            let elapsed = awaiting.spawned.elapsed().as_millis();
            let saved_batches = awaiting.handle.batches();
            self.core = Some(ActiveCore {
                handle: awaiting.handle,
                origin,
                last_local: 1,
                saved_batches,
                moved: false,
            });
            eprintln!("ferrux dev: core ready in {elapsed} ms");
            self.send_batch(&spliced);
            if self.rebuild_after_build {
                self.rebuild_after_build = false;
                self.start_build();
            }
            return Ok(());
        }
        if self
            .core
            .as_ref()
            .is_none_or(|active| active.handle.id() != core_id)
        {
            return Ok(());
        }
        let mut active = self.core.take().expect("the active core");
        let expected = active
            .last_local
            .checked_add(1)
            .ok_or_else(|| "the core's batch sequence ran out".to_owned())?;
        if batch.sequence != expected {
            return Err(format!(
                "the core sent batch {} when {expected} was due",
                batch.sequence
            ));
        }
        let shifted = self.ids.admit(&batch).map_err(|error| error.to_string())?;
        let sequence = active
            .origin
            .checked_add(batch.sequence)
            .ok_or_else(|| "the batch sequence ran out".to_owned())?;
        if sequence != self.last_sequence + 1 {
            return Err("a batch sequence has a gap".into());
        }
        let global = Batch {
            sequence,
            ops: shifted.ops,
        };
        self.headless.apply(&global).map_err(|violation| {
            format!("the core sent a batch that breaks the protocol: {violation}")
        })?;
        self.last_sequence = sequence;
        active.last_local = batch.sequence;
        active.moved = active.moved || active.handle.batches() > active.saved_batches;
        self.core = Some(active);
        self.send_batch(&global);
        Ok(())
    }

    fn send_batch(&mut self, batch: &Batch) {
        let bytes = batch.encode();
        let failed = match &mut self.connection {
            Connection::Active { writer, .. } => frame::write(writer, &bytes).is_err(),
            Connection::Free | Connection::Pending { .. } => false,
        };
        if failed {
            self.close_connection();
        }
        self.history.push(bytes);
    }

    fn replay_history(&mut self) {
        let mut failed = false;
        if let Connection::Active { writer, .. } = &mut self.connection {
            for bytes in &self.history {
                if frame::write(writer, bytes).is_err() {
                    failed = true;
                    break;
                }
            }
        }
        if failed {
            self.close_connection();
        }
    }

    fn close_connection(&mut self) {
        let old = std::mem::replace(&mut self.connection, Connection::Free);
        match old {
            Connection::Pending { writer, .. } | Connection::Active { writer, .. } => {
                let _ = writer.shutdown(Shutdown::Both);
            }
            Connection::Free => {}
        }
    }

    fn contracts_ok(&self, contracts: &[hello::Contract]) -> Option<String> {
        if contracts.is_empty() {
            return None;
        }
        let Some(core) = self
            .core
            .as_ref()
            .map(|active| &active.handle)
            .or_else(|| self.awaiting.as_ref().map(|awaiting| &awaiting.handle))
        else {
            return Some("ferrux dev: the core is not ready to check contracts; try again".into());
        };
        for contract in contracts {
            match core.contract(&contract.name, CONTRACT_PATIENCE) {
                ContractAnswer::Found(fingerprint) if fingerprint == contract.fingerprint => {}
                ContractAnswer::Found(_) | ContractAnswer::Missing => {
                    return Some(format!(
                        "ferrux dev: the bindings of {} are not those of the Rust library; run `cargo run -p {} --bin bindings`, then build again",
                        contract.name, self.app
                    ));
                }
                ContractAnswer::Silent => {
                    return Some(
                        "ferrux dev: the core did not answer the contract check; try again".into(),
                    );
                }
            }
        }
        None
    }

    fn handle_net(&mut self, event: NetEvent) {
        match event {
            NetEvent::Hello {
                id,
                greeting,
                decide,
            } => {
                if !matches!(&self.connection, Connection::Pending { id: pending, .. } if *pending == id)
                {
                    let _ = decide.send(Decision::Refuse(
                        "ferrux dev: another renderer is connected".into(),
                    ));
                    return;
                }
                let refusal = match greeting {
                    Greeting::Good(hello) => self.contracts_ok(&hello.contracts),
                    Greeting::Version(found) => Some(format!(
                        "ferrux dev: the renderer speaks wire version {found}, this tool speaks {WIRE_VERSION}; build the app again with `cargo build`"
                    )),
                    Greeting::WrongSecret | Greeting::Malformed => {
                        self.close_connection();
                        return;
                    }
                };
                if let Some(sentence) = refusal {
                    let _ = decide.send(Decision::Refuse(sentence));
                    return;
                }
                let old = std::mem::replace(&mut self.connection, Connection::Free);
                let Connection::Pending {
                    id: pending,
                    writer,
                } = old
                else {
                    self.connection = old;
                    return;
                };
                debug_assert_eq!(pending, id);
                let _ = decide.send(Decision::Accept);
                self.connection = Connection::Active { id, writer };
                self.replay_history();
            }
            NetEvent::Event { id, bytes } => {
                if !matches!(&self.connection, Connection::Active { id: active, .. } if *active == id)
                {
                    return;
                }
                match Event::decode(&bytes) {
                    Err(error) => {
                        eprintln!(
                            "ferrux dev: the renderer sent an event that cannot be read: {error}"
                        );
                        self.close_connection();
                    }
                    Ok(event) => {
                        if let Some(local) = self.ids.event(&event)
                            && let Some(active) = self.core.as_mut()
                        {
                            active.handle.dispatch(&local.encode());
                            active.moved = true;
                        }
                    }
                }
            }
            NetEvent::BadFrame { id, length } => {
                let ours = matches!(
                    &self.connection,
                    Connection::Pending { id: conn, .. } | Connection::Active { id: conn, .. }
                        if *conn == id
                );
                if ours {
                    eprintln!(
                        "ferrux dev: the renderer sent a frame of {length} bytes, over the limit of {LIMIT} bytes"
                    );
                    self.close_connection();
                }
            }
            NetEvent::Closed { id } => {
                if matches!(
                    &self.connection,
                    Connection::Pending { id: conn, .. } | Connection::Active { id: conn, .. }
                        if *conn == id
                ) {
                    self.connection = Connection::Free;
                }
            }
        }
    }

    fn accept_connections(&mut self) {
        loop {
            if !matches!(self.connection, Connection::Free) {
                match self.listener.accept() {
                    Ok((stream, _)) => drop(stream),
                    Err(_) => break,
                }
                continue;
            }
            let id = self.next_connection;
            let Some(writer) = net::accept(&self.listener, id, &self.secret, self.tx.clone())
            else {
                break;
            };
            self.next_connection += 1;
            self.connection = Connection::Pending { id, writer };
        }
    }

    fn run_loop(mut self, inbox: &Receiver<Message>) -> Result<(), String> {
        loop {
            let now = Instant::now();
            let wait = self.next_poll.saturating_duration_since(now).min(PERIOD);
            match inbox.recv_timeout(wait) {
                Ok(message) => self.handle(message)?,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            }
            self.accept_connections();
            let now = Instant::now();
            if now >= self.next_poll {
                self.next_poll = now + PERIOD;
                if self.watch.changed() {
                    if self.build.is_some() {
                        self.rebuild_after_build = true;
                    } else {
                        self.start_build();
                    }
                }
            }
        }
    }

    fn handle(&mut self, message: Message) -> Result<(), String> {
        match message {
            Message::Net(event) => {
                self.handle_net(event);
                Ok(())
            }
            Message::CoreBatch { core_id, bytes } => self.handle_core_batch(core_id, &bytes),
            Message::CoreDied {
                core_id,
                pid,
                reason,
            } => {
                self.handle_core_died(core_id, pid, &reason);
                Ok(())
            }
            Message::Built {
                generation,
                result,
                duration,
            } => {
                self.handle_built(generation, result, duration);
                Ok(())
            }
        }
    }
}

/// Runs the tool for `app` until the session ends.
///
/// # Errors
///
/// When the app does not build, the initial core does not start, or the
/// session runs out of node ids.
pub(crate) fn run(app: String) -> Result<(), String> {
    let built = compile::build(&app).map_err(|()| "the app did not build".to_owned())?;
    let dep_text = fs::read_to_string(&built.dep_info)
        .map_err(|error| format!("cannot read {}: {error}", built.dep_info.display()))?;
    let watch = Watch::new(depinfo::parse(&dep_text));
    let listener =
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|error| format!("{error}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("{error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("{error}"))?
        .port();
    let secret = Secret::generate().map_err(|error| format!("{error}"))?;
    let (tx, inbox) = mpsc::channel();
    let mut session = Session {
        app,
        tx,
        listener,
        secret,
        next_core: 0,
        next_connection: 0,
        next_build: 0,
        core: None,
        awaiting: None,
        ids: IdSpace::new(),
        last_sequence: 0,
        last_saved: None,
        headless: Headless::new(),
        history: Vec::new(),
        connection: Connection::Free,
        build: None,
        rebuild_after_build: false,
        watch,
        next_poll: Instant::now() + PERIOD,
    };
    session
        .spawn_core(&built.library, &[])
        .map_err(|error| format!("cannot start the core: {error}"))?;
    eprintln!(
        "ferrux dev: listening on 127.0.0.1:{port} secret {}",
        session.secret.hex()
    );
    session.run_loop(&inbox)
}
