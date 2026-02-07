//! HTTP Request Parser
//! 
//! Parses raw bytes into HTTP requests according to RFC 7230

use super::{Headers, Method, Version};
use std::collections::HashMap;
use std::str::FromStr;

/// Parsed HTTP request
#[derive(Debug, Clone)]
pub struct Request {
    /// HTTP method (GET, POST, etc.)
    pub method: Method,
    /// Request path (e.g., "/api/users")
    pub path: String,
    /// Query string parameters
    pub query: HashMap<String, String>,
    /// HTTP version
    pub version: Version,
    /// Request headers
    pub headers: Headers,
    /// Request body (if any)
    pub body: Vec<u8>,
    /// Raw query string
    pub query_string: Option<String>,
}

impl Request {
    /// Get a query parameter
    pub fn query_param(&self, key: &str) -> Option<&str> {
        self.query.get(key).map(|s| s.as_str())
    }

    /// Get the Host header
    pub fn host(&self) -> Option<&str> {
        self.headers.get("host")
    }

    /// Get Content-Type header
    pub fn content_type(&self) -> Option<&str> {
        self.headers.get("content-type")
    }

    /// Get body as string (if valid UTF-8)
    pub fn body_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.body).ok()
    }

    /// Check if client accepts gzip
    pub fn accepts_gzip(&self) -> bool {
        self.headers
            .accept_encoding()
            .iter()
            .any(|e| e.contains("gzip"))
    }

    /// Check if connection should be kept alive
    pub fn keep_alive(&self) -> bool {
        match self.version {
            Version::Http10 => {
                // HTTP/1.0 defaults to close, unless Connection: keep-alive
                self.headers
                    .get("connection")
                    .map(|v| v.to_lowercase().contains("keep-alive"))
                    .unwrap_or(false)
            }
            Version::Http11 => {
                // HTTP/1.1 defaults to keep-alive, unless Connection: close
                self.headers
                    .get("connection")
                    .map(|v| !v.to_lowercase().contains("close"))
                    .unwrap_or(true)
            }
        }
    }
}

/// HTTP Request Parser - Stateful parser for streaming data
pub struct RequestParser {
    buffer: Vec<u8>,
    state: ParseState,
    max_header_size: usize,
    max_body_size: usize,
}

#[derive(Debug, Clone)]
enum ParseState {
    RequestLine,
    Headers { method: Method, path: String, query: HashMap<String, String>, query_string: Option<String>, version: Version },
    Body { request: PartialRequest, remaining: usize },
    Complete(Request),
    Error(ParseError),
}

#[derive(Debug, Clone)]
struct PartialRequest {
    method: Method,
    path: String,
    query: HashMap<String, String>,
    query_string: Option<String>,
    version: Version,
    headers: Headers,
}

/// Errors that can occur during parsing
#[derive(Debug, Clone)]
pub enum ParseError {
    InvalidRequestLine,
    InvalidMethod(String),
    InvalidVersion(String),
    InvalidHeader(String),
    HeaderTooLarge,
    BodyTooLarge,
    MissingHostHeader,
    InvalidContentLength,
    IncompleteRequest,
    Utf8Error,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::InvalidRequestLine => write!(f, "Invalid request line"),
            ParseError::InvalidMethod(m) => write!(f, "Invalid method: {}", m),
            ParseError::InvalidVersion(v) => write!(f, "Invalid HTTP version: {}", v),
            ParseError::InvalidHeader(h) => write!(f, "Invalid header: {}", h),
            ParseError::HeaderTooLarge => write!(f, "Headers exceed maximum size"),
            ParseError::BodyTooLarge => write!(f, "Body exceeds maximum size"),
            ParseError::MissingHostHeader => write!(f, "Missing required Host header"),
            ParseError::InvalidContentLength => write!(f, "Invalid Content-Length value"),
            ParseError::IncompleteRequest => write!(f, "Incomplete request"),
            ParseError::Utf8Error => write!(f, "Invalid UTF-8 in request"),
        }
    }
}

impl std::error::Error for ParseError {}

impl RequestParser {
    /// Create a new parser with default limits
    pub fn new() -> Self {
        Self {
            buffer: Vec::with_capacity(8192),
            state: ParseState::RequestLine,
            max_header_size: 8 * 1024,      // 8KB headers
            max_body_size: 10 * 1024 * 1024, // 10MB body
        }
    }

    /// Create a parser with custom limits
    pub fn with_limits(max_header_size: usize, max_body_size: usize) -> Self {
        Self {
            buffer: Vec::with_capacity(max_header_size),
            state: ParseState::RequestLine,
            max_header_size,
            max_body_size,
        }
    }

    /// Feed more data to the parser
    pub fn feed(&mut self, data: &[u8]) {
        self.buffer.extend_from_slice(data);
    }

    /// Try to parse a complete request, returning None if more data needed
    pub fn try_parse(&mut self) -> Result<Option<Request>, ParseError> {
        loop {
            match &self.state {
                ParseState::RequestLine => {
                    if self.buffer.len() > self.max_header_size {
                        return Err(ParseError::HeaderTooLarge);
                    }

                    if let Some(line_end) = find_crlf(&self.buffer) {
                        let line = std::str::from_utf8(&self.buffer[..line_end])
                            .map_err(|_| ParseError::Utf8Error)?;
                        
                        let (method, path, query, query_string, version) = parse_request_line(line)?;
                        
                        self.buffer.drain(..line_end + 2); // Remove line + CRLF
                        self.state = ParseState::Headers { method, path, query, query_string, version };
                    } else {
                        return Ok(None); // Need more data
                    }
                }

                ParseState::Headers { method, path, query, query_string, version } => {
                    if self.buffer.len() > self.max_header_size {
                        return Err(ParseError::HeaderTooLarge);
                    }

                    // Look for end of headers (empty line = \r\n\r\n)
                    if let Some(headers_end) = find_double_crlf(&self.buffer) {
                        let headers_data = std::str::from_utf8(&self.buffer[..headers_end])
                            .map_err(|_| ParseError::Utf8Error)?;
                        
                        let headers = parse_headers(headers_data)?;
                        
                        self.buffer.drain(..headers_end + 4); // Remove headers + \r\n\r\n
                        
                        // Determine if there's a body
                        let content_length = headers.content_length().unwrap_or(0);
                        
                        if content_length > self.max_body_size {
                            return Err(ParseError::BodyTooLarge);
                        }

                        let partial = PartialRequest {
                            method: *method,
                            path: path.clone(),
                            query: query.clone(),
                            query_string: query_string.clone(),
                            version: *version,
                            headers,
                        };

                        if content_length > 0 {
                            self.state = ParseState::Body { 
                                request: partial, 
                                remaining: content_length 
                            };
                        } else {
                            // No body, request is complete
                            let request = Request {
                                method: partial.method,
                                path: partial.path,
                                query: partial.query,
                                query_string: partial.query_string,
                                version: partial.version,
                                headers: partial.headers,
                                body: Vec::new(),
                            };
                            self.state = ParseState::Complete(request.clone());
                            return Ok(Some(request));
                        }
                    } else {
                        return Ok(None); // Need more data
                    }
                }

                ParseState::Body { request, remaining } => {
                    if self.buffer.len() >= *remaining {
                        let body: Vec<u8> = self.buffer.drain(..*remaining).collect();
                        
                        let complete = Request {
                            method: request.method,
                            path: request.path.clone(),
                            query: request.query.clone(),
                            query_string: request.query_string.clone(),
                            version: request.version,
                            headers: request.headers.clone(),
                            body,
                        };
                        self.state = ParseState::Complete(complete.clone());
                        return Ok(Some(complete));
                    } else {
                        return Ok(None); // Need more data
                    }
                }

                ParseState::Complete(req) => {
                    let request = req.clone();
                    self.reset();
                    return Ok(Some(request));
                }

                ParseState::Error(err) => {
                    return Err(err.clone());
                }
            }
        }
    }

    /// Reset the parser for a new request (for keep-alive)
    pub fn reset(&mut self) {
        self.state = ParseState::RequestLine;
        // Don't clear buffer - may have pipelined requests
    }

    /// Check if there's remaining data in the buffer
    pub fn has_remaining_data(&self) -> bool {
        !self.buffer.is_empty()
    }
}

impl Default for RequestParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Find \r\n in buffer
fn find_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(2).position(|w| w == b"\r\n")
}

/// Find \r\n\r\n in buffer (end of headers)
fn find_double_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

/// Parse the request line: "GET /path HTTP/1.1"
fn parse_request_line(line: &str) -> Result<(Method, String, HashMap<String, String>, Option<String>, Version), ParseError> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    
    if parts.len() != 3 {
        return Err(ParseError::InvalidRequestLine);
    }

    let method = Method::from_str(parts[0])
        .map_err(|_| ParseError::InvalidMethod(parts[0].to_string()))?;

    let (path, query, query_string) = parse_path_and_query(parts[1]);

    let version = match parts[2] {
        "HTTP/1.0" => Version::Http10,
        "HTTP/1.1" => Version::Http11,
        v => return Err(ParseError::InvalidVersion(v.to_string())),
    };

    Ok((method, path, query, query_string, version))
}

/// Parse path and query string from URI
fn parse_path_and_query(uri: &str) -> (String, HashMap<String, String>, Option<String>) {
    if let Some(idx) = uri.find('?') {
        let path = uri[..idx].to_string();
        let query_str = &uri[idx + 1..];
        let query = parse_query_string(query_str);
        (path, query, Some(query_str.to_string()))
    } else {
        (uri.to_string(), HashMap::new(), None)
    }
}

/// Parse query string into key-value pairs
fn parse_query_string(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter(|s| !s.is_empty())
        .filter_map(|pair| {
            let mut parts = pair.splitn(2, '=');
            let key = parts.next()?;
            let value = parts.next().unwrap_or("");
            Some((url_decode(key), url_decode(value)))
        })
        .collect()
}

/// Basic URL decoding
fn url_decode(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                result.push(byte as char);
            } else {
                result.push('%');
                result.push_str(&hex);
            }
        } else if c == '+' {
            result.push(' ');
        } else {
            result.push(c);
        }
    }
    
    result
}

/// Parse headers from header block
fn parse_headers(data: &str) -> Result<Headers, ParseError> {
    let mut headers = Headers::new();
    
    for line in data.lines() {
        if line.is_empty() {
            continue;
        }
        
        let colon_idx = line.find(':')
            .ok_or_else(|| ParseError::InvalidHeader(line.to_string()))?;
        
        let key = line[..colon_idx].trim();
        let value = line[colon_idx + 1..].trim();
        
        if key.is_empty() {
            return Err(ParseError::InvalidHeader(line.to_string()));
        }
        
        headers.insert(key, value);
    }
    
    Ok(headers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_get() {
        let raw = b"GET /hello HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let mut parser = RequestParser::new();
        parser.feed(raw);
        
        let request = parser.try_parse().unwrap().unwrap();
        assert_eq!(request.method, Method::GET);
        assert_eq!(request.path, "/hello");
        assert_eq!(request.host(), Some("localhost"));
    }

    #[test]
    fn test_parse_with_query() {
        let raw = b"GET /search?q=rust&page=1 HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let mut parser = RequestParser::new();
        parser.feed(raw);
        
        let request = parser.try_parse().unwrap().unwrap();
        assert_eq!(request.path, "/search");
        assert_eq!(request.query_param("q"), Some("rust"));
        assert_eq!(request.query_param("page"), Some("1"));
    }

    #[test]
    fn test_parse_post_with_body() {
        let raw = b"POST /api HTTP/1.1\r\nHost: localhost\r\nContent-Length: 13\r\n\r\nHello, World!";
        let mut parser = RequestParser::new();
        parser.feed(raw);
        
        let request = parser.try_parse().unwrap().unwrap();
        assert_eq!(request.method, Method::POST);
        assert_eq!(request.body_str(), Some("Hello, World!"));
    }

    #[test]
    fn test_streaming_parse() {
        let mut parser = RequestParser::new();
        
        // Feed data in chunks
        parser.feed(b"GET /hel");
        assert!(parser.try_parse().unwrap().is_none());
        
        parser.feed(b"lo HTTP/1.1\r\n");
        assert!(parser.try_parse().unwrap().is_none());
        
        parser.feed(b"Host: localhost\r\n\r\n");
        let request = parser.try_parse().unwrap().unwrap();
        assert_eq!(request.path, "/hello");
    }
}
