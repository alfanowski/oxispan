//! Cores changing for a renderer: ready, swapping, dying and showing.

use std::time::Duration;

use ferrux_protocol::Batch;

use crate::core::{ContractAnswer, Core};
use crate::hello::Contract;
use crate::net::Decision;
use crate::renderer::{Candidate, CoreState, Desk, Renderer};
use crate::screen::Screen;
use crate::view::View;

const SAVE_PATIENCE: Duration = Duration::from_millis(1500);
const CONTRACT_PATIENCE: Duration = Duration::from_millis(1000);

impl Screen {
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

    pub(crate) fn retire(&mut self, renderer: Renderer) {
        if let Some(bytes) = renderer.save(SAVE_PATIENCE) {
            self.kept = Some(bytes);
        }
        renderer.stop();
    }

    pub(crate) fn disconnect_active(&mut self) {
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
                    let sentence = format!(
                        "ferrux dev: the app's library did not load: {reason}; fix the error and run the app again"
                    );
                    eprintln!("{sentence}");
                    candidate.refuse(&sentence);
                } else {
                    self.desk = Desk::Starting(candidate);
                }
            }
            Desk::Replacing { active, candidate } => {
                if candidate.loader.id() == core_id {
                    let sentence = format!(
                        "ferrux dev: the app's library did not load: {reason}; fix the error and run the app again"
                    );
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
        let matches = desk
            .active()
            .is_some_and(|renderer| renderer.is_running(core_id));
        if !matches {
            self.desk = desk;
            return Ok(());
        }
        let renderer = desk.active_mut().expect("the active renderer");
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
