//! One development session: the build, the watch and the renderer side.

use std::fs;
use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::compile;
use crate::depinfo;
use crate::message::Message;
use crate::screen::Screen;
use crate::secret::Secret;
use crate::watch::{PERIOD, Watch};

enum Builder {
    Idle,
    Running {
        generation: u64,
        started: SystemTime,
    },
    /// The running cargo build is already old; build again when it ends.
    Stale {
        generation: u64,
        started: SystemTime,
    },
}

struct Session {
    tx: Sender<Message>,
    listener: TcpListener,
    secret: Secret,
    next_build: u64,
    builder: Builder,
    watch: Watch,
    next_poll: Instant,
    screen: Screen,
}

impl Session {
    fn change_noticed(&mut self) {
        eprintln!("ferrux dev: change noticed");
        self.screen.save_active();
        self.screen.cancel_reload();
    }

    fn note_change(&mut self) {
        self.change_noticed();
        match self.builder {
            Builder::Idle => self.start_build_now(),
            Builder::Running {
                generation,
                started,
            } => {
                self.builder = Builder::Stale {
                    generation,
                    started,
                };
            }
            Builder::Stale { .. } => {}
        }
    }

    fn start_build_now(&mut self) {
        let generation = self.next_build;
        self.next_build += 1;
        let started = SystemTime::now();
        self.builder = Builder::Running {
            generation,
            started,
        };
        let app = self.screen.app().to_owned();
        let tx = self.tx.clone();
        let spawned = thread::Builder::new().name("build".into()).spawn(move || {
            let begin = Instant::now();
            let result = compile::build(&app);
            let duration = begin.elapsed();
            let _ = tx.send(Message::Built {
                generation,
                result,
                duration,
            });
        });
        if let Err(error) = spawned {
            eprintln!("ferrux dev: cannot start the build thread: {error}");
            self.builder = Builder::Idle;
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
        let (started, was_stale) = match self.builder {
            Builder::Running {
                generation: current,
                started,
            } if current == generation => (started, false),
            Builder::Stale {
                generation: current,
                started,
            } if current == generation => (started, true),
            _ => return,
        };
        self.builder = Builder::Idle;
        let stale = was_stale || changed_now;
        let Ok(built) = result else {
            if stale {
                self.start_build_now();
            } else {
                eprintln!(
                    "ferrux dev: build failed; fix the error above, then save again; the old app is still running"
                );
            }
            return;
        };
        let new_file_changed = match fs::read_to_string(&built.dep_info) {
            Ok(text) => self.watch.replace(depinfo::parse(&text), started),
            Err(error) => {
                eprintln!(
                    "ferrux dev: cannot read {}: {error}",
                    built.dep_info.display()
                );
                false
            }
        };
        if new_file_changed {
            self.change_noticed();
        }
        if stale || new_file_changed {
            eprintln!(
                "ferrux dev: source changed while building; building again (the running app is unchanged)"
            );
            self.start_build_now();
            return;
        }
        eprintln!("ferrux dev: built in {} ms", duration.as_millis());
        self.screen.built(built.library);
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
            self.screen.accept(&self.listener, &self.secret);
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
            Message::Net(event) => self.screen.net(event),
            Message::CoreReady { core_id } => self.screen.core_ready(core_id),
            Message::CoreBatch { core_id, bytes } => {
                self.screen.core_batch(core_id, &bytes)?;
            }
            Message::CoreDied {
                core_id,
                pid,
                reason,
            } => self.screen.core_died(core_id, pid, &reason),
            Message::Built {
                generation,
                result,
                duration,
            } => self.handle_built(generation, result, duration),
        }
        Ok(())
    }
}

/// Runs the tool for `app` until the session ends.
///
/// # Errors
///
/// When the app does not build or the session runs out of node ids.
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
    let screen = Screen::new(app, tx.clone(), built.library);
    let session = Session {
        tx,
        listener,
        secret,
        next_build: 0,
        builder: Builder::Idle,
        watch,
        next_poll: Instant::now() + PERIOD,
        screen,
    };
    eprintln!(
        "ferrux dev: listening on 127.0.0.1:{port} secret {}",
        session.secret.hex()
    );
    session.run_loop(&inbox)
}
