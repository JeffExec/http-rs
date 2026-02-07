//! HTTP/1.1 Protocol Implementation from Scratch
//! 
//! This module implements HTTP parsing and serialization without external HTTP libraries.

mod request;
mod response;
mod status;
mod headers;
mod method;

pub use request::{Request, RequestParser, ParseError};
pub use response::{Response, ResponseBuilder, MimeType};
pub use status::StatusCode;
pub use headers::Headers;
pub use method::Method;

/// HTTP version
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    Http10,
    Http11,
}

impl Version {
    pub fn as_str(&self) -> &'static str {
        match self {
            Version::Http10 => "HTTP/1.0",
            Version::Http11 => "HTTP/1.1",
        }
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
