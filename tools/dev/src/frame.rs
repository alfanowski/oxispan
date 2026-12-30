//! Length-prefixed messages over the socket to a renderer.
//!
//! The payload after the length is the bytes that already exist on the core's
//! own boundary: a batch one way, an event the other.

use std::io::{self, Read, Write};

/// The largest message a renderer or the tool may send.
pub(crate) const LIMIT: usize = 16 * 1024 * 1024;

/// Writes one framed message and flushes it.
///
/// # Errors
///
/// When the bytes are over [`LIMIT`] or the stream cannot be written.
pub(crate) fn write(out: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    if bytes.is_empty() || bytes.len() > LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the frame is over the limit or empty",
        ));
    }
    let length = u32::try_from(bytes.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "the frame is over the limit"))?;
    out.write_all(&length.to_le_bytes())?;
    out.write_all(bytes)?;
    out.flush()
}

/// What one read found.
pub(crate) enum FrameRead {
    /// One whole frame.
    Frame(Vec<u8>),
    /// A length over [`LIMIT`] (or zero); its bytes were not read.
    TooLong(u32),
    /// The other side closed the stream.
    Closed,
}

/// Reads one frame without allocating the payload until its length is allowed.
///
/// # Errors
///
/// When the stream fails or ends inside a frame.
pub(crate) fn read(input: &mut impl Read) -> io::Result<FrameRead> {
    let mut length = [0_u8; 4];
    match input.read_exact(&mut length) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(FrameRead::Closed),
        Err(error) => return Err(error),
    }
    let length = u32::from_le_bytes(length);
    if length == 0 || length as usize > LIMIT {
        return Ok(FrameRead::TooLong(length));
    }
    let mut bytes = vec![0_u8; length as usize];
    input.read_exact(&mut bytes)?;
    Ok(FrameRead::Frame(bytes))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::{FrameRead, LIMIT, read, write};

    #[test]
    fn a_frame_survives_the_trip() {
        let mut bytes = Vec::new();
        write(&mut bytes, b"hello").expect("writes");
        assert_eq!(bytes, [5, 0, 0, 0, b'h', b'e', b'l', b'l', b'o']);
        match read(&mut Cursor::new(bytes)).expect("reads") {
            FrameRead::Frame(payload) => assert_eq!(payload, b"hello"),
            _ => panic!("a frame"),
        }
    }

    #[test]
    fn a_length_over_the_limit_is_refused_before_its_bytes() {
        let raw = u32::try_from(LIMIT + 1).expect("fits").to_le_bytes();
        let mut input = Cursor::new(raw);
        assert!(
            matches!(read(&mut input).expect("reads"), FrameRead::TooLong(n) if n as usize == LIMIT + 1)
        );
        assert_eq!(input.position(), 4);
    }
}
