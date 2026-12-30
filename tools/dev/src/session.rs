//! One development session: the build, the watch and the renderer side.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use ferrux_protocol::{Batch, Event, WIRE_VERSION};

use crate::compile::{self, Built};
use crate::core::{Answer, Core, SAVE_PATIENCE};
use crate::depinfo;
use crate::frame::{self, LIMIT};
use crate::hello::{Contract, Greeting};
use crate::net::{self, Decision, NetEvent, WRITE_PATIENCE};
use crate::secret::Secret;
use crate::view::View;
use crate::watch::{PERIOD, Watch};

pub(crate) struct Line {
    pub(crate) id: u64,
    pub(crate) writer: TcpStream,
    pub(crate) contracts: Vec<Contract>,
}

impl Line {
    pub(crate) fn send(&mut self, bytes: &[u8]) -> Result<(), String> {
        frame::write(&mut self.writer, bytes).map_err(|error| {
            if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) {
                format!(
                    "the renderer stopped (did not read within {} ms); disconnected",
                    WRITE_PATIENCE.as_millis()
                )
            } else {
                format!("the renderer stopped (the connection failed: {error}); disconnected")
            }
        })
    }

    pub(crate) fn close(self) {
        let _ = self.writer.shutdown(Shutdown::Both);
    }
}

#[derive(Default)]
pub(crate) struct CoreState {
    pub(crate) core: Option<Core>,
    pub(crate) next: Option<Core>,
}

impl CoreState {
    pub(crate) fn save(&self, patience: Duration) -> Option<Vec<u8>> {
        self.core.as_ref()?.save(patience)
    }

    pub(crate) fn running(&self, core_id: u64) -> Option<&Core> {
        self.core.as_ref().filter(|core| core.id == core_id)
    }
}

pub(crate) struct Renderer {
    pub(crate) line: Line,
    pub(crate) view: View,
    pub(crate) core: CoreState,
}

pub(crate) struct Candidate {
    pub(crate) line: Line,
    pub(crate) decide: Sender<Decision>,
    pub(crate) loader: Core,
}

impl Candidate {
    pub(crate) fn refuse(self, sentence: &str) {
        let _ = self.decide.send(Decision::Refuse(sentence.to_owned()));
    }
}

#[derive(Default)]
pub(crate) struct Desk {
    pub(crate) active: Option<Renderer>,
    pub(crate) candidate: Option<Candidate>,
}

const MAX_UNPROVEN: usize = 16;
const CONTRACT_PATIENCE: Duration = Duration::from_millis(1000);

pub(crate) enum Message {
    Net(NetEvent),
    CoreReady(u64),
    CoreBatch(u64, Vec<u8>),
    CoreDied(u64, u32, String),
    Built(u64, Result<Built, ()>, Duration),
}

struct Build {
    generation: u64,
    started: SystemTime,
    stale: bool,
}

struct Session {
    app: String,
    tx: Sender<Message>,
    library: PathBuf,
    kept: Option<Vec<u8>>,
    next_core: u64,
    next_connection: u64,
    desk: Desk,
    unproven: BTreeMap<u64, TcpStream>,
    listener: TcpListener,
    secret: Secret,
    next_build: u64,
    build: Option<Build>,
    watch: Watch,
    next_poll: Instant,
}

impl Session {
    fn spawn_core(&mut self, library: &Path) -> io::Result<Core> {
        let id = self.next_core;
        self.next_core += 1;
        Core::spawn(id, library, self.tx.clone())
    }

    fn noticed(&mut self) {
        let saved = self
            .desk
            .active
            .as_ref()
            .and_then(|r| r.core.save(SAVE_PATIENCE));
        self.kept = saved.or(self.kept.take());
        if self.desk.candidate.is_none()
            && let Some(renderer) = self.desk.active.as_mut()
        {
            drop(renderer.core.next.take());
        }
    }

    fn active_is(&self, id: u64) -> bool {
        self.desk.active.as_ref().is_some_and(|r| r.line.id == id)
    }

    pub(crate) fn built(&mut self, library: PathBuf) {
        self.library = library;
        if self.desk.active.is_none() && self.desk.candidate.is_none() {
            return;
        }
        let library = self.library.clone();
        match self.spawn_core(&library) {
            Ok(core) => self.install_loader(core),
            Err(error) => say!(
                "cannot start a loader for the new library: {error}; the old app is still running"
            ),
        }
    }

    fn install_loader(&mut self, core: Core) {
        if let Some(candidate) = self.desk.candidate.as_mut() {
            drop(std::mem::replace(&mut candidate.loader, core));
        } else if let Some(renderer) = self.desk.active.as_mut() {
            drop(renderer.core.next.replace(core));
        }
    }

    fn event(&mut self, id: u64, bytes: &[u8]) {
        if !self.active_is(id) {
            return;
        }
        match Event::decode(bytes) {
            Err(error) => {
                say!("the renderer stopped (an event could not be read: {error}); disconnected");
                self.disconnect_active();
            }
            Ok(event) => {
                if let Some(renderer) = self.desk.active.as_mut() {
                    let full = renderer.view.event(&event).is_some_and(|local| {
                        renderer
                            .core
                            .core
                            .as_ref()
                            .is_some_and(|core| !core.dispatch(&local.encode()))
                    });
                    if full {
                        say!(
                            "the core is not reading its input; stopping it; save a file to start another"
                        );
                        renderer.core = CoreState::default();
                    }
                }
            }
        }
    }

    fn hello(&mut self, id: u64, greeting: Greeting, decide: Sender<Decision>) {
        let Some(writer) = self.unproven.remove(&id) else {
            drop(decide);
            return;
        };
        match greeting {
            Greeting::Good(contracts) => {
                let library = self.library.clone();
                match self.spawn_core(&library) {
                    Ok(core) => {
                        let line = Line {
                            id,
                            writer,
                            contracts,
                        };
                        if let Some(old) = self.desk.candidate.replace(Candidate {
                            line,
                            decide,
                            loader: core,
                        }) {
                            old.line.close();
                        }
                    }
                    Err(error) => {
                        Self::refuse(
                            &decide,
                            format!("ferrux dev: cannot start the core: {error}"),
                        );
                    }
                }
            }
            Greeting::Version(found) => Self::refuse(
                &decide,
                format!(
                    "ferrux dev: the renderer speaks wire version {found}, this tool speaks {WIRE_VERSION}; rebuild the app in Android Studio or Xcode and run it again"
                ),
            ),
            Greeting::WrongSecret | Greeting::Malformed => {}
        }
    }

    fn refuse(decide: &Sender<Decision>, sentence: String) {
        eprintln!("{sentence}");
        let _ = decide.send(Decision::Refuse(sentence));
    }

    pub(crate) fn net(&mut self, event: NetEvent) {
        match event {
            NetEvent::Hello(id, greeting, decide) => self.hello(id, greeting, decide),
            NetEvent::Event(id, bytes) => self.event(id, &bytes),
            NetEvent::BadFrame(id, length) => {
                if self.active_is(id) {
                    say!(
                        "the renderer stopped (a frame of {length} bytes is over the limit of {LIMIT}); disconnected"
                    );
                    self.disconnect_active();
                }
            }
            NetEvent::Closed(id) => {
                self.unproven.remove(&id);
                if self.active_is(id) {
                    say!("the renderer disconnected");
                    self.disconnect_active();
                    return;
                }
                if let Some(candidate) = self.desk.candidate.take_if(|c| c.line.id == id) {
                    candidate.line.close();
                }
            }
        }
    }

    pub(crate) fn accept(&mut self) {
        loop {
            let id = self.next_connection;
            let Some(writer) = net::accept(&self.listener, id, &self.secret, self.tx.clone())
            else {
                break;
            };
            self.next_connection += 1;
            self.unproven.insert(id, writer);
            if self.unproven.len() > MAX_UNPROVEN
                && let Some((_, old)) = self.unproven.pop_first()
            {
                let _ = old.shutdown(Shutdown::Both);
            }
        }
    }
    fn contracts_issue(&self, core: &Core, contracts: &[Contract]) -> Option<String> {
        contracts.iter().find_map(|contract| {
            match core.contract(&contract.name, CONTRACT_PATIENCE) {
                Answer::Found(fingerprint) if fingerprint == contract.fingerprint => None,
                Answer::Silent => Some(
                    "ferrux dev: the library did not answer the contract check; try again".into(),
                ),
                Answer::Found(_) | Answer::Missing => Some(format!(
                    "ferrux dev: the bindings of {} are not those of the Rust library; run `cargo run -p {} --bin bindings`, then rebuild the app in Android Studio or Xcode",
                    contract.name, self.app
                )),
            }
        })
    }

    fn retire(&mut self, renderer: Renderer) {
        self.kept = renderer.core.save(SAVE_PATIENCE).or(self.kept.take());
        let Renderer { line, core, .. } = renderer;
        drop(core);
        line.close();
    }

    pub(crate) fn disconnect_active(&mut self) {
        if let Some(active) = self.desk.active.take() {
            self.retire(active);
        }
    }

    fn start(&mut self, view: &mut View, core: Core) -> Option<Core> {
        view.restart_core();
        if core.start(self.kept.as_deref().unwrap_or_default()) {
            Some(core)
        } else {
            say!("the core did not take its start; save a file to start another");
            None
        }
    }

    fn finish_candidate(&mut self, candidate: Candidate, old: Option<Renderer>) {
        if let Some(sentence) = self.contracts_issue(&candidate.loader, &candidate.line.contracts) {
            eprintln!("{sentence}");
            candidate.refuse(&sentence);
            self.desk.active = old;
            return;
        }
        let Candidate {
            line,
            decide,
            loader,
        } = candidate;
        if decide.send(Decision::Accept).is_err() {
            drop(line);
            drop(loader);
            self.desk.active = old;
            return;
        }
        drop(decide);
        if let Some(active) = old {
            self.retire(active);
            say!("a newer renderer took the place of the old one");
        }
        let mut view = View::default();
        let core = self.start(&mut view, loader);
        self.desk.active = Some(Renderer {
            line,
            view,
            core: CoreState { core, next: None },
        });
    }

    fn ready_renderer(&mut self, mut renderer: Renderer, core_id: u64) -> Renderer {
        let Some(pending) = renderer.core.next.take_if(|c| c.id == core_id) else {
            return renderer;
        };
        if let Some(sentence) = self.contracts_issue(&pending, &renderer.line.contracts) {
            if renderer.core.core.is_some() {
                eprintln!("{sentence}; the old app is still running");
            } else {
                eprintln!("{sentence}");
            }
            drop(pending);
            return renderer;
        }
        if let Some(old) = renderer.core.core.take() {
            self.kept = old.save(SAVE_PATIENCE).or(self.kept.take());
            drop(old);
        }
        renderer.core.core = self.start(&mut renderer.view, pending);
        renderer
    }

    fn take_candidate(&mut self, core_id: u64) -> Option<Candidate> {
        self.desk.candidate.take_if(|c| c.loader.id == core_id)
    }

    pub(crate) fn core_ready(&mut self, core_id: u64) {
        if let Some(candidate) = self.take_candidate(core_id) {
            let old = self.desk.active.take();
            self.finish_candidate(candidate, old);
            return;
        }
        if let Some(active) = self.desk.active.take() {
            self.desk.active = Some(self.ready_renderer(active, core_id));
        }
    }

    fn dead_renderer(mut renderer: Renderer, core_id: u64, pid: u32, reason: &str) -> Renderer {
        if let Some(pending) = renderer.core.next.take_if(|c| c.id == core_id) {
            if renderer.core.core.is_some() {
                say!(
                    "the new library did not load: {reason}; the old app is still running; fix the error and save again"
                );
            } else {
                say!("the core stopped ({reason}) at process {pid}; save a file to start another");
            }
            drop(pending);
        } else if renderer.core.running(core_id).is_some() {
            say!("the core stopped ({reason}) at process {pid}; save a file to start another");
            renderer.core.core = None;
        }
        renderer
    }

    pub(crate) fn core_died(&mut self, core_id: u64, pid: u32, reason: &str) {
        if let Some(candidate) = self.take_candidate(core_id) {
            let sentence = format!(
                "ferrux dev: the app's library did not load: {reason}; fix the error and run the app again"
            );
            if self.desk.active.is_some() {
                eprintln!("{sentence}; the old app is still running");
            } else {
                eprintln!("{sentence}");
            }
            candidate.refuse(&sentence);
            return;
        }
        if let Some(active) = self.desk.active.take() {
            self.desk.active = Some(Self::dead_renderer(active, core_id, pid, reason));
        }
    }

    pub(crate) fn core_batch(&mut self, core_id: u64, bytes: &[u8]) -> Result<(), String> {
        let batch = Batch::decode(bytes)
            .map_err(|error| format!("the core sent a batch that cannot be read: {error}"))?;
        let failed = if let Some(renderer) = self.desk.active.as_mut()
            && let Some(core) = renderer.core.running(core_id)
        {
            let first = renderer.view.first();
            let elapsed = core.spawned.elapsed();
            let global = renderer.view.apply(&batch)?;
            match renderer.line.send(&global.encode()) {
                Ok(()) => {
                    if first {
                        say!("core ready in {} ms", elapsed.as_millis());
                    }
                    false
                }
                Err(reason) => {
                    say!("{reason}");
                    true
                }
            }
        } else {
            false
        };
        if failed {
            self.disconnect_active();
        }
        Ok(())
    }

    fn change_noticed(&mut self) {
        say!("change noticed");
        self.noticed();
    }

    fn note_change(&mut self) {
        self.change_noticed();
        if let Some(build) = &mut self.build {
            build.stale = true;
        } else {
            self.start_build_now();
        }
    }

    fn start_build_now(&mut self) {
        let generation = self.next_build;
        self.next_build += 1;
        self.build = Some(Build {
            generation,
            started: SystemTime::now(),
            stale: false,
        });
        let app = self.app.clone();
        let tx = self.tx.clone();
        let spawned = thread::Builder::new().name("build".into()).spawn(move || {
            let begin = Instant::now();
            let result = compile::build(&app);
            let _ = tx.send(Message::Built(generation, result, begin.elapsed()));
        });
        if let Err(error) = spawned {
            say!("cannot start the build thread: {error}");
            self.build = None;
        }
    }

    fn handle_built(
        &mut self,
        generation: u64,
        result: Result<compile::Built, ()>,
        duration: Duration,
    ) {
        let changed_now = self.watch.changed();
        if changed_now {
            self.change_noticed();
        }
        let Some(current) = self.build.as_ref().filter(|b| b.generation == generation) else {
            return;
        };
        let (started, was_stale) = (current.started, current.stale);
        self.build = None;
        let stale = was_stale || changed_now;
        let Ok(built) = result else {
            if stale {
                self.start_build_now();
            } else {
                say!(
                    "build failed; fix the error above, then save again; the old app is still running"
                );
            }
            return;
        };
        let new_file_changed = match fs::read_to_string(&built.dep_info) {
            Ok(text) => self.watch.replace(depinfo::parse(&text), started),
            Err(error) => {
                say!("cannot read {}: {error}", built.dep_info.display());
                false
            }
        };
        if new_file_changed {
            self.change_noticed();
        }
        if stale || new_file_changed {
            say!("source changed while building; building again (the running app is unchanged)");
            self.start_build_now();
            return;
        }
        say!("built in {} ms", duration.as_millis());
        self.built(built.library);
    }

    fn run_loop(mut self, inbox: &Receiver<Message>) -> Result<(), String> {
        loop {
            let wait = self
                .next_poll
                .saturating_duration_since(Instant::now())
                .min(PERIOD);
            match inbox.recv_timeout(wait) {
                Ok(message) => self.handle(message)?,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            }
            self.accept();
            let now = Instant::now();
            if now >= self.next_poll {
                self.next_poll = now + PERIOD;
                if self.watch.changed() {
                    self.note_change();
                }
            }
        }
    }

    fn handle(&mut self, message: Message) -> Result<(), String> {
        match message {
            Message::Net(event) => self.net(event),
            Message::CoreReady(core_id) => self.core_ready(core_id),
            Message::CoreBatch(core_id, bytes) => self.core_batch(core_id, &bytes)?,
            Message::CoreDied(id, pid, reason) => self.core_died(id, pid, &reason),
            Message::Built(number, result, duration) => self.handle_built(number, result, duration),
        }
        Ok(())
    }
}

fn io<T>(result: std::io::Result<T>) -> Result<T, String> {
    result.map_err(|error| error.to_string())
}

pub(crate) fn run(app: String) -> Result<(), String> {
    let built = compile::build(&app).map_err(|()| "the app did not build".to_owned())?;
    let dep_text = fs::read_to_string(&built.dep_info)
        .map_err(|error| format!("cannot read {}: {error}", built.dep_info.display()))?;
    let watch = Watch::new(depinfo::parse(&dep_text));
    let listener = io(TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))?;
    io(listener.set_nonblocking(true))?;
    let port = io(listener.local_addr())?.port();
    let secret = io(Secret::generate())?;
    let (tx, inbox) = mpsc::channel();
    let session = Session {
        app,
        tx,
        library: built.library,
        kept: None,
        next_core: 0,
        next_connection: 0,
        desk: Desk::default(),
        unproven: BTreeMap::new(),
        listener,
        secret,
        next_build: 0,
        build: None,
        watch,
        next_poll: Instant::now() + PERIOD,
    };
    let hex = session.secret.hex();
    say!("listening on 127.0.0.1:{port} secret {hex}");
    session.run_loop(&inbox)
}
