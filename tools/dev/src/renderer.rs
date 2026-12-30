//! The renderer side of a session: connections, their cores and their view.

use std::io;
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use crate::core::Core;
use crate::frame;
use crate::hello::Contract;
use crate::net::{Decision, WRITE_PATIENCE};
use crate::view::View;

/// One renderer socket and what it agreed on at its hello.
pub(crate) struct Line {
    pub(crate) id: u64,
    writer: TcpStream,
    pub(crate) contracts: Vec<Contract>,
}

impl Line {
    pub(crate) fn new(id: u64, writer: TcpStream, contracts: Vec<Contract>) -> Self {
        Self {
            id,
            writer,
            contracts,
        }
    }

    /// Writes one batch; an error says why the renderer is going away.
    pub(crate) fn send(&mut self, bytes: &[u8]) -> Result<(), String> {
        frame::write(&mut self.writer, bytes).map_err(|error| {
            if matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ) {
                format!(
                    "the renderer did not read within {} ms; disconnected",
                    WRITE_PATIENCE.as_millis()
                )
            } else {
                format!("the connection to the renderer failed ({error}); disconnected")
            }
        })
    }

    pub(crate) fn close(self) {
        let _ = self.writer.shutdown(Shutdown::Both);
    }
}

/// A child loading the next core, not started yet.
pub(crate) struct Pending {
    pub(crate) core: Core,
    pub(crate) spawned: Instant,
}

/// What is loaded and what runs for one renderer.
pub(crate) enum CoreState {
    /// No core is running; a child may already be loading the next one.
    Down { loader: Option<Pending> },
    /// A core is running; a child may be loading a newer library for it.
    Running {
        core: Core,
        spawned: Instant,
        next: Option<Pending>,
    },
}

/// One active renderer and its core.
pub(crate) struct Renderer {
    pub(crate) line: Line,
    pub(crate) view: View,
    pub(crate) core: CoreState,
}

impl Renderer {
    pub(crate) fn save(&self, patience: Duration) -> Option<Vec<u8>> {
        match &self.core {
            CoreState::Running { core, .. } => core.save(patience),
            CoreState::Down { .. } => None,
        }
    }

    pub(crate) fn stop(self) {
        match self.core {
            CoreState::Down { loader } => {
                if let Some(mut pending) = loader {
                    pending.core.shutdown();
                }
            }
            CoreState::Running { mut core, next, .. } => {
                core.shutdown();
                if let Some(pending) = next {
                    let mut loader = pending.core;
                    loader.shutdown();
                }
            }
        }
        self.line.close();
    }
}

/// A newer renderer waiting for its library to load and its contracts to pass.
pub(crate) struct Candidate {
    pub(crate) line: Line,
    pub(crate) decide: Sender<Decision>,
    pub(crate) loader: Core,
    pub(crate) spawned: Instant,
}

impl Candidate {
    /// Stops the loader and lets the waiting reader close the socket.
    pub(crate) fn discard(self) {
        drop(self.decide);
        self.line.close();
        let mut loader = self.loader;
        loader.shutdown();
    }

    /// Refuses the renderer with a sentence, before the loader starts anything.
    pub(crate) fn refuse(self, sentence: &str) {
        let _ = self.decide.send(Decision::Refuse(sentence.to_owned()));
        drop(self.decide);
        drop(self.line);
        let mut loader = self.loader;
        loader.shutdown();
    }
}

/// The renderer side of the session: one state at a time.
pub(crate) enum Desk {
    Empty,
    /// A first renderer is loading its core.
    Starting(Candidate),
    /// One renderer has its core.
    Running(Renderer),
    /// A newer renderer is loading while the old one still answers.
    Replacing {
        active: Renderer,
        candidate: Candidate,
    },
}

impl Desk {
    /// The renderer currently in charge, if any.
    pub(crate) fn active(&self) -> Option<&Renderer> {
        match self {
            Self::Running(renderer) => Some(renderer),
            Self::Replacing { active, .. } => Some(active),
            Self::Empty | Self::Starting(_) => None,
        }
    }

    /// The renderer currently in charge, mutably.
    pub(crate) fn active_mut(&mut self) -> Option<&mut Renderer> {
        match self {
            Self::Running(renderer) => Some(renderer),
            Self::Replacing { active, .. } => Some(active),
            Self::Empty | Self::Starting(_) => None,
        }
    }
}

impl Renderer {
    /// Whether `core_id` is the core currently running for this renderer.
    pub(crate) fn is_running(&self, core_id: u64) -> bool {
        matches!(&self.core, CoreState::Running { core, .. } if core.id() == core_id)
    }
}
