//! Length-prefixed JSON message framing.
//!
//! Each frame is a four-byte big-endian payload length followed by that many
//! bytes of JSON. The length cap rejects a corrupt or hostile prefix before
//! a buffer is allocated for it.

use std::io::{Read, Write};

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
pub fn read_message<R: Read, T: DeserializeOwned>(reader: &mut R) -> Result<T> {
    let mut len_bytes = [0u8; 4];
    reader.read_exact(&mut len_bytes)?;
    let len = u32::from_be_bytes(len_bytes);
    if len > MAX_MESSAGE_LEN {
        return Err(Error::MessageTooLarge { len: len as usize });
    }
    let mut payload = vec![0u8; len as usize];
    reader.read_exact(&mut payload)?;
    Ok(serde_json::from_slice(&payload)?)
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
    fn rejects_a_truncated_frame() {
        // The prefix claims eight payload bytes; only two follow.
        let mut cursor: &[u8] = &[0, 0, 0, 8, 1, 2];
        let result: Result<Sample> = read_message(&mut cursor);
        assert!(result.is_err());
    }
}
