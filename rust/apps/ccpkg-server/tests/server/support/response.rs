//! One answer of the server.

/// The status, headers and body of one answer.
#[derive(Debug)]
pub struct Response {
    /// The status code.
    pub status: u16,
    /// The header lines, lowercased.
    pub headers: String,
    /// The body, as text.
    pub body: String,
}

impl Response {
    /// The value of the header `name`, written in lowercase.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.lines().find_map(|line| {
            let (header, value) = line.split_once(':')?;
            (header == name).then(|| value.trim())
        })
    }
}
