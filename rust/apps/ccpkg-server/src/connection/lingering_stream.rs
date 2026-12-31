//! A connection that is still read once the server is done with it.
//!
//! Closing a socket that holds unread data resets it, and a reset discards the answer a client has not read.
//! The sending side is closed first, then what the client still sends is read until it closes too.

use std::io::{self, IoSlice};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::sync::OwnedSemaphorePermit;

/// A socket holding its connection slot until the last of its closing.
pub(super) struct LingeringStream {
    /// Taken when dropped, for the closing.
    stream: Option<TcpStream>,
    slot: Option<OwnedSemaphorePermit>,
    /// Longest closing, `None` to close at once.
    time: Option<Duration>,
    /// Most bytes read while closing.
    bytes: u64,
}

impl LingeringStream {
    /// `stream`, closed within `time` and `bytes`, its `slot` freed afterwards.
    pub fn new(
        stream: TcpStream,
        slot: Option<OwnedSemaphorePermit>,
        time: Option<Duration>,
        bytes: u64,
    ) -> Self {
        LingeringStream {
            stream: Some(stream),
            slot,
            time,
            bytes,
        }
    }
}

impl Drop for LingeringStream {
    fn drop(&mut self) {
        // No runtime is left only while the process stops, which closes the socket anyway.
        let (Some(stream), Some(time), Ok(runtime)) =
            (self.stream.take(), self.time, Handle::try_current())
        else {
            return;
        };
        let slot = self.slot.take();
        let bytes = self.bytes;
        runtime.spawn(async move {
            if tokio::time::timeout(time, close(stream, bytes))
                .await
                .is_err()
            {
                tracing::debug!("closed a connection its client kept open");
            }
            drop(slot);
        });
    }
}

/// Close the sending side of `stream`, then read what the client still sends.
async fn close(mut stream: TcpStream, bytes: u64) {
    // A client already gone leaves nothing to close: both steps then fail at once.
    if let Err(error) = stream.shutdown().await {
        tracing::debug!(%error, "could not close the sending side of a connection");
    }
    let mut rest = (&mut stream).take(bytes);
    if let Err(error) = tokio::io::copy(&mut rest, &mut tokio::io::sink()).await {
        tracing::debug!(%error, "a closing connection broke off");
    }
}

impl AsyncRead for LingeringStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.stream.as_mut() {
            Some(stream) => Pin::new(stream).poll_read(context, buffer),
            None => Poll::Ready(Ok(())),
        }
    }
}

impl AsyncWrite for LingeringStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.stream.as_mut() {
            Some(stream) => Pin::new(stream).poll_write(context, data),
            None => Poll::Ready(Err(io::ErrorKind::NotConnected.into())),
        }
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        data: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        match self.stream.as_mut() {
            Some(stream) => Pin::new(stream).poll_write_vectored(context, data),
            None => Poll::Ready(Err(io::ErrorKind::NotConnected.into())),
        }
    }

    fn is_write_vectored(&self) -> bool {
        self.stream
            .as_ref()
            .is_some_and(AsyncWrite::is_write_vectored)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.stream.as_mut() {
            Some(stream) => Pin::new(stream).poll_flush(context),
            None => Poll::Ready(Ok(())),
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.stream.as_mut() {
            Some(stream) => Pin::new(stream).poll_shutdown(context),
            None => Poll::Ready(Ok(())),
        }
    }
}
