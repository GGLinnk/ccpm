//! One connection to the server, written and read by hand.

use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::time::Duration;

use super::constants::PATIENCE;
use super::response::Response;

/// Bytes read at once.
const CHUNK: usize = 16 * 1024;

/// A connection on which requests are sent and answers read one by one.
pub struct Connection {
    stream: TcpStream,
    received: Vec<u8>,
}

impl Connection {
    /// Connect to `address`.
    pub fn open(address: SocketAddr) -> Self {
        let stream = TcpStream::connect(address).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream.set_write_timeout(Some(PATIENCE)).unwrap();
        Connection {
            stream,
            received: Vec::new(),
        }
    }

    /// Wait no longer than `patience` for what is read next.
    pub fn wait_at_most(&mut self, patience: Duration) {
        self.stream.set_read_timeout(Some(patience)).unwrap();
    }

    /// Send `bytes`, a failure saying that the server stopped taking them.
    pub fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.stream.write_all(bytes)
    }

    /// Close the sending side.
    pub fn end_sending(&mut self) {
        self.stream.shutdown(Shutdown::Write).unwrap();
    }

    /// The next answer, `None` when the connection ends or stays silent first.
    pub fn response(&mut self) -> Option<Response> {
        let mut response = self.head()?;
        let length = response
            .header("content-length")
            .map_or(0, |value| value.parse().unwrap());
        while self.received.len() < length {
            self.receive()?;
        }
        response.body = String::from_utf8_lossy(&self.received[..length]).into_owned();
        self.received.drain(..length);
        Some(response)
    }

    /// The status and headers of the next answer, its body left unread.
    pub fn head(&mut self) -> Option<Response> {
        let head_end = loop {
            if let Some(end) = find(&self.received, b"\r\n\r\n") {
                break end;
            }
            self.receive()?;
        };
        let head = String::from_utf8_lossy(&self.received[..head_end]).to_ascii_lowercase();
        let status = head.split_whitespace().nth(1)?.parse().ok()?;
        self.received.drain(..head_end + 4);
        Some(Response {
            status,
            headers: head,
            body: String::new(),
        })
    }

    /// Whether the server ends the connection before the patience runs out, and the bytes read first.
    pub fn until_closed(&mut self) -> (bool, usize) {
        let mut chunk = [0_u8; CHUNK];
        let mut read = self.received.len();
        self.received.clear();
        loop {
            match self.stream.read(&mut chunk) {
                Ok(0) => return (true, read),
                Ok(count) => read += count,
                Err(error) => {
                    let silent = matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut,
                    );
                    return (!silent, read);
                }
            }
        }
    }

    /// Read more of what the server sends, `None` when nothing more comes.
    fn receive(&mut self) -> Option<()> {
        let mut chunk = [0_u8; CHUNK];
        match self.stream.read(&mut chunk) {
            Ok(0) | Err(_) => None,
            Ok(count) => {
                self.received.extend_from_slice(&chunk[..count]);
                Some(())
            }
        }
    }
}

/// Where `wanted` starts in `bytes`.
fn find(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
    bytes
        .windows(wanted.len())
        .position(|window| window == wanted)
}
