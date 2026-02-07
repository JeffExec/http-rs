//! TCP Connection Handler

use crate::http::{Request, Response, RequestParser, ParseError};

use std::net::SocketAddr;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt, BufWriter};
use tokio::net::TcpStream;
use tokio::time::timeout;

/// Represents an active TCP connection
pub struct Connection {
    stream: TcpStream,
    addr: SocketAddr,
    parser: RequestParser,
    keep_alive_timeout: Duration,
    request_timeout: Duration,
    requests_served: usize,
}

impl Connection {
    pub fn new(
        stream: TcpStream,
        addr: SocketAddr,
        keep_alive_timeout: Duration,
        request_timeout: Duration,
        max_header_size: usize,
        max_body_size: usize,
    ) -> Self {
        Self {
            stream,
            addr,
            parser: RequestParser::with_limits(max_header_size, max_body_size),
            keep_alive_timeout,
            request_timeout,
            requests_served: 0,
        }
    }

    /// Get the client's address
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Get number of requests served on this connection
    pub fn requests_served(&self) -> usize {
        self.requests_served
    }

    /// Read a complete HTTP request from the connection
    pub async fn read_request(&mut self) -> Result<Option<Request>, ParseError> {
        let read_timeout = if self.requests_served == 0 {
            self.request_timeout
        } else {
            self.keep_alive_timeout
        };

        let mut buf = [0u8; 8192];

        loop {
            // Try to parse with existing buffer data first
            if self.parser.has_remaining_data() {
                match self.parser.try_parse() {
                    Ok(Some(request)) => {
                        self.requests_served += 1;
                        return Ok(Some(request));
                    }
                    Ok(None) => {
                        // Need more data
                    }
                    Err(e) => return Err(e),
                }
            }

            // Read more data with timeout
            match timeout(read_timeout, self.stream.read(&mut buf)).await {
                Ok(Ok(0)) => {
                    // Connection closed
                    return Ok(None);
                }
                Ok(Ok(n)) => {
                    self.parser.feed(&buf[..n]);
                    
                    // Try to parse
                    match self.parser.try_parse() {
                        Ok(Some(request)) => {
                            self.requests_served += 1;
                            return Ok(Some(request));
                        }
                        Ok(None) => {
                            // Need more data, continue loop
                        }
                        Err(e) => return Err(e),
                    }
                }
                Ok(Err(_e)) => {
                    // IO error
                    return Ok(None);
                }
                Err(_) => {
                    // Timeout - this is expected for keep-alive
                    return Ok(None);
                }
            }
        }
    }

    /// Write an HTTP response to the connection
    pub async fn write_response(&mut self, response: Response) -> std::io::Result<()> {
        let data = response.serialize();
        
        let mut writer = BufWriter::new(&mut self.stream);
        writer.write_all(&data).await?;
        writer.flush().await?;
        
        Ok(())
    }

    /// Close the connection
    pub async fn close(mut self) -> std::io::Result<()> {
        self.stream.shutdown().await
    }
}

#[cfg(test)]
mod tests {
    // Connection tests would require mocking TcpStream
    // which is complex in async context
}
