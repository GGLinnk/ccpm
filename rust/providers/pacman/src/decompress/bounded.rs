//! Decompression into at most a given number of bytes.

use std::io::Read;

use ccpm_http::ByteLimit;
use flate2::read::GzDecoder;
use lzma_rust2::XzReader;
use ruzstd::decoding::StreamingDecoder;

use crate::decompress::compression::Compression;
use crate::decompress::error::DecompressError;

/// Decompress `bytes`, detecting the format, and refuse an output larger than `limit`.
///
/// Every decoder is read as a stream, so memory stays in proportion to the limit.
pub(crate) fn decompress(bytes: &[u8], limit: ByteLimit) -> Result<Vec<u8>, DecompressError> {
    match Compression::detect(bytes) {
        Some(Compression::Zstd) => {
            let decoder = StreamingDecoder::new(bytes).map_err(DecompressError::ZstdFrame)?;
            read_bounded(decoder, limit)
        }
        Some(Compression::Xz) => read_bounded(XzReader::new(bytes, true), limit),
        Some(Compression::Gzip) => read_bounded(GzDecoder::new(bytes), limit),
        None => Err(DecompressError::UnrecognizedCompression),
    }
}

/// Read `decoder` to its end unless it yields more than `limit`.
fn read_bounded(decoder: impl Read, limit: ByteLimit) -> Result<Vec<u8>, DecompressError> {
    let mut output = Vec::new();
    // One byte past the limit tells a longer stream from one of exactly that size.
    decoder
        .take(limit.bytes().saturating_add(1))
        .read_to_end(&mut output)
        .map_err(DecompressError::Corrupt)?;
    if u64::try_from(output.len()).is_ok_and(|length| length <= limit.bytes()) {
        Ok(output)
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
