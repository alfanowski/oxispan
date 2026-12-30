//! The socket a renderer connects to, one at a time.

use std::io::{self, Read};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use crate::frame::{self, FrameRead};
use crate::hello::{self, Greeting};
use crate::message::Message;
use crate::secret::Secret;

const HELLO_PATIENCE: Duration = Duration::from_secs(5);

/// What a renderer connection tells the main loop.
pub(crate) enum NetEvent {
    /// Its hello was read and waits for the main loop's answer.
    Hello {
        /// Which connection.
        id: u64,
        /// What was read.
        greeting: Greeting,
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
    /// The connection closed.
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
    let _ = stream.set_read_timeout(Some(HELLO_PATIENCE));
    let greeting = hello::read_for(&mut stream, secret);
    let decision = match greeting {
        Greeting::WrongSecret | Greeting::Malformed => {
            let _ = tx.send(Message::Net(NetEvent::Closed { id }));
            return;
        }
        greeting => {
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
            answer.recv_timeout(HELLO_PATIENCE).ok()
        }
    };
    match decision {
        Some(Decision::Accept) => {}
        Some(Decision::Refuse(sentence)) => {
            let _ = frame::write(&mut stream, sentence.as_bytes());
            let _ = stream.shutdown(Shutdown::Write);
            let _ = tx.send(Message::Net(NetEvent::Closed { id }));
            let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
            let mut drained = [0_u8; 512];
            while matches!(stream.read(&mut drained), Ok(count) if count > 0) {}
            drop(stream);
            return;
        }
        None => {
            drop(stream);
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
