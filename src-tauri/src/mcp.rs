use crate::rpc;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, BufRead, Read, Write},
    path::Path,
};

const TOOLS: &[(&str, &str)] = &[
    ("system_snapshot", "Read the latest CPU, memory, disk, network, battery and Wi-Fi snapshot."),
    ("thermal_state", "Read thermal pressure, temperature sensors and fan speeds."),
    ("battery_history", "Read battery health, cycle estimates and locally recorded history."),
    ("network_summary", "Read configured targets, DNS, VPN, captive portal and network uptime."),
    ("agent_sessions", "Read active and recently observed local coding agents."),
    ("keep_awake_status", "Read whether keep-awake is on, when a timed session ends, and what started it."),
];
const WRITES: &[(&str, &str, &str, &str)] = &[
    ("set_keep_awake", "Start or end a keep-awake session after approval, optionally for a number of minutes.", "on", "boolean"),
    ("set_mode", "Change the Top Frame mode after approval.", "name", "string"),
    ("set_powerbank", "Toggle power bank mode after approval.", "on", "boolean"),
    ("start_timer", "Start a timer in seconds after approval.", "secs", "integer"),
];

#[derive(Serialize)]
pub struct Audit {
    pub ts: u64,
    pub tool: String,
    pub success: bool,
}

pub fn issue_token(path: &Path) -> io::Result<String> {
    let mut bytes = [0u8; 32];
    crate::platform::proc::random_bytes(&mut bytes)?;
    let token: String = bytes.iter().map(|n| format!("{n:02x}")).collect();
    crate::history::replace_file(&path.with_extension("new"), path, token.as_bytes())?;
    Ok(token)
}

pub fn authorized(path: &Path, offered: Option<&str>) -> bool {
    let Some(offered) = offered.filter(|s| s.len() == 64) else { return false };
    let Ok(meta) = fs::symlink_metadata(path) else { return false };
    if !meta.is_file() || meta.len() != 64 || crate::platform::proc::mode_bits(&meta) & 0o077 != 0 {
        return false;
    }
    fs::read(path).is_ok_and(|secret| secret.iter().zip(offered.bytes()).fold(0, |acc, (a, b)| acc | (*a ^ b)) == 0)
}

/// The optional `minutes` of `set_keep_awake`: absent or null means no limit, as before.
pub fn keep_awake_minutes(args: &Value) -> Result<Option<u64>, String> {
    match &args["minutes"] {
        Value::Null => Ok(None),
        v => v.as_u64().filter(|m| (1..=1440).contains(m)).map(Some).ok_or_else(|| "minutes must be an integer from 1 to 1440".into()),
    }
}

/// The sentence the approval dialog shows. Only static tool names and prevalidated values reach it.
fn approval_text(name: &str, args: &Value) -> Result<String, String> {
    let detail = match name {
        "set_keep_awake" => {
            let on = args["on"].as_bool().ok_or("on must be a boolean")?;
            match keep_awake_minutes(args)? {
                Some(m) if on => format!("Keep awake: true for {m} minutes"),
                _ => format!("Keep awake: {on}"),
            }
        }
        "set_powerbank" => format!("Power bank: {}", args["on"].as_bool().ok_or("on must be a boolean")?),
        "set_mode" => {
            let mode = args["name"].as_str().filter(|s| *s == "off" || crate::modes::Mode::parse(s).is_some()).ok_or("invalid mode")?;
            format!("Mode: {mode}")
        }
        "start_timer" => {
            let secs = args["secs"].as_u64().filter(|s| (1..=86_400).contains(s)).ok_or("invalid timer length")?;
            format!("Timer: {secs} seconds")
        }
        _ => return Err("unknown MCP action".into()),
    };
    Ok(format!("Approve Top Frame MCP request? {detail}"))
}

pub fn approve(name: &str, args: &Value) -> Result<(), String> {
    let text = approval_text(name, args)?;
    match dialog(&text)? {
        true => Ok(()),
        false => Err("MCP request was declined or timed out".into()),
    }
}

/// Whether an executable is on PATH (Linux helper detection).
#[cfg(target_os = "linux")]
fn on_path(bin: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(bin).is_file()))
}

/// Shows the native confirmation and reports whether the person allowed it. Each dialog gives up
/// after about 40 seconds, which counts as a refusal.
#[cfg(target_os = "macos")]
fn dialog(text: &str) -> Result<bool, String> {
    let script = format!(
        "with timeout of 45 seconds\ndisplay dialog \"{text}\" with title \"Top Frame\" buttons {{\"Cancel\", \"Allow\"}} default button \"Cancel\" cancel button \"Cancel\" giving up after 40\nend timeout"
    );
    Ok(crate::tools::run_timeout("/usr/bin/osascript", &["-e", &script], 46).is_some_and(|s| s.contains("button returned:Allow")))
}

#[cfg(windows)]
fn dialog(text: &str) -> Result<bool, String> {
    let script = format!("Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.MessageBox]::Show('{text}', 'Top Frame', 'OKCancel', 'Question', 'Button2')");
    Ok(crate::tools::run_timeout("powershell", &["-NoProfile", "-Command", &script], 46).is_some_and(|s| s.trim() == "OK"))
}

#[cfg(target_os = "linux")]
fn dialog(text: &str) -> Result<bool, String> {
    if on_path("zenity") {
        let (text, timeout) = (format!("--text={text}"), "--timeout=40");
        return Ok(crate::tools::run_ok(
            "zenity",
            &["--question", "--title=Top Frame", "--ok-label=Allow", "--cancel-label=Cancel", timeout, &text],
            46,
        )
        .is_some());
    }
    if on_path("kdialog") {
        return Ok(crate::tools::run_ok("kdialog", &["--title", "Top Frame", "--yesno", text], 46).is_some());
    }
    Err("MCP approvals on Linux need the zenity or kdialog dialog helper installed".into())
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn dialog(_text: &str) -> Result<bool, String> {
    Err("interactive MCP approvals are not available on this platform".into())
}

fn reply(req: Value, token: Option<&str>, call: impl FnOnce(&str, Value) -> Result<Value, String>) -> Option<Value> {
    let id = req.get("id").cloned();
    let error = |id: Value, code: i32, message: &str| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}});
    if req["jsonrpc"] != "2.0" || !req["method"].is_string() {
        return Some(error(id.unwrap_or(Value::Null), -32600, "Invalid request"));
    }
    let id = id?;
    let params = &req["params"];
    let value = match req["method"].as_str()? {
        "initialize" => {
            let version = params["protocolVersion"]
                .as_str()
                .filter(|v| matches!(*v, "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25"))
                .unwrap_or("2025-11-25");
            json!({
                "protocolVersion":version, "capabilities":{"tools":{}},
                "serverInfo":{"name":"topframe","version":env!("CARGO_PKG_VERSION")}
            })
        }
        "ping" => json!({}),
        "tools/list" => {
            let mut list: Vec<_> = TOOLS
                .iter()
                .map(|(name, description)| {
                    json!({
                        "name": name, "description": description, "inputSchema": {"type":"object", "additionalProperties":false},
                        "annotations": {"readOnlyHint":true}
                    })
                })
                .collect();
            if token.is_some() {
                list.extend(WRITES.iter().map(|(name, desc, key, kind)| {
                    let mut props = json!({*key: {"type": kind}});
                    if *name == "set_keep_awake" {
                        props["minutes"] = json!({"type":"integer", "minimum":1, "maximum":1440});
                    }
                    // Changes local settings, reversibly, and reaches no network.
                    json!({
                        "name": name, "description": desc,
                        "inputSchema": {"type":"object", "properties":props, "required":[key], "additionalProperties":false},
                        "annotations": {"readOnlyHint":false, "destructiveHint":false, "openWorldHint":false}
                    })
                }));
            }
            json!({"tools":list})
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let read = TOOLS.iter().any(|(tool, _)| *tool == name);
            let write = token.is_some() && WRITES.iter().any(|(tool, ..)| *tool == name);
            if !read && !write {
                let message = if WRITES.iter().any(|(tool, ..)| *tool == name) {
                    "Top Frame is not running or this client has no valid token; start Top Frame and reconnect"
                } else {
                    "Unknown or disabled tool"
                };
                return Some(error(id, -32602, message));
            }
            match call(name, json!({"input": params["arguments"], "token": write.then_some(token).flatten()})) {
                Ok(v) => json!({"content":[{"type":"text","text":v.to_string()}], "structuredContent":v}),
                Err(e) => json!({"content":[{"type":"text","text":e}], "isError":true}),
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":value}))
}

/// The write token from the environment, if Top Frame still accepts it. Checked on every request,
/// since Top Frame may start after this client did.
fn live_token(env_token: Option<&str>) -> Option<String> {
    env_token.filter(|t| rpc::call_blocking("mcp_validate", json!({"token":t})).is_ok_and(|v| v == true)).map(str::to_owned)
}

fn serve(mut input: impl BufRead, mut output: impl Write, env_token: Option<&str>) -> io::Result<()> {
    loop {
        let mut line = String::new();
        let n = input.by_ref().take(64 << 10).read_line(&mut line)?;
        if n == 0 {
            return Ok(());
        }
        if !line.ends_with('\n') {
            return Err(io::Error::other("MCP request is too large or lacks a newline"));
        }
        let resp = match serde_json::from_str(&line) {
            Ok(req) => {
                let token = live_token(env_token);
                reply(req, token.as_deref(), |name, args| rpc::call_blocking("mcp_call", json!({"name":name, "args":args})))
            }
            Err(_) => Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})),
        };
        if let Some(resp) = resp {
            writeln!(output, "{resp}")?;
            output.flush()?;
        }
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    let env_token = std::env::var("TOPFRAME_MCP_TOKEN").ok();
    match args {
        [] => serve(io::stdin().lock(), io::stdout().lock(), env_token.as_deref()).map_err(|e| e.to_string()),
        [a] if a == "token" => {
            let v = rpc::call_blocking("mcp_token", Value::Null)?;
            println!("{}", v.as_str().ok_or("could not generate MCP token")?);
            Ok(())
        }
        [flag, path] if flag == "--socket" => serve_socket(Path::new(path), env_token.as_deref()).map_err(|e| e.to_string()),
        _ => Err("use: topframe mcp [token | --socket PATH]".into()),
    }
}

/// Without Unix sockets: loopback TCP on a random port, with a 256-bit token in the endpoint file
/// at `path` (the same scheme as the tray's RPC). The per-user folder keeps other users out.
#[cfg(not(unix))]
fn serve_socket(path: &Path, env_token: Option<&str>) -> io::Result<()> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let mut bytes = [0u8; 32];
    crate::platform::proc::random_bytes(&mut bytes)?;
    let token: String = bytes.iter().map(|n| format!("{n:02x}")).collect();
    let endpoint = json!({"port": listener.local_addr()?.port(), "token": token}).to_string();
    crate::history::replace_file(&path.with_extension("new"), path, endpoint.as_bytes())?;
    serve_tcp(listener, &token, env_token)
}

/// Serves each connection whose first line is `token`. Any other connection is closed unanswered.
#[cfg(any(not(unix), test))]
fn serve_tcp(listener: std::net::TcpListener, token: &str, env_token: Option<&str>) -> io::Result<()> {
    use std::{io::BufReader, time::Duration};
    for conn in listener.incoming() {
        let conn = match conn {
            Ok(conn) => conn,
            Err(e) => {
                eprintln!("topframe mcp: accept failed: {e}");
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
        };
        let mut input = BufReader::new(conn.try_clone()?);
        let mut first = String::new();
        let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
        let admitted = input.by_ref().take(256).read_line(&mut first).is_ok() && rpc::same_token(first.trim_end(), token);
        let _ = conn.set_read_timeout(None);
        if admitted {
            if let Err(e) = serve(input, &conn, env_token) {
                eprintln!("topframe mcp: {e}");
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
fn serve_socket(path: &Path, env_token: Option<&str>) -> io::Result<()> {
    use std::io::BufReader;
    let parent = path.parent().ok_or_else(|| io::Error::other("socket path needs a private parent directory"))?;
    let dir = fs::metadata(parent)?;
    if !dir.is_dir() || crate::platform::proc::mode_bits(&dir) & 0o077 != 0 || !crate::platform::proc::owned_by_me(&dir) {
        return Err(io::Error::other("socket parent must be a directory owned by this user with mode 0700"));
    }
    let listener = bind_private(path)?;
    for conn in listener.incoming() {
        let conn = match conn {
            Ok(conn) => conn,
            Err(e) => {
                // Transient (for example out of file descriptors): keep serving, as the tray's socket does.
                eprintln!("topframe mcp: accept failed: {e}");
                std::thread::sleep(std::time::Duration::from_millis(50));
                continue;
            }
        };
        if let Err(e) = serve(BufReader::new(&conn), &conn, env_token) {
            eprintln!("topframe mcp: {e}");
        }
    }
    Ok(())
}

/// Binds the private socket, replacing a socket file that a dead process left behind. A socket
/// that still accepts connections belongs to a running server and is never removed.
#[cfg(unix)]
fn bind_private(path: &Path) -> io::Result<std::os::unix::net::UnixListener> {
    use std::os::unix::{
        fs::FileTypeExt,
        net::{UnixListener, UnixStream},
    };
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket()) {
        match UnixStream::connect(path) {
            Ok(_) => return Err(io::Error::new(io::ErrorKind::AddrInUse, format!("{} is already served", path.display()))),
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => fs::remove_file(path)?,
            Err(e) => return Err(e),
        }
    }
    // Owner-only from the moment it exists. SAFETY: umask is process-wide; restored right after the bind.
    // 0o077, not 0o177: the mask is process-wide, so a folder another thread creates meanwhile
    // must keep its owner execute bit (0o177 made it 0600, unusable).
    let old = unsafe { libc::umask(0o077) };
    let listener = UnixListener::bind(path);
    unsafe { libc::umask(old) };
    let listener = listener?;
    crate::platform::proc::set_mode(path, 0o600)?;
    Ok(listener)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_token_rotates_and_requires_private_permissions() {
        let dir = std::env::temp_dir().join(format!("topframe-mcp-token-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let path = dir.join("token");
        // A previous interrupted rotation may leave the old fixed staging filename behind.
        fs::write(path.with_extension("new"), b"stale staging file").unwrap();
        let first = issue_token(&path).unwrap();
        assert_eq!(fs::read(path.with_extension("new")).unwrap(), b"stale staging file");
        assert!(authorized(&path, Some(&first)));
        let second = issue_token(&path).unwrap();
        assert!(!authorized(&path, Some(&first)));
        assert!(authorized(&path, Some(&second)));
        // Mode bits do not exist on Windows; there the per-user folder is the protection.
        #[cfg(unix)]
        {
            crate::platform::proc::set_mode(&path, 0o644).unwrap();
            assert!(!authorized(&path, Some(&second)));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn approval_text_names_the_duration_and_validates_minutes() {
        assert_eq!(
            approval_text("set_keep_awake", &json!({"on":true,"minutes":60})).unwrap(),
            "Approve Top Frame MCP request? Keep awake: true for 60 minutes"
        );
        assert_eq!(approval_text("set_keep_awake", &json!({"on":true})).unwrap(), "Approve Top Frame MCP request? Keep awake: true");
        assert_eq!(approval_text("set_keep_awake", &json!({"on":false})).unwrap(), "Approve Top Frame MCP request? Keep awake: false");
        assert_eq!(keep_awake_minutes(&json!({"on":true})), Ok(None));
        assert_eq!(keep_awake_minutes(&json!({"minutes":1440})), Ok(Some(1440)));
        assert!(keep_awake_minutes(&json!({"minutes":0})).is_err());
        assert!(keep_awake_minutes(&json!({"minutes":1441})).is_err());
        assert!(keep_awake_minutes(&json!({"minutes":"60"})).is_err());
    }

    #[test]
    fn write_tools_are_annotated_as_changing_state() {
        let msg = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});
        let never = |_: &str, _: Value| -> Result<Value, String> { panic!("must never dispatch") };
        let list = reply(msg.clone(), Some("token"), never).unwrap();
        let tools = list["result"]["tools"].as_array().unwrap();
        for (name, ..) in WRITES {
            let tool = tools.iter().find(|t| t["name"] == *name).expect("write tool listed with a token");
            assert_eq!(tool["annotations"]["readOnlyHint"], false, "{name}");
        }
        for (name, _) in TOOLS {
            let tool = tools.iter().find(|t| t["name"] == *name).unwrap();
            assert_eq!(tool["annotations"]["readOnlyHint"], true, "{name}");
        }
        let keep = tools.iter().find(|t| t["name"] == "set_keep_awake").unwrap();
        assert_eq!(keep["inputSchema"]["properties"]["minutes"]["maximum"], 1440);
    }

    #[test]
    fn socket_admits_only_the_right_token() {
        use std::io::BufReader;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = "cd".repeat(32);
        let server_token = token.clone();
        std::thread::spawn(move || serve_tcp(listener, &server_token, None));
        let ask = |offered: &str| -> String {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(format!("{offered}\n{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}}\n").as_bytes()).unwrap();
            let mut line = String::new();
            // A refused connection may end with a reset; either way no reply arrives.
            let _ = BufReader::new(s).read_line(&mut line);
            line
        };
        assert!(ask("wrong-token").is_empty());
        assert!(ask(&token).contains("\"result\""));
    }

    #[cfg(unix)]
    #[test]
    fn private_socket_replaces_only_a_dead_one() {
        let dir = std::env::temp_dir().join(format!(
            "tfm{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let path = dir.join("m.sock");
        // A server that died without cleanup leaves its socket file behind.
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        let live = bind_private(&path).expect("dead socket is replaced");
        assert_eq!(bind_private(&path).err().map(|e| e.kind()), Some(io::ErrorKind::AddrInUse));
        drop(live);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn negotiates_and_gates_tools() {
        let msg = |method, params| json!({"jsonrpc":"2.0","id":3,"method":method,"params":params});
        let never = |_: &str, _: Value| -> Result<Value, String> { panic!("must never dispatch") };
        let init = reply(msg("initialize", json!({"protocolVersion":"2025-06-18"})), None, never).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        let list = reply(msg("tools/list", Value::Null), None, never).unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), TOOLS.len());
        let rejected = reply(msg("tools/call", json!({"name":"set_powerbank"})), None, never).unwrap();
        assert_eq!(rejected["error"]["code"], -32602);
    }
}
