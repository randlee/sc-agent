//! A real send through `sender` to a loopback socket.
use sc_agent_http::sender;
use sc_agent_types::{AuthTemplate, Cancel, Error, Failure, Method, Reply, Request, Target, error};
use std::{
    io::{self as std_io, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

const KEY: &str = "sk-bound-key";
const REPLY: &str = r#"{"ok":true}"#;
const SERVER_DEADLINE: Duration = Duration::from_secs(30);
const ACCEPT_WAKE_TIMEOUT: Duration = Duration::from_secs(1);

fn io(e: std::io::Error) -> Error {
    error("test.io", e)
}
fn remaining(deadline: Instant) -> std_io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|duration| !duration.is_zero())
        .ok_or_else(|| {
            std_io::Error::new(std_io::ErrorKind::TimedOut, "test server deadline expired")
        })
}
fn request(path: &str) -> Request {
    Request {
        method: Method::Post,
        path: path.into(),
        headers: vec![("content-type".into(), "application/json".into())],
        body: serde_json::json!({"model": "m", "n": 1}),
        auth: Some(AuthTemplate {
            header_name: "x-api-key".into(),
            value_prefix: "Key ".into(),
        }),
    }
}
fn content_length(head: &str) -> usize {
    head.lines()
        .filter_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(str::to_owned)
        })
        .find_map(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(0)
}
/// Serve one request and return the raw request text received.
struct Server {
    address: SocketAddr,
    result: mpsc::Receiver<Result<String, Error>>,
    finished: bool,
}

impl Server {
    fn receive(&mut self) -> Result<String, Error> {
        let result = self
            .result
            .recv_timeout(SERVER_DEADLINE)
            .map_err(|e| io(std_io::Error::other(e)))?;
        self.finished = true;
        result
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if !self.finished {
            // std has no accept timeout. Wake a still-blocked accept if the client
            // failed before connecting; the accepted stream then sees EOF.
            let _ = TcpStream::connect_timeout(&self.address, ACCEPT_WAKE_TIMEOUT);
        }
    }
}

fn serve(listener: TcpListener) -> Result<Server, Error> {
    let address = listener.local_addr().map_err(io)?;
    let (sender, result) = mpsc::sync_channel(1);
    let _worker = std::thread::spawn(move || {
        let result = (|| {
            let deadline = Instant::now() + SERVER_DEADLINE;
            let (mut stream, _) = listener.accept().map_err(io)?;
            let mut received = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                stream
                    .set_read_timeout(Some(remaining(deadline).map_err(io)?))
                    .map_err(io)?;
                let count = stream.read(&mut buffer).map_err(io)?;
                received.extend_from_slice(buffer.get(..count).unwrap_or_default());
                let text = String::from_utf8_lossy(&received).into_owned();
                if let Some((head, body)) = text.split_once("\r\n\r\n")
                    && body.len() >= content_length(head)
                {
                    break;
                }
                if count == 0 {
                    break;
                }
            }

            let response = format!(
                "HTTP/1.1 201 Created\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{REPLY}",
                REPLY.len()
            );
            let mut pending = response.as_bytes();
            while !pending.is_empty() {
                stream
                    .set_write_timeout(Some(remaining(deadline).map_err(io)?))
                    .map_err(io)?;
                let count = stream.write(pending).map_err(io)?;
                if count == 0 {
                    return Err(io(std_io::Error::new(
                        std_io::ErrorKind::WriteZero,
                        "server response write returned zero",
                    )));
                }
                pending = pending.get(count..).unwrap_or_default();
            }

            Ok(String::from_utf8_lossy(&received).into_owned())
        })();
        let _ = sender.send(result);
    });
    Ok(Server {
        address,
        result,
        finished: false,
    })
}
fn target(listener: &TcpListener, prefix: &str) -> Result<Target, Error> {
    let port = listener.local_addr().map_err(io)?.port();
    Target::from_preflight(format!("http://127.0.0.1:{port}{prefix}"), || {
        Ok(Some(KEY.into()))
    })
}
fn send_with(target: &Target, request: &Request) -> Result<Reply, Failure> {
    let cancel = Arc::new(Cancel::default());
    sender(&cancel)(request, target, Duration::from_secs(10))
}

#[test]
fn sender_posts_to_endpoint_path_with_body_and_bound_key() -> Result<(), Error> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(io)?;
    let target = target(&listener, "/v1")?;
    let mut server = serve(listener)?;
    let reply = send_with(&target, &request("/messages")).map_err(|f| match f {
        Failure::Timeout(e) | Failure::Other(e) => e,
    })?;
    let received = server.receive()?;
    let lower = received.to_ascii_lowercase();
    assert!(
        received.starts_with("POST /v1/messages HTTP/1.1\r\n"),
        "{received}"
    );
    assert!(lower.contains("x-api-key: key sk-bound-key"), "{received}");
    assert!(
        lower.contains("content-type: application/json"),
        "{received}"
    );
    let body = received.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(body).map_err(|e| error("test.json", e))?,
        serde_json::json!({"model": "m", "n": 1})
    );
    assert_eq!(reply.status, 201);
    assert_eq!(reply.body, REPLY);
    Ok(())
}

#[test]
fn sender_refuses_a_path_without_leading_slash_and_sends_nothing() -> Result<(), Error> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(io)?;
    let target = target(&listener, "/v1")?;
    listener.set_nonblocking(true).map_err(io)?;
    let Err(Failure::Other(Error::Failure { id, message, .. })) =
        send_with(&target, &request("messages"))
    else {
        return Err(error("test.expected", "expected a refused path"));
    };
    assert_eq!(id, "http.network");
    assert!(
        message.contains("invalid origin-relative request path"),
        "{message}"
    );
    assert!(!message.contains(KEY));
    let accepted = listener.accept();
    assert!(
        matches!(&accepted, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "the server received a connection: {accepted:?}"
    );
    Ok(())
}
