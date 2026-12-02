use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl HttpRequest {
    pub fn body_str(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn body_str(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
}

pub fn parse_http_request(stream: &mut TcpStream) -> Result<HttpRequest, String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut reader = BufReader::new(stream);
    let mut first_line = String::new();
    let bytes_read = reader
        .read_line(&mut first_line)
        .map_err(|e| format!("Failed to read request line: {}", e))?;
    if bytes_read == 0 {
        return Err("Empty request (connection closed)".to_string());
    }

    let parts: Vec<&str> = first_line.trim().split_whitespace().collect();
    if parts.len() < 2 {
        return Err(format!("Malformed request line: {}", first_line.trim()));
    }
    let method = parts[0].to_uppercase();
    let path = parts[1].to_string();

    let mut headers = HashMap::new();
    let mut content_length = 0usize;
    let mut is_chunked = false;

    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("Header read error: {}", e))?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_length = val.parse().unwrap_or(0);
            } else if key == "transfer-encoding" && val.to_lowercase().contains("chunked") {
                is_chunked = true;
            }
            headers.insert(key, val);
        }
    }

    let mut body = Vec::new();
    if is_chunked {
        loop {
            let mut size_line = String::new();
            reader
                .read_line(&mut size_line)
                .map_err(|e| format!("Chunk size error: {}", e))?;
            let size_hex = size_line.trim().split(';').next().unwrap_or("0");
            let chunk_size = usize::from_str_radix(size_hex, 16).unwrap_or(0);
            if chunk_size == 0 {
                let mut trail = String::new();
                let _ = reader.read_line(&mut trail);
                break;
            }
            let mut chunk = vec![0u8; chunk_size];
            reader
                .read_exact(&mut chunk)
                .map_err(|e| format!("Chunk read error: {}", e))?;
            body.extend_from_slice(&chunk);
            let mut crlf = [0u8; 2];
            let _ = reader.read_exact(&mut crlf);
        }
    } else if content_length > 0 {
        body.resize(content_length, 0);
        reader
            .read_exact(&mut body)
            .map_err(|e| format!("Body read error: {}", e))?;
    }

    Ok(HttpRequest {
        method,
        path,
        headers,
        body,
    })
}

pub fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    status_text: &str,
    content_type: &str,
    extra_headers: &[(&str, &str)],
    body: &[u8],
) -> Result<(), String> {
    let mut header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization, X-Target-Profile\r\nConnection: close\r\n",
        status,
        status_text,
        content_type,
        body.len()
    );
    for (k, v) in extra_headers {
        header.push_str(&format!("{}: {}\r\n", k, v));
    }
    header.push_str("\r\n");

    stream
        .write_all(header.as_bytes())
        .map_err(|e| format!("Header write error: {}", e))?;
    stream
        .write_all(body)
        .map_err(|e| format!("Body write error: {}", e))?;
    stream
        .flush()
        .map_err(|e| format!("Flush error: {}", e))?;
    Ok(())
}

/// Perform an HTTP request to `llama-server` backend.
pub fn http_request_backend(
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    body: Option<&str>,
    timeout_secs: u64,
) -> Result<HttpResponse, String> {
    let addr = format!("{}:{}", host, port);
    let mut stream = TcpStream::connect(&addr)
        .map_err(|e| format!("Backend connect error ({}): {}", addr, e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(timeout_secs)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let payload = body.unwrap_or("");
    let req_str = if body.is_some() {
        format!(
            "{} {} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            method,
            path,
            host,
            port,
            payload.len(),
            payload
        )
    } else {
        format!(
            "{} {} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\n\r\n",
            method, path, host, port
        )
    };

    stream
        .write_all(req_str.as_bytes())
        .map_err(|e| format!("Backend write error: {}", e))?;
    stream
        .flush()
        .map_err(|e| format!("Backend flush error: {}", e))?;

    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|e| format!("Backend read status error: {}", e))?;
    let parts: Vec<&str> = status_line.trim().splitn(3, ' ').collect();
    if parts.len() < 2 {
        return Err(format!("Invalid backend status line: {}", status_line));
    }
    let status: u16 = parts[1].parse().unwrap_or(500);
    let status_text = if parts.len() >= 3 {
        parts[2].to_string()
    } else {
        "OK".to_string()
    };

    let mut headers = HashMap::new();
    let mut content_length: Option<usize> = None;
    let mut is_chunked = false;

    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("Backend header error: {}", e))?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_length = val.parse().ok();
            } else if key == "transfer-encoding" && val.to_lowercase().contains("chunked") {
                is_chunked = true;
            }
            headers.insert(key, val);
        }
    }

    let mut resp_body = Vec::new();
    if is_chunked {
        loop {
            let mut size_line = String::new();
            let n = reader
                .read_line(&mut size_line)
                .map_err(|e| format!("Backend chunk size error: {}", e))?;
            if n == 0 {
                break;
            }
            let size_hex = size_line.trim().split(';').next().unwrap_or("0");
            let chunk_size = usize::from_str_radix(size_hex, 16).unwrap_or(0);
            if chunk_size == 0 {
                break;
            }
            let mut chunk = vec![0u8; chunk_size];
            reader
                .read_exact(&mut chunk)
                .map_err(|e| format!("Backend chunk body error: {}", e))?;
            resp_body.extend_from_slice(&chunk);
            let mut crlf = [0u8; 2];
            let _ = reader.read_exact(&mut crlf);
        }
    } else if let Some(len) = content_length {
        resp_body.resize(len, 0);
        reader
            .read_exact(&mut resp_body)
            .map_err(|e| format!("Backend body exact read error: {}", e))?;
    } else {
        reader
            .read_to_end(&mut resp_body)
            .map_err(|e| format!("Backend body read_to_end error: {}", e))?;
    }

    Ok(HttpResponse {
        status,
        status_text,
        headers,
        body: resp_body,
    })
}

/// Stream an SSE (`stream: true`) request directly from `llama-server` to the client socket,
/// injecting custom `X-Routed-*` headers in the HTTP response.
pub fn stream_proxy_backend(
    client_stream: &mut TcpStream,
    host: &str,
    port: u16,
    path: &str,
    payload: &str,
    extra_headers: &[(&str, &str)],
) -> Result<(), String> {
    let addr = format!("{}:{}", host, port);
    let mut backend = TcpStream::connect(&addr)
        .map_err(|e| format!("Backend stream connect error ({}): {}", addr, e))?;
    let _ = backend.set_read_timeout(Some(Duration::from_secs(1800)));

    let req_str = format!(
        "POST {} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        path,
        host,
        port,
        payload.len(),
        payload
    );
    backend
        .write_all(req_str.as_bytes())
        .map_err(|e| format!("Backend stream write error: {}", e))?;
    backend.flush().ok();

    let mut reader = BufReader::new(backend);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|e| format!("Backend stream status error: {}", e))?;

    // Consume backend headers
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).unwrap_or(0);
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
    }

    // Write SSE response headers to client
    let mut client_hdr = String::from(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\n",
    );
    for (k, v) in extra_headers {
        client_hdr.push_str(&format!("{}: {}\r\n", k, v));
    }
    client_hdr.push_str("\r\n");
    client_stream
        .write_all(client_hdr.as_bytes())
        .map_err(|e| format!("Client stream header error: {}", e))?;

    let mut buf = [0u8; 4096];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if client_stream.write_all(&buf[..n]).is_err() {
                    break;
                }
                let _ = client_stream.flush();
            }
            Err(_) => break,
        }
    }
    Ok(())
}
