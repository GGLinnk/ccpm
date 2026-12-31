//! Decompression into at most a given number of bytes.

use std::io::{ErrorKind, Read};

use ccpm_http::ByteLimit;
use flate2::read::MultiGzDecoder;
use lzma_rust2::XzReader;
use ruzstd::decoding::StreamingDecoder;
use ruzstd::decoding::errors::{FrameDecoderError, ReadFrameHeaderError};

use crate::decompress::compression::Compression;
use crate::decompress::error::DecompressError;

/// Decompress `bytes`, detecting the format, and refuse an output larger than `limit`.
///
/// Every frame or member of the stream is read, and data that is none of them is refused.
/// Every decoder is read as a stream, so memory stays in proportion to the limit.
pub(crate) fn decompress(bytes: &[u8], limit: ByteLimit) -> Result<Vec<u8>, DecompressError> {
    let mut output = Vec::new();
    match Compression::detect(bytes) {
        Some(Compression::Zstd) => append_zstd_frames(bytes, &mut output, limit)?,
        Some(Compression::Xz) => append_bounded(XzReader::new(bytes, true), &mut output, limit)?,
        Some(Compression::Gzip) => append_bounded(MultiGzDecoder::new(bytes), &mut output, limit)?,
        None => return Err(DecompressError::UnrecognizedCompression),
    }
    Ok(output)
}

/// Append the content of every zstd frame of `rest` to `output`, skippable frames aside.
fn append_zstd_frames(
    mut rest: &[u8],
    output: &mut Vec<u8>,
    limit: ByteLimit,
) -> Result<(), DecompressError> {
    while !rest.is_empty() {
        match StreamingDecoder::new(&mut rest) {
            Ok(frame) => append_bounded(frame, output, limit)?,
            Err(FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::SkipFrame {
                length,
                ..
            })) => {
                rest = usize::try_from(length)
                    .ok()
                    .and_then(|length| rest.get(length..))
                    .ok_or_else(|| DecompressError::Corrupt(ErrorKind::UnexpectedEof.into()))?;
            }
            Err(error) => return Err(DecompressError::ZstdFrame(error)),
        }
    }
    Ok(())
}

/// Read `decoder` to its end into `output` unless that makes it larger than `limit`.
fn append_bounded(
    decoder: impl Read,
    output: &mut Vec<u8>,
    limit: ByteLimit,
) -> Result<(), DecompressError> {
    let held = output.len() as u64;
    // One byte past the limit tells a longer stream from one of exactly that size.
    decoder
        .take(limit.bytes().saturating_add(1).saturating_sub(held))
        .read_to_end(output)
        .map_err(DecompressError::Corrupt)?;
    if u64::try_from(output.len()).is_ok_and(|length| length <= limit.bytes()) {
        Ok(())
    } else {
        Err(DecompressError::TooLarge { limit })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// Enough zeros to compress to a small fraction of their size.
    static PAYLOAD: [u8; 100_000] = [0; 100_000];

    fn gzip(data: &[u8]) -> Vec<u8> {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    fn zstd(data: &[u8]) -> Vec<u8> {
        ruzstd::encoding::compress_to_vec(data, ruzstd::encoding::CompressionLevel::Fastest)
    }

    fn xz(data: &[u8]) -> Vec<u8> {
        let mut encoder =
            lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::default()).unwrap();
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    fn formats() -> [(&'static str, Vec<u8>); 3] {
        [
            ("gzip", gzip(&PAYLOAD)),
            ("zstd", zstd(&PAYLOAD)),
            ("xz", xz(&PAYLOAD)),
        ]
    }

    #[test]
    fn yields_every_format_up_to_exactly_the_limit() {
        let exact = ByteLimit::new(PAYLOAD.len() as u64);
        for (format, compressed) in formats() {
            let output = decompress(&compressed, exact).unwrap();
            assert_eq!(output, PAYLOAD, "{format}");
        }
    }

    #[test]
    fn refuses_every_format_one_byte_over_the_limit() {
        let limit = ByteLimit::new(PAYLOAD.len() as u64 - 1);
        for (format, compressed) in formats() {
            assert!(
                matches!(
                    decompress(&compressed, limit),
                    Err(DecompressError::TooLarge { limit: refused }) if refused == limit,
                ),
                "{format}",
            );
        }
    }

    #[test]
    fn reads_every_member_of_a_stream_of_several() {
        let exact = ByteLimit::new(PAYLOAD.len() as u64 * 2);
        for (format, compressed) in formats() {
            let output = decompress(&compressed.repeat(2), exact).unwrap();
            assert_eq!(output.len(), PAYLOAD.len() * 2, "{format}");
        }
    }

    #[test]
    fn refuses_data_after_a_stream_that_is_no_member_of_it() {
        for (format, mut compressed) in formats() {
            compressed.extend_from_slice(b"left over");
            let refused = decompress(&compressed, ByteLimit::new(u64::MAX));
            assert!(
                refused.is_err(),
                "{format}: {:?}",
                refused.map(|output| output.len())
            );
        }
    }

    #[test]
    fn counts_every_member_against_the_limit() {
        let limit = ByteLimit::new(PAYLOAD.len() as u64 * 2 - 1);
        for (format, compressed) in formats() {
            let refused = decompress(&compressed.repeat(2), limit);
            assert!(
                matches!(refused, Err(DecompressError::TooLarge { .. })),
                "{format}: {:?}",
                refused.map(|output| output.len()),
            );
        }
    }

    #[test]
    fn steps_over_a_skippable_zstd_frame() {
        let mut compressed = zstd(&PAYLOAD);
        // A skippable frame: its magic number, its length, then that many bytes.
        compressed.extend_from_slice(&[0x50, 0x2a, 0x4d, 0x18, 3, 0, 0, 0, 1, 2, 3]);
        compressed.extend_from_slice(&zstd(&PAYLOAD));

        let output = decompress(&compressed, ByteLimit::new(u64::MAX)).unwrap();

        assert_eq!(output.len(), PAYLOAD.len() * 2);
    }

    #[test]
    fn reports_a_corrupt_stream() {
        let mut compressed = xz(&PAYLOAD);
        compressed.truncate(compressed.len() / 2);
        assert!(matches!(
            decompress(&compressed, ByteLimit::new(u64::MAX)),
            Err(DecompressError::Corrupt(_)),
        ));
    }

    #[test]
    fn rejects_an_unrecognized_compression() {
        assert!(matches!(
            decompress(b"not a compressed archive", ByteLimit::new(u64::MAX)),
            Err(DecompressError::UnrecognizedCompression),
        ));
    }
}
