//! The socket a renderer connects to, one connection per reader thread.

use std::io::{self, Read};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::frame::{self, FrameRead};
use crate::hello::{self, Greeting, Proven};
use crate::message::Message;
use crate::secret::Secret;

/// How long one hello, including its decision and any refusal drain, may take.
const HELLO_PATIENCE: Duration = Duration::from_secs(5);
/// How long a write to a renderer may take before it is disconnected.
pub(crate) const WRITE_PATIENCE: Duration = Duration::from_millis(500);
/// How long a refused connection gets to read its sentence and leave.
const REFUSAL_DRAIN: Duration = Duration::from_millis(200);
/// How many bytes a refused connection may still send while leaving.
const DRAIN_LIMIT: usize = 4096;

/// What a renderer connection tells the main loop.
pub(crate) enum NetEvent {
    /// Its secret was right and its hello depends on the main loop's answer.
    Hello {
        /// Which connection.
        id: u64,
        /// What was read after a right secret.
        greeting: Proven,
        /// Where the answer goes.
        decide: Sender<Decision>,
    },
    /// One event frame arrived.
    Event {
        /// Which connection.
        id: u64,
        /// The bytes of one event.
        bytes: Vec<u8>,
    },
    /// A frame's length was over the limit (or zero).
    BadFrame {
        /// Which connection.
        id: u64,
        /// The length it claimed.
        length: u32,
    },
    /// The connection closed before it was accepted.
    Closed {
        /// Which connection.
        id: u64,
    },
}

/// What the main loop tells a connection's reader after its hello.
pub(crate) enum Decision {
    /// The hello was right: read event frames.
    Accept,
    /// Refuse with this sentence and close.
    Refuse(String),
}

/// Reads from the stream while the one hello deadline still has time left.
struct Until<'a> {
    stream: &'a mut TcpStream,
    deadline: Instant,
}

impl Read for Until<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let remaining = self
            .deadline
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
            .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "the hello ran out of time"))?;
        self.stream.set_read_timeout(Some(remaining))?;
        self.stream.read(buffer)
    }
}

/// Accepts one connection if one is waiting, starts its reader and returns
/// the writing side.
pub(crate) fn accept(
    listener: &TcpListener,
    id: u64,
    secret: &Secret,
    tx: Sender<Message>,
) -> Option<TcpStream> {
    let (stream, _) = match listener.accept() {
        Ok(accepted) => accepted,
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => return None,
        Err(error) => {
            eprintln!("ferrux dev: cannot accept a renderer: {error}");
            return None;
        }
    };
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(WRITE_PATIENCE));
    let writer = match stream.try_clone() {
        Ok(writer) => writer,
        Err(error) => {
            eprintln!("ferrux dev: cannot clone the renderer socket: {error}");
            return None;
        }
    };
    let secret = secret.clone();
    let spawned = thread::Builder::new()
        .name(format!("renderer-{id}"))
        .spawn(move || read(id, stream, &secret, &tx));
    if let Err(error) = spawned {
        eprintln!("ferrux dev: cannot start a renderer reader: {error}");
        return None;
    }
    Some(writer)
}

fn read(id: u64, mut stream: TcpStream, secret: &Secret, tx: &Sender<Message>) {
    let deadline = Instant::now() + HELLO_PATIENCE;
    let greeting = {
        let mut until = Until {
            stream: &mut stream,
            deadline,
        };
        hello::read_for(&mut until, secret)
    };
    let greeting = match greeting {
        Greeting::Good(contracts) => Proven::Good(contracts),
        Greeting::Version(found) => Proven::Version(found),
        Greeting::WrongSecret | Greeting::Malformed => {
            let _ = tx.send(Message::Net(NetEvent::Closed { id }));
            return;
        }
    };
    let (decide, answer) = mpsc::channel();
    if tx
        .send(Message::Net(NetEvent::Hello {
            id,
            greeting,
            decide,
        }))
        .is_err()
    {
        return;
    }
    let remaining = deadline.saturating_duration_since(Instant::now());
    let decision = answer.recv_timeout(remaining).ok();
    match decision {
        Some(Decision::Accept) => {}
        Some(Decision::Refuse(sentence)) => {
            let _ = frame::write(&mut stream, sentence.as_bytes());
            let _ = stream.shutdown(Shutdown::Write);
            let _ = tx.send(Message::Net(NetEvent::Closed { id }));
            let drain_deadline = Instant::now() + REFUSAL_DRAIN;
            let mut drained = [0_u8; 512];
            let mut total = 0_usize;
            let mut until = Until {
                stream: &mut stream,
                deadline: drain_deadline,
            };
            while total < DRAIN_LIMIT {
                match until.read(&mut drained) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => total += count,
                }
            }
            return;
        }
        None => {
            let _ = tx.send(Message::Net(NetEvent::Closed { id }));
            return;
        }
    }
    let _ = stream.set_read_timeout(None);
    loop {
        match frame::read(&mut stream) {
            Ok(FrameRead::Frame(bytes)) => {
                if tx
                    .send(Message::Net(NetEvent::Event { id, bytes }))
                    .is_err()
                {
                    break;
                }
            }
            Ok(FrameRead::TooLong(length)) => {
                let _ = tx.send(Message::Net(NetEvent::BadFrame { id, length }));
                break;
            }
            Ok(FrameRead::Closed) | Err(_) => break,
        }
    }
    drop(stream);
    let _ = tx.send(Message::Net(NetEvent::Closed { id }));
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::Until;
    use crate::hello::{self, Greeting};
    use crate::secret::{LEN, Secret};

    #[test]
    fn one_deadline_covers_a_dripping_hello() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let mut client =
            TcpStream::connect(listener.local_addr().expect("an address")).expect("connects");
        let (mut server, _) = listener.accept().expect("accepts");
        let stop = Arc::new(AtomicBool::new(false));
        let dripping = Arc::clone(&stop);
        let writer = thread::spawn(move || {
            for byte in [1_u8; 40] {
                if dripping.load(Ordering::Relaxed) {
                    break;
                }
                if client.write_all(&[byte]).is_err() {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
        });
        let start = Instant::now();
        let expected = Secret::from_bytes([3; LEN]);
        let mut until = Until {
            stream: &mut server,
            deadline: start + Duration::from_millis(100),
        };
        let greeting = hello::read_for(&mut until, &expected);
        let elapsed = start.elapsed();
        stop.store(true, Ordering::Relaxed);
        let _ = writer.join();
        assert!(matches!(greeting, Greeting::WrongSecret));
        assert!(
            elapsed < Duration::from_millis(300),
            "the hello took {elapsed:?}"
        );
    }
}
