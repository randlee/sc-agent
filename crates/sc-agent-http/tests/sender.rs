//! A real send through `sender` to a loopback socket.
use sc_agent_http::sender;
use sc_agent_types::{AuthTemplate, Cancel, Error, Failure, Method, Reply, Request, Target, error};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Arc,
    thread::JoinHandle,
    time::Duration,
};

const KEY: &str = "sk-bound-key";
const REPLY: &str = r#"{"ok":true}"#;

fn io(e: std::io::Error) -> Error {
    error("test.io", e)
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
fn serve(listener: TcpListener) -> JoinHandle<Result<String, Error>> {
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().map_err(io)?;
        let mut received = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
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
        stream.write_all(response.as_bytes()).map_err(io)?;
        Ok(String::from_utf8_lossy(&received).into_owned())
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
    let server = serve(listener);
    let reply = send_with(&target, &request("/messages")).map_err(|f| match f {
        Failure::Timeout(e) | Failure::Other(e) => e,
    })?;
    let received = server
        .join()
        .map_err(|_| error("test.join", "server thread panicked"))??;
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
