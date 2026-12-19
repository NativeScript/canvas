//! WebSocket server for the canvas devtools. JS polls the inbox, so nothing here calls into JS.

use std::ffi::{CStr, CString};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::os::raw::c_char;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use base64::Engine;

pub const OPEN_FRAME: &str = r#"{"__dt":"open"}"#;
pub const CLOSE_FRAME: &str = r#"{"__dt":"close"}"#;

// Snapshots arrive as base64 PNGs.
const MAX_MESSAGE: usize = 64 * 1024 * 1024;
const MAX_HANDSHAKE: usize = 16 * 1024;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

const OP_CONTINUATION: u8 = 0x0;
const OP_TEXT: u8 = 0x1;
const OP_BINARY: u8 = 0x2;
const OP_CLOSE: u8 = 0x8;
const OP_PING: u8 = 0x9;
const OP_PONG: u8 = 0xA;

const CLOSE_GOING_AWAY: u16 = 1001;
const CLOSE_PROTOCOL_ERROR: u16 = 1002;
const CLOSE_INVALID_DATA: u16 = 1007;
const CLOSE_TOO_BIG: u16 = 1009;

enum Out {
    Text(String),
    Pong(Vec<u8>),
    Close(Option<u16>),
}

struct Client {
    id: u64,
    tx: Sender<Out>,
}

struct Server {
    port: u16,
    stop: Arc<AtomicBool>,
    wake: SocketAddr,
    thread: JoinHandle<()>,
}

static SERVER: Mutex<Option<Server>> = Mutex::new(None);
static CLIENT: Mutex<Option<Client>> = Mutex::new(None);
static INBOX: Mutex<Vec<String>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

// A panicking connection thread must not wedge the JS thread's poll.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// -1: the port could not be bound.
pub fn start(port: u16, bind_all: bool) -> i32 {
    let mut server = lock(&SERVER);
    if let Some(server) = server.as_ref() {
        return server.port as i32;
    }
    let ip = if bind_all {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    };
    let listener = match TcpListener::bind((ip, port)) {
        Ok(listener) => listener,
        Err(_) => return -1,
    };
    let bound = match listener.local_addr() {
        Ok(addr) => addr.port(),
        Err(_) => return -1,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let thread = {
        let stop = Arc::clone(&stop);
        match thread::Builder::new()
            .name("canvas-devtools".into())
            .spawn(move || accept_loop(listener, stop))
        {
            Ok(thread) => thread,
            Err(_) => return -1,
        }
    };
    *server = Some(Server {
        port: bound,
        stop,
        wake: SocketAddr::from((Ipv4Addr::LOCALHOST, bound)),
        thread,
    });
    bound as i32
}

pub fn stop() {
    let Some(server) = lock(&SERVER).take() else {
        return;
    };
    server.stop.store(true, Ordering::SeqCst);
    if let Some(client) = lock(&CLIENT).take() {
        lock(&INBOX).push(CLOSE_FRAME.to_string());
        let _ = client.tx.send(Out::Close(Some(CLOSE_GOING_AWAY)));
    }
    // accept() has no timeout; a connection of our own wakes it.
    let _ = TcpStream::connect_timeout(&server.wake, Duration::from_secs(1));
    let _ = server.thread.join();
}

pub fn send(text: String) {
    if let Some(client) = lock(&CLIENT).as_ref() {
        let _ = client.tx.send(Out::Text(text));
    }
}

pub fn poll() -> Option<String> {
    let frames = {
        let mut inbox = lock(&INBOX);
        if inbox.is_empty() {
            return None;
        }
        std::mem::take(&mut *inbox)
    };
    let mut out = String::with_capacity(frames.iter().map(|f| f.len() + 3).sum::<usize>() + 2);
    out.push('[');
    for (i, frame) in frames.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_json_string(&mut out, frame);
    }
    out.push(']');
    Some(out)
}

pub fn is_running() -> bool {
    lock(&SERVER).is_some()
}

fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    let mut start = 0;
    for (i, b) in s.bytes().enumerate() {
        let escape = match b {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0..=0x1f => "",
            _ => continue,
        };
        out.push_str(&s[start..i]);
        if escape.is_empty() {
            out.push_str(&format!("\\u{:04x}", b));
        } else {
            out.push_str(escape);
        }
        start = i + 1;
    }
    out.push_str(&s[start..]);
    out.push('"');
}

fn accept_loop(listener: TcpListener, stop: Arc<AtomicBool>) {
    let mut conns: Vec<(TcpStream, JoinHandle<()>)> = Vec::new();
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let stream = match stream {
            Ok(stream) => stream,
            Err(_) => {
                // Out of descriptors and the like: back off instead of spinning.
                thread::sleep(Duration::from_millis(50));
                continue;
            }
        };
        conns.retain(|(_, handle)| !handle.is_finished());
        let Ok(handle_stream) = stream.try_clone() else {
            continue;
        };
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let stop = Arc::clone(&stop);
        if let Ok(handle) = thread::Builder::new()
            .name("canvas-devtools-conn".into())
            .spawn(move || connection(id, stream, stop))
        {
            conns.push((handle_stream, handle));
        }
    }
    drop(listener);
    // A short window for clients to answer the close, then cut whatever is left.
    let deadline = Instant::now() + Duration::from_millis(250);
    while Instant::now() < deadline && conns.iter().any(|(_, h)| !h.is_finished()) {
        thread::sleep(Duration::from_millis(5));
    }
    for (stream, handle) in conns {
        let _ = stream.shutdown(Shutdown::Both);
        let _ = handle.join();
    }
}

fn connection(id: u64, stream: TcpStream, stop: Arc<AtomicBool>) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT));
    let Ok(write_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    if handshake(&mut reader, &write_stream).is_err() {
        let _ = write_stream.shutdown(Shutdown::Both);
        return;
    }
    let _ = write_stream.set_read_timeout(None);

    let (tx, rx) = mpsc::channel();
    let reader_done = Arc::new(AtomicBool::new(false));
    let writer = write_stream.try_clone().and_then(|stream| {
        let reader_done = Arc::clone(&reader_done);
        thread::Builder::new()
            .name("canvas-devtools-write".into())
            .spawn(move || write_loop(stream, rx, reader_done))
    });
    let Ok(writer) = writer else {
        let _ = write_stream.shutdown(Shutdown::Both);
        return;
    };

    {
        let mut client = lock(&CLIENT);
        // stop() sets the flag before taking the client, so a late handshake reports no session.
        if stop.load(Ordering::SeqCst) {
            drop(client);
            drop(tx);
            let _ = write_stream.shutdown(Shutdown::Both);
            let _ = writer.join();
            return;
        }
        let mut inbox = lock(&INBOX);
        if let Some(old) = client.take() {
            let _ = old.tx.send(Out::Close(Some(CLOSE_GOING_AWAY)));
            inbox.push(CLOSE_FRAME.to_string());
        }
        inbox.push(OPEN_FRAME.to_string());
        *client = Some(Client { id, tx: tx.clone() });
    }

    let closing = read_loop(id, &mut reader, &tx);
    reader_done.store(true, Ordering::SeqCst);
    if !closing {
        // The peer is gone; do not let the writer block on it.
        let _ = write_stream.shutdown(Shutdown::Both);
    }
    {
        let mut client = lock(&CLIENT);
        if client.as_ref().is_some_and(|c| c.id == id) {
            *client = None;
            lock(&INBOX).push(CLOSE_FRAME.to_string());
        }
    }
    drop(tx);
    let _ = writer.join();
    let _ = write_stream.shutdown(Shutdown::Both);
}

fn handshake(reader: &mut BufReader<TcpStream>, mut out: &TcpStream) -> io::Result<()> {
    let mut total = 0;
    let mut request_line = String::new();
    let mut key = None;
    let mut upgrade = false;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader
            .by_ref()
            .take((MAX_HANDSHAKE - total) as u64)
            .read_line(&mut line)?;
        total += n;
        if n == 0 || total >= MAX_HANDSHAKE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if request_line.is_empty() {
            request_line = trimmed.to_string();
            continue;
        }
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            let value = value.trim();
            if name.eq_ignore_ascii_case("sec-websocket-key") {
                key = Some(value.to_string());
            } else if name.eq_ignore_ascii_case("upgrade") {
                upgrade = value.eq_ignore_ascii_case("websocket");
            }
        }
    }
    let key = match (request_line.starts_with("GET "), upgrade, key) {
        (true, true, Some(key)) => key,
        _ => {
            let _ = out.write_all(
                b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return Err(io::ErrorKind::InvalidData.into());
        }
    };
    let response = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        accept_key(&key)
    );
    out.write_all(response.as_bytes())
}

fn accept_key(key: &str) -> String {
    let mut input = Vec::with_capacity(key.len() + WS_GUID.len());
    input.extend_from_slice(key.as_bytes());
    input.extend_from_slice(WS_GUID.as_bytes());
    base64::engine::general_purpose::STANDARD.encode(sha1(&input))
}

/// false: the socket failed.
fn read_loop(id: u64, reader: &mut BufReader<TcpStream>, tx: &Sender<Out>) -> bool {
    let close = |code: u16| {
        let _ = tx.send(Out::Close(Some(code)));
        true
    };
    let mut message: Vec<u8> = Vec::new();
    let mut in_message = false;
    let mut message_is_text = false;
    loop {
        let frame = match read_frame(reader) {
            Ok(frame) => frame,
            Err(FrameError::Io) => return false,
            Err(FrameError::Protocol(code)) => return close(code),
        };
        match frame.opcode {
            OP_PING => {
                let _ = tx.send(Out::Pong(frame.payload));
                continue;
            }
            OP_PONG => continue,
            OP_CLOSE => {
                return match frame.payload.len() {
                    0 => {
                        let _ = tx.send(Out::Close(None));
                        true
                    }
                    1 => close(CLOSE_PROTOCOL_ERROR),
                    _ => close(u16::from_be_bytes([frame.payload[0], frame.payload[1]])),
                };
            }
            OP_TEXT | OP_BINARY => {
                if in_message {
                    return close(CLOSE_PROTOCOL_ERROR);
                }
                message = frame.payload;
                message_is_text = frame.opcode == OP_TEXT;
                in_message = !frame.fin;
            }
            OP_CONTINUATION => {
                if !in_message {
                    return close(CLOSE_PROTOCOL_ERROR);
                }
                if message.len() + frame.payload.len() > MAX_MESSAGE {
                    return close(CLOSE_TOO_BIG);
                }
                message.extend_from_slice(&frame.payload);
                in_message = !frame.fin;
            }
            _ => return close(CLOSE_PROTOCOL_ERROR),
        }
        if in_message {
            continue;
        }
        let bytes = std::mem::take(&mut message);
        // The protocol is JSON text; binary frames are not part of it.
        if !message_is_text {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            return close(CLOSE_INVALID_DATA);
        };
        let client = lock(&CLIENT);
        if client.as_ref().map(|c| c.id) != Some(id) {
            // Replaced or stopped, and the close is already queued.
            return true;
        }
        lock(&INBOX).push(text);
    }
}

struct Frame {
    fin: bool,
    opcode: u8,
    payload: Vec<u8>,
}

enum FrameError {
    Io,
    Protocol(u16),
}

impl From<io::Error> for FrameError {
    fn from(_: io::Error) -> Self {
        FrameError::Io
    }
}

fn read_frame(reader: &mut impl Read) -> Result<Frame, FrameError> {
    let mut head = [0u8; 2];
    reader.read_exact(&mut head)?;
    let fin = head[0] & 0x80 != 0;
    let opcode = head[0] & 0x0F;
    // No extensions are negotiated, so the reserved bits must be clear.
    if head[0] & 0x70 != 0 {
        return Err(FrameError::Protocol(CLOSE_PROTOCOL_ERROR));
    }
    if head[1] & 0x80 == 0 {
        return Err(FrameError::Protocol(CLOSE_PROTOCOL_ERROR));
    }
    let len = match head[1] & 0x7F {
        126 => {
            let mut b = [0u8; 2];
            reader.read_exact(&mut b)?;
            u16::from_be_bytes(b) as u64
        }
        127 => {
            let mut b = [0u8; 8];
            reader.read_exact(&mut b)?;
            u64::from_be_bytes(b)
        }
        n => n as u64,
    };
    if opcode >= OP_CLOSE && (!fin || len > 125) {
        return Err(FrameError::Protocol(CLOSE_PROTOCOL_ERROR));
    }
    if len > MAX_MESSAGE as u64 {
        return Err(FrameError::Protocol(CLOSE_TOO_BIG));
    }
    let mut mask = [0u8; 4];
    reader.read_exact(&mut mask)?;
    let mut payload = vec![0u8; len as usize];
    reader.read_exact(&mut payload)?;
    for (i, b) in payload.iter_mut().enumerate() {
        *b ^= mask[i & 3];
    }
    Ok(Frame {
        fin,
        opcode,
        payload,
    })
}

fn write_loop(mut stream: TcpStream, rx: Receiver<Out>, reader_done: Arc<AtomicBool>) {
    for out in rx {
        let result = match out {
            Out::Text(text) => write_frame(&mut stream, OP_TEXT, text.as_bytes()),
            Out::Pong(payload) => write_frame(&mut stream, OP_PONG, &payload),
            Out::Close(code) => {
                let body = code.map(u16::to_be_bytes);
                let body = body.as_ref().map_or(&[][..], |b| &b[..]);
                if write_frame(&mut stream, OP_CLOSE, body).is_ok() {
                    let _ = stream.shutdown(Shutdown::Write);
                    // Dropping a socket with unread data can reset it before the client sees the close.
                    for _ in 0..200 {
                        if reader_done.load(Ordering::SeqCst) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                }
                let _ = stream.shutdown(Shutdown::Both);
                return;
            }
        };
        if result.is_err() {
            let _ = stream.shutdown(Shutdown::Both);
            return;
        }
    }
}

fn write_frame(stream: &mut TcpStream, opcode: u8, payload: &[u8]) -> io::Result<()> {
    let mut head = Vec::with_capacity(10 + payload.len().min(4096));
    head.push(0x80 | opcode);
    let len = payload.len();
    if len < 126 {
        head.push(len as u8);
    } else if len <= u16::MAX as usize {
        head.push(126);
        head.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        head.push(127);
        head.extend_from_slice(&(len as u64).to_be_bytes());
    }
    if len <= 4096 {
        head.extend_from_slice(payload);
        stream.write_all(&head)
    } else {
        stream.write_all(&head)?;
        stream.write_all(payload)
    }
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (hv, v) in h.iter_mut().zip([a, b, c, d, e]) {
            *hv = hv.wrapping_add(v);
        }
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

#[no_mangle]
pub extern "C" fn canvas_native_devtools_start(port: u16, bind_all: bool) -> i32 {
    start(port, bind_all)
}

#[no_mangle]
pub extern "C" fn canvas_native_devtools_stop() {
    stop()
}

/// # Safety
/// `text` is null or a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_devtools_send(text: *const c_char) {
    if text.is_null() {
        return;
    }
    let text = unsafe { CStr::from_ptr(text) };
    send(text.to_string_lossy().into_owned())
}

/// Free the result with `canvas_native_string_destroy`. Null when nothing is pending.
#[no_mangle]
pub extern "C" fn canvas_native_devtools_poll() -> *mut c_char {
    match poll().and_then(|json| CString::new(json).ok()) {
        Some(json) => json.into_raw(),
        None => std::ptr::null_mut(),
    }
}
