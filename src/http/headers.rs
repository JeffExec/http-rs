//! HTTP Headers Implementation

use std::collections::HashMap;

/// HTTP headers collection with case-insensitive key lookup
#[derive(Debug, Clone, Default)]
pub struct Headers {
    /// Internal storage: lowercase key -> (original key, value)
    inner: HashMap<String, (String, String)>,
}

impl Headers {
    pub fn new() -> Self {
        Self {
            inner: HashMap::new(),
        }
    }

    /// Insert a header, replacing any existing value
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let lower_key = key.to_lowercase();
        self.inner.insert(lower_key, (key, value.into()));
    }

    /// Get a header value (case-insensitive)
    pub fn get(&self, key: &str) -> Option<&str> {
        self.inner.get(&key.to_lowercase()).map(|(_, v)| v.as_str())
    }

    /// Check if a header exists
    pub fn contains(&self, key: &str) -> bool {
        self.inner.contains_key(&key.to_lowercase())
    }

    /// Remove a header
    pub fn remove(&mut self, key: &str) -> Option<String> {
        self.inner.remove(&key.to_lowercase()).map(|(_, v)| v)
    }

    /// Get content-length if present
    pub fn content_length(&self) -> Option<usize> {
        self.get("content-length")
            .and_then(|v| v.parse().ok())
    }

    /// Check if connection should be kept alive
    pub fn keep_alive(&self) -> bool {
        self.get("connection")
            .map(|v| v.to_lowercase() != "close")
            .unwrap_or(true) // HTTP/1.1 defaults to keep-alive
    }

    /// Get accepted encodings
    pub fn accept_encoding(&self) -> Vec<&str> {
        self.get("accept-encoding")
            .map(|v| v.split(',').map(|s| s.trim()).collect())
            .unwrap_or_default()
    }

    /// Iterate over all headers
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.inner.values().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Number of headers
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Serialize headers to HTTP format
    pub fn serialize(&self) -> String {
        let mut result = String::new();
        for (key, value) in self.iter() {
            result.push_str(key);
            result.push_str(": ");
            result.push_str(value);
            result.push_str("\r\n");
        }
        result
    }
}

impl FromIterator<(String, String)> for Headers {
    fn from_iter<T: IntoIterator<Item = (String, String)>>(iter: T) -> Self {
        let mut headers = Headers::new();
        for (k, v) in iter {
            headers.insert(k, v);
        }
        headers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_case_insensitive() {
        let mut headers = Headers::new();
        headers.insert("Content-Type", "text/html");
        
        assert_eq!(headers.get("content-type"), Some("text/html"));
        assert_eq!(headers.get("CONTENT-TYPE"), Some("text/html"));
        assert_eq!(headers.get("Content-Type"), Some("text/html"));
    }

    #[test]
    fn test_content_length() {
        let mut headers = Headers::new();
        headers.insert("Content-Length", "1234");
        
        assert_eq!(headers.content_length(), Some(1234));
    }
}
