use std::ffi::CString;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use canvas_c::devtools::{self, CLOSE_FRAME, OPEN_FRAME};
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::{Message, WebSocket};

// The server is process-wide.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    devtools::stop();
    while devtools::poll().is_some() {}
    guard
}

type Client = WebSocket<TcpStream>;

fn connect(port: i32) -> Client {
    let stream = TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let (ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream).unwrap();
    ws
}

fn frames(n: usize) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut out = Vec::new();
    while out.len() < n {
        assert!(
            Instant::now() < deadline,
            "timed out with {} of {n} frames",
            out.len()
        );
        match devtools::poll() {
            Some(json) => out.extend(parse_string_array(&json)),
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    }
    out
}

fn assert_quiet() {
    std::thread::sleep(Duration::from_millis(100));
    if let Some(json) = devtools::poll() {
        panic!("unexpected frames: {}", &json[..json.len().min(200)]);
    }
}

fn read_text(ws: &mut Client) -> String {
    loop {
        match ws.read().unwrap() {
            Message::Text(text) => return text.to_string(),
            Message::Ping(_) | Message::Pong(_) => {}
            other => panic!("expected text, got {other:?}"),
        }
    }
}

fn expect_closed(ws: &mut Client) {
    loop {
        match ws.read() {
            Ok(Message::Close(_)) => {}
            Ok(other) => panic!("expected close, got {other:?}"),
            Err(_) => return,
        }
    }
}

fn parse_string_array(json: &str) -> Vec<String> {
    let mut chars = json.chars().peekable();
    assert_eq!(chars.next(), Some('['));
    let mut out = Vec::new();
    loop {
        match chars.next() {
            Some(']') => break,
            Some(',') => continue,
            Some('"') => {}
            other => panic!("unexpected {other:?} in {json}"),
        }
        let mut s = String::new();
        loop {
            match chars.next().expect("unterminated string") {
                '"' => break,
                '\\' => match chars.next().unwrap() {
                    '"' => s.push('"'),
                    '\\' => s.push('\\'),
                    '/' => s.push('/'),
                    'n' => s.push('\n'),
                    'r' => s.push('\r'),
                    't' => s.push('\t'),
                    'b' => s.push('\u{8}'),
                    'f' => s.push('\u{c}'),
                    'u' => {
                        let hex: String = (0..4).map(|_| chars.next().unwrap()).collect();
                        let unit = u32::from_str_radix(&hex, 16).unwrap();
                        assert!(!(0xD800..0xE000).contains(&unit), "lone surrogate escape");
                        s.push(char::from_u32(unit).unwrap());
                    }
                    c => panic!("bad escape \\{c}"),
                },
                c => {
                    assert!(c as u32 >= 0x20, "raw control character in JSON");
                    s.push(c);
                }
            }
        }
        out.push(s);
    }
    assert!(chars.next().is_none());
    out
}

fn big(len: usize, seed: u8) -> String {
    (0..len)
        .map(|i| (b'A' + ((i as u8).wrapping_add(seed)) % 26) as char)
        .collect()
}

#[test]
fn round_trip() {
    let _guard = serial();
    let port = devtools::start(0, false);
    assert!(port > 0);
    assert_eq!(
        devtools::start(0, false),
        port,
        "start while running returns the port"
    );
    assert!(devtools::poll().is_none());

    devtools::send("nobody is listening".into());

    let mut ws = connect(port);
    assert_eq!(frames(1), [OPEN_FRAME]);

    let tricky = "quote \" backslash \\ newline \n tab \t nul \0 bell \u{7} é 😀 \u{2028}";
    let large = big(3 * 1024 * 1024 + 7, 1);
    ws.send(Message::text("hello")).unwrap();
    ws.send(Message::text(tricky)).unwrap();
    ws.send(Message::text(large.clone())).unwrap();
    ws.send(Message::binary(vec![1u8, 2, 3])).unwrap();
    ws.send(Message::text("after binary")).unwrap();
    let got = frames(4);
    assert_eq!(got.len(), 4);
    assert_eq!(got[0], "hello");
    assert_eq!(got[1], tricky);
    assert!(
        got[2] == large,
        "large frame mismatch ({} bytes)",
        got[2].len()
    );
    assert_eq!(got[3], "after binary");

    // The C entry points, as the V8 bindings use them.
    ws.send(Message::text("via c")).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let raw = loop {
        let ptr = devtools::canvas_native_devtools_poll();
        if !ptr.is_null() {
            break unsafe { CString::from_raw(ptr) };
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    };
    assert_eq!(raw.to_str().unwrap(), r#"["via c"]"#);
    assert!(devtools::canvas_native_devtools_poll().is_null());
    let c_text = CString::new("from c").unwrap();
    unsafe { devtools::canvas_native_devtools_send(c_text.as_ptr()) };
    assert_eq!(read_text(&mut ws), "from c");

    let large_out = big(2 * 1024 * 1024 + 3, 5);
    devtools::send("small".into());
    devtools::send(large_out.clone());
    devtools::send("é 😀".into());
    assert_eq!(read_text(&mut ws), "small");
    assert!(read_text(&mut ws) == large_out);
    assert_eq!(read_text(&mut ws), "é 😀");

    ws.send(Message::Ping(b"ping!".to_vec().into())).unwrap();
    ws.flush().unwrap();
    match ws.read().unwrap() {
        Message::Pong(payload) => assert_eq!(&payload[..], b"ping!"),
        other => panic!("expected pong, got {other:?}"),
    }

    ws.close(None).unwrap();
    expect_closed(&mut ws);
    assert_eq!(frames(1), [CLOSE_FRAME]);

    devtools::stop();
    assert!(!devtools::is_running());
    assert_quiet();
}

#[test]
fn new_client_replaces_old() {
    let _guard = serial();
    let port = devtools::start(0, false);
    assert!(port > 0);

    let mut first = connect(port);
    assert_eq!(frames(1), [OPEN_FRAME]);
    first.send(Message::text("from first")).unwrap();
    assert_eq!(frames(1), ["from first"]);

    let mut second = connect(port);
    assert_eq!(frames(2), [CLOSE_FRAME, OPEN_FRAME]);

    match first.read() {
        Ok(Message::Close(Some(frame))) => assert_eq!(frame.code, CloseCode::Away),
        other => panic!("old client should get a close frame, got {other:?}"),
    }
    // Whatever the old client still sends belongs to a dead session.
    let _ = first.send(Message::text("stale"));
    expect_closed(&mut first);

    devtools::send("to second".into());
    assert_eq!(read_text(&mut second), "to second");
    second.send(Message::text("from second")).unwrap();
    assert_eq!(frames(1), ["from second"]);

    // The old client going away must not report the new one closed.
    drop(first);
    assert_quiet();

    devtools::stop();
    assert_eq!(frames(1), [CLOSE_FRAME]);
    expect_closed(&mut second);
}

#[test]
fn stop_closes_and_restarts() {
    let _guard = serial();
    let port = devtools::start(0, false);
    let mut ws = connect(port);
    assert_eq!(frames(1), [OPEN_FRAME]);

    let started = Instant::now();
    devtools::stop();
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "stop took {:?}",
        started.elapsed()
    );
    assert!(!devtools::is_running());
    assert_eq!(frames(1), [CLOSE_FRAME]);
    expect_closed(&mut ws);
    assert!(
        TcpStream::connect(("127.0.0.1", port as u16)).is_err(),
        "listener still open"
    );

    devtools::send("dropped".into());
    devtools::stop();

    let again = devtools::start(0, false);
    assert!(again > 0);
    let mut ws = connect(again);
    assert_eq!(frames(1), [OPEN_FRAME]);
    devtools::send("again".into());
    assert_eq!(read_text(&mut ws), "again");
    devtools::stop();
    assert_eq!(frames(1), [CLOSE_FRAME]);
}

#[test]
fn port_in_use_fails() {
    let _guard = serial();
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    assert_eq!(devtools::start(port, false), -1);
    assert!(!devtools::is_running());
}

fn raw_handshake(port: i32, key: &str) -> (TcpStream, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(
        stream,
        "GET / HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
    .unwrap();
    let mut response = Vec::new();
    let mut byte = [0u8; 1];
    while !response.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        response.push(byte[0]);
    }
    (stream, String::from_utf8(response).unwrap())
}

fn raw_frame(fin: bool, opcode: u8, payload: &[u8], masked: bool) -> Vec<u8> {
    let mut out = vec![(if fin { 0x80 } else { 0 }) | opcode];
    let mask_bit = if masked { 0x80 } else { 0 };
    match payload.len() {
        n if n < 126 => out.push(mask_bit | n as u8),
        n if n <= 0xFFFF => {
            out.push(mask_bit | 126);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            out.push(mask_bit | 127);
            out.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    if masked {
        let mask = [0x12, 0x34, 0x56, 0x78];
        out.extend_from_slice(&mask);
        out.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i & 3]));
    } else {
        out.extend_from_slice(payload);
    }
    out
}

fn read_raw_frame(stream: &mut TcpStream) -> (u8, Vec<u8>) {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).unwrap();
    assert_eq!(head[1] & 0x80, 0, "server frames are unmasked");
    let len = match head[1] & 0x7F {
        126 => {
            let mut b = [0u8; 2];
            stream.read_exact(&mut b).unwrap();
            u16::from_be_bytes(b) as usize
        }
        127 => {
            let mut b = [0u8; 8];
            stream.read_exact(&mut b).unwrap();
            u64::from_be_bytes(b) as usize
        }
        n => n as usize,
    };
    let mut payload = vec![0u8; len];
    stream.read_exact(&mut payload).unwrap();
    (head[0] & 0x0F, payload)
}

#[test]
fn raw_protocol() {
    let _guard = serial();
    let port = devtools::start(0, false);

    // The handshake example from RFC 6455 section 1.3.
    let (mut stream, response) = raw_handshake(port, "dGhlIHNhbXBsZSBub25jZQ==");
    assert!(response.starts_with("HTTP/1.1 101"), "{response}");
    assert!(
        response.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n"),
        "{response}"
    );
    assert_eq!(frames(1), [OPEN_FRAME]);

    // A fragmented message with a ping between its fragments, the last one 64-bit sized.
    let tail = big(70_000, 3);
    stream
        .write_all(&raw_frame(false, 0x1, b"frag-", true))
        .unwrap();
    stream
        .write_all(&raw_frame(false, 0x0, "mént-".as_bytes(), true))
        .unwrap();
    stream
        .write_all(&raw_frame(true, 0x9, b"mid", true))
        .unwrap();
    stream
        .write_all(&raw_frame(true, 0x0, tail.as_bytes(), true))
        .unwrap();
    assert_eq!(read_raw_frame(&mut stream), (0xA, b"mid".to_vec()));
    assert_eq!(frames(1), [format!("frag-mént-{tail}")]);

    // Client frames must be masked.
    stream
        .write_all(&raw_frame(true, 0x1, b"unmasked", false))
        .unwrap();
    let (opcode, payload) = read_raw_frame(&mut stream);
    assert_eq!(opcode, 0x8);
    assert_eq!(payload, 1002u16.to_be_bytes());
    assert_eq!(frames(1), [CLOSE_FRAME]);

    // Invalid UTF-8 in a text frame.
    let (mut stream, _) = raw_handshake(port, "AQIDBAUGBwgJCgsMDQ4PEA==");
    assert_eq!(frames(1), [OPEN_FRAME]);
    stream
        .write_all(&raw_frame(true, 0x1, &[0xC3, 0x28], true))
        .unwrap();
    let (opcode, payload) = read_raw_frame(&mut stream);
    assert_eq!(opcode, 0x8);
    assert_eq!(payload, 1007u16.to_be_bytes());
    assert_eq!(frames(1), [CLOSE_FRAME]);

    // A client close is answered with the same code.
    let (mut stream, _) = raw_handshake(port, "EBESExQVFhcYGRobHB0eHw==");
    assert_eq!(frames(1), [OPEN_FRAME]);
    stream
        .write_all(&raw_frame(true, 0x8, &4000u16.to_be_bytes(), true))
        .unwrap();
    assert_eq!(
        read_raw_frame(&mut stream),
        (0x8, 4000u16.to_be_bytes().to_vec())
    );
    assert_eq!(frames(1), [CLOSE_FRAME]);

    // Plain HTTP is refused and never shows up as a connection.
    let mut plain = TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
    plain
        .write_all(b"GET /json HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    plain.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");

    devtools::stop();
    assert_quiet();
}

#[test]
fn null_and_empty_c_strings() {
    let _guard = serial();
    unsafe { devtools::canvas_native_devtools_send(std::ptr::null()) };
    assert!(devtools::canvas_native_devtools_poll().is_null());
    unsafe { devtools::canvas_native_devtools_send(c"".as_ptr()) };
}
