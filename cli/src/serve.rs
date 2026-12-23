//! A small web server for the demo folder, for local use only.

use std::error::Error;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

const FOLDER: &str = "docs/demo";

pub fn run(port: u16, open: bool) -> Result<(), Box<dyn Error>> {
    if !Path::new(FOLDER).join("index.html").exists() {
        return Err(format!("{FOLDER} is missing. Run this from the repository folder.").into());
    }
    // From here on the port accepts connections, so the address can be shown.
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let address = format!("http://{}/", listener.local_addr()?);
    println!("Open {address} (stop with Ctrl+C)");
    std::io::stdout().flush()?;
    if open {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        // Without a desktop there is nothing to open. The address is printed above.
        let _ = Command::new(opener).arg(&address).spawn();
    }
    for stream in listener.incoming().flatten() {
        thread::spawn(move || answer(stream));
    }
    Ok(())
}

fn answer(mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let request = lines.next().transpose()?.unwrap_or_default();
    // The rest of the request is read too: closing with unread data can reset the connection.
    for line in lines {
        if line?.is_empty() {
            break;
        }
    }
    let content = file(&request).and_then(|path| Some((kind(&path), fs::read(path).ok()?)));
    let (status, kind, body) = match content {
        Some((kind, body)) => ("200 OK", kind, body),
        None => ("404 Not Found", "text/plain", b"not found".to_vec()),
    };
    let length = body.len();
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n")?;
    stream.write_all(b"Cache-Control: no-store\r\nConnection: close\r\n\r\n")?;
    stream.write_all(&body)
}

/// The requested file, or `None` if the path could leave the folder.
fn file(request: &str) -> Option<PathBuf> {
    let path = request.strip_prefix("GET /")?.split([' ', '?']).next()?;
    let path = Path::new(if path.is_empty() { "index.html" } else { path });
    let inside = path.components().all(|part| matches!(part, Component::Normal(_)));
    inside.then(|| Path::new(FOLDER).join(path))
}

fn kind(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css",
        Some("js") => "text/javascript",
        Some("json") => "application/json",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_in_the_folder_are_served() {
        assert_eq!(file("GET / HTTP/1.1"), Some("docs/demo/index.html".into()));
        assert_eq!(file("GET /results/recall.json?x HTTP/1.1"), Some("docs/demo/results/recall.json".into()));
        for bad in [
            "GET /../Cargo.toml HTTP/1.1",
            "GET //etc/passwd HTTP/1.1",
            "GET /a/../../b HTTP/1.1",
            "POST / HTTP/1.1",
            "",
        ] {
            assert_eq!(file(bad), None, "{bad}");
        }
    }
}
