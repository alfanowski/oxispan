//! A renderer, the cores behind it and the one waiting to take its place.

use std::io::ErrorKind;
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::Sender;
use std::time::Duration;

use crate::core::Core;
use crate::frame;
use crate::hello::Contract;
use crate::net::{Decision, WRITE_PATIENCE, refusal};
use crate::view::View;

/// The socket to a renderer, and the contracts it was built with.
pub(crate) struct Line {
    pub(crate) id: u64,
    pub(crate) writer: TcpStream,
    pub(crate) contracts: Vec<Contract>,
}

impl Line {
    /// Sends a batch, or says why the renderer is let go: one that does not read must not stop the tool.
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

/// The core that answers and, while it still does, the one that is loading to take its place.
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

/// A phone that was let in, what it shows and the core it talks to.
pub(crate) struct Renderer {
    pub(crate) line: Line,
    pub(crate) view: View,
    pub(crate) core: CoreState,
}

/// A phone with the right secret, until the library is loaded and its contracts are compared.
pub(crate) struct Candidate {
    pub(crate) line: Line,
    pub(crate) decide: Sender<Decision>,
    pub(crate) loader: Core,
}

impl Candidate {
    pub(crate) fn refuse(self, sentence: &str) {
        let Candidate {
            mut line,
            decide,
            loader,
        } = self;
        let _ = frame::write(&mut line.writer, &refusal(sentence));
        let _ = line.writer.shutdown(Shutdown::Write);
        let _ = decide.send(Decision::Refuse);
        drop(loader);
    }
}

/// Who is here. The newest renderer takes the place of `active`, which keeps working until then.
#[derive(Default)]
pub(crate) struct Desk {
    pub(crate) active: Option<Renderer>,
    pub(crate) candidate: Option<Candidate>,
}
