//! The socket a renderer connects to, one connection per reader thread.

use std::io::{self, Read};
use std::net::{TcpListener, TcpStream};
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

/// The answer to a good hello: one payload byte 0.
pub(crate) const ACCEPT: &[u8] = &[0];

/// The answer to a refused hello: payload byte 1, then the UTF-8 sentence.
pub(crate) fn refusal(sentence: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(1 + sentence.len());
    bytes.push(1);
    bytes.extend_from_slice(sentence.as_bytes());
    bytes
}

pub(crate) enum Decision {
    Accept,
    Refuse,
}

pub(crate) fn refuse(writer: &mut TcpStream, decide: &Sender<Decision>, sentence: &str) {
    let _ = frame::write(writer, &refusal(sentence));
    let _ = writer.shutdown(std::net::Shutdown::Write);
    let _ = decide.send(Decision::Refuse);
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
    // Session owns every sender and either answers or drops it; the hello deadline is over.
    match answer.recv().ok() {
        Some(Decision::Accept) => {}
        Some(Decision::Refuse) => {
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
        None => return,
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
    use std::collections::HashMap;
    use std::io::{Cursor, Read as _, Write as _};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use super::{ACCEPT, Decision, NetEvent, Until, refusal};
    use crate::frame;
    use crate::hello::{self, Contract, Greeting};
    use crate::secret::{LEN, Secret};
    use crate::session::Message;

    fn hex_bytes(hex: &str) -> Vec<u8> {
        assert!(hex.len().is_multiple_of(2), "two hex digits a byte");
        (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("two hex digits"))
            .collect()
    }

    #[test]
    fn the_dev_wire_vectors_match_the_host_side() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/vectors/dev.txt");
        let text = std::fs::read_to_string(path).expect("the dev wire vectors");
        let mut vectors = HashMap::new();
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, hex) = line.split_once(' ').expect("a name and hex");
            vectors.insert(name.to_owned(), hex_bytes(hex));
        }
        let secret = Secret::from_bytes(std::array::from_fn(|index| {
            u8::try_from(index).expect("the secret is 32 bytes")
        }));
        let hello = vectors.get("hello").expect("a hello vector");
        assert_eq!(
            hello::read_for(&mut Cursor::new(hello), &secret),
            Greeting::Good(vec![
                Contract {
                    name: "SeatingPlan".into(),
                    fingerprint: 0x0123_4567_89ab_cdef,
                },
                Contract {
                    name: "Chart".into(),
                    fingerprint: 0xfedc_ba98_7654_3210,
                },
            ])
        );
        let frame_vector = vectors.get("frame").expect("a frame vector");
        let mut written = Vec::new();
        frame::write(&mut written, b"hello").expect("writes a frame");
        assert_eq!(&written, frame_vector);
        match frame::read(&mut Cursor::new(frame_vector.clone())).expect("reads a frame") {
            frame::FrameRead::Frame(payload) => assert_eq!(payload, b"hello"),
            _ => panic!("a frame"),
        }
        let accepted = vectors.get("accept").expect("an accept vector");
        let mut written = Vec::new();
        frame::write(&mut written, ACCEPT).expect("writes the answer");
        assert_eq!(&written, accepted);
        let refused = vectors.get("refuse").expect("a refusal vector");
        let mut written = Vec::new();
        frame::write(&mut written, &refusal("oxispan dev: refused")).expect("writes the refusal");
        assert_eq!(&written, refused);
    }

    #[test]
    fn only_the_main_loop_writes_the_answer_and_the_first_batch_comes_after_it() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("an address");
        let secret = Secret::from_bytes([7; LEN]);
        let (tx, rx) = mpsc::channel();
        let mut client = TcpStream::connect(address).expect("connects");
        let mut writer = super::accept(&listener, 1, &secret, tx).expect("accepted");
        let mut hello = [7_u8; LEN].to_vec();
        hello.push(oxispan_protocol::WIRE_VERSION);
        hello.extend_from_slice(&0_u16.to_le_bytes());
        client.write_all(&hello).expect("writes the hello");
        let Message::Net(NetEvent::Hello(id, Greeting::Good(contracts), decide)) =
            rx.recv_timeout(Duration::from_secs(2)).expect("the hello")
        else {
            panic!("a good hello");
        };
        assert_eq!(id, 1);
        let [] = contracts.as_slice() else {
            panic!("contracts: {contracts:?}");
        };
        decide.send(Decision::Accept).expect("accepts");
        client
            .set_read_timeout(Some(Duration::from_millis(150)))
            .expect("a short read");
        let mut byte = [0_u8; 1];
        assert!(
            matches!(
                client.read(&mut byte),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    )
            ),
            "the reader wrote the answer itself"
        );
        frame::write(&mut writer, ACCEPT).expect("writes the answer");
        frame::write(&mut writer, b"first batch").expect("writes a batch");
        let mut answer = [0_u8; 5];
        client
            .read_exact(&mut answer)
            .expect("reads the answer first");
        assert_eq!(answer, [1, 0, 0, 0, 0]);
        let mut length = [0_u8; 4];
        client
            .read_exact(&mut length)
            .expect("reads the batch length");
        assert_eq!(u32::from_le_bytes(length), 11);
        let mut batch = [0_u8; 11];
        client.read_exact(&mut batch).expect("reads the batch");
        assert_eq!(&batch, b"first batch");
        drop(writer);
        drop(client);
    }

    #[test]
    fn a_refusal_is_written_only_by_the_main_loop() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("an address");
        let secret = Secret::from_bytes([7; LEN]);
        let (tx, rx) = mpsc::channel();
        let mut client = TcpStream::connect(address).expect("connects");
        let mut writer = super::accept(&listener, 2, &secret, tx).expect("accepted");
        let mut hello = [7_u8; LEN].to_vec();
        hello.push(oxispan_protocol::WIRE_VERSION + 1);
        hello.extend_from_slice(&0_u16.to_le_bytes());
        client.write_all(&hello).expect("writes the hello");
        let Message::Net(NetEvent::Hello(id, Greeting::Version(_), decide)) =
            rx.recv_timeout(Duration::from_secs(2)).expect("the hello")
        else {
            panic!("a refused hello");
        };
        assert_eq!(id, 2);
        client
            .set_read_timeout(Some(Duration::from_millis(150)))
            .expect("a short read");
        decide.send(Decision::Refuse).expect("refuses");
        let mut byte = [0_u8; 1];
        assert!(
            matches!(
                client.read(&mut byte),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    )
            ),
            "the reader wrote the refusal itself"
        );
        frame::write(&mut writer, &refusal("oxispan dev: refused")).expect("writes the refusal");
        writer
            .shutdown(std::net::Shutdown::Write)
            .expect("shuts down writing");
        let mut length = [0_u8; 4];
        client
            .read_exact(&mut length)
            .expect("reads the refusal length");
        let length = u32::from_le_bytes(length) as usize;
        let mut bytes = vec![0_u8; length];
        client.read_exact(&mut bytes).expect("reads the refusal");
        assert_eq!(bytes, refusal("oxispan dev: refused"));
        drop(writer);
    }

    #[test]
    fn the_answer_waits_without_a_limit_after_the_hello() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("an address");
        let secret = Secret::from_bytes([7; LEN]);
        let (tx, rx) = mpsc::channel();
        let mut client = TcpStream::connect(address).expect("connects");
        let mut writer = super::accept(&listener, 4, &secret, tx).expect("accepted");
        let mut hello = [7_u8; LEN].to_vec();
        hello.push(oxispan_protocol::WIRE_VERSION);
        hello.extend_from_slice(&0_u16.to_le_bytes());
        client.write_all(&hello).expect("writes the hello");
        let Message::Net(NetEvent::Hello(id, Greeting::Good(_), decide)) =
            rx.recv_timeout(Duration::from_secs(2)).expect("the hello")
        else {
            panic!("a good hello");
        };
        assert_eq!(id, 4);
        thread::sleep(super::HELLO_PATIENCE + Duration::from_millis(200));
        assert!(
            rx.try_recv().is_err(),
            "the reader answered before the main loop did"
        );
        super::refuse(&mut writer, &decide, "oxispan dev: refused late");
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("a read timeout");
        let mut length = [0_u8; 4];
        client
            .read_exact(&mut length)
            .expect("reads the refusal length");
        let length = u32::from_le_bytes(length) as usize;
        let mut bytes = vec![0_u8; length];
        client.read_exact(&mut bytes).expect("reads the refusal");
        assert_eq!(bytes, refusal("oxispan dev: refused late"));
        drop(writer);
        drop(client);
    }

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
