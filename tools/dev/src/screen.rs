//! The renderer side: connections, their cores, saves and contracts.

use std::collections::BTreeMap;
use std::io;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use ferrux_protocol::{Event, WIRE_VERSION};

use crate::core::Core;
use crate::frame::LIMIT;
use crate::hello::Greeting;
use crate::message::Message;
use crate::net::{self, Decision, NetEvent};
use crate::renderer::{Candidate, CoreState, Desk, Line, Pending};
use crate::secret::Secret;

const SAVE_PATIENCE: Duration = Duration::from_millis(1500);
/// How many connections may be saying their hello at once.
const MAX_UNPROVEN: usize = 16;

/// Everything that belongs to the renderer that is connected right now.
pub(crate) struct Screen {
    pub(crate) app: String,
    tx: Sender<Message>,
    library: PathBuf,
    pub(crate) kept: Option<Vec<u8>>,
    next_core: u64,
    next_connection: u64,
    pub(crate) desk: Desk,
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
        if let Some(renderer) = self.desk.active()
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

    fn event(&mut self, id: u64, bytes: &[u8]) {
        let matches = self
            .desk
            .active_mut()
            .is_some_and(|renderer| renderer.line.id == id);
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
                if let Some(renderer) = self.desk.active_mut()
                    && let Some(local) = renderer.view.event(&event)
                    && let CoreState::Running { core, .. } = &renderer.core
                {
                    full = !core.dispatch(&local.encode());
                }
                if full {
                    eprintln!(
                        "ferrux dev: the core is not reading its input; stopping it; save a file to start another"
                    );
                    if let Some(renderer) = self.desk.active_mut() {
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
                let ours = self
                    .desk
                    .active_mut()
                    .is_some_and(|renderer| renderer.line.id == id);
                if ours {
                    eprintln!(
                        "ferrux dev: the renderer sent a frame of {length} bytes, over the limit of {LIMIT} bytes; disconnected"
                    );
                    self.disconnect_active();
                }
            }
            NetEvent::Closed { id } => {
                self.unproven.remove(&id);
                let active_closed = self
                    .desk
                    .active()
                    .is_some_and(|renderer| renderer.line.id == id);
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
}
