//! The rmate remote-edit protocol.
//!
//! A remote host runs `rmate FILE`, which connects back over SSH to a local
//! listener and offers the file's text. The protocol is line based over a TCP
//! socket: `open <path>`, then `data <len>` followed by that many bytes; each
//! command is acknowledged with `ok`.
//!
//! This module is the transport and parser only; the workspace decides what to
//! do with an [`RmateFile`]. Kept free of GPUI so it can be unit tested with a
//! loopback socket.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::Sender;

/// One file offered over rmate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RmateFile {
    pub path: String,
    pub text: String,
}

/// Serve one rmate connection until the client closes it or sends a whole
/// file. Each completed `open` + `data` pair is handed to `on_file`.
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
            break;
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
            if let Some(path) = current.take() {
                on_file(RmateFile {
                    path,
                    text: String::from_utf8_lossy(&buf).into_owned(),
                });
            }
        } else if line == "close" {
            break;
        } else {
            stream.write_all(b"ok\n")?;
            stream.flush()?;
        }
    }
    Ok(())
}

/// Listen on `127.0.0.1:port` and hand every file a client offers to `sender`.
/// A background thread runs for the life of the process.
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

    #[test]
    fn a_client_opens_then_sends_data() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
        let addr = listener.local_addr().expect("addr");
        let (tx, rx) = mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = handle_connection(&mut stream, &mut |file| {
                let _ = tx.send(file);
            });
        });

        let mut client = TcpStream::connect(addr).expect("connect");
        let mut reader = BufReader::new(client.try_clone().expect("clone"));

        client.write_all(b"open /tmp/remote.txt\n").expect("open");
        client.flush().expect("flush");
        let mut line = String::new();
        reader.read_line(&mut line).expect("ok");
        assert_eq!(line, "ok\n");

        client.write_all(b"data 5\nhello").expect("data");
        client.flush().expect("flush");
        line.clear();
        reader.read_line(&mut line).expect("ok");
        assert_eq!(line, "ok\n");

        let file = rx.recv_timeout(Duration::from_secs(2)).expect("file");
        assert_eq!(file.path, "/tmp/remote.txt");
        assert_eq!(file.text, "hello");

        // Close both handles so the server's next read sees EOF and returns.
        drop(reader);
        drop(client);
        let _ = server.join();
    }
}
