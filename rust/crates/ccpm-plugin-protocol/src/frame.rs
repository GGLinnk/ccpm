//! Length-prefixed JSON message framing.
//!
//! Each frame is a four-byte big-endian payload length followed by that many
//! bytes of JSON. The length cap rejects a corrupt or hostile prefix before
//! a buffer is allocated for it.

use std::io::{ErrorKind, Read, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};

/// Largest payload a single frame may carry, in bytes.
const MAX_MESSAGE_LEN: u32 = 16 * 1024 * 1024;

/// Write a value as one length-prefixed JSON frame, then flush.
pub fn write_message<W: Write, T: Serialize>(writer: &mut W, message: &T) -> Result<()> {
    let payload = serde_json::to_vec(message)?;
    let len = u32::try_from(payload.len())
        .ok()
        .filter(|len| *len <= MAX_MESSAGE_LEN)
        .ok_or(Error::MessageTooLarge { len: payload.len() })?;
    writer.write_all(&len.to_be_bytes())?;
    writer.write_all(&payload)?;
    writer.flush()?;
    Ok(())
}

/// Read one length-prefixed JSON frame and deserialize it.
///
/// # Errors
///
/// [`Error::Disconnected`] when the stream ends before a frame starts.
/// [`Error::Truncated`] when it ends inside one.
/// [`Error::Json`] leaves the stream at the next frame, the payload being read whole.
pub fn read_message<R: Read, T: DeserializeOwned>(reader: &mut R) -> Result<T> {
    let mut len_bytes = [0u8; size_of::<u32>()];
    let started = read_start(reader, &mut len_bytes)?;
    read_inside_frame(reader, &mut len_bytes[started..])?;
    let len = u32::from_be_bytes(len_bytes);
    if len > MAX_MESSAGE_LEN {
        return Err(Error::MessageTooLarge { len: len as usize });
    }
    let mut payload = vec![0u8; len as usize];
    read_inside_frame(reader, &mut payload)?;
    Ok(serde_json::from_slice(&payload)?)
}

/// Read the first bytes of a frame into `prefix`, returning how many arrived.
fn read_start<R: Read>(reader: &mut R, prefix: &mut [u8]) -> Result<usize> {
    loop {
        match reader.read(prefix) {
            Ok(0) => return Err(Error::Disconnected),
            Ok(read) => return Ok(read),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(Error::Io(error)),
        }
    }
}

/// Fill `buffer` with bytes of a frame that has started.
fn read_inside_frame<R: Read>(reader: &mut R, buffer: &mut [u8]) -> Result<()> {
    reader
        .read_exact(buffer)
        .map_err(|error| match error.kind() {
            ErrorKind::UnexpectedEof => Error::Truncated,
            _ => Error::Io(error),
        })
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::*;

    #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Sample {
        id: u32,
        name: String,
    }

    #[test]
    fn round_trips_a_value_through_a_frame() {
        let value = Sample {
            id: 7,
            name: "deko3d".to_owned(),
        };
        let mut buffer = Vec::new();
        write_message(&mut buffer, &value).unwrap();

        let mut cursor = buffer.as_slice();
        let read: Sample = read_message(&mut cursor).unwrap();
        assert_eq!(read, value);
    }

    #[test]
    fn writes_a_four_byte_big_endian_length_prefix() {
        let mut buffer = Vec::new();
        write_message(
            &mut buffer,
            &Sample {
                id: 1,
                name: String::new(),
            },
        )
        .unwrap();
        let declared = u32::from_be_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]);
        assert_eq!(declared as usize, buffer.len() - 4);
    }

    #[test]
    fn a_stream_ending_between_frames_is_a_disconnection() {
        let mut cursor: &[u8] = &[];
        let result: Result<Sample> = read_message(&mut cursor);
        assert!(matches!(result, Err(Error::Disconnected)), "{result:?}");
    }

    #[test]
    fn a_stream_ending_inside_a_length_prefix_is_truncated() {
        let mut cursor: &[u8] = &[0, 0];
        let result: Result<Sample> = read_message(&mut cursor);
        assert!(matches!(result, Err(Error::Truncated)), "{result:?}");
    }

    #[test]
    fn a_stream_ending_inside_a_payload_is_truncated() {
        // The prefix claims eight payload bytes; only two follow.
        let mut cursor: &[u8] = &[0, 0, 0, 8, 1, 2];
        let result: Result<Sample> = read_message(&mut cursor);
        assert!(matches!(result, Err(Error::Truncated)), "{result:?}");
    }

    #[test]
    fn an_unreadable_payload_leaves_the_stream_at_the_next_frame() {
        let mut buffer = vec![0, 0, 0, 1, b'{'];
        write_message(&mut buffer, &7_u32).unwrap();
        let mut cursor = buffer.as_slice();

        let unreadable: Result<u32> = read_message(&mut cursor);

        assert!(matches!(unreadable, Err(Error::Json(_))), "{unreadable:?}");
        assert_eq!(read_message::<_, u32>(&mut cursor).unwrap(), 7);
    }
}
