//! The renderer side: connections, their cores, saves and contracts.

use std::collections::BTreeMap;
use std::io;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use ferrux_protocol::{Batch, Event, WIRE_VERSION};

use crate::core::{ContractAnswer, Core};
use crate::frame::LIMIT;
use crate::hello::{Contract, Greeting};
use crate::message::Message;
use crate::net::{self, Decision, NetEvent};
use crate::renderer::{Candidate, CoreState, Desk, Line, Pending, Renderer};
use crate::secret::Secret;
use crate::view::View;

const SAVE_PATIENCE: Duration = Duration::from_millis(1500);
const CONTRACT_PATIENCE: Duration = Duration::from_millis(1000);
/// How many connections may be saying their hello at once.
const MAX_UNPROVEN: usize = 16;

fn active(desk: &Desk) -> Option<&Renderer> {
    match desk {
        Desk::Running(renderer) => Some(renderer),
        Desk::Replacing { active, .. } => Some(active),
        Desk::Empty | Desk::Starting(_) => None,
    }
}

fn active_mut(desk: &mut Desk) -> Option<&mut Renderer> {
    match desk {
        Desk::Running(renderer) => Some(renderer),
        Desk::Replacing { active, .. } => Some(active),
        Desk::Empty | Desk::Starting(_) => None,
    }
}

fn running(renderer: &Renderer, core_id: u64) -> bool {
    matches!(&renderer.core, CoreState::Running { core, .. } if core.id() == core_id)
}

/// Everything that belongs to the renderer that is connected right now.
pub(crate) struct Screen {
    app: String,
    tx: Sender<Message>,
    library: PathBuf,
    kept: Option<Vec<u8>>,
    next_core: u64,
    next_connection: u64,
    desk: Desk,
    unproven: BTreeMap<u64, TcpStream>,
}

impl Screen {
    pub(crate) fn new(app: String, tx: Sender<Message>, library: PathBuf) -> Self {
        Self {
            app,
            tx,
            library,
            kept: None,
            next_core: 0,
            next_connection: 0,
            desk: Desk::Empty,
            unproven: BTreeMap::new(),
        }
    }

    pub(crate) fn app(&self) -> &str {
        &self.app
    }

    fn spawn_core(&mut self, library: &Path) -> io::Result<Core> {
        let id = self.next_core;
        self.next_core += 1;
        Core::spawn(id, library, self.tx.clone())
    }

    /// Drops a loader that was getting an older library ready for the next core.
    pub(crate) fn cancel_reload(&mut self) {
        if let Desk::Running(renderer) = &mut self.desk {
            let pending = match &mut renderer.core {
                CoreState::Down { loader } => loader.take(),
                CoreState::Running { next, .. } => next.take(),
            };
            if let Some(pending) = pending {
                let mut loader = pending.core;
                loader.shutdown();
            }
        }
    }

    /// Saves what the running core holds, if there is one.
    pub(crate) fn save_active(&mut self) {
        if let Some(renderer) = active(&self.desk)
            && let Some(bytes) = renderer.save(SAVE_PATIENCE)
        {
            self.kept = Some(bytes);
        }
    }

    /// Uses the library cargo just built; a renderer waiting for a core loads
    /// it while its old core, if any, keeps answering.
    pub(crate) fn built(&mut self, library: PathBuf) {
        self.library = library;
        if matches!(self.desk, Desk::Empty) {
            return;
        }
        let library = self.library.clone();
        match self.spawn_core(&library) {
            Ok(core) => self.install_loader(core),
            Err(error) => eprintln!(
                "ferrux dev: cannot start a loader for the new library: {error}; the old app is still running"
            ),
        }
    }

    fn install_loader(&mut self, core: Core) {
        let pending = Pending {
            core,
            spawned: Instant::now(),
        };
        match &mut self.desk {
            Desk::Empty => {
                let mut orphan = pending.core;
                orphan.shutdown();
            }
            Desk::Starting(candidate) | Desk::Replacing { candidate, .. } => {
                let mut old = std::mem::replace(&mut candidate.loader, pending.core);
                candidate.spawned = pending.spawned;
                old.shutdown();
            }
            Desk::Running(renderer) => match &mut renderer.core {
                CoreState::Down { loader } => {
                    if let Some(old) = loader.replace(pending) {
                        let mut old = old.core;
                        old.shutdown();
                    }
                }
                CoreState::Running { next, .. } => {
                    if let Some(old) = next.replace(pending) {
                        let mut old = old.core;
                        old.shutdown();
                    }
                }
            },
        }
    }

    fn contracts_issue(&self, core: &Core, contracts: &[Contract]) -> Option<String> {
        for contract in contracts {
            match core.contract(&contract.name, CONTRACT_PATIENCE) {
                ContractAnswer::Found(fingerprint) if fingerprint == contract.fingerprint => {}
                ContractAnswer::Found(_) | ContractAnswer::Missing => {
                    return Some(format!(
                        "ferrux dev: the bindings of {} are not those of the Rust library; run `cargo run -p {} --bin bindings`, then rebuild the app in Android Studio or Xcode",
                        contract.name, self.app
                    ));
                }
                ContractAnswer::Silent => {
                    return Some(
                        "ferrux dev: the library did not answer the contract check; try again"
                            .into(),
                    );
                }
            }
        }
        None
    }

    fn retire(&mut self, renderer: Renderer) {
        if let Some(bytes) = renderer.save(SAVE_PATIENCE) {
            self.kept = Some(bytes);
        }
        renderer.stop();
    }

    fn disconnect_active(&mut self) {
        match std::mem::replace(&mut self.desk, Desk::Empty) {
            Desk::Empty => {}
            Desk::Starting(candidate) => self.desk = Desk::Starting(candidate),
            Desk::Running(renderer) => self.retire(renderer),
            Desk::Replacing { active, candidate } => {
                self.retire(active);
                self.desk = Desk::Starting(candidate);
            }
        }
    }

    fn finish_candidate(&mut self, candidate: Candidate, old: Option<Renderer>) {
        if let Some(sentence) = self.contracts_issue(&candidate.loader, &candidate.line.contracts) {
            eprintln!("{sentence}");
            candidate.refuse(&sentence);
            if let Some(active) = old {
                self.desk = Desk::Running(active);
            }
            return;
        }
        let Candidate {
            line,
            decide,
            loader,
            spawned,
        } = candidate;
        if decide.send(Decision::Accept).is_err() {
            drop(line);
            let mut loader = loader;
            loader.shutdown();
            if let Some(active) = old {
                self.desk = Desk::Running(active);
            }
            return;
        }
        drop(decide);
        if let Some(active) = old {
            self.retire(active);
            eprintln!("ferrux dev: a newer renderer took the place of the old one");
        }
        let kept = self.kept.clone().unwrap_or_default();
        let mut view = View::new();
        view.restart_core();
        if loader.start(&kept) {
            self.desk = Desk::Running(Renderer {
                line,
                view,
                core: CoreState::Running {
                    core: loader,
                    spawned,
                    next: None,
                },
            });
        } else {
            eprintln!("ferrux dev: the core did not take its start; save a file to start another");
            let mut loader = loader;
            loader.shutdown();
            self.desk = Desk::Running(Renderer {
                line,
                view,
                core: CoreState::Down { loader: None },
            });
        }
    }

    fn ready_renderer(&mut self, mut renderer: Renderer, core_id: u64) -> Renderer {
        let state = std::mem::replace(&mut renderer.core, CoreState::Down { loader: None });
        match state {
            CoreState::Down {
                loader: Some(pending),
            } if pending.core.id() == core_id => {
                if let Some(sentence) =
                    self.contracts_issue(&pending.core, &renderer.line.contracts)
                {
                    eprintln!("{sentence}");
                    let mut dead = pending.core;
                    dead.shutdown();
                    return renderer;
                }
                renderer.view.restart_core();
                let kept = self.kept.clone().unwrap_or_default();
                let mut loader = pending.core;
                if loader.start(&kept) {
                    renderer.core = CoreState::Running {
                        core: loader,
                        spawned: pending.spawned,
                        next: None,
                    };
                } else {
                    eprintln!(
                        "ferrux dev: the core did not take its start; save a file to start another"
                    );
                    loader.shutdown();
                    renderer.core = CoreState::Down { loader: None };
                }
            }
            CoreState::Down { loader } => {
                renderer.core = CoreState::Down { loader };
            }
            CoreState::Running {
                core,
                spawned,
                next: Some(pending),
            } if pending.core.id() == core_id => {
                if let Some(sentence) =
                    self.contracts_issue(&pending.core, &renderer.line.contracts)
                {
                    eprintln!("{sentence}; the old app is still running");
                    let mut loader = pending.core;
                    loader.shutdown();
                    renderer.core = CoreState::Running {
                        core,
                        spawned,
                        next: None,
                    };
                    return renderer;
                }
                if let Some(bytes) = core.save(SAVE_PATIENCE) {
                    self.kept = Some(bytes);
                }
                let mut old = core;
                old.shutdown();
                renderer.view.restart_core();
                let kept = self.kept.clone().unwrap_or_default();
                let mut loader = pending.core;
                if loader.start(&kept) {
                    renderer.core = CoreState::Running {
                        core: loader,
                        spawned: pending.spawned,
                        next: None,
                    };
                } else {
                    eprintln!(
                        "ferrux dev: the core did not take its start; save a file to start another"
                    );
                    loader.shutdown();
                    renderer.core = CoreState::Down { loader: None };
                }
            }
            CoreState::Running {
                core,
                spawned,
                next,
            } => {
                renderer.core = CoreState::Running {
                    core,
                    spawned,
                    next,
                };
            }
        }
        renderer
    }

    fn core_ready_inner(&mut self, core_id: u64) {
        match std::mem::replace(&mut self.desk, Desk::Empty) {
            Desk::Empty => {}
            Desk::Starting(candidate) => {
                if candidate.loader.id() == core_id {
                    self.finish_candidate(candidate, None);
                } else {
                    self.desk = Desk::Starting(candidate);
                }
            }
            Desk::Replacing { active, candidate } => {
                if candidate.loader.id() == core_id {
                    self.finish_candidate(candidate, Some(active));
                } else {
                    let active = self.ready_renderer(active, core_id);
                    self.desk = Desk::Replacing { active, candidate };
                }
            }
            Desk::Running(renderer) => {
                let renderer = self.ready_renderer(renderer, core_id);
                self.desk = Desk::Running(renderer);
            }
        }
    }

    fn dead_renderer(mut renderer: Renderer, core_id: u64, pid: u32, reason: &str) -> Renderer {
        let state = std::mem::replace(&mut renderer.core, CoreState::Down { loader: None });
        match state {
            CoreState::Down {
                loader: Some(pending),
            } if pending.core.id() == core_id => {
                eprintln!(
                    "ferrux dev: the core stopped ({reason}) at process {pid}; save a file to start another"
                );
                let mut loader = pending.core;
                loader.shutdown();
            }
            CoreState::Down { loader } => {
                renderer.core = CoreState::Down { loader };
            }
            CoreState::Running {
                core,
                next: Some(pending),
                ..
            } if core.id() == core_id => {
                eprintln!(
                    "ferrux dev: the core stopped ({reason}) at process {pid}; save a file to start another"
                );
                let mut old = core;
                old.shutdown();
                renderer.core = CoreState::Down {
                    loader: Some(pending),
                };
            }
            CoreState::Running {
                core,
                spawned,
                next: Some(pending),
            } if pending.core.id() == core_id => {
                eprintln!(
                    "ferrux dev: the new library did not load: {reason}; the old app is still running; fix the error and save again"
                );
                let mut loader = pending.core;
                loader.shutdown();
                renderer.core = CoreState::Running {
                    core,
                    spawned,
                    next: None,
                };
            }
            CoreState::Running {
                core,
                spawned,
                next: Some(pending),
            } => {
                renderer.core = CoreState::Running {
                    core,
                    spawned,
                    next: Some(pending),
                };
            }
            CoreState::Running {
                core, next: None, ..
            } if core.id() == core_id => {
                eprintln!(
                    "ferrux dev: the core stopped ({reason}) at process {pid}; save a file to start another"
                );
                let mut old = core;
                old.shutdown();
            }
            CoreState::Running {
                core,
                spawned,
                next: None,
            } => {
                renderer.core = CoreState::Running {
                    core,
                    spawned,
                    next: None,
                };
            }
        }
        renderer
    }

    fn core_died_inner(&mut self, core_id: u64, pid: u32, reason: &str) {
        match std::mem::replace(&mut self.desk, Desk::Empty) {
            Desk::Empty => {}
            Desk::Starting(candidate) => {
                if candidate.loader.id() == core_id {
                    let sentence = format!("ferrux dev: the app's library did not load: {reason}");
                    eprintln!("{sentence}");
                    candidate.refuse(&sentence);
                } else {
                    self.desk = Desk::Starting(candidate);
                }
            }
            Desk::Replacing { active, candidate } => {
                if candidate.loader.id() == core_id {
                    let sentence = format!("ferrux dev: the app's library did not load: {reason}");
                    eprintln!("{sentence}; the old app is still running");
                    candidate.refuse(&sentence);
                    self.desk = Desk::Running(active);
                } else {
                    let active = Self::dead_renderer(active, core_id, pid, reason);
                    self.desk = Desk::Replacing { active, candidate };
                }
            }
            Desk::Running(renderer) => {
                let renderer = Self::dead_renderer(renderer, core_id, pid, reason);
                self.desk = Desk::Running(renderer);
            }
        }
    }

    fn core_batch_inner(&mut self, core_id: u64, bytes: &[u8]) -> Result<(), String> {
        let batch = Batch::decode(bytes)
            .map_err(|error| format!("the core sent a batch that cannot be read: {error}"))?;
        let mut desk = std::mem::replace(&mut self.desk, Desk::Empty);
        let matches = active(&desk).is_some_and(|renderer| running(renderer, core_id));
        if !matches {
            self.desk = desk;
            return Ok(());
        }
        let renderer = active_mut(&mut desk).expect("the active renderer");
        let first = renderer.view.first();
        let elapsed = match &renderer.core {
            CoreState::Running { spawned, .. } => spawned.elapsed(),
            CoreState::Down { .. } => Duration::ZERO,
        };
        let global = match renderer.view.apply(&batch) {
            Ok(global) => global,
            Err(error) => {
                self.desk = desk;
                return Err(error);
            }
        };
        let mut disconnect = false;
        if let Err(reason) = renderer.line.send(&global.encode()) {
            eprintln!("ferrux dev: {reason}");
            disconnect = true;
        } else if first {
            eprintln!("ferrux dev: core ready in {} ms", elapsed.as_millis());
        }
        self.desk = desk;
        if disconnect {
            self.disconnect_active();
        }
        Ok(())
    }

    fn event(&mut self, id: u64, bytes: &[u8]) {
        let matches = active_mut(&mut self.desk).is_some_and(|renderer| renderer.line.id == id);
        if !matches {
            return;
        }
        match Event::decode(bytes) {
            Err(error) => {
                eprintln!(
                    "ferrux dev: the renderer sent an event that cannot be read: {error}; disconnected"
                );
                self.disconnect_active();
            }
            Ok(event) => {
                let mut full = false;
                if let Some(renderer) = active_mut(&mut self.desk)
                    && let Some(local) = renderer.view.event(&event)
                    && let CoreState::Running { core, .. } = &renderer.core
                {
                    full = !core.dispatch(&local.encode());
                }
                if full {
                    eprintln!(
                        "ferrux dev: the core is not reading its input; stopping it; save a file to start another"
                    );
                    if let Some(renderer) = active_mut(&mut self.desk) {
                        let state =
                            std::mem::replace(&mut renderer.core, CoreState::Down { loader: None });
                        match state {
                            CoreState::Running { mut core, next, .. } => {
                                core.shutdown();
                                if let Some(pending) = next {
                                    let mut loader = pending.core;
                                    loader.shutdown();
                                }
                            }
                            CoreState::Down { loader } => {
                                renderer.core = CoreState::Down { loader };
                            }
                        }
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
                        let candidate = Candidate {
                            line: Line::new(id, writer, contracts),
                            decide,
                            loader: core,
                            spawned: Instant::now(),
                        };
                        self.install_candidate(candidate);
                    }
                    Err(error) => {
                        let sentence = format!("ferrux dev: cannot start the core: {error}");
                        eprintln!("{sentence}");
                        let _ = decide.send(Decision::Refuse(sentence));
                        drop(writer);
                    }
                }
            }
            Greeting::Version(found) => {
                let sentence = format!(
                    "ferrux dev: the renderer speaks wire version {found}, this tool speaks {WIRE_VERSION}; rebuild the app in Android Studio or Xcode and run it again"
                );
                eprintln!("{sentence}");
                let _ = decide.send(Decision::Refuse(sentence));
                drop(writer);
            }
            Greeting::WrongSecret | Greeting::Malformed => {
                drop(decide);
                drop(writer);
            }
        }
    }

    fn install_candidate(&mut self, candidate: Candidate) {
        match std::mem::replace(&mut self.desk, Desk::Empty) {
            Desk::Empty => self.desk = Desk::Starting(candidate),
            Desk::Starting(old) => {
                old.discard();
                self.desk = Desk::Starting(candidate);
            }
            Desk::Running(active) => {
                self.desk = Desk::Replacing { active, candidate };
            }
            Desk::Replacing {
                active,
                candidate: old,
            } => {
                old.discard();
                self.desk = Desk::Replacing { active, candidate };
            }
        }
    }

    /// One connection event.
    pub(crate) fn net(&mut self, event: NetEvent) {
        match event {
            NetEvent::Hello {
                id,
                greeting,
                decide,
            } => self.hello(id, greeting, decide),
            NetEvent::Event { id, bytes } => self.event(id, &bytes),
            NetEvent::BadFrame { id, length } => {
                let ours =
                    active_mut(&mut self.desk).is_some_and(|renderer| renderer.line.id == id);
                if ours {
                    eprintln!(
                        "ferrux dev: the renderer sent a frame of {length} bytes, over the limit of {LIMIT} bytes; disconnected"
                    );
                    self.disconnect_active();
                }
            }
            NetEvent::Closed { id } => {
                self.unproven.remove(&id);
                let active_closed =
                    active(&self.desk).is_some_and(|renderer| renderer.line.id == id);
                if active_closed {
                    eprintln!("ferrux dev: the renderer disconnected");
                    self.disconnect_active();
                    return;
                }
                match std::mem::replace(&mut self.desk, Desk::Empty) {
                    Desk::Starting(candidate) if candidate.line.id == id => candidate.discard(),
                    Desk::Replacing { active, candidate } if candidate.line.id == id => {
                        candidate.discard();
                        self.desk = Desk::Running(active);
                    }
                    other => self.desk = other,
                }
            }
        }
    }

    /// Accepts as many waiting connections as there are, keeping unproven
    /// handshakes bounded without letting an old one keep a new one out.
    pub(crate) fn accept(&mut self, listener: &TcpListener, secret: &Secret) {
        loop {
            let id = self.next_connection;
            let Some(writer) = net::accept(listener, id, secret, self.tx.clone()) else {
                break;
            };
            self.next_connection += 1;
            self.unproven.insert(id, writer);
            if self.unproven.len() > MAX_UNPROVEN {
                let oldest = *self.unproven.keys().next().expect("an unproven connection");
                if let Some(old) = self.unproven.remove(&oldest) {
                    let _ = old.shutdown(Shutdown::Both);
                }
            }
        }
    }

    pub(crate) fn core_ready(&mut self, core_id: u64) {
        self.core_ready_inner(core_id);
    }

    pub(crate) fn core_died(&mut self, core_id: u64, pid: u32, reason: &str) {
        self.core_died_inner(core_id, pid, reason);
    }

    pub(crate) fn core_batch(&mut self, core_id: u64, bytes: &[u8]) -> Result<(), String> {
        self.core_batch_inner(core_id, bytes)
    }
}
