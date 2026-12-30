//! The socket a renderer connects to, one connection per reader thread.

use std::io::{self, Read};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::frame::{self, FrameRead};
use crate::hello::{self, Greeting};
use crate::secret::Secret;
use crate::session::Message;

/// For the whole hello, not for each read: a byte now and then buys no time.
const HELLO_PATIENCE: Duration = Duration::from_secs(5);
/// A renderer that reads nothing for so long, stopped in a debugger maybe, is let go.
pub(crate) const WRITE_PATIENCE: Duration = Duration::from_millis(500);
const REFUSAL_DRAIN: Duration = Duration::from_millis(200);
const DRAIN_LIMIT: usize = 4096;

pub(crate) enum NetEvent {
    Hello(u64, Greeting, Sender<Decision>),
    Event(u64, Vec<u8>),
    BadFrame(u64, u32),
    Closed(u64),
}

pub(crate) enum Decision {
    Accept,
    Refuse(String),
}

/// Reads until one moment, however many reads it takes.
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
            say!("cannot accept a renderer: {error}");
            return None;
        }
    };
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(WRITE_PATIENCE));
    let writer = stream
        .try_clone()
        .inspect_err(|error| say!("cannot clone the renderer socket: {error}"))
        .ok()?;
    let secret = secret.clone();
    let spawned = thread::Builder::new()
        .name(format!("renderer-{id}"))
        .spawn(move || read(id, stream, &secret, &tx));
    if let Err(error) = spawned {
        say!("cannot start a renderer reader: {error}");
        return None;
    }
    Some(writer)
}

fn read(id: u64, mut stream: TcpStream, secret: &Secret, tx: &Sender<Message>) {
    let deadline = Instant::now() + HELLO_PATIENCE;
    let mut until = Until {
        stream: &mut stream,
        deadline,
    };
    let greeting = hello::read_for(&mut until, secret);
    if matches!(greeting, Greeting::WrongSecret | Greeting::Malformed) {
        let _ = tx.send(Message::Net(NetEvent::Closed(id)));
        return;
    }
    let (decide, answer) = mpsc::channel();
    if tx
        .send(Message::Net(NetEvent::Hello(id, greeting, decide)))
        .is_err()
    {
        return;
    }
    let remaining = deadline.saturating_duration_since(Instant::now());
    match answer.recv_timeout(remaining).ok() {
        Some(Decision::Accept) => {}
        Some(Decision::Refuse(sentence)) => {
            let _ = frame::write(&mut stream, sentence.as_bytes());
            let _ = stream.shutdown(Shutdown::Write);
            let _ = tx.send(Message::Net(NetEvent::Closed(id)));
            let mut drained = [0_u8; 512];
            let mut total = 0_usize;
            let mut until = Until {
                stream: &mut stream,
                deadline: Instant::now() + REFUSAL_DRAIN,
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
            let _ = tx.send(Message::Net(NetEvent::Closed(id)));
            return;
        }
    }
    let _ = stream.set_read_timeout(None);
    loop {
        let event = match frame::read(&mut stream) {
            Ok(FrameRead::Frame(bytes)) => NetEvent::Event(id, bytes),
            Ok(FrameRead::TooLong(length)) => {
                let _ = tx.send(Message::Net(NetEvent::BadFrame(id, length)));
                break;
            }
            Ok(FrameRead::Closed) | Err(_) => break,
        };
        if tx.send(Message::Net(event)).is_err() {
            break;
        }
    }
    drop(stream);
    let _ = tx.send(Message::Net(NetEvent::Closed(id)));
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
