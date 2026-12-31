//! The framed request/response connection to a plugin process.

use std::io::{Read, Write};

use ccpm_backend::Error as BackendError;
use ccpm_logging::LogSettings;
use ccpm_plugin_protocol::{
    Hello, PROTOCOL_VERSION, Ready, RemoteError, Reply, Request, Response, read_message,
    read_ready, write_message,
};

/// A bidirectional, length-framed connection to a plugin.
///
/// Requests are written to the plugin's input and replies read from its
/// output. The transports are boxed, so the connection is one concrete type
/// whether it is backed by a child process or, in tests, by pipes.
pub(crate) struct PluginConnection {
    writer: Box<dyn Write + Send>,
    reader: Box<dyn Read + Send>,
}

impl PluginConnection {
    /// Build a connection over an established writer/reader pair.
    pub(crate) fn new(writer: Box<dyn Write + Send>, reader: Box<dyn Read + Send>) -> Self {
        PluginConnection { writer, reader }
    }

    /// Exchange the opening handshake and return the plugin's `Ready` reply.
    ///
    /// The plugin is told the log settings of this process.
    pub(crate) fn handshake(&mut self, log: LogSettings) -> ccpm_plugin_protocol::Result<Ready> {
        write_message(
            &mut self.writer,
            &Hello {
                protocol_version: PROTOCOL_VERSION,
                log: Some(log),
            },
        )?;
        read_ready(&mut self.reader)
    }

    /// Send one capability request and await its reply.
    pub(crate) fn call(&mut self, request: &Request) -> Result<Reply, BackendError> {
        self.exchange(request)?.map_err(backend_error)
    }

    /// Send one request and await the plugin's answer, a failure kept as the plugin sent it.
    ///
    /// # Errors
    ///
    /// Only the exchange itself fails here.
    pub(crate) fn exchange(&mut self, request: &Request) -> Result<Response, BackendError> {
        write_message(&mut self.writer, request).map_err(transport_error)?;
        read_message(&mut self.reader).map_err(transport_error)
    }
}

/// Wrap a protocol transport failure as a backend error.
fn transport_error(error: ccpm_plugin_protocol::Error) -> BackendError {
    BackendError::Io {
        source: Box::new(error),
    }
}

/// Reconstruct a backend error from the plugin's structured wire error.
pub(crate) fn backend_error(remote: RemoteError) -> BackendError {
    match remote {
        RemoteError::ToolchainNotInstalled => BackendError::ToolchainNotInstalled,
        RemoteError::MissingPackages {
            packages,
            install_command,
        } => BackendError::MissingPackages {
            packages,
            install_command,
        },
        RemoteError::ToolFailed {
            tool,
            exit_code,
            stderr,
        } => BackendError::ToolFailed {
            tool,
            exit_code,
            stderr,
        },
        other => BackendError::Plugin {
            message: other.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::io::pipe;
    use std::thread;

    use ccpm_plugin_protocol::RemoteError;

    use super::*;

    /// Run a one-shot fake plugin: answer a single request with `response`.
    fn one_shot(response: Response) -> PluginConnection {
        let (request_reader, request_writer) = pipe().unwrap();
        let (reply_reader, reply_writer) = pipe().unwrap();
        thread::spawn(move || {
            let mut request_reader = request_reader;
            let mut reply_writer = reply_writer;
            let _request: Request = read_message(&mut request_reader).unwrap();
            write_message(&mut reply_writer, &response).unwrap();
        });
        PluginConnection::new(Box::new(request_writer), Box::new(reply_reader))
    }

    /// The handshake reply of a later protocol, naming a capability unknown to this one.
    #[derive(serde::Serialize)]
    struct LaterReady {
        protocol_version: u32,
        capabilities: Vec<&'static str>,
    }

    #[test]
    fn an_answer_of_another_protocol_is_refused_for_its_version() {
        let later = PROTOCOL_VERSION + 1;
        let (mut request_reader, request_writer) = pipe().unwrap();
        let (reply_reader, mut reply_writer) = pipe().unwrap();
        thread::spawn(move || {
            let _hello: Hello = read_message(&mut request_reader).unwrap();
            let ready = LaterReady {
                protocol_version: later,
                capabilities: vec!["a-later-capability"],
            };
            write_message(&mut reply_writer, &ready).unwrap();
        });
        let mut connection =
            PluginConnection::new(Box::new(request_writer), Box::new(reply_reader));

        let error = connection.handshake(LogSettings::default()).unwrap_err();

        assert!(
            matches!(
                error,
                ccpm_plugin_protocol::Error::VersionMismatch { plugin, .. } if plugin == later
            ),
            "{error:?}"
        );
    }

    #[test]
    fn call_round_trips_a_request_and_reply() {
        let mut connection = one_shot(Ok(Reply::Installed(None)));
        let reply = connection
            .call(&Request::Installed {
                name: "switch-glm".to_owned(),
            })
            .unwrap();
        assert_eq!(reply, Reply::Installed(None));
    }

    #[test]
    fn call_maps_a_generic_remote_error_to_a_plugin_error() {
        let mut connection = one_shot(Err(RemoteError::failed("the index is offline")));
        let error = connection.call(&Request::RefreshIndexes).unwrap_err();
        assert!(matches!(
            error,
            BackendError::Plugin { message } if message == "the index is offline",
        ));
    }

    #[test]
    fn call_reconstructs_a_structured_missing_packages_error() {
        let mut connection = one_shot(Err(RemoteError::MissingPackages {
            packages: vec!["switch-deko3d".to_owned()],
            install_command: "dkp-pacman -S switch-deko3d".to_owned(),
        }));
        let error = connection.call(&Request::RefreshIndexes).unwrap_err();
        assert!(matches!(
            error,
            BackendError::MissingPackages { packages, .. } if packages == ["switch-deko3d"],
        ));
    }
}
