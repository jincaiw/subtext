//! The rmate remote-edit protocol.
//!
//! A remote host runs `rmate FILE`, which connects back over SSH to a local
//! listener and offers the file's text. The protocol is line based over a TCP
//! socket: `open <path>`, then `data <len>` followed by that many bytes; each
//! command is acknowledged with `ok`. When the editor saves, it sends
//! `save <path>` then `data <len>` and waits for `ok` after each.
//!
//! Kept free of GPUI so it can be unit tested with a loopback socket.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};

/// One file offered over rmate, plus a handle to save it back.
#[derive(Debug)]
pub struct RmateFile {
    pub path: String,
    pub text: String,
    pub control: RmateControl,
}

struct SaveRequest {
    content: String,
    reply: Sender<Result<(), String>>,
}

/// A handle that asks the connection thread to write `content` back to the
/// remote host and reports the outcome.
#[derive(Debug, Clone)]
pub struct RmateControl {
    tx: Sender<SaveRequest>,
}

impl RmateControl {
    /// Save `content` to the file the client offered.
    pub fn save(&self, content: &str) -> Result<(), String> {
        let (reply_tx, reply_rx) = channel();
        self.tx
            .send(SaveRequest {
                content: content.to_string(),
                reply: reply_tx,
            })
            .map_err(|_| "the rmate connection is closed".to_string())?;
        reply_rx
            .recv()
            .unwrap_or_else(|_| Err("the rmate connection is closed".to_string()))
    }
}

/// Serve one rmate connection. A `open` + `data` pair is handed to `on_file`;
/// afterwards the thread serves save requests for that file until the client or
/// the editor closes the connection.
pub fn handle_connection(
    stream: &mut TcpStream,
    on_file: &mut dyn FnMut(RmateFile),
) -> std::io::Result<()> {
    let reader_stream = stream.try_clone()?;
    let mut reader = BufReader::new(reader_stream);
    let mut current: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let line = line.trim_end_matches(['\r', '\n']).to_string();
        if line.is_empty() {
            continue;
        }
        if let Some(path) = line.strip_prefix("open ") {
            current = Some(path.to_string());
            stream.write_all(b"ok\n")?;
            stream.flush()?;
        } else if let Some(len) = line.strip_prefix("data ") {
            let len: usize = len.trim().parse().unwrap_or(0);
            let mut buf = vec![0u8; len];
            reader.read_exact(&mut buf)?;
            stream.write_all(b"ok\n")?;
            stream.flush()?;
            let Some(path) = current.take() else {
                continue;
            };
            let text = String::from_utf8_lossy(&buf).into_owned();
            let (save_tx, save_rx) = channel();
            on_file(RmateFile {
                path: path.clone(),
                text,
                control: RmateControl { tx: save_tx },
            });
            serve_saves(stream, &mut reader, &path, save_rx);
            return Ok(());
        } else if line == "close" {
            return Ok(());
        } else {
            stream.write_all(b"ok\n")?;
            stream.flush()?;
        }
    }
}

fn serve_saves(
    stream: &mut TcpStream,
    reader: &mut BufReader<TcpStream>,
    path: &str,
    rx: Receiver<SaveRequest>,
) {
    while let Ok(request) = rx.recv() {
        let result = save_file(stream, reader, path, &request.content);
        let _ = request.reply.send(result);
    }
}

fn save_file(
    stream: &mut TcpStream,
    reader: &mut BufReader<TcpStream>,
    path: &str,
    content: &str,
) -> Result<(), String> {
    let write = |stream: &mut TcpStream, bytes: &[u8]| -> Result<(), String> {
        stream.write_all(bytes).map_err(|e| e.to_string())?;
        stream.flush().map_err(|e| e.to_string())
    };
    write(stream, format!("save {path}\n").as_bytes())?;
    read_ok(reader)?;
    write(stream, format!("data {}\n", content.len()).as_bytes())?;
    write(stream, content.as_bytes())?;
    read_ok(reader)
}

fn read_ok(reader: &mut BufReader<TcpStream>) -> Result<(), String> {
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    if line.trim() == "ok" {
        Ok(())
    } else {
        Err(format!("rmate replied {:?}", line.trim()))
    }
}

/// Listen on `127.0.0.1:port` and hand every file a client offers to `sender`.
pub fn start(port: u16, sender: Sender<RmateFile>) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let tx = sender.clone();
            let _ = handle_connection(&mut stream, &mut |file| {
                let _ = tx.send(file);
            });
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc;
    use std::time::Duration;

    /// A socket pair whose server end runs `server` and whose client end is
    /// returned for the test to drive.
    fn pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
        let addr = listener.local_addr().expect("addr");
        let client = TcpStream::connect(addr).expect("connect");
        let (server, _) = listener.accept().expect("accept");
        (server, client)
    }

    #[test]
    fn a_client_opens_then_sends_data() {
        let (mut server, client) = pair();
        let (tx, rx) = mpsc::channel();
        let handle = std::thread::spawn(move || {
            let _ = handle_connection(&mut server, &mut |file| {
                let _ = tx.send(file);
            });
        });
        let mut writer = client.try_clone().expect("clone");
        let mut reader = BufReader::new(client);
        writer.write_all(b"open /tmp/remote.txt\n").expect("open");
        writer.flush().expect("flush");
        let mut line = String::new();
        reader.read_line(&mut line).expect("ok");
        assert_eq!(line, "ok\n");
        writer.write_all(b"data 5\nhello").expect("data");
        writer.flush().expect("flush");
        line.clear();
        reader.read_line(&mut line).expect("ok");
        assert_eq!(line, "ok\n");
        let file = rx.recv_timeout(Duration::from_secs(2)).expect("file");
        assert_eq!(file.path, "/tmp/remote.txt");
        assert_eq!(file.text, "hello");
        // Dropping the control closes the connection and lets the server exit.
        drop(file);
        drop(reader);
        drop(writer);
        let _ = handle.join();
    }

    #[test]
    fn a_save_round_trips_to_the_client() {
        let (mut server, client) = pair();
        let handle = std::thread::spawn(move || {
            let mut reader = BufReader::new(server.try_clone().expect("clone"));
            parse_save(&mut server, &mut reader)
        });
        let mut writer = client.try_clone().expect("clone");
        let mut reader = BufReader::new(client);
        let mut line = String::new();
        reader.read_line(&mut line).expect("save");
        assert_eq!(line, "save /tmp/remote.txt\n");
        writer.write_all(b"ok\n").expect("ok");
        writer.flush().expect("flush");
        line.clear();
        reader.read_line(&mut line).expect("data");
        assert_eq!(line, "data 2\n");
        let mut body = [0u8; 2];
        std::io::Read::read_exact(&mut reader, &mut body).expect("body");
        assert_eq!(&body, b"hi");
        writer.write_all(b"ok\n").expect("ok");
        writer.flush().expect("flush");
        assert_eq!(handle.join().expect("join"), Ok(()));
    }

    fn parse_save(stream: &mut TcpStream, reader: &mut BufReader<TcpStream>) -> Result<(), String> {
        save_file(stream, reader, "/tmp/remote.txt", "hi")
    }
}
