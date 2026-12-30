//! What the tool's threads tell its main loop.

use std::time::Duration;

use crate::compile::Built;
use crate::net::NetEvent;

/// One thing that happened outside the main loop.
pub(crate) enum Message {
    /// A renderer connection changed.
    Net(NetEvent),
    /// A child loaded its library and is ready to be checked and started.
    CoreReady {
        /// Which core.
        core_id: u64,
    },
    /// A core showed a batch.
    CoreBatch {
        /// Which core.
        core_id: u64,
        /// The bytes from its `show`.
        bytes: Vec<u8>,
    },
    /// A core stopped.
    CoreDied {
        /// Which core.
        core_id: u64,
        /// Its process id, for the terminal.
        pid: u32,
        /// Why it stopped.
        reason: String,
    },
    /// The build thread finished.
    Built {
        /// Which build.
        generation: u64,
        /// The library, or a failure already printed by cargo.
        result: Result<Built, ()>,
        /// How long cargo took.
        duration: Duration,
    },
}
