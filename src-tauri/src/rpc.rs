//! Local RPC between the tray process and the short-lived UI process.
//!
//! The tray process never loads a web view. The dashboard and settings run in a second
//! process of the same binary (`--ui`) that exits when its window closes, so all WebKit
//! memory goes back to the OS. The UI process asks the tray process for data over a local
//! channel, framed as newline-delimited JSON.
//!
//! On macOS and Linux the channel is a Unix socket in the temp directory (mode 0600); Linux
//! includes the user's UID in its socket filename to avoid collisions in shared `/tmp`. Windows
//! has no Unix socket for this, so the tray listens on 127.0.0.1 on a random port and
//! writes the port and a random 256-bit token to an endpoint file in the per-user temp folder.
//! Every connection must send that token as its first line or it is closed. Other users cannot
//! read the file; programs running as the same user can, as they can already reach the socket.

use crate::platform::proc;
use serde_json::{json, Value};
use std::{io, path::PathBuf, time::Duration};
use tauri::AppHandle;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    time::timeout,
};

#[cfg(windows)]
use std::net::TcpStream as BlockingStream;
#[cfg(unix)]
use std::os::unix::net::UnixStream as BlockingStream;
#[cfg(windows)]
use tokio::net::{TcpListener as Listener, TcpStream as Stream};
#[cfg(unix)]
use tokio::net::{UnixListener as Listener, UnixStream as Stream};

/// Largest request we accept. Settings used to be the biggest payload; now a scratchpad note
/// (up to 1 MB), an export (8 MiB) or a pasted plugin (64 KiB, before JSON escaping) can be
/// larger, so the transport must not reject payloads the commands themselves accept (Astra
/// F38/F27). 16 MiB leaves room for JSON escaping on top of the 8 MiB export ceiling.
const MAX_REQUEST: u64 = 16 * 1024 * 1024;

/// Version of the frame shape. Bump it when a request changes, so an older tray refuses clearly.
const PROTOCOL: u64 = 1;
const VERSION_MISMATCH: &str = "Top Frame needs a restart to finish the update; restart Top Frame";

/// Whether a frame carries this build's protocol version.
fn current_protocol(req: &Value) -> bool {
    req["v"].as_u64() == Some(PROTOCOL)
}

#[cfg(all(unix, not(target_os = "linux")))]
const DEFAULT_NAME: &str = "topframe.sock";
#[cfg(windows)]
const DEFAULT_NAME: &str = "topframe-rpc.json";

/// The socket path on unix, the endpoint file on Windows. `TOPFRAME_SOCK` overrides it, and the
/// dashboard process gets it that way from the tray.
fn default_socket_path() -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        // Linux's default temp directory is commonly the shared /tmp. Include the real UID so
        // separate desktop users never contend for one socket or mistake it for another tray.
        std::env::temp_dir().join(format!("topframe-{}.sock", proc::current_uid()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::env::temp_dir().join(DEFAULT_NAME)
    }
}

pub fn socket_path() -> PathBuf {
    std::env::var_os("TOPFRAME_SOCK").map(PathBuf::from).unwrap_or_else(default_socket_path)
}

#[cfg(unix)]
async fn listen() -> io::Result<(Listener, Option<String>)> {
    Ok((listen_at(&socket_path())?, None))
}

/// Binds the socket. A path that still accepts connections belongs to a running tray, even a busy
/// one that is too slow to answer a ping, so it is never removed.
#[cfg(unix)]
fn listen_at(path: &std::path::Path) -> io::Result<Listener> {
    if BlockingStream::connect(path).is_ok() {
        return Err(io::Error::new(io::ErrorKind::AddrInUse, "another Top Frame is serving this socket"));
    }
    let _ = std::fs::remove_file(path);
    // Owner-only from the moment it exists, not only after `set_mode`.
    // SAFETY: umask is process-wide; restored right after the bind.
    // 0o077, not 0o177: the mask is process-wide, so a folder another thread creates meanwhile
    // must keep its owner execute bit (0o177 made it 0600, unusable).
    let old = unsafe { libc::umask(0o077) };
    let listener = Listener::bind(path);
    unsafe { libc::umask(old) };
    let listener = listener?;
    let _ = proc::set_mode(path, 0o600);
    Ok(listener)
}

#[cfg(windows)]
async fn listen() -> io::Result<(Listener, Option<String>)> {
    let listener = Listener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let mut bytes = [0u8; 32];
    proc::random_bytes(&mut bytes)?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let path = socket_path();
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, json!({ "port": port, "token": token }).to_string())?;
    replace_endpoint_file(&temp, &path)?;
    Ok((listener, Some(token)))
}

/// Replace a stale endpoint. Windows uses an atomic MoveFileEx replacement because
/// std::fs::rename does not replace an existing file there.
#[cfg(windows)]
fn replace_endpoint_file(temp: &std::path::Path, path: &std::path::Path) -> io::Result<()> {
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    let temp: Vec<u16> = temp.as_os_str().encode_wide().chain(once(0)).collect();
    let path: Vec<u16> = path.as_os_str().encode_wide().chain(once(0)).collect();
    // SAFETY: both buffers are UTF-16 strings terminated with a NUL and remain alive
    // for the duration of the move.
    let ok = unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileExW(temp.as_ptr(), path.as_ptr(), MOVEFILE_REPLACE_EXISTING) };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(all(not(windows), test))]
fn replace_endpoint_file(temp: &std::path::Path, path: &std::path::Path) -> io::Result<()> {
    let _ = std::fs::remove_file(path);
    std::fs::rename(temp, path)
}

#[cfg(unix)]
fn dial_blocking() -> io::Result<(BlockingStream, Option<String>)> {
    Ok((BlockingStream::connect(socket_path())?, None))
}

#[cfg(unix)]
async fn dial() -> io::Result<(Stream, Option<String>)> {
    Ok((Stream::connect(socket_path()).await?, None))
}

/// Where the tray process listens on Windows, from the endpoint file.
#[cfg(windows)]
fn read_endpoint() -> io::Result<(u16, String)> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(socket_path())?).map_err(io::Error::other)?;
    let port = v["port"].as_u64().and_then(|p| u16::try_from(p).ok()).ok_or_else(|| io::Error::other("bad endpoint file"))?;
    Ok((port, v["token"].as_str().unwrap_or_default().to_string()))
}

#[cfg(windows)]
fn dial_blocking() -> io::Result<(BlockingStream, Option<String>)> {
    let (port, token) = read_endpoint()?;
    Ok((BlockingStream::connect(("127.0.0.1", port))?, Some(token)))
}

#[cfg(windows)]
async fn dial() -> io::Result<(Stream, Option<String>)> {
    let (port, token) = read_endpoint()?;
    Ok((Stream::connect(("127.0.0.1", port)).await?, Some(token)))
}

/// Constant-time comparison, so the token check does not leak how much of it matched.
pub fn same_token(offered: &str, expected: &str) -> bool {
    offered.len() == expected.len() && offered.bytes().zip(expected.bytes()).fold(0, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// True when another tray process already answers on the socket (single-instance guard).
pub fn another_instance_running() -> bool {
    use std::io::{BufRead, BufReader, Write};
    let Ok((mut s, token)) = dial_blocking() else { return false };
    // Generous: a tray busy with a refresh must still count as running.
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
    let mut buf = String::new();
    if let Some(token) = token {
        if s.write_all(format!("{token}\n").as_bytes()).is_err() {
            return false;
        }
    }
    s.write_all(format!("{{\"v\":{PROTOCOL},\"cmd\":\"ping\"}}\n").as_bytes()).is_ok()
        && BufReader::new(s).read_line(&mut buf).is_ok()
        && buf.contains("pong")
}

/// Has the server look at once whether its socket is still there.
static LOOK: tokio::sync::Notify = tokio::sync::Notify::const_new();
/// How often it looks by itself.
const LOOK_EVERY: Duration = Duration::from_secs(300);

/// For whoever is about to connect: opens the socket again if it was removed. It lies in the temp folder,
/// which Windows and clean-up apps empty of old files, and without it nothing reaches this process.
pub fn check_socket() {
    if !socket_path().exists() {
        LOOK.notify_one();
    }
}

/// Starts the server. Requests are answered by `crate::app::dispatch`.
pub fn serve(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let path = socket_path();
        let (mut listener, mut token) = match listen().await {
            Ok(v) => v,
            Err(e) => return eprintln!("topframe: cannot open {}: {e}", path.display()),
        };
        loop {
            let accepted = tokio::select! {
                accepted = listener.accept() => accepted,
                _ = async { tokio::select! { _ = LOOK.notified() => (), _ = tokio::time::sleep(LOOK_EVERY) => () } } => {
                    if !path.exists() {
                        match listen().await {
                            Ok(again) => (listener, token) = again,
                            Err(e) => eprintln!("topframe: cannot open {} again: {e}", path.display()),
                        }
                    }
                    continue;
                }
            };
            let Ok((stream, _)) = accepted else {
                // Out of file descriptors: back off instead of spinning a worker.
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            };
            let app = app.clone();
            let token = token.clone();
            tauri::async_runtime::spawn(async move {
                let _ = handle(app, stream, token).await;
            });
        }
    });
}

async fn handle(app: AppHandle, stream: Stream, token: Option<String>) -> io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read);
    if let Some(expected) = token {
        let mut first = String::new();
        timeout(Duration::from_secs(5), (&mut read).take(256).read_line(&mut first))
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
        if !same_token(first.trim_end(), &expected) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "missing or wrong token"));
        }
    }
    let mut line = String::new();
    loop {
        line.clear();
        let n = timeout(Duration::from_secs(90), (&mut read).take(MAX_REQUEST).read_line(&mut line))
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
        if n == 0 {
            return Ok(());
        }
        // A request over the limit cannot be read to its end: answer with the reason, then hang up.
        let oversized = !line.ends_with('\n') && n as u64 >= MAX_REQUEST;
        if !line.ends_with('\n') && !oversized {
            return Err(io::Error::other("request ended mid-frame"));
        }
        let reply = if oversized {
            // Read the rest of the frame first, or closing with unread data resets the reply away.
            let mut rest = Vec::new();
            let _ = timeout(Duration::from_secs(5), (&mut read).take(MAX_REQUEST).read_until(b'\n', &mut rest)).await;
            json!({ "err": "request is larger than the 16 MiB limit; send a smaller payload" })
        } else {
            match serde_json::from_str::<Value>(&line) {
                Ok(req) if !current_protocol(&req) => json!({ "err": VERSION_MISMATCH }),
                Ok(req) => match crate::app::dispatch(&app, req["cmd"].as_str().unwrap_or(""), req["args"].clone()).await {
                    Ok(v) => json!({ "ok": v }),
                    Err(e) => json!({ "err": e }),
                },
                Err(_) => json!({ "err": "malformed request" }),
            }
        };
        timeout(Duration::from_secs(5), write.write_all(format!("{reply}\n").as_bytes()))
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
        if oversized {
            return Ok(());
        }
    }
}

fn parse_reply(line: &str) -> Result<Value, String> {
    if line.trim().is_empty() {
        return Err("Top Frame closed the connection without a reply".into());
    }
    let reply: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    match (reply.get("err"), reply.get("ok")) {
        (Some(e), _) => Err(e.as_str().unwrap_or("error").to_string()),
        (None, Some(ok)) => Ok(ok.clone()),
        (None, None) => Err("unexpected reply from Top Frame".into()),
    }
}

/// "Not running" only when nothing listens at the endpoint; any other failure keeps its cause.
fn dial_failure(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => "Top Frame is not running".into(),
        _ => e.to_string(),
    }
}

/// Blocking client for the command line (`topframe toggle`, ...). No async runtime needed.
pub fn call_blocking(cmd: &str, args: Value) -> Result<Value, String> {
    use std::io::{BufRead, BufReader, Write};
    let (mut s, token) = dial_blocking().map_err(dial_failure)?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(180)));
    if let Some(token) = token {
        writeln!(s, "{token}").map_err(|e| e.to_string())?;
    }
    writeln!(s, "{}", json!({ "v": PROTOCOL, "cmd": cmd, "args": args })).map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(|e| e.to_string())?;
    parse_reply(&line)
}

type Wire = BufReader<Stream>;
static FAST: tokio::sync::Mutex<Option<Wire>> = tokio::sync::Mutex::const_new(None);

async fn open() -> io::Result<Wire> {
    let (stream, token) = timeout(Duration::from_secs(3), dial()).await.map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
    let mut wire = BufReader::new(stream);
    if let Some(token) = token {
        wire.get_mut().write_all(format!("{token}\n").as_bytes()).await?;
    }
    Ok(wire)
}

async fn exchange(stream: &mut Wire, req: &Value, seconds: u64) -> io::Result<String> {
    stream.get_mut().write_all(format!("{req}\n").as_bytes()).await?;
    let mut line = String::new();
    timeout(Duration::from_secs(seconds), stream.read_line(&mut line)).await.map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
    if line.is_empty() {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }
    Ok(line)
}

/// Reuse one connection for frequent read-only requests. Mutations use their own connection,
/// never get retried, and do not block dashboard refreshes behind a system dialog.
pub async fn call(cmd: &str, args: Value) -> Result<Value, String> {
    let io_err = |e: io::Error| format!("cannot reach the Top Frame menu bar process: {e}");
    let req = json!({ "v": PROTOCOL, "cmd": cmd, "args": args });
    if matches!(cmd, "dash" | "settings_get" | "bootstrap") {
        let mut fast = FAST.lock().await;
        // Hold the connection locally during the round trip so cancellation cannot leave an
        // unread response for another request.
        let mut stream = match fast.take() {
            Some(stream) => stream,
            None => open().await.map_err(io_err)?,
        };
        let line = match exchange(&mut stream, &req, 3).await {
            Ok(line) => line,
            Err(_) => {
                stream = open().await.map_err(io_err)?;
                exchange(&mut stream, &req, 3).await.map_err(io_err)?
            }
        };
        *fast = Some(stream);
        return parse_reply(&line);
    }
    let mut stream = open().await.map_err(io_err)?;
    let line = exchange(&mut stream, &req, 180).await.map_err(io_err)?;
    parse_reply(&line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[tokio::test]
    async fn request_roundtrip_over_a_socket() {
        use tokio::net::UnixListener;
        let path = std::env::temp_dir().join(format!("topframe-test-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        tokio::spawn(async move {
            let (s, _) = listener.accept().await.unwrap();
            let (r, mut w) = s.into_split();
            let mut line = String::new();
            BufReader::new(r).read_line(&mut line).await.unwrap();
            let req: Value = serde_json::from_str(&line).unwrap();
            w.write_all(format!("{}\n", json!({ "ok": req["args"] })).as_bytes()).await.unwrap();
        });
        std::env::set_var("TOPFRAME_SOCK", &path);
        let out = call("echo", json!({ "n": 7 })).await.unwrap();
        assert_eq!(out["n"], 7);
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn request_roundtrip_over_loopback_with_token() {
        let path = std::env::temp_dir().join(format!("topframe-rpc-test-{}.json", std::process::id()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = "ab".repeat(32);
        std::fs::write(&path, json!({ "port": port, "token": token }).to_string()).unwrap();
        std::env::set_var("TOPFRAME_SOCK", &path);
        let expected = token.clone();
        tokio::spawn(async move {
            let (s, _) = listener.accept().await.unwrap();
            let (r, mut w) = s.into_split();
            let mut r = BufReader::new(r);
            let mut first = String::new();
            r.read_line(&mut first).await.unwrap();
            assert_eq!(first.trim_end(), expected);
            let mut line = String::new();
            r.read_line(&mut line).await.unwrap();
            let req: Value = serde_json::from_str(&line).unwrap();
            w.write_all(format!("{}\n", json!({ "ok": req["args"] })).as_bytes()).await.unwrap();
        });
        let out = call("echo", json!({ "n": 7 })).await.unwrap();
        assert_eq!(out["n"], 7);
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn default_socket_path_is_scoped_to_the_current_uid() {
        let expected = format!("topframe-{}.sock", proc::current_uid());
        assert_eq!(default_socket_path().file_name().and_then(|s| s.to_str()), Some(expected.as_str()));
    }

    #[test]
    fn frames_must_carry_this_protocol_version() {
        assert!(current_protocol(&json!({ "v": PROTOCOL, "cmd": "ping" })));
        assert!(!current_protocol(&json!({ "cmd": "dash" })), "an unversioned frame is refused");
        assert!(!current_protocol(&json!({ "v": PROTOCOL + 1, "cmd": "dash" })));
    }

    #[test]
    fn token_check_is_exact() {
        assert!(same_token("abc", "abc"));
        assert!(!same_token("abc", "abd"));
        assert!(!same_token("ab", "abc"));
    }

    #[test]
    fn endpoint_file_replaces_a_stale_destination() {
        let root = std::env::temp_dir().join(format!("topframe-endpoint-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let temp = root.join("rpc.tmp");
        let path = root.join("rpc.json");
        std::fs::write(&temp, "new").unwrap();
        std::fs::write(&path, "old").unwrap();
        replace_endpoint_file(&temp, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert!(!temp.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn replies_need_an_ok_or_err_key() {
        assert_eq!(parse_reply(r#"{"ok":null}"#), Ok(Value::Null));
        assert_eq!(parse_reply(r#"{"err":"nope"}"#), Err("nope".to_string()));
        assert_eq!(parse_reply("{}"), Err("unexpected reply from Top Frame".to_string()));
        assert_eq!(parse_reply(r#"{"result":1}"#), Err("unexpected reply from Top Frame".to_string()));
        assert!(parse_reply("").unwrap_err().contains("closed the connection without a reply"));
    }

    #[test]
    fn only_a_missing_or_refused_endpoint_means_not_running() {
        assert_eq!(dial_failure(io::Error::from(io::ErrorKind::NotFound)), "Top Frame is not running");
        assert_eq!(dial_failure(io::Error::from(io::ErrorKind::ConnectionRefused)), "Top Frame is not running");
        assert!(dial_failure(io::Error::from(io::ErrorKind::PermissionDenied)).contains("permission denied"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn live_socket_is_never_unlinked() {
        let dir = std::env::temp_dir().join(format!(
            "tfr{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.sock");
        // A tray that is alive but not accepting yet still owns its socket.
        let live = std::os::unix::net::UnixListener::bind(&path).unwrap();
        assert_eq!(listen_at(&path).err().map(|e| e.kind()), Some(io::ErrorKind::AddrInUse));
        assert!(path.exists());
        // Left behind by a process that died: removed and bound again.
        drop(live);
        listen_at(&path).expect("stale socket is replaced");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
