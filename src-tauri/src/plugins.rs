//! User-installed xbar/SwiftBar plugins. Installation is local-only and never runs code.
//! Enabling permits scheduled runs at the manifest interval; manual runs are also available.
//! Execution fails closed when the macOS sandbox is absent.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::{
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{TrayIcon, TrayIconBuilder},
    AppHandle, Wry,
};

const MAX_TREE: u64 = 8 * 1024 * 1024;
const OUTPUT_LIMIT: usize = 32 * 1024;
/// A pasted plugin (manifest plus its script) is one small text blob.
const MAX_PASTE: usize = 64 * 1024;
// The gallery is byte-pinned to one release tag: the URL, the SHA-256 and the prefix checked in
// validate_gallery() move together, only when the gallery is re-pinned to a newer tag (whose
// gallery/index.json must then equal the embedded one).
const GALLERY_TAG_URL: &str = "https://raw.githubusercontent.com/top-frame/top-frame/v2.9.0/gallery/";
const GALLERY_INDEX_URL: &str = "https://raw.githubusercontent.com/top-frame/top-frame/v2.9.0/gallery/index.json";
const GALLERY_INDEX_SHA256: &str = "fd931863b283e425aafdb81c02372a02831131c221e5dbbae8536839420720a5";
const EMBEDDED_GALLERY: &[u8] = include_bytes!("../../gallery/index.json");
const GALLERY_MACOS_ONLY: &str = "The plugin gallery is available on macOS only.";
static TEMP_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub entry: String,
    #[serde(default = "default_refresh")]
    pub refresh_seconds: u32,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u32,
    #[serde(default)]
    pub environment: Vec<String>,
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default = "default_render")]
    pub render: String,
    /// One custom URL scheme this plugin's dropdown rows may open, so a wrapper can hand a click
    /// back to the app it drives. Everything else in a row's `href` is still http(s) only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url_scheme: Option<String>,
    /// One line on what the plugin is for, shown under its name in Settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// A link to the plugin's own guide or README, opened in the browser from Settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<String>,
    /// What the Settings "Open" button launches. When absent, the first dropdown row with an
    /// `href` is used. http(s), or the one scheme this plugin declared in `urlScheme`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
}
fn default_refresh() -> u32 {
    60
}
fn default_timeout() -> u32 {
    10
}
fn default_render() -> String {
    "both".into()
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Permissions {
    #[serde(default)]
    pub network: bool,
}

fn root(base: &Path) -> &Path {
    base
}
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn validate_manifest(m: &mut Manifest) -> Result<(), String> {
    if !valid_id(&m.id) || m.name.trim().is_empty() || m.name.len() > 120 {
        return Err("invalid plugin id or name".into());
    }
    if !(1..=30).contains(&m.timeout_seconds) || !(15..=86400).contains(&m.refresh_seconds) {
        return Err("refresh must be 15–86400 seconds; timeout 1–30 seconds".into());
    }
    if m.render.is_empty() {
        m.render = "both".into();
    }
    if let Some(scheme) = m.url_scheme.as_deref() {
        let scheme = scheme.to_ascii_lowercase();
        if !valid_url_scheme(&scheme) {
            return Err("urlScheme must be a short scheme name, and not file, data, javascript or topframe".into());
        }
        m.url_scheme = Some(scheme);
    }
    if let Some(desc) = m.description.take() {
        let trimmed = desc.trim();
        if trimmed.is_empty() {
            m.description = None;
        } else if trimmed.chars().count() > 280 || trimmed.chars().any(char::is_control) {
            return Err("description must be at most 280 characters and a single line".into());
        } else {
            m.description = Some(trimmed.to_string());
        }
    }
    if let Some(guide) = m.guide.as_deref() {
        if !(guide.starts_with("http://") || guide.starts_with("https://")) {
            return Err("guide must be an http(s) link".into());
        }
    }
    if let Some(open) = m.open.as_deref() {
        if safe_href(open, m.url_scheme.as_deref()).is_none() {
            return Err("open must be an http(s) link, or the scheme declared in urlScheme".into());
        }
    }
    if !matches!(m.render.as_str(), "menu-bar" | "dashboard" | "both") {
        return Err("render must be menu-bar, dashboard, or both".into());
    }
    if m.environment.len() > 32 || m.environment.iter().any(|k| !valid_env_key(k)) {
        return Err("environment must list at most 32 safe variable names".into());
    }
    let entry = Path::new(&m.entry);
    if entry.is_absolute() || entry.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err("entry must be a relative path without ..".into());
    }
    Ok(())
}
fn checked_manifest(path: &Path) -> Result<Manifest, String> {
    let raw = fs::read(path.join("plugin.json")).map_err(|e| format!("cannot read plugin.json: {e}"))?;
    if raw.len() > 64 * 1024 {
        return Err("plugin.json exceeds 64 KiB".into());
    }
    let mut m: Manifest = serde_json::from_slice(&raw).map_err(|e| format!("invalid plugin.json: {e}"))?;
    validate_manifest(&mut m)?;
    let entry = Path::new(&m.entry);
    let exe = path.join(entry);
    let meta = fs::symlink_metadata(&exe).map_err(|e| format!("cannot read plugin entry: {e}"))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("plugin entry must be a regular file".into());
    }
    Ok(m)
}
/// A scheme a plugin may open: RFC 3986 shape, lowercase, short, and never one that can read a
/// file, run script or drive Top Frame itself.
fn valid_url_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    let ok_start = chars.next().is_some_and(|c| c.is_ascii_lowercase());
    let ok_body = scheme.len() >= 2
        && scheme.len() <= 32
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '.'));
    ok_start && ok_body && !matches!(scheme, "http" | "https" | "file" | "data" | "javascript" | "blob" | "topframe" | "topframe-lid")
}

fn valid_env_key(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_') && !blocked_env_key(s)
}
fn blocked_env_key(key: &str) -> bool {
    matches!(
        key,
        "PATH"
            | "HOME"
            | "SHELL"
            | "IFS"
            | "ENV"
            | "BASH_ENV"
            | "ZDOTDIR"
            | "CDPATH"
            | "GIT_CONFIG"
            | "PYTHONPATH"
            | "PYTHONHOME"
            | "NODE_OPTIONS"
            | "PERL5OPT"
            | "RUBYOPT"
            | "TMPDIR"
            | "TMP"
            | "TEMP"
            | "TOPFRAME_CACHE"
            | "XDG_CACHE_HOME"
    ) || key.starts_with("DYLD_")
        || key.starts_with("LD_")
        || key.starts_with("GIT_CONFIG_")
}

/// Files Top Frame keeps per plugin (state, saved secrets, run lock, cache). A source folder's own
/// copies are never installed, so a folder cannot arrive enabled or carry secrets in.
const RUNTIME_FILES: [&str; 4] = [".topframe-state.json", ".env.json", ".running", "cache"];

fn copy_tree(src: &Path, dst: &Path, total: &mut u64, skip: &[&str]) -> Result<(), String> {
    for ent in fs::read_dir(src).map_err(|e| e.to_string())? {
        let ent = ent.map_err(|e| e.to_string())?;
        if skip.iter().any(|s| ent.file_name() == *s) {
            continue;
        }
        let meta = fs::symlink_metadata(ent.path()).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            return Err("plugin package cannot contain symlinks".into());
        }
        let to = dst.join(ent.file_name());
        if meta.is_dir() {
            fs::create_dir(&to).map_err(|e| e.to_string())?;
            crate::platform::proc::set_mode(&to, 0o700).map_err(|e| e.to_string())?;
            copy_tree(&ent.path(), &to, total, &[])?;
        } else if meta.is_file() {
            *total += meta.len();
            if *total > MAX_TREE {
                return Err("plugin package exceeds 8 MiB".into());
            }
            fs::copy(ent.path(), to).map_err(|e| e.to_string())?;
            let mode = if crate::platform::proc::mode_bits(&meta) & 0o111 != 0 { 0o700 } else { 0o600 };
            crate::platform::proc::set_mode(dst.join(ent.file_name()), mode).map_err(|e| e.to_string())?;
        } else {
            return Err("plugin package contains unsupported file".into());
        }
    }
    Ok(())
}

/// Top-level manifest keys this build reads. `script` is the paste-only entry text.
const KNOWN_KEYS: &[&str] = &[
    "id",
    "name",
    "entry",
    "refreshSeconds",
    "timeoutSeconds",
    "environment",
    "permissions",
    "render",
    "urlScheme",
    "description",
    "guide",
    "open",
    "script",
];
/// One warning per top-level key the manifest does not know; a near miss names the key it meant.
/// Unknown keys are only reported: the install still succeeds, as it always has.
fn unknown_key_warnings(raw: &Value) -> Vec<String> {
    let Some(obj) = raw.as_object() else { return vec![] };
    obj.keys()
        .filter(|key| !KNOWN_KEYS.contains(&key.as_str()))
        .map(|key| {
            let lower = key.to_ascii_lowercase();
            let near = KNOWN_KEYS
                .iter()
                .map(|known| (edit_distance(&lower, &known.to_ascii_lowercase()), known))
                .min()
                .filter(|(distance, _)| *distance <= 2);
            match near {
                Some((_, known)) => format!("unknown key \"{key}\" is ignored; did you mean \"{known}\"?"),
                None => format!("unknown key \"{key}\" is ignored"),
            }
        })
        .collect()
}
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut row = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            row.push((prev[j] + usize::from(ca != *cb)).min(prev[j + 1] + 1).min(row[j] + 1));
        }
        prev = row;
    }
    prev[b.len()]
}

fn install_dir(base: &Path, src: &Path) -> Result<Value, String> {
    let m = checked_manifest(src)?;
    let raw: Value = fs::read(src.join("plugin.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    fs::create_dir_all(root(base)).map_err(|e| e.to_string())?;
    crate::platform::proc::set_mode(root(base), 0o700).map_err(|e| e.to_string())?;
    let dst = base.join(&m.id);
    if dst.exists() {
        return Err("plugin id already installed".into());
    }
    fs::create_dir(&dst).map_err(|e| e.to_string())?;
    crate::platform::proc::set_mode(&dst, 0o700).map_err(|e| e.to_string())?;
    let result = copy_tree(src, &dst, &mut 0, &RUNTIME_FILES);
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&dst);
        return Err(e);
    }
    let installed = checked_manifest(&dst)?;
    // Report the same record shape as `list`, so the CLI's install output and the UI agree.
    let mut made = record(&dst, &installed);
    made["warnings"] = json!(unknown_key_warnings(&raw));
    Ok(made)
}

fn sha256_bytes(bytes: &[u8]) -> Result<String, String> {
    let mut child = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("SHA-256 tool unavailable: {e}"))?;
    child.stdin.take().ok_or("SHA-256 stdin unavailable")?.write_all(bytes).map_err(|e| e.to_string())?;
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("SHA-256 calculation failed".into());
    }
    let digest = String::from_utf8_lossy(&output.stdout).split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("unexpected SHA-256 output".into());
    }
    Ok(digest)
}

fn temp_path(label: &str) -> PathBuf {
    let id = TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("topframe-{label}-{}-{id}", std::process::id()))
}

fn fetch_https(url: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
    let parsed = tauri::Url::parse(url).map_err(|_| "invalid gallery URL")?;
    if parsed.scheme() != "https"
        || parsed.host_str() != Some("raw.githubusercontent.com")
        || parsed.port().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err("gallery download must use the pinned raw.githubusercontent.com HTTPS host".into());
    }
    let path = temp_path("download");
    let _reserve = crate::platform::proc::with_mode(fs::OpenOptions::new().write(true).create_new(true), 0o600)
        .open(&path)
        .map_err(|e| e.to_string())?;
    let max = max_bytes.to_string();
    let result = Command::new("/usr/bin/curl")
        .args(["-q", "-fsS", "--proto", "=https", "--max-filesize", &max, "-m", "20", "-o"])
        .arg(&path)
        .arg(url)
        .status();
    let bytes = match result {
        Ok(status) if status.success() => {
            let meta = fs::metadata(&path).map_err(|e| e.to_string())?;
            if meta.len() > max_bytes {
                Err("gallery asset exceeds size limit".into())
            } else {
                fs::read(&path).map_err(|e| e.to_string())
            }
        }
        _ => Err("gallery download failed".into()),
    };
    let _ = fs::remove_file(path);
    bytes
}

fn validate_gallery(bytes: &[u8]) -> Result<Value, String> {
    if bytes.len() > 256 * 1024 {
        return Err("gallery index exceeds 256 KiB".into());
    }
    let digest = sha256_bytes(bytes)?;
    if digest != GALLERY_INDEX_SHA256 {
        return Err("gallery index SHA-256 mismatch".into());
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|e| format!("invalid gallery index: {e}"))?;
    if value["schemaVersion"].as_u64() != Some(1) {
        return Err("unsupported gallery index schema".into());
    }
    let plugins = value["plugins"].as_array().ok_or("gallery index has no plugins list")?;
    if plugins.len() > 100 {
        return Err("gallery has too many plugin entries".into());
    }
    let mut ids = std::collections::HashSet::new();
    for p in plugins {
        let id = p["id"].as_str().ok_or("gallery plugin is missing id")?;
        if !valid_id(id) || !ids.insert(id.to_owned()) {
            return Err("gallery contains invalid or duplicate plugin id".into());
        }
        let url = p["downloadUrl"].as_str().ok_or("gallery plugin is missing download URL")?;
        let file = url
            .strip_prefix(GALLERY_TAG_URL)
            .and_then(|f| f.strip_prefix("plugins/"))
            .ok_or("gallery plugin URL is outside pinned release path")?;
        if file.is_empty() || file.contains('/') || file.contains(['?', '#', '%', '\\']) {
            return Err("invalid gallery plugin filename".into());
        }
        let sha = p["sha256"].as_str().ok_or("gallery plugin missing SHA-256")?;
        if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
            return Err("invalid gallery plugin SHA-256".into());
        }
        let mut manifest: Manifest =
            serde_json::from_value(p["manifest"].clone()).map_err(|e| format!("invalid gallery plugin manifest: {e}"))?;
        validate_manifest(&mut manifest)?;
        if manifest.id != id || manifest.entry != file || manifest.permissions.network {
            return Err("gallery plugin manifest does not match pinned asset or requests network".into());
        }
        if p["license"].as_str().is_none_or(|l| l.is_empty() || l.len() > 64) {
            return Err("gallery plugin needs a license badge".into());
        }
    }
    let themes = value["themes"].as_array().ok_or("gallery index has no themes list")?;
    if themes.len() > 100 {
        return Err("gallery has too many theme entries".into());
    }
    for theme in themes {
        if theme["id"].as_str().is_none_or(|id| !valid_id(id))
            || theme["name"].as_str().is_none_or(|n| n.is_empty() || n.len() > 80)
            || theme["license"].as_str().is_none_or(|l| l.is_empty() || l.len() > 64)
        {
            return Err("invalid gallery theme metadata".into());
        }
    }
    Ok(value)
}

fn embedded_gallery() -> Result<Value, String> {
    validate_gallery(EMBEDDED_GALLERY)
}

/// Fetches the pinned index on demand; remote bytes must equal the embedded, SHA-pinned index.
pub fn gallery() -> Result<Value, String> {
    // The pinned check and the download use /usr/bin/shasum and /usr/bin/curl, which only macOS has.
    if !cfg!(target_os = "macos") {
        return Err(GALLERY_MACOS_ONLY.into());
    }
    let local_hash = sha256_bytes(EMBEDDED_GALLERY)?;
    if local_hash != GALLERY_INDEX_SHA256 {
        return Err("embedded gallery SHA-256 mismatch".into());
    }
    let remote = fetch_https(GALLERY_INDEX_URL, 256 * 1024)?;
    validate_gallery(&remote)
}

/// Accept a theme as a strict data object; only approved colour tokens survive. No CSS text accepted.
pub fn sanitize_theme(input: &Value) -> Result<Value, String> {
    const ALLOWED: &[&str] = &[
        "--bg", "--panel", "--bar", "--fg", "--fg2", "--fg3", "--accent", "--ok", "--warn", "--bad", "--blue", "--cyan", "--teal",
        "--mint", "--green", "--yellow", "--orange", "--red", "--pink", "--purple", "--indigo", "--gray",
    ];
    let id = input["id"].as_str().ok_or("theme id missing")?;
    let name = input["name"].as_str().ok_or("theme name missing")?;
    let scheme = input["scheme"].as_str().ok_or("theme scheme missing")?;
    if !valid_id(id)
        || name.trim().is_empty()
        || name.len() > 80
        || name.chars().any(char::is_control)
        || !matches!(scheme, "light" | "dark")
    {
        return Err("invalid theme id, name, or color scheme".into());
    }
    let vars = input["vars"].as_object().ok_or("theme vars must be a JSON object")?;
    if vars.is_empty() || vars.len() > ALLOWED.len() {
        return Err("theme must define 1–22 approved color variables".into());
    }
    let mut clean = serde_json::Map::new();
    for (key, value) in vars {
        if !ALLOWED.contains(&key.as_str()) {
            return Err(format!("theme variable {key} is not allowed"));
        }
        let color = value.as_str().ok_or("theme colors must be strings")?;
        let digits = color.strip_prefix('#').ok_or("theme colors must be hex tokens")?;
        if !matches!(digits.len(), 3 | 4 | 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("theme colors must be #RGB, #RGBA, #RRGGBB, or #RRGGBBAA".into());
        }
        clean.insert(key.clone(), json!(color.to_ascii_lowercase()));
    }
    let license = input["license"].as_str().unwrap_or("");
    if license.len() > 64 || license.chars().any(char::is_control) {
        return Err("invalid theme license badge".into());
    }
    Ok(json!({"id":id,"name":name,"scheme":scheme,"vars":clean,"license":license}))
}

/// Resolve one built-in gallery theme ID or fetch and sanitize a small HTTPS JSON theme object.
pub fn resolve_theme(source: &str) -> Result<Value, String> {
    let index = embedded_gallery()?;
    if let Some(theme) = index["themes"].as_array().and_then(|themes| themes.iter().find(|t| t["id"].as_str() == Some(source))) {
        return Ok(json!({"id":theme["id"],"name":theme["name"],"license":theme["license"],"builtIn":true}));
    }
    let bytes = fetch_https(source, 64 * 1024)?;
    let input: Value = serde_json::from_slice(&bytes).map_err(|_| "theme URL must return a JSON theme object")?;
    sanitize_theme(&input)
}

/// Install by gallery id or exact allowlisted HTTPS asset URL. Verify bytes before staging; never run.
pub fn install_gallery(base: &Path, source: &str) -> Result<Value, String> {
    let (manifest, code) = gallery_parts(source)?;
    stage_and_install(base, &manifest, &code, "plugin-stage")
}

/// The manifest and script of a pinned gallery plugin, after its SHA-256 has been checked.
fn gallery_parts(source: &str) -> Result<(Manifest, Vec<u8>), String> {
    let index = gallery()?;
    let entries = index["plugins"].as_array().ok_or("gallery plugins unavailable")?;
    let entry = entries
        .iter()
        .find(|p| p["id"].as_str() == Some(source) || p["downloadUrl"].as_str() == Some(source))
        .ok_or("plugin URL or id is not in the pinned gallery")?;
    let url = entry["downloadUrl"].as_str().ok_or("gallery plugin URL missing")?;
    let expected = entry["sha256"].as_str().ok_or("gallery plugin checksum missing")?;
    let code = fetch_https(url, MAX_TREE)?;
    if sha256_bytes(&code)? != expected {
        return Err("plugin source SHA-256 mismatch".into());
    }
    let mut manifest: Manifest = serde_json::from_value(entry["manifest"].clone()).map_err(|e| e.to_string())?;
    validate_manifest(&mut manifest)?;
    Ok((manifest, code))
}

/// The pinned gallery with each entry's install state: `installed`, and `updateAvailable` when the
/// installed script's SHA-256 is not the pinned one.
pub fn gallery_status(base: &Path) -> Result<Value, String> {
    let mut index = gallery()?;
    let installed = dirs(base)?;
    if let Some(entries) = index["plugins"].as_array_mut() {
        for entry in entries.iter_mut() {
            let Some(id) = entry["manifest"]["id"].as_str() else { continue };
            let Some((p, m)) = installed.iter().find(|(_, m)| m.id == id) else { continue };
            let pinned = entry["sha256"].as_str().unwrap_or_default().to_owned();
            let differs = fs::read(p.join(&m.entry)).ok().and_then(|bytes| sha256_bytes(&bytes).ok()).is_some_and(|h| h != pinned);
            entry["installed"] = json!(true);
            entry["updateAvailable"] = json!(differs);
        }
    }
    Ok(index)
}

/// Write a manifest and its entry script into a fresh mode-0700 package at `staging`. Shared by the
/// install and update paths, so the checks cannot drift apart.
fn write_package(staging: &Path, manifest: &Manifest, script: &[u8]) -> Result<(), String> {
    fs::create_dir(staging).map_err(|e| e.to_string())?;
    crate::platform::proc::set_mode(staging, 0o700).map_err(|e| e.to_string())?;
    let manifest_bytes = serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
    let mut mf = crate::platform::proc::with_mode(fs::OpenOptions::new().write(true).create_new(true), 0o600)
        .open(staging.join("plugin.json"))
        .map_err(|e| e.to_string())?;
    mf.write_all(&manifest_bytes).map_err(|e| e.to_string())?;
    let entry = Path::new(&manifest.entry);
    // `validate_manifest` already refused absolute paths and `..`; create any named subfolder.
    if let Some(parent) = entry.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(staging.join(parent)).map_err(|e| e.to_string())?;
    }
    let mut f = crate::platform::proc::with_mode(fs::OpenOptions::new().write(true).create_new(true), 0o700)
        .open(staging.join(entry))
        .map_err(|e| e.to_string())?;
    f.write_all(script).map_err(|e| e.to_string())?;
    crate::platform::proc::set_file_mode(&f, 0o700).map_err(|e| e.to_string())
}

/// Write a manifest and its entry script into a staging package, then move it into the store.
/// Shared by the gallery, paste and code paths so they cannot drift apart.
fn stage_and_install(base: &Path, manifest: &Manifest, script: &[u8], label: &str) -> Result<Value, String> {
    let staging = temp_path(label);
    let result = write_package(&staging, manifest, script).and_then(|_| install_dir(base, &staging));
    let _ = fs::remove_dir_all(&staging);
    result
}

/// Replace an installed plugin's `plugin.json` and entry script with a newer package. The new package
/// is checked in staging first, so a failed check leaves the installed version as it was. Its
/// `.env.json`, state and enabled flag are kept.
pub fn update(base: &Path, source: &str) -> Result<Value, String> {
    let source = source.trim();
    let (manifest, script, warnings) = if source.starts_with('{') {
        let (m, s, w) = paste_parts(source)?;
        (m, s.into_bytes(), w)
    } else if let Some(id) = source.strip_prefix("gallery:") {
        let (m, s) = gallery_parts(id.trim())?;
        (m, s, vec![])
    } else if source.starts_with("http://") || source.starts_with("https://") {
        let (m, s) = gallery_parts(source)?;
        (m, s, vec![])
    } else {
        return Err("update takes a pasted plugin JSON or a gallery id".into());
    };
    let dst = root(base).join(&manifest.id);
    if !dst.join("plugin.json").is_file() {
        return Err("plugin is not installed; install it first".into());
    }
    if dst.join(".running").exists() {
        return Err("stop plugin before updating it".into());
    }
    let staging = temp_path("plugin-update");
    let result = write_package(&staging, &manifest, &script)
        .and_then(|_| checked_manifest(&staging).map(|_| ()))
        .and_then(|_| swap_in(&staging, &dst, &manifest));
    let _ = fs::remove_dir_all(&staging);
    result?;
    let mut made = record(&dst, &manifest);
    made["warnings"] = json!(warnings);
    Ok(made)
}

/// Copy the checked `plugin.json` and entry over the installed ones, one file at a time through a
/// temp name, then drop the old entry script if the entry was renamed.
fn swap_in(staging: &Path, dst: &Path, manifest: &Manifest) -> Result<(), String> {
    let old_entry = fs::read(dst.join("plugin.json")).ok().and_then(|b| serde_json::from_slice::<Manifest>(&b).ok()).map(|m| m.entry);
    for rel in [PathBuf::from("plugin.json"), PathBuf::from(&manifest.entry)] {
        if let Some(parent) = rel.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(dst.join(parent)).map_err(|e| e.to_string())?;
        }
        let tmp = dst.join(format!(".update-{}.tmp", std::process::id()));
        let _ = fs::remove_file(&tmp);
        fs::copy(staging.join(&rel), &tmp).map_err(|e| e.to_string())?;
        fs::rename(&tmp, dst.join(&rel)).map_err(|e| e.to_string())?;
    }
    if let Some(old) = old_entry.filter(|old| *old != manifest.entry) {
        let _ = fs::remove_file(dst.join(old));
    }
    Ok(())
}

/// Install from one string. In order: a pasted JSON blob (`{…}`), a `gallery:ID` or allowlisted
/// HTTPS URL, a local folder, a downloaded `.json` file, or a bare app **code** (e.g. `kiosk`).
/// The code path writes the standard bridge itself and never reaches the network.
pub fn install(base: &Path, source: &str) -> Result<Value, String> {
    let source = source.trim();
    if source.is_empty() {
        return Err("nothing to install".into());
    }
    // A paste begins with `{`: a manifest that carries its own script, so no folder is needed.
    if source.starts_with('{') {
        return install_paste(base, source);
    }
    if let Some(id) = source.strip_prefix("gallery:") {
        return install_gallery(base, id.trim());
    }
    if source.starts_with("http://") || source.starts_with("https://") {
        return install_gallery(base, source);
    }
    let path = PathBuf::from(source);
    if path.is_dir() {
        return install_dir(base, &path);
    }
    // A downloaded `.json` blob installs the same way as a paste.
    if path.is_file() {
        // Checked before reading: a huge file must not be loaded whole just to be refused.
        if fs::metadata(&path).map_or(true, |m| m.len() > MAX_PASTE as u64) {
            return Err("that plugin file is too large".into());
        }
        return match fs::read_to_string(&path) {
            Ok(text) if text.trim_start().starts_with('{') => install_paste(base, &text),
            _ => Err("a plugin file must be a JSON blob; use a folder, or paste the JSON".into()),
        };
    }
    install_code(base, source)
}

/// The shortest install path: a bare app name. Top Frame writes the standard bridge itself, so
/// nothing is downloaded and nothing is fetched — the convention is fixed (`state`, `state --json`,
/// `<code>://open`). Refused unless the name is also a usable URL scheme.
pub fn install_code(base: &Path, code: &str) -> Result<Value, String> {
    let (manifest, script) = code_parts(code)?;
    stage_and_install(base, &manifest, script.as_bytes(), "plugin-code")
}

/// The exact script `install_code` would write, shown before anything is written. Installing the same
/// code afterwards writes these bytes, because both come from `code_parts`.
pub fn code_preview(code: &str) -> Result<Value, String> {
    let (manifest, script) = code_parts(code)?;
    Ok(json!({"id": manifest.id, "name": manifest.name, "entry": manifest.entry, "script": script}))
}

fn code_parts(code: &str) -> Result<(Manifest, String), String> {
    let code = code.trim().to_ascii_lowercase();
    if !valid_url_scheme(&code) {
        return Err("a code is a short lowercase app name like `kiosk`; otherwise use a folder, pasted JSON, or gallery:ID".into());
    }
    let name = display_name(&code);
    let mut manifest = Manifest {
        id: code.clone(),
        name: name.clone(),
        entry: format!("{code}.sh"),
        refresh_seconds: 30,
        timeout_seconds: 8,
        environment: vec![],
        permissions: Permissions::default(),
        render: "menu-bar".into(),
        url_scheme: Some(code.clone()),
        description: None,
        guide: None,
        open: None,
    };
    validate_manifest(&mut manifest)?;
    Ok((manifest, bridge_script(&code, &name)))
}

/// `build-status` -> `Build Status`.
fn display_name(code: &str) -> String {
    code.split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The standard bridge for a top-bar-compatible app: find its binary, print the one line its `state`
/// command returns, and offer to open the app by its URL scheme. `code` is a validated scheme name,
/// so it is safe to interpolate into the script.
fn bridge_script(code: &str, name: &str) -> String {
    format!(
        r#"#!/bin/sh
# Top Frame bridge for "{code}", written on your Mac — nothing was downloaded.
# The app answers `{code} state` with one short line; this prints it and offers to open it.
BIN=""
for p in /usr/local/bin/{code} /opt/homebrew/bin/{code}; do
  [ -x "$p" ] && BIN="$p" && break
done
if [ -z "$BIN" ]; then
  printf '%s\n' '{name} not installed'
else
  line=$("$BIN" state 2>/dev/null | awk 'NF{{print; exit}}')
  printf '%s\n' "${{line:-{name} unavailable}}"
fi
printf -- '---\n'
printf 'Open {name} | href={code}://open\n'
"#
    )
}

/// Install a plugin pasted as one JSON object: the usual manifest fields plus a `script` string that
/// becomes the entry file. This is code the user copied from somewhere, so it gets the gallery's
/// rules rather than the local-folder ones: no network permission, and the script is written as a
/// fresh non-symlink file at mode 0700 inside a mode 0700 package.
pub fn install_paste(base: &Path, text: &str) -> Result<Value, String> {
    let (manifest, script, warnings) = paste_parts(text)?;
    let mut made = stage_and_install(base, &manifest, script.as_bytes(), "plugin-paste")?;
    made["warnings"] = json!(warnings);
    Ok(made)
}

/// The manifest, script and unknown-key warnings of a pasted plugin, checked as a paste is.
fn paste_parts(text: &str) -> Result<(Manifest, String, Vec<String>), String> {
    if text.len() > MAX_PASTE {
        return Err("pasted plugin exceeds 64 KiB".into());
    }
    let mut v: Value = serde_json::from_str(text).map_err(|e| format!("invalid plugin JSON: {e}"))?;
    let script = v["script"].as_str().map(str::to_owned).ok_or("the pasted JSON needs a \"script\" string")?;
    if script.trim().is_empty() {
        return Err("the plugin script is empty".into());
    }
    if script.len() > MAX_PASTE {
        return Err("the plugin script exceeds 64 KiB".into());
    }
    let warnings = unknown_key_warnings(&v);
    // `script` is not a manifest field; keep it out of the plugin.json that gets written.
    if let Some(obj) = v.as_object_mut() {
        obj.remove("script");
    }
    let mut manifest: Manifest = serde_json::from_value(v).map_err(|e| format!("invalid plugin manifest: {e}"))?;
    validate_manifest(&mut manifest)?;
    if manifest.permissions.network {
        return Err("a pasted plugin cannot ask for network access; install a folder if you need it".into());
    }
    Ok((manifest, script, warnings))
}

/// An installed plugin as one pasteable JSON object: its manifest fields and its script. Saved
/// environment values, run history and state are never included. A plugin with more than one file
/// cannot be carried in one paste, so it is refused rather than exported without the rest.
pub fn export(base: &Path, id: &str) -> Result<Value, String> {
    let (p, m) = dirs(base)?.into_iter().find(|(_, m)| m.id == id).ok_or("plugin not found")?;
    let only_entry = |name: &std::ffi::OsStr| {
        name == "plugin.json" || name == "cache" || name.to_string_lossy().starts_with('.') || name == m.entry.as_str()
    };
    let flat_entry = Path::new(&m.entry).components().count() == 1;
    let stray = fs::read_dir(&p).map_err(|e| e.to_string())?.flatten().any(|ent| !only_entry(&ent.file_name()));
    if !flat_entry || stray {
        return Err("this plugin has other files, so it cannot be exported as one JSON object; share the folder instead".into());
    }
    let script = fs::read_to_string(p.join(&m.entry)).map_err(|_| "plugin script is not readable UTF-8 text, so it cannot be exported")?;
    let mut v = serde_json::to_value(&m).map_err(|e| e.to_string())?;
    v["script"] = json!(script);
    let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    if text.len() > MAX_PASTE {
        return Err("this plugin is larger than 64 KiB, so it cannot be exported as JSON; share the folder instead".into());
    }
    Ok(json!({"id": m.id, "json": text, "network": m.permissions.network}))
}

fn dirs(base: &Path) -> Result<Vec<(PathBuf, Manifest)>, String> {
    let Ok(rd) = fs::read_dir(root(base)) else { return Ok(vec![]) };
    let mut out = vec![];
    for ent in rd.flatten() {
        let p = ent.path();
        if ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
            if let Ok(m) = checked_manifest(&p) {
                out.push((p, m));
            }
        }
    }
    // A stored menu bar order comes first; plugins without one keep alphabetical order after it.
    out.sort_by_cached_key(|(p, m)| (state(p)["order"].as_u64().unwrap_or(u64::MAX), m.name.to_lowercase()));
    Ok(out)
}
fn state_path(p: &Path) -> PathBuf {
    p.join(".topframe-state.json")
}
fn state(p: &Path) -> Value {
    fs::read(state_path(p)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({"enabled":false}))
}
fn write_state(p: &Path, v: &Value) -> Result<(), String> {
    let path = state_path(p);
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("plugin state file cannot be a symlink".into());
    }
    let mut f = crate::platform::proc::with_mode(fs::OpenOptions::new().write(true).create(true).truncate(true), 0o600)
        .open(path)
        .map_err(|e| e.to_string())?;
    crate::platform::proc::set_file_mode(&f, 0o600).map_err(|e| e.to_string())?;
    f.write_all(&serde_json::to_vec(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
/// The granted variables that hold a saved value, by name only: the values stay in `.env.json`.
fn env_saved(p: &Path, m: &Manifest) -> Vec<String> {
    let saved: serde_json::Map<String, Value> =
        fs::read(p.join(".env.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    m.environment.iter().filter(|key| saved.contains_key(key.as_str())).cloned().collect()
}
fn record(p: &Path, m: &Manifest) -> Value {
    let s = state(p);
    json!({"id":m.id,"name":m.name,"enabled":s["enabled"].as_bool().unwrap_or(false),"refreshSeconds":m.refresh_seconds,"timeoutSeconds":m.timeout_seconds,"render":m.render,"urlScheme":m.url_scheme,"description":m.description,"guide":m.guide,"open":m.open,"openTarget":open_url(m, &s["items"]),"permissions":{"network":m.permissions.network},"envKeys":m.environment,"envSaved":env_saved(p, m),"lastRunMs":s["lastRunMs"],"durationMs":s["durationMs"],"exitCode":s["exitCode"],"signal":s["signal"],"stderr":s["stderr"],"output":s["output"],"items":s["items"],"paused":s["paused"].as_bool().unwrap_or(false),"order":s["order"],"truncated":s["truncated"].as_bool().unwrap_or(false),"droppedBytes":s["droppedBytes"],"droppedLines":s["droppedLines"]})
}
pub fn list(base: &Path) -> Result<Value, String> {
    Ok(Value::Array(dirs(base)?.iter().map(|(p, m)| record(p, m)).collect()))
}
/// Move a menu bar plugin one place up or down among the menu bar plugins. Every plugin's position
/// is then stored as `order` in its state file, so the new order survives a restart.
pub fn move_plugin(base: &Path, id: &str, up: bool) -> Result<Value, String> {
    let mut all = dirs(base)?;
    let bar = |m: &Manifest| matches!(m.render.as_str(), "menu-bar" | "both");
    let at = all.iter().position(|(_, m)| m.id == id).ok_or("plugin not found")?;
    if !bar(&all[at].1) {
        return Err("only menu bar plugins can be moved".into());
    }
    let neighbour =
        if up { all[..at].iter().rposition(|(_, m)| bar(m)) } else { all[at + 1..].iter().position(|(_, m)| bar(m)).map(|i| at + 1 + i) };
    let Some(other) = neighbour else { return Ok(json!({"id":id,"moved":false})) };
    all.swap(at, other);
    for (i, (p, _)) in all.iter().enumerate() {
        let mut s = state(p);
        s["order"] = json!(i);
        write_state(p, &s)?;
    }
    Ok(json!({"id":id,"moved":true}))
}
pub fn remove(base: &Path, id: &str) -> Result<Value, String> {
    if !valid_id(id) {
        return Err("invalid plugin id".into());
    }
    let p = root(base).join(id);
    if !p.exists() {
        return Err("plugin not found".into());
    }
    if p.join(".running").exists() {
        return Err("stop plugin before removing it".into());
    }
    fs::remove_dir_all(p).map_err(|e| e.to_string())?;
    Ok(json!({"removed":id}))
}
pub fn set_enabled(base: &Path, id: &str, enabled: bool) -> Result<Value, String> {
    let (p, m) = dirs(base)?.into_iter().find(|(_, m)| m.id == id).ok_or("plugin not found")?;
    if p.join(".running").exists() {
        return Err("wait for plugin run to finish before changing its state".into());
    }
    let mut s = state(&p);
    s["enabled"] = json!(enabled);
    if enabled {
        s["paused"] = json!(false);
    }
    write_state(&p, &s)?;
    Ok(record(&p, &m))
}

/// Store only manifest-granted variables in a user-only file; values never enter logs or list output.
pub fn set_env(base: &Path, id: &str, values: &Value) -> Result<Value, String> {
    let (p, m) = dirs(base)?.into_iter().find(|(_, m)| m.id == id).ok_or("plugin not found")?;
    if p.join(".running").exists() {
        return Err("wait for plugin run to finish before changing its environment".into());
    }
    let object = values.as_object().ok_or("environment must be an object")?;
    if object.len() > m.environment.len() {
        return Err("environment contains an ungranted variable".into());
    }
    let path = p.join(".env.json");
    // Only a missing file starts empty: a corrupt one must not be rewritten with just this request's keys.
    let mut safe: serde_json::Map<String, Value> = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| "saved environment file is corrupt; fix or remove .env.json")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::Map::new(),
        Err(e) => return Err(e.to_string()),
    };
    for (key, value) in object {
        if !m.environment.iter().any(|allowed| allowed == key) {
            return Err(format!("environment variable {key} is not granted by plugin.json"));
        }
        // null clears a saved value; "" keeps it (the field was left blank).
        if value.is_null() {
            safe.remove(key);
            continue;
        }
        let value = value.as_str().ok_or("environment values must be text or null")?;
        if value.len() > 4096 || value.contains('\0') {
            return Err("environment value exceeds 4096 bytes or contains NUL".into());
        }
        // Redaction replaces every occurrence in the output, so a one-character value would mangle it.
        if !value.is_empty() && value.chars().count() < 4 {
            return Err(format!("environment value for {key} must be at least 4 characters"));
        }
        if !value.is_empty() {
            safe.insert(key.clone(), json!(value));
        }
    }
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("plugin environment file cannot be a symlink".into());
    }
    // Write a whole new file, then rename it over the old one: a crash never leaves a partial save.
    let tmp = p.join(format!(".env.json.{}.tmp", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let bytes = serde_json::to_vec(&safe).map_err(|e| e.to_string())?;
    let mut file = crate::platform::proc::with_mode(fs::OpenOptions::new().write(true).create_new(true), 0o600)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let written = crate::platform::proc::set_file_mode(&file, 0o600)
        .and_then(|_| file.write_all(&bytes))
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string());
    drop(file);
    if let Err(e) = written.and_then(|_| fs::rename(&tmp, &path).map_err(|e| e.to_string())) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(json!({"saved":true}))
}

struct RunLock(PathBuf);
impl Drop for RunLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn acquire_run_lock(p: &Path) -> Result<RunLock, String> {
    let path = p.join(".running");
    for _ in 0..2 {
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(RunLock(path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let stale = fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age > Duration::from_secs(60));
                if stale {
                    let _ = fs::remove_file(&path);
                    continue;
                }
                return Err("plugin is already running".into());
            }
            Err(e) => return Err(format!("cannot lock plugin run: {e}")),
        }
    }
    Err("plugin is already running".into())
}

/// Appends what `r` produces to `sink` as it arrives, so a reader can keep what came before a hang.
/// Returns how many bytes were past `OUTPUT_LIMIT` and so were not kept.
fn read_limited(mut r: impl Read, sink: &std::sync::Mutex<Vec<u8>>) -> usize {
    let mut chunk = [0u8; 4096];
    let mut dropped = 0;
    loop {
        match r.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let mut b = sink.lock().unwrap_or_else(|e| e.into_inner());
                let keep = n.min(OUTPUT_LIMIT.saturating_sub(b.len()));
                b.extend_from_slice(&chunk[..keep]);
                dropped += n - keep;
            }
        }
    }
    dropped
}
/// A pipe being read in the background: its bytes so far, and the dropped byte count once it reaches end of file.
type Pipe = (std::sync::Arc<std::sync::Mutex<Vec<u8>>>, std::sync::mpsc::Receiver<usize>);
/// Waits up to a second for the pipe to close, then keeps whatever it has. A child that left the
/// process group can hold the pipe open, and the output the script printed must still survive.
/// The dropped count is 0 when the pipe was still open, so the caller also checks for a full buffer.
fn drained(pipe: Pipe) -> (String, usize) {
    let (sink, done) = pipe;
    let dropped = done.recv_timeout(Duration::from_secs(1)).unwrap_or(0);
    let bytes = sink.lock().unwrap_or_else(|e| e.into_inner()).clone();
    (String::from_utf8_lossy(&bytes).into_owned(), dropped)
}
/// What the limits cut from one run: bytes past the byte cap and lines past the 500-line cap.
fn cut_notice(dropped_bytes: usize, output: &str) -> Value {
    let dropped_lines = output.lines().count().saturating_sub(500);
    let truncated = dropped_bytes > 0 || dropped_lines > 0 || output.len() >= OUTPUT_LIMIT;
    json!({"truncated": truncated, "droppedBytes": dropped_bytes, "droppedLines": dropped_lines})
}
fn redact_secrets(mut text: String, values: &Value) -> String {
    if let Some(vars) = values.as_object() {
        let mut secrets: Vec<&str> = vars.values().filter_map(Value::as_str).filter(|s| !s.is_empty()).collect();
        secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
        for secret in secrets {
            text = text.replace(secret, "[redacted]");
        }
    }
    text
}
/// Parses the common xbar/SwiftBar title/options form and dropdown separators.
pub fn parse_output(output: &str) -> Vec<Value> {
    output
        .lines()
        .take(500)
        .map(|line| {
            let line = line.trim_end_matches('\r');
            if line.trim() == "---" {
                return json!({"separator":true});
            }
            let mut parts = line.split(" | ");
            let title = parts.next().unwrap_or("").trim();
            let mut options = serde_json::Map::new();
            for part in parts {
                let Some((key, value)) = part.trim().split_once('=') else { continue };
                let key = key.trim();
                let value = value.trim().trim_matches('"').trim_matches('\'');
                if matches!(
                    key,
                    "color"
                        | "font"
                        | "size"
                        | "href"
                        | "bash"
                        | "refresh"
                        | "terminal"
                        | "alternate"
                        | "dropdown"
                        | "trim"
                        | "sfimage"
                        | "image"
                        | "length"
                        | "ansi"
                ) || key.starts_with("param")
                {
                    options.insert(key.to_string(), json!(value));
                }
            }
            json!({"title":title,"options":options})
        })
        .collect()
}
pub fn run(base: &Path, id: &str) -> Result<Value, String> {
    execute(base, id, false)
}
/// Runs a plugin once, enabled or not, so its output can be looked at. Same sandbox and environment as
/// `run`, but its state file is never written: nothing is scheduled, and a timeout does not pause it.
/// Its output stays in the card and never reaches the menu bar.
pub fn preview(base: &Path, id: &str) -> Result<Value, String> {
    execute(base, id, true)
}
fn execute(base: &Path, id: &str, preview: bool) -> Result<Value, String> {
    let (p, m) = dirs(base)?.into_iter().find(|(_, m)| m.id == id).ok_or("plugin not found")?;
    let p = fs::canonicalize(p).map_err(|e| format!("cannot resolve installed plugin path: {e}"))?;
    let mut s = state(&p);
    if !preview {
        if !s["enabled"].as_bool().unwrap_or(false) {
            return Err("enable plugin before running".into());
        }
        if s["paused"].as_bool().unwrap_or(false) {
            return Err("plugin paused after exceeding its runtime budget".into());
        }
    }
    let _run_lock = acquire_run_lock(&p)?;
    let sandbox = Path::new("/usr/bin/sandbox-exec");
    if !sandbox.is_file() {
        return Err("plugin sandbox unavailable; refusing to execute".into());
    }
    let cache = p.join("cache");
    if fs::symlink_metadata(&cache).is_ok_and(|m| m.file_type().is_symlink() || !m.is_dir()) {
        return Err("plugin cache path is not a regular directory".into());
    }
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    crate::platform::proc::set_mode(&cache, 0o700).map_err(|e| e.to_string())?;
    let quote_path = |path: &Path| path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    let cache_profile_path = quote_path(&cache);
    let plugin_profile_path = quote_path(&p);
    let profile = format!(
        "(version 1)(deny default)\
        (allow file-read* (literal \"/\") (subpath \"/System\") (subpath \"/usr\") (subpath \"/bin\") (subpath \"/sbin\") (subpath \"/dev\") (subpath \"/private/var/db/dyld\") (subpath \"/opt/homebrew/bin\") (subpath \"/opt/homebrew/lib\") (subpath \"/opt/homebrew/opt\") (subpath \"/opt/homebrew/Cellar\") (subpath \"{}\") (subpath \"/private/etc/ssl\") (literal \"/private/etc/hosts\") (literal \"/private/etc/resolv.conf\") (literal \"/private/etc/paths\"))\
        (allow file-read-metadata)\
        (allow file-write* (literal \"/dev/null\") (subpath \"{}\"))\
        (allow sysctl-read)\
        (allow process-fork)\
        (allow process-exec){}",
        plugin_profile_path, cache_profile_path,
        if m.permissions.network { "(allow network*)" } else { "" }
    );
    let entry = p.join(&m.entry);
    let mut cmd = Command::new(sandbox);
    cmd.args(["-p", &profile, entry.to_string_lossy().as_ref()]);
    cmd.current_dir(&cache)
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin")
        .env("HOME", &cache)
        .env("TOPFRAME_CACHE", &cache)
        .env("TMPDIR", &cache)
        .env("TMP", &cache)
        .env("TEMP", &cache)
        .env("XDG_CACHE_HOME", &cache)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let env_values: Value = fs::read(p.join(".env.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}));
    for key in &m.environment {
        if let Some(v) = env_values.get(key).and_then(Value::as_str) {
            cmd.env(key, v);
        }
    }
    // Own process group (killed as a whole on timeout), CPU / file size / open file caps on unix.
    crate::platform::proc::own_group(&mut cmd);
    crate::platform::proc::cap_resources(&mut cmd, m.timeout_seconds as u64 + 1, 2 * 1024 * 1024, 32);
    let started = Instant::now();
    let mut child = cmd.spawn().map_err(|e| format!("cannot start plugin: {e}"))?;
    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    // Read through channels, not `join`: a child that left the process group (`setsid`) can hold
    // the pipes open after the run ends, and a join would then wait for it forever.
    let reader = |pipe: Box<dyn std::io::Read + Send>| -> Pipe {
        let sink = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (tx, rx) = std::sync::mpsc::channel();
        let writer = sink.clone();
        thread::spawn(move || {
            let dropped = read_limited(pipe, &writer);
            let _ = tx.send(dropped);
        });
        (sink, rx)
    };
    let (ot, et) = (reader(Box::new(out)), reader(Box::new(err)));
    let deadline = Duration::from_secs(m.timeout_seconds as u64);
    let mut timed_out = false;
    let pid = child.id() as i32;
    let mut leader_status = None;
    let status = loop {
        if leader_status.is_none() {
            leader_status = child.try_wait().map_err(|e| e.to_string())?;
        }
        // Once the script itself has exited its result stands; a background job it left in the group is stopped, not waited for.
        if leader_status.is_some() {
            if crate::platform::proc::group_alive(pid as u32) {
                crate::platform::proc::kill_group(pid as u32, crate::platform::proc::SIGKILL);
            }
            break leader_status;
        }
        if started.elapsed() >= deadline {
            timed_out = true;
            crate::platform::proc::kill_group(pid as u32, crate::platform::proc::SIGKILL);
            leader_status = child.wait().ok();
            break leader_status;
        }
        thread::sleep(Duration::from_millis(30));
    };
    let (stdout, out_dropped) = drained(ot);
    let stdout = redact_secrets(stdout, &env_values);
    let stderr = redact_secrets(drained(et).0, &env_values);
    let cut = cut_notice(out_dropped, &stdout);
    let duration = started.elapsed().as_millis() as u64;
    let exit = status.and_then(|s| s.code());
    let signal = status.as_ref().and_then(crate::platform::proc::exit_signal);
    let stderr_tail: String = stderr.chars().rev().take(1000).collect::<String>().chars().rev().collect();
    if preview {
        return Ok(
            json!({"id":id,"preview":true,"exitCode":exit,"signal":signal,"timedOut":timed_out,"durationMs":duration,"stderr":stderr_tail,"output":stdout,"items":parse_output(&stdout),"truncated":cut["truncated"]}),
        );
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    s["lastRunMs"] = json!(now);
    s["durationMs"] = json!(duration);
    s["exitCode"] = json!(exit);
    s["signal"] = json!(signal);
    s["stderr"] = json!(stderr_tail);
    s["output"] = json!(stdout);
    s["items"] = json!(parse_output(&stdout));
    s["truncated"] = cut["truncated"].clone();
    s["droppedBytes"] = cut["droppedBytes"].clone();
    s["droppedLines"] = cut["droppedLines"].clone();
    if timed_out {
        s["paused"] = json!(true);
    }
    if signal.is_some() {
        s["paused"] = json!(true);
    }
    write_state(&p, &s)?;
    if timed_out {
        return Err(format!("plugin exceeded {} second timeout and was paused", m.timeout_seconds));
    }
    if let Some(signal) = signal {
        return Err(format!("plugin was terminated by signal {signal} and paused"));
    }
    if exit == Some(71) && stderr.starts_with("sandbox-exec:") {
        return Err("macOS sandbox refused plugin execution; no unsandboxed retry was attempted".into());
    }
    Ok(json!({"id":id,"exitCode":exit,"durationMs":duration,"stderr":s["stderr"],"output":stdout,"items":parse_output(&stdout)}))
}

/// Called by an isolated blocking worker; runs enabled plugins only when refresh period elapsed.
pub fn run_due(base: &Path) -> Result<Value, String> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let entries = dirs(base)?;
    let mut results = Vec::new();
    for (p, m) in entries {
        let s = state(&p);
        if !s["enabled"].as_bool().unwrap_or(false) || s["paused"].as_bool().unwrap_or(false) {
            continue;
        }
        let last = s["lastRunMs"].as_u64().unwrap_or(0);
        if now.saturating_sub(last) < m.refresh_seconds as u64 * 1000 {
            continue;
        }
        match run(base, &m.id) {
            Ok(v) => results.push(v),
            Err(e) => results.push(json!({"id":m.id,"error":e})),
        }
    }
    Ok(Value::Array(results))
}

thread_local! {
    static PLUGIN_TRAYS: RefCell<Vec<(String, TrayIcon)>> = const { RefCell::new(Vec::new()) };
    static PLUGIN_TRAY_SNAPSHOT: RefCell<String> = const { RefCell::new(String::new()) };
    static PLUGIN_LINK_TARGETS: RefCell<HashMap<String,String>> = RefCell::new(HashMap::new());
}

fn safe_href(value: &str, allowed_scheme: Option<&str>) -> Option<String> {
    let url = tauri::Url::parse(value).ok()?;
    let ok = matches!(url.scheme(), "http" | "https") || Some(url.scheme()) == allowed_scheme;
    ok.then(|| url.to_string())
}
fn safe_title(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).take(120).collect()
}

/// Plugins whose first output line belongs on the menu bar, in plugin order.
fn bar_plugins(list: &Value) -> Vec<Value> {
    list.as_array()
        .map(|plugins| {
            plugins
                .iter()
                .filter(|p| {
                    p["enabled"].as_bool().unwrap_or(false)
                        && matches!(p["render"].as_str().unwrap_or("both"), "menu-bar" | "both")
                        && p["items"].as_array().is_some_and(|items| {
                            items.iter().any(|i| {
                                !i["separator"].as_bool().unwrap_or(false)
                                    && !safe_title(i["title"].as_str().unwrap_or("")).trim().is_empty()
                            })
                        })
                })
                .take(20)
                // Only what the status item draws: run timings would make every refresh look
                // like a change and rebuild the menu under the user's pointer.
                .map(|p| {
                    json!({
                        "id": p["id"], "name": p["name"], "urlScheme": p["urlScheme"], "items": p["items"]
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Tooltip text, dropdown menu, face image, and whether the face is a template (tints with
/// the menu bar) — everything one plugin's status item needs.
type TrayParts = (String, Menu<Wry>, Image<'static>, bool);

/// Everything one plugin's status item needs: tooltip text, dropdown, and face.
fn tray_parts(app: &AppHandle, id: &str, plugin: &Value) -> tauri::Result<Option<TrayParts>> {
    let name = safe_title(plugin["name"].as_str().unwrap_or(id));
    let Some(lines) = plugin["items"].as_array() else { return Ok(None) };
    let Some(first) = lines
        .iter()
        .find(|line| !line["separator"].as_bool().unwrap_or(false) && !safe_title(line["title"].as_str().unwrap_or("")).trim().is_empty())
    else {
        return Ok(None);
    };
    let top = safe_title(first["title"].as_str().unwrap_or(""));
    // A row may open http(s) or the one scheme this plugin declared, and nothing else.
    let scheme = plugin["urlScheme"].as_str();
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::new(app, &name, false, None::<&str>)?)?;
    let mut ordinal = 0usize;
    for (index, line) in lines.iter().enumerate() {
        if line["separator"].as_bool().unwrap_or(false) {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
            continue;
        }
        let title = safe_title(line["title"].as_str().unwrap_or(""));
        if title.trim().is_empty() {
            continue;
        }
        let href = line["options"]["href"].as_str().and_then(|v| safe_href(v, scheme));
        let item_id = format!("plugin-link:{id}:{index}");
        let item = MenuItem::with_id(app, &item_id, &title, href.is_some(), None::<&str>)?;
        menu.append(&item)?;
        if let Some(url) = href {
            PLUGIN_LINK_TARGETS.with(|links| {
                links.borrow_mut().insert(item_id, url);
            });
        }
        ordinal += 1;
        if ordinal >= 250 {
            break;
        }
    }
    let face = crate::widget::compose(&[crate::widget::Part::Value { text: top.chars().take(24).collect(), reserve: "".into() }]);
    let icon = Image::new_owned(face.rgba, face.w, face.h);
    Ok(Some((name, menu, icon, face.template)))
}

/// Remove every plugin status item. Used when the whole layout has to be re-created.
pub fn reset_trays(app: &AppHandle) {
    PLUGIN_TRAYS.with(|trays| {
        for (_, tray) in trays.borrow_mut().drain(..) {
            app.remove_tray_by_id(tray.id());
        }
    });
    PLUGIN_TRAY_SNAPSHOT.with(|s| s.borrow_mut().clear());
    PLUGIN_LINK_TARGETS.with(|links| links.borrow_mut().clear());
}

/// Remove one plugin's status item, leaving every other item alone.
///
/// Re-creating Top Frame's whole bar at once is what wedged macOS 27's menu bar agent, so
/// `move <plugin> visible` changes exactly the item it was asked about. Returns whether an
/// item was there to remove.
pub fn remove_one(app: &AppHandle, id: &str) -> bool {
    let tray = PLUGIN_TRAYS.with(|trays| {
        let mut trays = trays.borrow_mut();
        let pos = trays.iter().position(|(tid, _)| tid == id)?;
        Some(trays.remove(pos).1)
    });
    let Some(tray) = tray else { return false };
    app.remove_tray_by_id(tray.id());
    // The rows of this plugin's dropdown go with it; other plugins keep their links.
    let prefix = format!("plugin-link:{id}:");
    PLUGIN_LINK_TARGETS.with(|links| links.borrow_mut().retain(|key, _| !key.starts_with(&prefix)));
    true
}

/// Create (or re-create) one plugin's status item and nothing else. Call after `remove_one`
/// and a short pause, so macOS sees one item go and one item arrive rather than a burst.
///
/// An item created while icon hiding is asserted is never placed (it has no window), so the
/// hiding is lifted for the moment the item is made and put back once it is on the bar.
pub fn place_one(app: &AppHandle, list: &Value, id: &str) -> tauri::Result<bool> {
    let visible = bar_plugins(list);
    let order: Vec<&str> = visible.iter().filter_map(|p| p["id"].as_str()).collect();
    let Some(plugin) = visible.iter().find(|p| p["id"].as_str() == Some(id)) else { return Ok(false) };
    let prefix = format!("plugin-link:{id}:");
    PLUGIN_LINK_TARGETS.with(|links| links.borrow_mut().retain(|key, _| !key.starts_with(&prefix)));
    let Some((name, menu, icon, template)) = tray_parts(app, id, plugin)? else { return Ok(false) };
    let mode = crate::hide::mode();
    let lifted = crate::hide::is_active();
    if lifted {
        crate::hide::deactivate();
    }
    let builder = TrayIconBuilder::with_id(format!("plugin-{id}"));
    let builder = if template { builder.icon_templated(icon) } else { builder.icon(icon) };
    let tray = match builder.tooltip(&name).menu(&menu).show_menu_on_left_click(true).build(app) {
        Ok(tray) => tray,
        Err(e) => {
            if lifted {
                crate::app::hide_after_placed(app, mode);
            }
            return Err(e);
        }
    };
    PLUGIN_TRAYS.with(|trays| {
        let mut trays = trays.borrow_mut();
        trays.retain(|(tid, _)| tid != id);
        let at = order
            .iter()
            .position(|other| *other == id)
            .map(|mine| {
                trays.iter().position(|(tid, _)| order.iter().position(|o| o == tid).unwrap_or(usize::MAX) > mine).unwrap_or(trays.len())
            })
            .unwrap_or(trays.len());
        trays.insert(at, (id.to_string(), tray));
    });
    if lifted && mode != crate::hide::Mode::All {
        crate::app::hide_after_placed(app, mode);
    }
    Ok(true)
}

/// Synchronize xbar-style menu bar items from the plugin output snapshot. Call on the main thread.
/// Snapshot comparison avoids touching native status items when output is stable; when only text
/// changed the items are updated in place, because macOS places a re-created item leftmost (under
/// the overflow chevron). Creation order decides where an item lands: the newest item is the
/// leftmost, so plugin items are created before Top Frame's own items to keep them on the visible
/// side of the bar.
pub fn sync_trays(app: &AppHandle, list: &Value) -> tauri::Result<()> {
    let visible = bar_plugins(list);
    let snapshot = serde_json::to_string(&visible).unwrap_or_default();
    if PLUGIN_TRAY_SNAPSHOT.with(|s| *s.borrow() == snapshot) {
        return Ok(());
    }
    PLUGIN_LINK_TARGETS.with(|links| links.borrow_mut().clear());
    let mut wanted = Vec::new();
    for plugin in &visible {
        let id = plugin["id"].as_str().unwrap_or("plugin").to_string();
        if let Some((name, menu, icon, template)) = tray_parts(app, &id, plugin)? {
            wanted.push((id, (name, menu, icon, template)));
        }
    }
    let reuse = PLUGIN_TRAYS.with(|trays| {
        let trays = trays.borrow();
        trays.len() == wanted.len() && trays.iter().zip(wanted.iter()).all(|((id, _), (want, _))| id == want)
    });
    // Items created while icons are hidden are never placed by macOS. Lift the hiding for the
    // moment the new status items are made, then put it back once they are on the bar.
    let mode = crate::hide::mode();
    let lifted = crate::hide::is_active() && !reuse;
    if lifted {
        crate::hide::deactivate();
    }
    if reuse {
        PLUGIN_TRAYS.with(|trays| {
            let trays = trays.borrow();
            for ((_, tray), (_, (name, menu, icon, template))) in trays.iter().zip(wanted) {
                if template {
                    tray.set_icon_templated(Some(icon))?;
                } else {
                    tray.set_icon(Some(icon))?;
                }
                tray.set_menu(Some(menu))?;
                tray.set_tooltip(Some(name))?;
            }
            Ok::<(), tauri::Error>(())
        })?;
    } else {
        reset_trays(app);
        let mut built = Vec::new();
        for (id, (name, menu, icon, template)) in wanted.into_iter().rev() {
            let builder = TrayIconBuilder::with_id(format!("plugin-{id}"));
            let builder = if template { builder.icon_templated(icon) } else { builder.icon(icon) };
            let tray = builder.tooltip(&name).menu(&menu).show_menu_on_left_click(true).build(app)?;
            built.push((id, tray));
        }
        // Stored in display order: the reuse check compares ids position by position.
        built.reverse();
        PLUGIN_TRAYS.with(|trays| *trays.borrow_mut() = built);
        // Created last = leftmost = first into the overflow. Give the built-in items to macOS
        // after the plugin items so the plugins keep the visible end of the bar.
        crate::app::rebuild_own_bar(app);
    }
    PLUGIN_TRAY_SNAPSHOT.with(|s| *s.borrow_mut() = snapshot);
    if lifted && mode != crate::hide::Mode::All {
        crate::app::hide_after_placed(app, mode);
    }
    Ok(())
}

/// Where macOS put each plugin status item, for diagnostics (`topframe plugin_rects`).
pub fn rects() -> Vec<Value> {
    PLUGIN_TRAYS.with(|trays| trays.borrow().iter().map(|(id, tray)| json!({"id": id, "rect": tray.rect().ok().flatten()})).collect())
}

/// Resolve only links validated during the latest tray synchronization.
pub fn link_for_menu_id(id: &str) -> Option<String> {
    PLUGIN_LINK_TARGETS.with(|links| links.borrow().get(id).cloned())
}

/// The URL a plugin's Settings "Open" button should launch: its manifest `open`, or the first
/// dropdown row that carries an `href`. Both are checked against the scheme the plugin declared,
/// so the button can never open anything the dropdown itself could not.
pub fn open_target(base: &Path, id: &str) -> Result<Option<String>, String> {
    let (p, m) = dirs(base)?.into_iter().find(|(_, m)| m.id == id).ok_or("plugin not found")?;
    Ok(open_url(&m, &state(&p)["items"]))
}

/// The one rule for a plugin's Open target, shared by `open_target` and the record Settings reads,
/// so the button is drawn exactly when a click would have something to open.
fn open_url(m: &Manifest, items: &Value) -> Option<String> {
    if let Some(open) = m.open.as_deref() {
        return safe_href(open, m.url_scheme.as_deref());
    }
    items.as_array().and_then(|items| {
        items.iter().find_map(|line| line["options"]["href"].as_str().and_then(|v| safe_href(v, m.url_scheme.as_deref())))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(timeout: u32, environment: &[&str], script: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "topframe-plugin-test-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let source = root.join("source");
        let store = root.join("store");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&store).unwrap();
        crate::platform::proc::set_mode(&root, 0o700).unwrap();
        crate::platform::proc::set_mode(&source, 0o700).unwrap();
        crate::platform::proc::set_mode(&store, 0o700).unwrap();
        let manifest = json!({
            "id":"runner-test", "name":"Runner Test", "entry":"probe.sh",
            "refreshSeconds":60, "timeoutSeconds":timeout, "environment":environment,
            "permissions":{"network":false}, "render":"dashboard"
        });
        fs::write(source.join("plugin.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
        fs::write(source.join("probe.sh"), script).unwrap();
        crate::platform::proc::set_mode(source.join("probe.sh"), 0o700).unwrap();
        (root, source)
    }

    #[test]
    fn bar_plugins_keeps_menu_bar_plugins_in_order() {
        let list = json!([
            {"id":"a","enabled":true,"render":"menu-bar","items":[{"title":"A1"}]},
            {"id":"b","enabled":true,"render":"dropdown","items":[{"title":"B1"}]},
            {"id":"c","enabled":false,"render":"both","items":[{"title":"C1"}]},
            {"id":"d","enabled":true,"render":"both","items":[{"separator":true},{"title":"  "}]},
            {"id":"e","enabled":true,"items":[{"title":"E1"}]}
        ]);
        let picked = bar_plugins(&list);
        let ids: Vec<&str> = picked.iter().filter_map(|p| p["id"].as_str()).collect();
        assert_eq!(ids, ["a", "e"]);
    }

    #[test]
    fn bar_plugins_caps_the_number_of_status_items() {
        let all: Vec<Value> = (0..25).map(|i| json!({"id":format!("p{i}"),"enabled":true,"items":[{"title":"x"}]})).collect();
        assert_eq!(bar_plugins(&Value::Array(all)).len(), 20);
    }

    #[test]
    fn reserved_environment_is_rejected_and_state_files_are_private() {
        assert!(!valid_env_key("DYLD_INSERT_LIBRARIES"));
        assert!(!valid_env_key("LD_PRELOAD"));
        assert!(!valid_env_key("BASH_ENV"));
        assert!(!valid_env_key("PATH"));
        let (root, source) = fixture(5, &["DYLD_INSERT_LIBRARIES"], "#!/bin/sh\nexit 0\n");
        assert!(install(&root.join("store"), source.to_str().unwrap()).is_err());
        let _ = fs::remove_dir_all(root);
    }

    // A loopback server the test owns, so "the sandbox let the plugin out" is proved without
    // needing the internet. It serves one request and records whether anything arrived.
    #[cfg(target_os = "macos")]
    fn serve_once() -> (u16, std::sync::Arc<std::sync::atomic::AtomicBool>, thread::JoinHandle<()>) {
        use std::io::Write as _;
        use std::sync::atomic::{AtomicBool, Ordering};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind a loopback port");
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let hit = std::sync::Arc::new(AtomicBool::new(false));
        let seen = hit.clone();
        let handle = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(6);
            while Instant::now() < deadline {
                match listener.accept() {
                    Ok((mut sock, _)) => {
                        seen.store(true, Ordering::SeqCst);
                        let _ = sock.write_all(b"HTTP/1.0 200 OK\r\nContent-Length: 2\r\n\r\nok");
                        return;
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(25)),
                    Err(_) => return,
                }
            }
        });
        (port, hit, handle)
    }

    // Hashing shells out to a Unix tool, and plugins do not run on Windows.
    #[cfg(unix)]
    #[test]
    fn the_embedded_gallery_is_the_pinned_one_and_its_scripts_match() {
        let index = embedded_gallery().expect("the embedded gallery validates");
        assert_eq!(sha256_bytes(EMBEDDED_GALLERY).unwrap(), GALLERY_INDEX_SHA256, "re-pin the gallery after editing index.json");
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../gallery/plugins");
        for p in index["plugins"].as_array().unwrap() {
            let code = fs::read(dir.join(p["manifest"]["entry"].as_str().unwrap())).unwrap();
            assert_eq!(sha256_bytes(&code).unwrap(), p["sha256"].as_str().unwrap(), "{} changed: update its sha256", p["id"]);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_disk_free_plugin_runs_in_the_sandbox() {
        let (root, _) = fixture(5, &[], "#!/bin/sh\n");
        let base = root.join("store");
        let index = embedded_gallery().unwrap();
        let entry = index["plugins"].as_array().unwrap().iter().find(|p| p["id"] == "disk-free").unwrap();
        let mut manifest: Manifest = serde_json::from_value(entry["manifest"].clone()).unwrap();
        validate_manifest(&mut manifest).unwrap();
        let code = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../gallery/plugins/disk-free.sh")).unwrap();
        stage_and_install(&base, &manifest, &code, "gallery-test").unwrap();
        set_enabled(&base, "disk-free", true).unwrap();
        let out = run(&base, "disk-free").unwrap();
        assert!(out["output"].as_str().unwrap().contains("GB free"), "{out}");
        let _ = fs::remove_dir_all(root);
    }

    // Plugins run inside macOS's sandbox-exec. Elsewhere they refuse to run, by design.
    #[cfg(target_os = "macos")]
    #[test]
    fn installed_script_runs_with_isolated_environment_and_private_outputs() {
        let (port, hit, server) = serve_once();
        let url = format!("{}://127.0.0.1:{port}/", "http");
        let script = format!(
            "#!/bin/sh\n\
[ \"$HOME\" = \"$TOPFRAME_CACHE\" ] && printf 'HOME_OK '\n\
[ \"$PATH\" = '/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin' ] && printf 'PATH_OK '\n\
[ -z \"${{DYLD_INSERT_LIBRARIES:-}}\" ] && printf 'DYLD_CLEAR '\n\
[ -z \"${{LD_PRELOAD:-}}\" ] && printf 'LD_CLEAR '\n\
[ -z \"${{BASH_ENV:-}}\" ] && printf 'BASH_ENV_CLEAR '\n\
if /bin/cat \"$PLUGIN_OUTSIDE_PROBE\" > \"$TOPFRAME_CACHE/readprobe\"; then printf 'OUTSIDE_READ_ALLOWED '; else printf 'OUTSIDE_READ_BLOCKED '; fi\n\
if printf hacked > \"$PLUGIN_OUTSIDE_PROBE\"; then printf 'OUTSIDE_WRITE_ALLOWED '; else printf 'OUTSIDE_WRITE_BLOCKED '; fi\n\
# curl has to be able to start: it loads the system TLS config and writes to /dev/null itself.\n\
if /bin/cat /private/etc/ssl/openssl.cnf > /dev/null 2>&1; then printf 'TLS_CONFIG_READABLE '; else printf 'TLS_CONFIG_BLOCKED '; fi\n\
/bin/cat /private/etc/ssl/openssl.cnf > \"$TOPFRAME_CACHE/tlsprobe\" 2>/dev/null && printf 'TLS_PROBE_OK '\n\
if /usr/bin/curl -q -sS --connect-timeout 1 --max-time 2 -o /dev/null \"{url}\" 2>\"$TOPFRAME_CACHE/net.err\"; then printf 'NETWORK_OPEN '; else printf 'NETWORK_BLOCKED '; fi\n\
printf '%s\\n' \"$PLUGIN_TEST_SECRET\"\n"
        );
        let (root, source) = fixture(5, &["PLUGIN_TEST_SECRET", "PLUGIN_OUTSIDE_PROBE"], &script);
        let base = root.join("store");
        let outside = root.join("outside-secret.txt");
        fs::write(&outside, "outside secret marker").unwrap();
        install(&base, source.to_str().unwrap()).unwrap();
        set_enabled(&base, "runner-test", true).unwrap();
        set_env(&base, "runner-test", &json!({"PLUGIN_TEST_SECRET":"private-test-value","PLUGIN_OUTSIDE_PROBE":outside.to_str().unwrap()}))
            .unwrap();
        let output = run(&base, "runner-test").expect("installed script should run inside sandbox");
        let output = output["output"].as_str().unwrap().to_owned();
        assert!(
            output.contains("HOME_OK PATH_OK DYLD_CLEAR LD_CLEAR BASH_ENV_CLEAR OUTSIDE_READ_BLOCKED OUTSIDE_WRITE_BLOCKED"),
            "unexpected sandbox output: {output}"
        );
        // `curl` could not read the system TLS config before the /private/etc/ssl allowance, so every
        // shell bridge that reached for it died in the loader instead of talking to its service.
        assert!(output.contains("TLS_CONFIG_READABLE"), "the sandbox hid the TLS config: {output}");
        assert!(!output.contains("TLS_CONFIG_BLOCKED"), "the sandbox hid the TLS config: {output}");
        // NETWORK_BLOCKED has to mean the socket was refused, not that curl never started.
        assert!(output.contains("NETWORK_BLOCKED"), "a plugin without network permission got out: {output}");
        let _ = server.join();
        assert!(!hit.load(std::sync::atomic::Ordering::SeqCst), "a plugin without network permission reached the server");
        let _ = fs::remove_dir_all(root);
    }

    // A folder plugin may ask for network access. When it does, the sandbox has to open: the point
    // of the permission is that a bridge can talk to its own service.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_granted_network_permission_reaches_the_network() {
        let (port, hit, server) = serve_once();
        let url = format!("{}://127.0.0.1:{port}/", "http");
        let script = format!(
            "#!/bin/sh\n/usr/bin/curl -q -sS --connect-timeout 2 --max-time 4 -o \"$TOPFRAME_CACHE/body\" -w '%{{http_code}}\\n' \"{url}\" 2>&1\n"
        );
        let (root, source) = fixture(8, &[], &script);
        let mut manifest: Value = serde_json::from_slice(&fs::read(source.join("plugin.json")).unwrap()).unwrap();
        manifest["permissions"] = json!({"network": true});
        fs::write(source.join("plugin.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        assert!(list(&base).unwrap()[0]["permissions"]["network"].as_bool().unwrap());
        set_enabled(&base, "runner-test", true).unwrap();
        let output = run(&base, "runner-test").expect("installed script should run inside sandbox");
        let output = output["output"].as_str().unwrap().to_owned();
        let _ = server.join();
        assert!(hit.load(std::sync::atomic::Ordering::SeqCst), "the plugin never reached the server: {output}");
        assert!(output.contains("200"), "expected the server's status line in: {output}");
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn env_null_clears_a_saved_value_and_blank_keeps_it() {
        let (root, source) = fixture(5, &["A", "B"], "#!/bin/sh\necho ok\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        set_env(&base, "runner-test", &json!({"A": "four", "B": "five"})).unwrap();
        set_env(&base, "runner-test", &json!({"A": null, "B": ""})).unwrap();
        let saved: Value = serde_json::from_slice(&fs::read(base.join("runner-test/.env.json")).unwrap()).unwrap();
        assert_eq!(saved, json!({"B": "five"}));
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn record_names_saved_env_keys_without_their_values() {
        let (root, source) = fixture(5, &["A", "B"], "#!/bin/sh\necho ok\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        set_env(&base, "runner-test", &json!({"A": "secret-value"})).unwrap();
        let listed = list(&base).unwrap();
        let record = listed.as_array().unwrap().iter().find(|r| r["id"] == "runner-test").unwrap();
        assert_eq!(record["envSaved"], json!(["A"]));
        assert!(!record.to_string().contains("secret-value"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    #[cfg(target_os = "macos")] // needs sandbox-exec
    fn timed_out_installed_script_is_killed_and_paused() {
        let (root, source) =
            fixture(1, &[], "#!/bin/sh\n(/bin/sleep 2; printf descendant-survived > \"$TOPFRAME_CACHE/late-marker\") &\nwait\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        set_enabled(&base, "runner-test", true).unwrap();
        let error = run(&base, "runner-test").unwrap_err();
        assert!(error.contains("exceeded 1 second timeout and was paused"));
        let list = list(&base).unwrap();
        assert!(list[0]["paused"].as_bool().unwrap());
        assert!(list[0]["durationMs"].as_u64().unwrap() >= 1_000);
        thread::sleep(Duration::from_millis(2_100));
        assert!(!base.join("runner-test/cache/late-marker").exists(), "timed-out plugin child kept running");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_url_scheme_is_optional_scoped_and_never_a_dangerous_one() {
        let mut good = Manifest {
            id: "w".into(),
            name: "Wrapper".into(),
            entry: "w.sh".into(),
            refresh_seconds: 60,
            timeout_seconds: 5,
            environment: vec![],
            permissions: Permissions::default(),
            render: "menu-bar".into(),
            url_scheme: Some("KIOSK".into()),
            description: None,
            guide: None,
            open: None,
        };
        validate_manifest(&mut good).unwrap();
        assert_eq!(good.url_scheme.as_deref(), Some("kiosk"), "scheme is lowercased");

        for bad in ["file", "data", "javascript", "topframe", "http", "a", "kiosk/../x", "KIOSK X", ""] {
            let mut m = Manifest { url_scheme: Some(bad.into()), ..good.clone() };
            assert!(validate_manifest(&mut m).is_err(), "{bad} should be refused");
        }

        // http(s) always work; a custom scheme only when the plugin declared it.
        assert!(safe_href("https://example.com/x", None).is_some());
        assert!(safe_href("kiosk://open", None).is_none());
        assert!(safe_href("kiosk://open", Some("kiosk")).is_some());
        assert!(safe_href("other://open", Some("kiosk")).is_none());
        assert!(safe_href("topframe://pause", Some("kiosk")).is_none());
        // Nothing else sneaks through.
        assert!(safe_href("javascript:alert(1)", Some("kiosk")).is_none());
        assert!(safe_href("file:///etc/passwd", None).is_none());
    }

    #[test]
    fn a_description_and_guide_are_optional_bounded_and_safe() {
        let mut m = Manifest {
            id: "w".into(),
            name: "Wrapper".into(),
            entry: "w.sh".into(),
            refresh_seconds: 60,
            timeout_seconds: 5,
            environment: vec![],
            permissions: Permissions::default(),
            render: "menu-bar".into(),
            url_scheme: Some("kiosk".into()),
            description: Some("  Kiosk launcher  ".into()),
            guide: Some("https://example.com/guide".into()),
            open: Some("kiosk://open".into()),
        };
        validate_manifest(&mut m).unwrap();
        assert_eq!(m.description.as_deref(), Some("Kiosk launcher"), "description is trimmed");

        // A blank description is normalised away rather than refused.
        let mut blank = Manifest { description: Some("   ".into()), ..m.clone() };
        validate_manifest(&mut blank).unwrap();
        assert!(blank.description.is_none());

        // A guide must be a real link; a description must stay one short line.
        for bad in [
            Manifest { guide: Some("kiosk://open".into()), ..m.clone() },
            Manifest { guide: Some("javascript:alert(1)".into()), ..m.clone() },
            Manifest { description: Some("x".repeat(281)), ..m.clone() },
            Manifest { description: Some("two\nlines".into()), ..m.clone() },
        ] {
            let mut bad = bad;
            assert!(validate_manifest(&mut bad).is_err());
        }

        // `open` may be http(s) or the plugin's own scheme, and nothing else.
        for (value, ok) in [
            ("https://example.com/app", true),
            ("kiosk://open", true),
            ("other://open", false),
            ("topframe://pause", false),
            ("file:///etc/passwd", false),
        ] {
            let mut m = Manifest { open: Some(value.into()), ..m.clone() };
            assert_eq!(validate_manifest(&mut m).is_ok(), ok, "open={value}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_plugins_open_button_follows_its_manifest_or_its_first_row() {
        let base = std::env::temp_dir().join(format!(
            "topframe-open-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&base).unwrap();
        crate::platform::proc::set_mode(&base, 0o700).unwrap();
        // `open` wins outright, even when rows also carry a link.
        let blob = json!({
            "id":"kiosk", "name":"Kiosk", "entry":"kiosk.sh", "refreshSeconds":30,
            "timeoutSeconds":5, "render":"menu-bar", "urlScheme":"kiosk",
            "open":"kiosk://open",
            "script":"#!/bin/sh\nprintf '%s\\n' 'Kiosk idle'\nprintf -- '---\\n'\nprintf 'Open Kiosk | href=other://nope\\n'\n"
        });
        install_paste(&base, &blob.to_string()).unwrap();
        assert_eq!(open_target(&base, "kiosk").unwrap().as_deref(), Some("kiosk://open"));

        // Without `open`, the first row that carries a valid href is used — and an href that the
        // plugin's own scheme does not cover is skipped rather than exposed.
        let bare = json!({
            "id":"plain", "name":"Plain", "entry":"plain.sh", "refreshSeconds":30,
            "timeoutSeconds":5, "render":"menu-bar",
            "script":"#!/bin/sh\nprintf '%s\\n' 'Plain'\nprintf -- '---\\n'\nprintf 'Go | href=javascript:alert(1)\\n'\nprintf 'Docs | href=https://example.com/docs\\n'\n"
        });
        install_paste(&base, &bare.to_string()).unwrap();
        set_enabled(&base, "plain", true).unwrap();
        run(&base, "plain").unwrap();
        assert_eq!(open_target(&base, "plain").unwrap().as_deref(), Some("https://example.com/docs"));

        // A row in a scheme the plugin did not declare is no target, and the record says so too.
        let undeclared = json!({
            "id":"undeclared", "name":"Undeclared", "entry":"undeclared.sh", "refreshSeconds":30,
            "timeoutSeconds":5, "render":"menu-bar",
            "script":"#!/bin/sh\nprintf '%s\\n' 'Undeclared'\nprintf -- '---\\n'\nprintf 'Open | href=kiosk://open\\n'\n"
        });
        install_paste(&base, &undeclared.to_string()).unwrap();
        set_enabled(&base, "undeclared", true).unwrap();
        run(&base, "undeclared").unwrap();
        assert_eq!(open_target(&base, "undeclared").unwrap(), None);
        let records = list(&base).unwrap();
        let record_of = |id: &str| records.as_array().unwrap().iter().find(|p| p["id"] == id).unwrap().clone();
        assert!(record_of("undeclared")["openTarget"].is_null());
        assert_eq!(record_of("plain")["openTarget"], "https://example.com/docs");

        // A plugin whose rows carry nothing openable reports so, and an unknown id is an error.
        let quiet = json!({
            "id":"quiet", "name":"Quiet", "entry":"quiet.sh", "refreshSeconds":30,
            "timeoutSeconds":5, "render":"menu-bar", "script":"#!/bin/sh\nprintf '%s\\n' 'Quiet'\n"
        });
        install_paste(&base, &quiet.to_string()).unwrap();
        assert_eq!(open_target(&base, "quiet").unwrap(), None);
        assert!(open_target(&base, "missing").is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_folder_install_starts_disabled_without_the_folders_own_state_or_secrets() {
        let (root, source) = fixture(5, &["PLUGIN_TEST_SECRET"], "#!/bin/sh\necho hi\n");
        fs::write(source.join(".topframe-state.json"), r#"{"enabled":true}"#).unwrap();
        fs::write(source.join(".env.json"), r#"{"PLUGIN_TEST_SECRET":"shipped"}"#).unwrap();
        fs::write(source.join(".running"), "").unwrap();
        fs::create_dir(source.join("cache")).unwrap();
        fs::write(source.join("cache").join("old"), "x").unwrap();
        let base = root.join("store");
        let made = install(&base, source.to_str().unwrap()).unwrap();
        assert_eq!(made["enabled"], false, "a folder must not arrive enabled");
        let dir = base.join("runner-test");
        assert!(dir.join("probe.sh").is_file());
        for name in RUNTIME_FILES {
            assert!(!dir.join(name).exists(), "{name} was copied from the source folder");
        }
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_pasted_plugin_installs_disabled_then_runs_and_prints_a_menu_bar_line() {
        let base = std::env::temp_dir().join(format!(
            "topframe-paste-run-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&base).unwrap();
        crate::platform::proc::set_mode(&base, 0o700).unwrap();
        let blob = json!({
            "id":"kiosk", "name":"Kiosk", "entry":"kiosk.sh", "refreshSeconds":30,
            "timeoutSeconds":5, "render":"menu-bar", "urlScheme":"kiosk",
            "script":"#!/bin/sh\nprintf '%s\\n' 'Kiosk idle'\nprintf -- '---\\n'\nprintf 'Open Kiosk | href=kiosk://open\\n'\n"
        });
        install_paste(&base, &blob.to_string()).unwrap();
        // A pasted plugin is inert until it is enabled on purpose.
        assert!(run(&base, "kiosk").is_err(), "a pasted plugin must not run while disabled");
        set_enabled(&base, "kiosk", true).unwrap();
        let out = run(&base, "kiosk").expect("an enabled pasted plugin should run");
        let items = out["items"].as_array().cloned().unwrap_or_default();
        assert_eq!(items[0]["title"], "Kiosk idle");
        assert!(items[1]["separator"].as_bool().unwrap_or(false));
        assert_eq!(items[2]["title"], "Open Kiosk");
        assert_eq!(items[2]["options"]["href"], "kiosk://open");
        // The declared scheme reaches the record the tray and the dashboard read.
        assert_eq!(list(&base).unwrap()[0]["urlScheme"], "kiosk");
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn a_child_that_leaves_the_process_group_cannot_hang_the_run() {
        let base = std::env::temp_dir().join(format!(
            "topframe-setsid-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&base).unwrap();
        crate::platform::proc::set_mode(&base, 0o700).unwrap();
        let blob = json!({
            "id":"escape", "name":"Escape", "entry":"escape.sh", "refreshSeconds":30, "timeoutSeconds":2, "render":"menu-bar",
            // The background child keeps stdout open in a session of its own.
            "script":"#!/bin/sh\necho hi\n/usr/bin/perl -MPOSIX -e 'setsid(); sleep 20' &\n"
        });
        install_paste(&base, &blob.to_string()).unwrap();
        set_enabled(&base, "escape", true).unwrap();
        let t0 = Instant::now();
        #[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
        let out = run(&base, "escape");
        assert!(t0.elapsed() < Duration::from_secs(8), "the run waited for an escaped child: {:?}", t0.elapsed());
        #[cfg(target_os = "macos")]
        assert!(
            out.expect("the script exited cleanly")["output"].as_str().is_some_and(|o| o.contains("hi")),
            "the output printed before the escape was lost"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_bare_code_writes_the_standard_bridge_locally() {
        let base = std::env::temp_dir().join(format!(
            "topframe-code-test-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&base).unwrap();
        crate::platform::proc::set_mode(&base, 0o700).unwrap();

        let made = install_code(&base, "kiosk").unwrap();
        assert_eq!(made["id"], "kiosk");
        assert_eq!(made["name"], "Kiosk");
        assert_eq!(made["render"], "menu-bar");
        assert_eq!(made["urlScheme"], "kiosk");
        assert_eq!(made["enabled"], false);
        assert_eq!(made["permissions"]["network"], false);

        let dir = base.join("kiosk");
        let script = fs::read_to_string(dir.join("kiosk.sh")).unwrap();
        assert!(script.starts_with("#!/bin/sh\n"), "script:\n{script}");
        assert!(script.contains("\"$BIN\" state"), "script:\n{script}");
        assert!(script.contains("href=kiosk://open"), "script:\n{script}");
        assert!(script.contains("Kiosk not installed"), "script:\n{script}");
        #[cfg(unix)]
        assert_eq!(crate::platform::proc::mode_bits(&fs::metadata(dir.join("kiosk.sh")).unwrap()) & 0o777, 0o700);
        eprintln!("--- generated bridge ---\n{script}--- end ---");

        // A hyphenated code reads as two words.
        assert_eq!(install_code(&base, "build-status").unwrap()["name"], "Build Status");

        // The same code twice is refused, like every other install path.
        assert!(install_code(&base, "kiosk").is_err());

        // Bad codes, and names that are not usable schemes, are refused.
        for bad in ["", "x", "two words", "kiosk/x", "http", "9lives"] {
            assert!(install_code(&base, bad).is_err(), "{bad} should be refused");
        }

        // `install` routes a bare word (with padding) to the code path, not the gallery.
        assert_eq!(install(&base, "  widget  ").unwrap()["id"], "widget");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_pasted_plugin_writes_its_own_script_and_is_refused_the_second_time() {
        let base = std::env::temp_dir().join(format!(
            "topframe-paste-test-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&base).unwrap();
        crate::platform::proc::set_mode(&base, 0o700).unwrap();

        let blob = json!({
            "id":"pasted", "name":"Pasted", "entry":"go.sh", "refreshSeconds":60,
            "timeoutSeconds":5, "render":"menu-bar", "urlScheme":"pasted",
            "script":"#!/bin/sh\necho hello\n"
        });
        let made = install_paste(&base, &blob.to_string()).unwrap();
        assert_eq!(made["id"], "pasted");
        assert_eq!(made["enabled"], false);
        assert_eq!(made["permissions"]["network"], false);
        // The install result has the same shape as `list`, down to the declared scheme.
        assert_eq!(made["urlScheme"], "pasted");
        assert_eq!(made["items"], Value::Null);
        let dir = base.join("pasted");
        assert!(dir.join("plugin.json").is_file() && dir.join("go.sh").is_file());
        #[cfg(unix)]
        assert_eq!(crate::platform::proc::mode_bits(&fs::metadata(dir.join("go.sh")).unwrap()) & 0o777, 0o700);
        // The script is not left inside the manifest we wrote.
        let written: Value = serde_json::from_slice(&fs::read(dir.join("plugin.json")).unwrap()).unwrap();
        assert!(written.get("script").is_none());
        // And the installed plugin is a normal, listable plugin.
        assert_eq!(list(&base).unwrap()[0]["id"], "pasted");

        // Re-installing the same id is refused, like every other install path.
        assert!(install_paste(&base, &blob.to_string()).is_err());
        // A paste with no script, or one that asks for the network, is refused.
        assert!(install_paste(&base, &json!({"id":"x","name":"X","entry":"x.sh"}).to_string()).is_err());
        assert!(install_paste(
            &base,
            &json!({"id":"n","name":"N","entry":"n.sh","permissions":{"network":true},"script":"#!/bin/sh\n"}).to_string()
        )
        .is_err());
        // The same blob through `install`, which is what the CLI and the UI call.
        assert!(install(&base, blob.to_string().as_str()).is_err(), "id already taken");
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_script_that_exits_cleanly_with_a_background_job_is_not_paused() {
        let (root, source) = fixture(5, &[], "#!/bin/sh\necho done\nsleep 5 &\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        set_enabled(&base, "runner-test", true).unwrap();
        let t0 = Instant::now();
        let out = run(&base, "runner-test").expect("a clean exit is not a timeout");
        assert!(t0.elapsed() < Duration::from_secs(4), "the run waited for the background job: {:?}", t0.elapsed());
        assert_eq!(out["exitCode"], 0);
        assert!(out["output"].as_str().is_some_and(|o| o.contains("done")));
        assert_eq!(list(&base).unwrap()[0]["paused"], false);
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn the_bridge_shows_only_the_first_state_line_and_never_probes_home() {
        let dir = std::env::temp_dir().join(format!(
            "topframe-bridge-test-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join(".local/bin")).unwrap();
        // The probe is pointed at a fake binary; the code is unique, so no real app shares the name.
        let fake = dir.join("probe-x");
        let script_for = |probe: &Path| {
            let text = bridge_script("probe-x", "Probe X")
                .replace("/usr/local/bin/probe-x", probe.to_str().unwrap())
                .replace("/opt/homebrew/bin/probe-x", dir.join("none").to_str().unwrap());
            let path = dir.join("bridge.sh");
            fs::write(&path, text).unwrap();
            let out = std::process::Command::new("/bin/sh").arg(&path).env("HOME", &dir).output().unwrap();
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        // Blank lines before the state line, and extra lines after it, do not reach the menu bar.
        fs::write(&fake, "#!/bin/sh\nprintf '\\n\\nProbe X 3 | color=red\\nsecond row\\n'\n").unwrap();
        crate::platform::proc::set_mode(&fake, 0o700).unwrap();
        assert_eq!(script_for(&fake), "Probe X 3 | color=red\n---\nOpen Probe X | href=probe-x://open\n");
        // A reply that is only blank lines falls back to the unavailable text.
        fs::write(&fake, "#!/bin/sh\nprintf '\\n  \\n'\n").unwrap();
        assert!(script_for(&fake).starts_with("Probe X unavailable\n---\n"));
        // A binary in the real HOME is not probed: the sandbox cannot run it from there.
        let home_bin = dir.join(".local/bin/probe-x");
        fs::write(&home_bin, "#!/bin/sh\necho from home\n").unwrap();
        crate::platform::proc::set_mode(&home_bin, 0o700).unwrap();
        assert!(script_for(&dir.join("missing")).starts_with("Probe X not installed\n---\n"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupt_environment_file_is_an_error_and_is_left_alone() {
        let base = std::env::temp_dir().join(format!(
            "topframe-env-test-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&base).unwrap();
        crate::platform::proc::set_mode(&base, 0o700).unwrap();
        let blob = json!({
            "id":"envfile", "name":"Env File", "entry":"go.sh", "refreshSeconds":60, "timeoutSeconds":5,
            "render":"menu-bar", "environment":["TOKEN"], "script":"#!/bin/sh\necho hi\n"
        });
        install_paste(&base, &blob.to_string()).unwrap();
        let path = base.join("envfile").join(".env.json");
        fs::write(&path, "{ not json").unwrap();
        assert!(set_env(&base, "envfile", &json!({"TOKEN":"abcd"})).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
        // With no file yet, the first save simply writes it.
        fs::remove_file(&path).unwrap();
        set_env(&base, "envfile", &json!({"TOKEN":"abcd"})).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()["TOKEN"], "abcd");
        // Values under four characters are refused, so redaction cannot rewrite ordinary output.
        assert!(set_env(&base, "envfile", &json!({"TOKEN":"1"})).is_err());
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()["TOKEN"], "abcd");
        let _ = fs::remove_dir_all(&base);
    }

    fn scratch(label: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "topframe-{label}-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&base).unwrap();
        crate::platform::proc::set_mode(&base, 0o700).unwrap();
        base
    }

    #[test]
    fn unknown_manifest_keys_warn_and_a_near_miss_names_its_key() {
        let base = scratch("warn");
        let blob = json!({
            "id":"typo", "name":"Typo", "entry":"typo.sh", "refreshSeconds":60, "timeoutSeconds":5,
            "render":"menu-bar", "urlscheme":"typo", "colour":"red", "script":"#!/bin/sh\necho hi\n"
        });
        let made = install_paste(&base, &blob.to_string()).expect("unknown keys never block an install");
        let warnings: Vec<&str> = made["warnings"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(warnings.iter().any(|w| w.contains("\"urlscheme\"") && w.contains("did you mean \"urlScheme\"")), "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("\"colour\"") && !w.contains("did you mean")), "{warnings:?}");
        // The misspelt key was ignored, exactly as the warning says.
        assert!(made["urlScheme"].is_null());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn output_past_the_byte_cap_is_counted_and_flagged() {
        let sink = std::sync::Mutex::new(Vec::new());
        let dropped = read_limited(std::io::repeat(b'x').take(40 * 1024), &sink);
        assert_eq!(sink.lock().unwrap().len(), OUTPUT_LIMIT);
        assert_eq!(dropped, 40 * 1024 - OUTPUT_LIMIT);
        let notice = cut_notice(dropped, &"x".repeat(OUTPUT_LIMIT));
        assert_eq!(notice["truncated"], true);
        assert_eq!(notice["droppedBytes"], 8192);
        assert_eq!(cut_notice(0, "a\nb\n")["truncated"], false);
        assert_eq!(cut_notice(0, &"line\n".repeat(600))["droppedLines"], 100);
    }

    #[test]
    fn the_bridge_preview_is_the_script_that_gets_installed() {
        let base = scratch("bridge-preview");
        let shown = code_preview("kiosk").unwrap();
        assert_eq!(shown["entry"], "kiosk.sh");
        install_code(&base, "kiosk").unwrap();
        assert_eq!(fs::read_to_string(base.join("kiosk/kiosk.sh")).unwrap(), shown["script"].as_str().unwrap());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn an_exported_plugin_pastes_back_to_the_same_manifest_without_saved_values() {
        let base = scratch("export");
        let blob = json!({
            "id":"exp", "name":"Export", "entry":"exp.sh", "refreshSeconds":60, "timeoutSeconds":5,
            "render":"menu-bar", "environment":["TOKEN"], "script":"#!/bin/sh\necho hi\n"
        });
        install_paste(&base, &blob.to_string()).unwrap();
        set_env(&base, "exp", &json!({"TOKEN":"secret-value"})).unwrap();
        fs::write(base.join("exp/.topframe-state.json"), br#"{"enabled":true,"output":"history"}"#).unwrap();
        let out = export(&base, "exp").unwrap();
        let text = out["json"].as_str().unwrap();
        assert!(!text.contains("secret-value") && !text.contains("history"), "{text}");
        assert_eq!(out["network"], false);
        let copy = scratch("export-copy");
        install_paste(&copy, text).expect("the exported JSON installs through install_paste");
        let original = serde_json::to_value(checked_manifest(&base.join("exp")).unwrap()).unwrap();
        let again = serde_json::to_value(checked_manifest(&copy.join("exp")).unwrap()).unwrap();
        assert_eq!(original, again);
        let _ = fs::remove_dir_all(base);
        let _ = fs::remove_dir_all(copy);
    }

    #[test]
    fn a_network_plugin_exports_with_the_flag_and_paste_refuses_it() {
        let (root, source) = fixture(5, &[], "#!/bin/sh\necho hi\n");
        let mut manifest: Value = serde_json::from_slice(&fs::read(source.join("plugin.json")).unwrap()).unwrap();
        manifest["permissions"] = json!({"network": true});
        fs::write(source.join("plugin.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
        install(&root.join("store"), source.to_str().unwrap()).unwrap();
        let out = export(&root.join("store"), "runner-test").unwrap();
        assert_eq!(out["network"], true);
        assert!(install_paste(&root.join("paste"), out["json"].as_str().unwrap()).is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn an_update_replaces_the_package_and_keeps_env_state_and_enabled() {
        let base = scratch("update");
        let v1 = json!({"id":"upd","name":"Upd","entry":"upd.sh","refreshSeconds":60,"timeoutSeconds":5,"render":"menu-bar","environment":["TOKEN"],"script":"#!/bin/sh\necho one\n"});
        install_paste(&base, &v1.to_string()).unwrap();
        set_env(&base, "upd", &json!({"TOKEN":"kept-value"})).unwrap();
        set_enabled(&base, "upd", true).unwrap();
        let v2 = json!({"id":"upd","name":"Upd Two","entry":"upd.sh","refreshSeconds":60,"timeoutSeconds":5,"render":"menu-bar","environment":["TOKEN"],"script":"#!/bin/sh\necho two\n"});
        let made = update(&base, &v2.to_string()).unwrap();
        assert_eq!(made["name"], "Upd Two");
        assert_eq!(made["enabled"], true);
        assert_eq!(fs::read_to_string(base.join("upd/upd.sh")).unwrap(), "#!/bin/sh\necho two\n");
        let env: Value = serde_json::from_slice(&fs::read(base.join("upd/.env.json")).unwrap()).unwrap();
        assert_eq!(env["TOKEN"], "kept-value");
        // A package that fails its check leaves the installed version as it was.
        let bad = json!({"id":"upd","name":"Upd Three","entry":"upd.sh","refreshSeconds":60,"timeoutSeconds":5,"render":"menu-bar","script":"  \n"});
        assert!(update(&base, &bad.to_string()).is_err());
        assert_eq!(list(&base).unwrap()[0]["name"], "Upd Two");
        let absent = json!({"id":"absent","name":"Absent","entry":"a.sh","script":"#!/bin/sh\n"});
        assert!(update(&base, &absent.to_string()).is_err(), "updating needs an installed plugin");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn moving_a_menu_bar_plugin_stores_an_order_and_no_order_stays_alphabetical() {
        let base = scratch("order");
        for id in ["alpha", "bravo", "charlie"] {
            let blob = json!({"id":id,"name":id,"entry":"x.sh","refreshSeconds":60,"timeoutSeconds":5,"render":"menu-bar","script":"#!/bin/sh\necho hi\n"});
            install_paste(&base, &blob.to_string()).unwrap();
        }
        let ids = |list: Value| list.as_array().unwrap().iter().filter_map(|p| p["id"].as_str().map(str::to_owned)).collect::<Vec<_>>();
        assert_eq!(ids(list(&base).unwrap()), ["alpha", "bravo", "charlie"]);
        assert_eq!(move_plugin(&base, "charlie", true).unwrap()["moved"], true);
        assert_eq!(ids(list(&base).unwrap()), ["alpha", "charlie", "bravo"]);
        assert_eq!(move_plugin(&base, "alpha", true).unwrap()["moved"], false, "already first");
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_preview_runs_a_disabled_plugin_once_and_reports_a_timeout_without_pausing() {
        let base = scratch("preview");
        let blob = json!({"id":"peek","name":"Peek","entry":"peek.sh","refreshSeconds":60,"timeoutSeconds":5,"render":"menu-bar","script":"#!/bin/sh\necho peeked\necho oops >&2\n"});
        install_paste(&base, &blob.to_string()).unwrap();
        let out = preview(&base, "peek").expect("a disabled plugin can be previewed");
        assert!(out["output"].as_str().unwrap().contains("peeked"));
        assert!(out["stderr"].as_str().unwrap().contains("oops"));
        assert_eq!(list(&base).unwrap()[0]["enabled"], false);
        assert!(!base.join("peek/.topframe-state.json").exists(), "a preview writes no state");
        let slow = json!({"id":"slow","name":"Slow","entry":"slow.sh","refreshSeconds":60,"timeoutSeconds":1,"render":"menu-bar","script":"#!/bin/sh\n/bin/sleep 5\n"});
        install_paste(&base, &slow.to_string()).unwrap();
        let out = preview(&base, "slow").unwrap();
        assert_eq!(out["timedOut"], true);
        assert!(list(&base).unwrap().as_array().unwrap().iter().all(|p| p["paused"] == false));
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_gallery_says_it_needs_macos_instead_of_a_tool_error() {
        assert_eq!(gallery().unwrap_err(), GALLERY_MACOS_ONLY);
    }
}
