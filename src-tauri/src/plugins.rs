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
    /// Names from `environment` whose values are not secret (a port, a ticker, a unit): any length is
    /// accepted, they are shown in Settings, and they are not redacted from the output.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plain_settings: Vec<String>,
    /// How Settings names each variable, and one line on what goes in. Without it the bare name is shown.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub setting_info: std::collections::BTreeMap<String, SettingInfo>,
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
    /// Store metadata: how well the plugin works out of the box, 1–5 (5 = a local read with
    /// nothing to set up). Shown in Settings › Plugins so a choice is informed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<u8>,
    /// Store metadata: peak memory one run adds, in MB, measured from `/usr/bin/time -l`. A plugin
    /// is a short script that exits; it keeps no process alive, so it adds no RAM between runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ram_mb: Option<u32>,
    /// Store metadata: the name of one of the app's line icons, drawn as the store tile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Store metadata: one of `CATEGORIES`, used for the store's category chips.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

/// What Settings shows for one variable instead of its bare name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SettingInfo {
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hint: String,
}

/// A store icon name: 1-24 of `a-z`, `0-9` and `-`.
fn valid_icon_name(i: &str) -> bool {
    (1..=24).contains(&i.len()) && i.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Store categories, in the order the store shows them.
pub const CATEGORIES: [&str; 7] = ["system", "battery", "network", "developer", "security", "data", "ai"];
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
    /// Read-only access to the recorded history in the app's own data directory, not to the settings.
    /// Off by default, and never a write: a plugin that could rewrite the recordings would make
    /// every reading in the app untrustworthy, so the sandbox opens `file-read*` for it only.
    #[serde(default)]
    pub data: bool,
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
    m.quality = m.quality.map(|q| q.clamp(1, 5));
    m.ram_mb = m.ram_mb.map(|mb| mb.min(2048));
    // An icon is the name of one of the app's line icons (like `batt`). Anything else, such as an
    // emoji from an older manifest, is dropped and the store draws its generic plug instead.
    m.icon = m.icon.take().map(|i| i.trim().to_string()).filter(|i| valid_icon_name(i));
    m.category = m.category.take().map(|c| c.trim().to_ascii_lowercase()).filter(|c| CATEGORIES.contains(&c.as_str()));
    if m.environment.len() > 32 || m.environment.iter().any(|k| !valid_env_key(k)) {
        return Err("environment must list at most 32 safe variable names".into());
    }
    if let Some(name) = m.plain_settings.iter().find(|name| !m.environment.contains(name)) {
        return Err(format!("plainSettings names {name}, which is not in environment"));
    }
    for (name, info) in &mut m.setting_info {
        if !m.environment.contains(name) {
            return Err(format!("settingInfo names {name}, which is not in environment"));
        }
        info.label = info.label.trim().to_string();
        info.hint = info.hint.trim().to_string();
        let long = |text: &str, most: usize| text.chars().count() > most || text.chars().any(char::is_control);
        if info.label.is_empty() || long(&info.label, 40) || long(&info.hint, 160) {
            return Err(format!("settingInfo for {name} needs a label of at most 40 characters, and a hint of at most 160"));
        }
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
    ok_start
        && ok_body
        && !matches!(scheme, "http" | "https" | "file" | "data" | "javascript" | "blob" | "topframe" | "topframe-lid" | "barwatch")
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
            | "TOPFRAME_CONFIG_DIR"
            | "TOPFRAME_STATUS"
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
    "plainSettings",
    "settingInfo",
    "permissions",
    "render",
    "urlScheme",
    "description",
    "guide",
    "open",
    "script",
    "quality",
    "ramMb",
    "icon",
    "category",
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
        Ok(status) if status.success() => match fs::metadata(&path) {
            Ok(meta) if meta.len() > max_bytes => Err("gallery asset exceeds size limit".into()),
            _ => fs::read(&path).map_err(|e| e.to_string()),
        },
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
        if manifest.id != id || manifest.entry != file || manifest.permissions.network || manifest.permissions.data {
            return Err("gallery plugin manifest does not match pinned asset or asks for network/recordings".into());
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

/// How long a failed gallery fetch is remembered before the next attempt. A good answer is kept
/// for the life of the process (the index is byte-pinned); a failure is retried after this.
const GALLERY_RETRY: std::time::Duration = std::time::Duration::from_secs(300);
type GalleryCache = std::sync::OnceLock<std::sync::Mutex<Option<(std::time::Instant, Result<Value, String>)>>>;
static GALLERY_CACHE: GalleryCache = std::sync::OnceLock::new();

/// The pinned index. The fetch is a network round trip (and used to run on every call, which made
/// opening Settings lag for as long as curl took), so the result is cached: a success forever, a
/// failure for `GALLERY_RETRY`. Remote bytes must equal the embedded, SHA-pinned index.
pub fn gallery() -> Result<Value, String> {
    // The pinned check and the download use /usr/bin/shasum and /usr/bin/curl, which only macOS has.
    if !cfg!(target_os = "macos") {
        return Err(GALLERY_MACOS_ONLY.into());
    }
    let cache = GALLERY_CACHE.get_or_init(|| std::sync::Mutex::new(None));
    let now = std::time::Instant::now();
    {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, result)) = guard.as_ref() {
            if result.is_ok() || now.duration_since(*at) < GALLERY_RETRY {
                return result.clone();
            }
        }
    }
    let fresh = fetch_gallery();
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((now, fresh.clone()));
    fresh
}

fn fetch_gallery() -> Result<Value, String> {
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
/// A bundled plugin id installs from the copy that ships with the app: no download at all.
pub fn install_gallery(base: &Path, source: &str) -> Result<Value, String> {
    if let Some(result) = install_bundled(base, source) {
        return result;
    }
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
    let installed = all(base);
    if let Some(entries) = index["plugins"].as_array_mut() {
        for entry in entries.iter_mut() {
            let Some(id) = entry["manifest"]["id"].as_str() else { continue };
            let Some((p, m, _)) = installed.iter().find(|(_, m, _)| m.id == id) else { continue };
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
    if is_running(&dst) {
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
    // Any case: on a Mac's usual disk `Check.sh` and `check.sh` are one file, the one just written.
    if let Some(old) = old_entry.filter(|old| !old.eq_ignore_ascii_case(&manifest.entry)) {
        let _ = fs::remove_file(dst.join(old));
    }
    // The menu bar item shows the manifest's name and links.
    touched(dst);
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
        plain_settings: vec![],
        setting_info: Default::default(),
        permissions: Permissions::default(),
        render: "menu-bar".into(),
        url_scheme: Some(code.clone()),
        description: None,
        guide: None,
        open: None,
        quality: None,
        ram_mb: None,
        icon: None,
        category: None,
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
    // A pasted blob is code from somewhere else, so it gets the same refusal as the gallery: it can
    // never be handed the recordings, which are the evidence every reading in the app rests on.
    if manifest.permissions.network || manifest.permissions.data {
        return Err("a pasted plugin cannot ask for network access or to read your recordings; install a folder if you need it".into());
    }
    Ok((manifest, script, warnings))
}

/// An installed plugin as one pasteable JSON object: its manifest fields and its script. Saved
/// environment values, run history and state are never included. A plugin with more than one file
/// cannot be carried in one paste, so it is refused rather than exported without the rest.
pub fn export(base: &Path, id: &str) -> Result<Value, String> {
    let (p, m) = installed(base, id)?;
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

/// The plugin folders in the store. A name with a leading dot is a copy an update is working on.
fn folders(base: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(root(base)) else { return vec![] };
    rd.flatten()
        .filter(|ent| !ent.file_name().to_string_lossy().starts_with('.') && ent.file_type().is_ok_and(|t| t.is_dir()))
        .map(|ent| ent.path())
        .collect()
}

/// The installed plugin `id`. Its folder has the same name, so the others are read only when that one
/// does not hold it.
fn installed(base: &Path, id: &str) -> Result<(PathBuf, Manifest), String> {
    let own = root(base).join(id);
    if valid_id(id) && fs::symlink_metadata(&own).is_ok_and(|m| m.is_dir()) {
        if let Some(m) = checked_manifest(&own).ok().filter(|m| m.id == id) {
            return Ok((own, m));
        }
    }
    all(base).into_iter().find(|(_, m, _)| m.id == id).map(|(p, m, _)| (p, m)).ok_or_else(|| "plugin not found".into())
}

/// Every working plugin with its folder and saved state, in menu bar order.
fn all(base: &Path) -> Vec<(PathBuf, Manifest, Value)> {
    let read = |p: PathBuf| checked_manifest(&p).ok().map(|m| (state(&p), m)).map(|(s, m)| (p, m, s));
    let mut out: Vec<_> = folders(base).into_iter().filter_map(read).collect();
    // A stored menu bar order comes first; plugins without one keep alphabetical order after it.
    out.sort_by_cached_key(|(_, m, s)| (s["order"].as_u64().unwrap_or(u64::MAX), m.name.to_lowercase()));
    out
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
    // Replaced whole: a half-written state file reads as "off", and the plugin would quietly stop.
    crate::history::replace_file(&path, &path, &serde_json::to_vec(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    touched(p);
    Ok(())
}
/// The saved values of a plugin's variables.
fn saved_env(p: &Path) -> serde_json::Map<String, Value> {
    fs::read(p.join(".env.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn record(p: &Path, m: &Manifest) -> Value {
    record_of(p, m, &state(p))
}
fn record_of(p: &Path, m: &Manifest, s: &Value) -> Value {
    let mut plain = saved_env(p);
    // The granted variables that hold a saved value, by name only: the values stay in `.env.json`.
    let env_saved: Vec<&String> = m.environment.iter().filter(|key| plain.contains_key(key.as_str())).collect();
    let env_saved = json!(env_saved);
    // The saved values Settings may show: only those the manifest calls plain.
    plain.retain(|key, _| m.plain_settings.contains(key));
    json!({"id":m.id,"name":m.name,"enabled":s["enabled"].as_bool().unwrap_or(false),"refreshSeconds":m.refresh_seconds,"timeoutSeconds":m.timeout_seconds,"render":m.render,"urlScheme":m.url_scheme,"description":m.description,"guide":m.guide,"open":m.open,"openTarget":open_url(m, &s["items"]),"permissions":{"network":m.permissions.network,"data":m.permissions.data},"envKeys":m.environment,"envSaved":env_saved,"plainSettings":m.plain_settings,"settingInfo":m.setting_info,"settings":plain,"lastRunMs":s["lastRunMs"],"durationMs":s["durationMs"],"exitCode":s["exitCode"],"signal":s["signal"],"stderr":s["stderr"],"output":s["output"],"items":s["items"],"paused":s["paused"].as_bool().unwrap_or(false),"order":s["order"],"truncated":s["truncated"].as_bool().unwrap_or(false),"droppedBytes":s["droppedBytes"],"droppedLines":s["droppedLines"],"cacheBytes":cache_bytes(&p.join("cache"))})
}
/// Where the plugins that ship with Top Frame are read from. `TOPFRAME_PLUGINS_DIR` overrides it
/// (the sandbox and tests use that); a bundled app keeps them in Contents/Resources/plugins, and a
/// development build reads the repo's own `plugins/` folder.
pub fn bundled_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TOPFRAME_PLUGINS_DIR") {
        let p = PathBuf::from(p);
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        // Top Frame.app/Contents/MacOS/barwatch -> Contents/Resources/plugins
        if let Some(contents) = exe.parent().and_then(|p| p.parent()) {
            let p = contents.join("Resources").join("plugins");
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugins");
    repo.is_dir().then_some(repo)
}

/// The bundled plugins, read once per folder: it only changes when the app is updated.
fn bundled_manifests() -> std::sync::Arc<Vec<(PathBuf, Manifest)>> {
    type Bundled = Option<(PathBuf, std::sync::Arc<Vec<(PathBuf, Manifest)>>)>;
    static CACHE: std::sync::Mutex<Bundled> = std::sync::Mutex::new(None);
    let Some(dir) = bundled_dir() else { return Default::default() };
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, known)) = cache.as_ref().filter(|(from, _)| *from == dir) {
        return known.clone();
    }
    let Ok(rd) = fs::read_dir(&dir) else { return Default::default() };
    let mut out: Vec<(PathBuf, Manifest)> = rd
        .flatten()
        .map(|ent| ent.path())
        .filter(|p| p.is_dir() && !p.is_symlink())
        .filter_map(|p| checked_manifest(&p).ok().map(|m| (p, m)))
        .collect();
    out.sort_by_key(|a| a.1.name.to_lowercase());
    let out = std::sync::Arc::new(out);
    *cache = Some((dir, out.clone()));
    out
}

fn store_entry(m: &Manifest) -> Value {
    json!({
        "id": m.id, "name": m.name, "description": m.description, "render": m.render,
        "refreshSeconds": m.refresh_seconds, "timeoutSeconds": m.timeout_seconds,
        "permissions": {"network": m.permissions.network, "data": m.permissions.data},
        "envKeys": m.environment, "plainSettings": m.plain_settings, "settingInfo": m.setting_info, "guide": m.guide, "open": m.open,
        "quality": m.quality, "ramMb": m.ram_mb, "icon": m.icon, "category": m.category,
    })
}

/// The store's entries are built once per bundled folder (38 manifests + READMEs + 38 SVG
/// previews takes tens of milliseconds with debug assertions on, and every Plugins open asked for
/// them again). The folder only changes when the app is updated, so a path-keyed cache is enough.
static STORE_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<(PathBuf, Value)>>> = std::sync::OnceLock::new();

/// The plugin store: every plugin that ships with Top Frame. No network is touched here: each
/// entry comes from the bundled copy's manifest, its README and a preview drawn from the README's
/// sample output. Legacy checksum-pinned gallery entries stay available through `gallery()`.
pub fn store_entries() -> Value {
    let key = bundled_dir().unwrap_or_default();
    let cache = STORE_CACHE.get_or_init(|| std::sync::Mutex::new(None));
    {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((dir, value)) = guard.as_ref() {
            if *dir == key {
                return value.clone();
            }
        }
    }
    let value = build_store_entries();
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, value.clone()));
    value
}

fn build_store_entries() -> Value {
    let out: Vec<Value> = bundled_manifests()
        .iter()
        .map(|(dir, m)| {
            let readme = read_readme(dir);
            let mut e = store_entry(m);
            e["bundled"] = json!(true);
            // The store lists only plugins that ship with the app and pass `scripts/plugin-lint.sh`
            // in CI, so every entry is verified; folders, pasted JSON and gallery ids installed by
            // hand are not. A plugin is a short-lived child process and adds nothing to the app's
            // own memory; `ramMb` stays the measured peak of one run.
            e["verified"] = json!(true);
            e["addsRamMb"] = json!(0);
            e["license"] = json!("GPL-3.0-or-later");
            e["preview"] = json!(preview_svg(m, &sample_output(&readme)));
            e
        })
        .collect();
    Value::Array(out)
}

/// The README of a bundled plugin (for the store's detail page). At most 48 KiB of text; missing
/// files answer an empty string rather than an error, so a plugin without a README still opens.
pub fn readme(id: &str) -> Result<Value, String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') {
        return Err("invalid plugin id".into());
    }
    let bundled = bundled_manifests();
    let (dir, _) = bundled.iter().find(|(_, m)| m.id == id).ok_or("no bundled plugin with that id")?;
    Ok(json!({"id": id, "text": read_readme(dir)}))
}

fn read_readme(dir: &Path) -> String {
    let Ok(bytes) = fs::read(dir.join("README.md")) else { return String::new() };
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(48 * 1024)]).to_string();
    text.replace("\r\n", "\n")
}

/// The first fenced block under a `## Sample output` heading in a README. Empty when there is one.
pub fn sample_output(readme: &str) -> Vec<String> {
    let mut after_heading = false;
    let mut in_block = false;
    let mut lines = Vec::new();
    for line in readme.lines() {
        let t = line.trim_start();
        if !in_block {
            if t.starts_with("## Sample output") {
                after_heading = true;
            } else if after_heading && t.starts_with("```") {
                in_block = true;
            } else if after_heading && t.starts_with("## ") {
                break;
            }
        } else if t.starts_with("```") {
            break;
        } else {
            lines.push(line.trim_end().to_string());
        }
    }
    lines.truncate(8);
    lines
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// A small preview image for the store, as SVG: the first sample line as the menu bar chip and the
/// next rows as dashboard rows. Purely illustrative of what the plugin prints, from its own README.
pub fn preview_svg(m: &Manifest, sample: &[String]) -> String {
    let bar_raw = sample.first().map(String::as_str).unwrap_or(&m.name);
    let bar: String =
        if bar_raw.chars().count() > 24 { bar_raw.chars().take(23).collect::<String>() + "\u{2026}" } else { bar_raw.to_string() };
    let chip_w = 26 + bar.chars().count() as i32 * 7;
    let chip_x = 616 - chip_w;
    let mut rows = String::new();
    for (i, line) in sample.iter().skip(1).filter(|l| l.trim() != "---" && !l.trim().is_empty()).take(5).enumerate() {
        let text: String = if line.chars().count() > 64 { line.chars().take(63).collect::<String>() + "\u{2026}" } else { line.clone() };
        let y = 132 + i as i32 * 30;
        rows.push_str(&format!(
            r##"<circle cx="48" cy="{ry}" r="3" fill="#5aa8ff"/><text x="62" y="{y}" font-family="ui-monospace,Menlo,monospace" font-size="14" fill="#e7e9ee">{t}</text>"##,
            ry = y - 4,
            y = y,
            t = xml_escape(&text)
        ));
    }
    let stars = "★".repeat(m.quality.unwrap_or(0) as usize);
    let foot = [if stars.is_empty() { None } else { Some(stars) }, m.category.clone(), m.ram_mb.map(|mb| format!("~{mb} MB per run"))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  ·  ");
    let name = xml_escape(&m.name);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="380" viewBox="0 0 640 380" role="img" aria-label="{name} preview"><defs><linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1f232b"/><stop offset="1" stop-color="#111318"/></linearGradient><linearGradient id="ac" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#5aa8ff"/><stop offset="1" stop-color="#7c6cff"/></linearGradient></defs><path d="M36 0h568c32.76 0 36 3.24 36 36v308c0 32.76 -3.24 36 -36 36h-568c-32.76 0 -36 -3.24 -36 -36v-308c0 -32.76 3.24 -36 36 -36z" fill="url(#bg)"/><path d="M35.2 1h569.6c31.12 0 34.2 3.08 34.2 34.2v309.6c0 31.12 -3.08 34.2 -34.2 34.2h-569.6c-31.12 0 -34.2 -3.08 -34.2 -34.2v-309.6c0 -31.12 3.08 -34.2 34.2 -34.2z" fill="none" stroke="#ffffff22"/><path d="M37 18h566c15.47 0 17 1.53 17 17c0 15.47 -1.53 17 -17 17h-566c-15.47 0 -17 -1.53 -17 -17c0 -15.47 1.53 -17 17 -17z" fill="#ffffff0d"/><text x="38" y="40" font-family="-apple-system,Helvetica,Arial,sans-serif" font-size="12" fill="#aab1bd">Top Frame</text><path d="M{chip_l} 24h{chip_mid}c10 0 11 1 11 11c0 10 -1 11 -11 11h-{chip_mid}c-10 0 -11 -1 -11 -11c0 -10 1 -11 11 -11z" fill="url(#ac)"/><text x="{chip_tx}" y="39" font-family="-apple-system,Helvetica,Arial,sans-serif" font-size="12" font-weight="600" fill="#0b1220">{bar}</text><path d="M45.2 66h549.6c22.93 0 25.2 2.27 25.2 25.2v201.6c0 22.93 -2.27 25.2 -25.2 25.2h-549.6c-22.93 0 -25.2 -2.27 -25.2 -25.2v-201.6c0 -22.93 2.27 -25.2 25.2 -25.2z" fill="#ffffff08" stroke="#ffffff14"/><text x="40" y="96" font-family="-apple-system,Helvetica,Arial,sans-serif" font-size="11" letter-spacing="1.5" fill="#8b93a1">DASHBOARD ROWS</text>{rows}<text x="24" y="348" font-family="-apple-system,Helvetica,Arial,sans-serif" font-size="15" font-weight="700" fill="#e7e9ee">{name}</text><text x="24" y="366" font-family="-apple-system,Helvetica,Arial,sans-serif" font-size="11" fill="#8b93a1">{foot}</text><text x="616" y="348" text-anchor="end" font-family="-apple-system,Helvetica,Arial,sans-serif" font-size="11" fill="#8b93a1">topframe plugin</text></svg>"##,
        name = name,
        chip_l = chip_x + 11,
        chip_mid = chip_w - 22,
        chip_tx = chip_x + 13,
        bar = xml_escape(&bar),
        rows = rows,
        foot = xml_escape(&foot),
    )
}

/// Installs a bundled plugin by id from the copy that ships with the app; `None` when the id is not
/// one of them, so the caller can fall through to the pinned gallery index. Installing over an
/// existing copy is a reinstall: the files are replaced by the app's, but the user's saved env
/// values and run state are carried across, so a reinstall does not forget their settings. A copy that
/// asks for a permission the installed one did not have is left switched off: switching it on is the
/// user's consent, and an update must not take that for granted.
fn install_bundled(base: &Path, id: &str) -> Option<Result<Value, String>> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id == "." || id == ".." {
        return None;
    }
    let path = bundled_manifests().iter().find(|(_, m)| m.id == id)?.0.clone();
    let dst = base.join(id);
    if !dst.is_dir() {
        return Some(install_dir(base, &path));
    }
    // Read again, not from the list: it decides whether the copy about to be installed needs consent.
    let new = match checked_manifest(&path) {
        Ok(new) => new,
        Err(e) => return Some(Err(e)),
    };
    if is_running(&dst) {
        return Some(Err("wait for plugin run to finish before updating it".into()));
    }
    // An installed copy too broken to read counts as one without permissions.
    let had = checked_manifest(&dst).map(|old| old.permissions).unwrap_or_default();
    let asks = new_permissions(&had, &new.permissions);
    let keep: Vec<(String, Vec<u8>)> = [".env.json", ".topframe-state.json"]
        .iter()
        .filter_map(|name| fs::read(dst.join(name)).ok().map(|bytes| ((*name).to_string(), bytes)))
        .collect();
    // Reinstall without destroying the working copy first (Astra F4): build the replacement in a
    // staging folder beside it, restore the user's saved env/state there, then swap. Any failed
    // copy or write leaves the installed plugin and its settings untouched.
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tag = format!("{}-{nanos}", std::process::id());
    let stage = base.join(format!(".reinstall-{id}-{tag}"));
    let _ = fs::remove_dir_all(&stage);
    if let Err(e) = fs::create_dir_all(&stage) {
        return Some(Err(e.to_string()));
    }
    let result = (|| -> Result<(), String> {
        install_dir(&stage, &path)?;
        let staged = stage.join(id);
        for (name, bytes) in &keep {
            let mut f = crate::platform::proc::with_mode(fs::OpenOptions::new().write(true).create(true).truncate(true), 0o600)
                .open(staged.join(name))
                .map_err(|e| e.to_string())?;
            f.write_all(bytes).map_err(|e| e.to_string())?;
        }
        if !asks.is_empty() {
            let mut s = state(&staged);
            s["enabled"] = json!(false);
            write_state(&staged, &s)?;
        }
        let old = base.join(format!(".previous-{id}-{tag}"));
        let _ = fs::remove_dir_all(&old);
        fs::rename(&dst, &old).map_err(|e| e.to_string())?;
        if let Err(e) = fs::rename(&staged, &dst) {
            let _ = fs::rename(&old, &dst);
            return Err(e.to_string());
        }
        let _ = fs::remove_dir_all(&old);
        Ok(())
    })();
    let _ = fs::remove_dir_all(&stage);
    touched(&dst);
    // Re-read the record after restoring the files, so the reply already shows the kept state.
    Some(result.and_then(|()| checked_manifest(&dst)).map(|m| {
        let mut made = record(&dst, &m);
        made["newPermissions"] = json!(asks);
        made
    }))
}

pub fn list(base: &Path) -> Result<Value, String> {
    let bundled = bundled_manifests();
    let mut out: Vec<Value> = all(base)
        .iter()
        .map(|(p, m, s)| {
            let mut r = record_of(p, m, s);
            if let Some((dir, new)) = bundled.iter().find(|(_, b)| b.id == m.id) {
                // Installing the id again is the update; it keeps the saved values and the state.
                let same = fs::read(p.join(&m.entry)).ok() == fs::read(dir.join(&new.entry)).ok()
                    && serde_json::to_value(m).ok() == serde_json::to_value(new).ok();
                r["updateAvailable"] = json!(!same);
                r["newPermissions"] = json!(new_permissions(&m.permissions, &new.permissions));
            }
            r
        })
        .collect();
    out.extend(broken_entries(base));
    Ok(Value::Array(out))
}

/// What the menu bar needs of every plugin. Read after each run, so it skips what only Settings shows.
pub fn bar_list(base: &Path) -> Value {
    all(base)
        .into_iter()
        .map(|(_, m, mut s)| {
            let on = s["enabled"].as_bool().unwrap_or(false);
            json!({"id": m.id, "name": m.name, "enabled": on, "render": m.render, "urlScheme": m.url_scheme, "items": s["items"].take()})
        })
        .collect()
}

/// What `new` asks for and the installed `old` did not have.
fn new_permissions(o: &Permissions, n: &Permissions) -> Vec<&'static str> {
    [("network", n.network && !o.network), ("data", n.data && !o.data)].into_iter().filter(|p| p.1).map(|p| p.0).collect()
}

/// Plugin folders whose manifest or entry is unreadable (#B17). They are listed with `broken: true`
/// and the reason, so an installed plugin that goes bad stays visible with its Remove button
/// instead of quietly disappearing from the store.
fn broken_entries(base: &Path) -> Vec<Value> {
    let mut out = vec![];
    for p in folders(base) {
        if let Err(e) = checked_manifest(&p) {
            let id = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            out.push(json!({"id": id, "name": id, "broken": true, "error": e, "enabled": false, "output": null, "items": [], "cacheBytes": cache_bytes(&p.join("cache"))}));
        }
    }
    out.sort_by(|a, b| a["id"].as_str().unwrap_or("").cmp(b["id"].as_str().unwrap_or("")));
    out
}

/// Bytes held by a plugin's cache folder. Symlinks are not followed and never counted, so a link
/// planted inside the cache cannot make the size (or a clear) reach outside it.
pub fn cache_bytes(dir: &Path) -> u64 {
    let Ok(rd) = fs::read_dir(dir) else { return 0 };
    let mut total = 0;
    for ent in rd.flatten() {
        let Ok(meta) = fs::symlink_metadata(ent.path()) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            total += cache_bytes(&ent.path());
        } else if meta.is_file() {
            total += meta.len();
        }
    }
    total
}

/// What a plugin's cache may hold before the next run trims it. Plugin output is capped at 64 KiB,
/// so 16 MiB is plenty for any plugin that caches responses; past it, the oldest files go first.
pub const CACHE_CAP: u64 = 16 * 1024 * 1024;

/// Keeps the cache under `CACHE_CAP` by deleting its oldest files first. Called before every run;
/// returns the bytes removed. Errors are swallowed: a cache that cannot be trimmed must not stop
/// the plugin from running.
fn trim_cache(dir: &Path) -> u64 {
    fn walk(d: &Path, out: &mut Vec<(std::time::SystemTime, u64, PathBuf)>) {
        if let Ok(rd) = fs::read_dir(d) {
            for ent in rd.flatten() {
                let Ok(meta) = fs::symlink_metadata(ent.path()) else { continue };
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_dir() {
                    walk(&ent.path(), out);
                } else if meta.is_file() {
                    out.push((meta.modified().unwrap_or(std::time::UNIX_EPOCH), meta.len(), ent.path()));
                }
            }
        }
    }
    let mut files = Vec::new();
    walk(dir, &mut files);
    let mut total: u64 = files.iter().map(|(_, n, _)| *n).sum();
    let mut removed = 0u64;
    if total > CACHE_CAP {
        files.sort_by_key(|(t, _, _)| *t);
        for (_, n, path) in files {
            if total <= CACHE_CAP {
                break;
            }
            if fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(n);
                removed += n;
            }
        }
    }
    removed
}

/// Unticks the cache of one plugin (#B7): the button beside the plugin's cache size in the store.
/// Refuses symlinks inside the cache, the same as `run`.
pub fn clear_cache(base: &Path, id: &str) -> Result<Value, String> {
    if !valid_id(id) {
        return Err("invalid plugin id".into());
    }
    let p = root(base).join(id);
    if !p.is_dir() {
        return Err("plugin not found".into());
    }
    if is_running(&p) {
        return Err("wait for plugin run to finish before clearing its cache".into());
    }
    let cache = p.join("cache");
    if fs::symlink_metadata(&cache).is_ok_and(|m| m.file_type().is_symlink() || !m.is_dir()) {
        return Err("plugin cache path is not a regular directory".into());
    }
    let before = cache_bytes(&cache);
    if cache.is_dir() {
        fs::remove_dir_all(&cache).map_err(|e| e.to_string())?;
    }
    // Put the empty folder back with the same private mode `run` gives it.
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    crate::platform::proc::set_mode(&cache, 0o700).map_err(|e| e.to_string())?;
    Ok(json!({"id": id, "cleared_bytes": before}))
}
/// Move a menu bar plugin one place up or down among the menu bar plugins. Every plugin's position
/// is then stored as `order` in its state file, so the new order survives a restart.
pub fn move_plugin(base: &Path, id: &str, up: bool) -> Result<Value, String> {
    let mut all = all(base);
    let bar = |m: &Manifest| matches!(m.render.as_str(), "menu-bar" | "both");
    let at = all.iter().position(|(_, m, _)| m.id == id).ok_or("plugin not found")?;
    if !bar(&all[at].1) {
        return Err("only menu bar plugins can be moved".into());
    }
    let neighbour = if up {
        all[..at].iter().rposition(|(_, m, _)| bar(m))
    } else {
        all[at + 1..].iter().position(|(_, m, _)| bar(m)).map(|i| at + 1 + i)
    };
    let Some(other) = neighbour else { return Ok(json!({"id":id,"moved":false})) };
    all.swap(at, other);
    for (i, (p, ..)) in all.iter().enumerate() {
        // Read again: a run may have finished since the list was made.
        let mut s = state(p);
        if s["order"] != json!(i) {
            s["order"] = json!(i);
            write_state(p, &s)?;
        }
    }
    Ok(json!({"id":id,"moved":true}))
}
pub fn remove(base: &Path, id: &str) -> Result<Value, String> {
    // A broken plugin can carry a folder name that is not a valid id (#B17); any one path component
    // is removable, never a path that could leave `plugins/`.
    if !valid_id(id) && (id.is_empty() || id.len() > 64 || id == "." || id == ".." || id.contains(['/', '\\']) || id.contains('\0')) {
        return Err("invalid plugin id".into());
    }
    let p = root(base).join(id);
    if !p.is_dir() {
        return Err("plugin not found".into());
    }
    if is_running(&p) {
        return Err("stop plugin before removing it".into());
    }
    let removed = fs::remove_dir_all(&p);
    touched(&p);
    removed.map_err(|e| e.to_string())?;
    Ok(json!({"removed":id}))
}
pub fn set_enabled(base: &Path, id: &str, enabled: bool) -> Result<Value, String> {
    let (p, m) = installed(base, id)?;
    if is_running(&p) {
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
    let (p, m) = installed(base, id)?;
    if is_running(&p) {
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
        if !value.is_empty() && value.chars().count() < 4 && !m.plain_settings.contains(key) {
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
    // What it shows belongs to the old settings, and its next turn can be hours away: it is due now.
    let mut s = state(&p);
    if s["enabled"].as_bool().unwrap_or(false) {
        s["lastRunMs"] = json!(0);
        write_state(&p, &s)?;
    }
    Ok(json!({"saved":true}))
}

struct RunLock(PathBuf);
impl Drop for RunLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
/// Whether a run holds the lock at `path`. A run lasts 30 s at most, so a lock older than a minute, or
/// one dated in the future, was left by a crash and must not block the plugin for good.
fn lock_live(path: &Path) -> bool {
    fs::metadata(path).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|age| age <= Duration::from_secs(60)))
}
fn is_running(p: &Path) -> bool {
    lock_live(&p.join(".running"))
}
fn acquire_run_lock(p: &Path) -> Result<RunLock, String> {
    let path = p.join(".running");
    for _ in 0..2 {
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(RunLock(path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if !lock_live(&path) {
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
fn redact_secrets(mut text: String, values: &Value, plain: &[String]) -> String {
    if let Some(vars) = values.as_object() {
        let mut secrets: Vec<&str> =
            vars.iter().filter(|(k, _)| !plain.contains(k)).filter_map(|(_, v)| v.as_str()).filter(|s| !s.is_empty()).collect();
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
    let (p, m) = installed(base, id)?;
    let p = fs::canonicalize(p).map_err(|e| format!("cannot resolve installed plugin path: {e}"))?;
    let _run_lock = acquire_run_lock(&p)?;
    if !preview {
        let s = state(&p);
        if !s["enabled"].as_bool().unwrap_or(false) {
            return Err("enable plugin before running".into());
        }
        if s["paused"].as_bool().unwrap_or(false) {
            return Err("plugin paused after exceeding its runtime budget".into());
        }
    }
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
    let _ = trim_cache(&cache);
    let quote_path = |path: &Path| path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    let cache_profile_path = quote_path(&cache);
    let plugin_profile_path = quote_path(&p);
    // The recordings live in the app's data directory, one level above `plugins/` (see the callers
    // in app.rs). A plugin that declared the data permission may read them; the profile adds no
    // write rule, so the history it reads is still the history the user recorded.
    let data_dir = m.permissions.data.then(|| {
        let parent = base.parent().unwrap_or(base);
        fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf())
    });
    // The same folder holds what no recording is: the other plugins with their saved keys, the clipboard
    // history (also a damaged one that was moved aside), the scratchpad, the MCP token, and the settings with
    // their copies, which hold webhook addresses and secrets. The last matching rule wins, so the plugin's own folder is opened again.
    let read_data = data_dir
        .as_ref()
        .map(|d| {
            let d = quote_path(d);
            format!(
                "(allow file-read* (subpath \"{d}\"))\
                (deny file-read-data (subpath \"{d}/plugins\") (literal \"{d}/clipboard.json\") (literal \"{d}/clipboard.json.bad\") (literal \"{d}/scratchpad.txt\") (literal \"{d}/mcp.token\") \
                (literal \"{d}/settings.json\") (literal \"{d}/settings.json.bad\") (literal \"{d}/settings.json.unknown\") (subpath \"{d}/settings-backups\"))\
                (allow file-read-data (subpath \"{plugin_profile_path}\"))"
            )
        })
        .unwrap_or_default();
    let profile = format!(
        "(version 1)(deny default)\
        (allow file-read* (literal \"/\") (subpath \"/System\") (subpath \"/usr\") (subpath \"/bin\") (subpath \"/sbin\") (subpath \"/dev\") (subpath \"/private/var/db/dyld\") (subpath \"/private/var/db/timezone\") (subpath \"/opt/homebrew/bin\") (subpath \"/opt/homebrew/lib\") (subpath \"/opt/homebrew/opt\") (subpath \"/opt/homebrew/Cellar\") (subpath \"{}\") (subpath \"/private/etc/ssl\") (literal \"/private/etc/hosts\") (literal \"/private/etc/resolv.conf\") (literal \"/private/etc/paths\") (literal \"/private/etc/localtime\"))\
        (allow file-read-metadata)\
        (allow file-write* (literal \"/dev/null\") (subpath \"{}\"))\
        (allow sysctl-read)\
        (allow process-fork)\
        (allow process-exec){}{}",
        plugin_profile_path, cache_profile_path,
        if m.permissions.network { "(allow network*)" } else { "" },
        read_data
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
    // Set here rather than left to the manifest: a plugin must not be able to point the app's
    // recordings somewhere it chose. `blocked_env_key` also refuses the key from a manifest.
    if let Some(d) = &data_dir {
        cmd.env("TOPFRAME_CONFIG_DIR", d);
        // The app's own last readings: the sandbox keeps a script from most of these.
        if let Some(status) = STATUS.get().and_then(|read| read()) {
            cmd.env("TOPFRAME_STATUS", status.to_string());
        }
    }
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
    // Looked at often at first, as most scripts are done in a blink, then less and less.
    let mut pause = Duration::from_millis(5);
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
        thread::sleep(pause.min(deadline.saturating_sub(started.elapsed())));
        pause = (pause * 2).min(Duration::from_millis(100));
    };
    let (stdout, out_dropped) = drained(ot);
    let stdout = redact_secrets(stdout, &env_values, &m.plain_settings);
    let stderr = redact_secrets(drained(et).0, &env_values, &m.plain_settings);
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
    // Read now, not before the run: the plugin may have been moved in the menu bar meanwhile.
    let mut s = state(&p);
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

/// When a plugin that is on last ran and how often it runs (ms), with the times of the files that say so.
#[derive(Clone, Copy)]
struct Turn {
    read: [Option<SystemTime>; 2],
    /// `None` while the plugin is off or paused.
    last_every: Option<(u64, u64)>,
}
static TURNS: std::sync::Mutex<std::collections::BTreeMap<PathBuf, Turn>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// How long until the plugin in `p` is due, `None` while it is off. A state file holds the whole output of
/// the last run, so it is read again only when it was written.
fn due_in(p: &Path, now: u64) -> Option<u64> {
    let time = |f: PathBuf| fs::metadata(f).and_then(|m| m.modified()).ok();
    let read = [time(state_path(p)), time(p.join("plugin.json"))];
    let known = TURNS.lock().unwrap_or_else(|e| e.into_inner()).get(p).copied().filter(|t| t.read == read);
    let last_every = match known {
        Some(turn) => turn.last_every,
        None => {
            let s = state(p);
            let on = s["enabled"].as_bool().unwrap_or(false) && !s["paused"].as_bool().unwrap_or(false);
            // A broken plugin is not remembered: what is wrong may be put right without touching these files.
            let every = if on { u64::from(checked_manifest(p).ok()?.refresh_seconds) * 1000 } else { 0 };
            let last_every = on.then(|| (s["lastRunMs"].as_u64().unwrap_or(0), every));
            TURNS.lock().unwrap_or_else(|e| e.into_inner()).insert(p.to_path_buf(), Turn { read, last_every });
            last_every
        }
    };
    let (last, every) = last_every?;
    // A clock set back must not stop a plugin until the old time comes round again.
    Some(if last > now { 0 } else { (last + every).saturating_sub(now) })
}

/// Called by an isolated blocking worker; runs enabled plugins only when refresh period elapsed.
/// Answers whether any did, and how long until the next one is due (`None`: none is on).
pub fn run_due(base: &Path) -> (bool, Option<Duration>) {
    let now = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let folders = folders(base);
    TURNS.lock().unwrap_or_else(|e| e.into_inner()).retain(|p, _| p.parent() != Some(root(base)) || folders.contains(p));
    let mut ran = false;
    for p in &folders {
        if due_in(p, now()) == Some(0) {
            let Ok(m) = checked_manifest(p) else { continue };
            let _ = run(base, &m.id);
            ran = true;
        }
    }
    (ran, folders.iter().filter_map(|p| due_in(p, now())).min().map(Duration::from_millis))
}

/// Puts back or clears what an update that was cut short left behind: a `.previous-` copy is the plugin
/// itself when its folder is gone. Copies of this very process belong to an update that may be running.
/// Called once at start-up.
pub fn tidy(base: &Path) {
    let Ok(rd) = fs::read_dir(root(base)) else { return };
    for ent in rd.flatten().filter(|ent| ent.file_type().is_ok_and(|t| t.is_dir())) {
        let name = ent.file_name().to_string_lossy().into_owned();
        // `.previous-<id>-<pid>-<time>`: an id may hold dashes itself.
        let mut parts = name.rsplitn(3, '-');
        let (Some(_), Some(pid), Some(rest)) = (parts.next(), parts.next(), parts.next()) else { continue };
        if pid == std::process::id().to_string() {
            continue;
        }
        if let Some(id) = rest.strip_prefix(".previous-").filter(|id| valid_id(id)) {
            let own = root(base).join(id);
            if !own.exists() && fs::rename(ent.path(), &own).is_ok() {
                continue;
            }
        } else if !rest.starts_with(".reinstall-") {
            continue;
        }
        let _ = fs::remove_dir_all(ent.path());
    }
}

/// What `TOPFRAME_STATUS` holds, set at start-up. `None` until there is a first sample.
pub static STATUS: std::sync::OnceLock<Box<dyn Fn() -> Option<Value> + Send + Sync>> = std::sync::OnceLock::new();

/// Set by every state change and removal, so the menu bar items are compared only after one.
static CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn take_changed() -> bool {
    CHANGED.swap(false, std::sync::atomic::Ordering::Relaxed)
}
/// `take_changed` without taking it.
pub fn changed() -> bool {
    CHANGED.load(std::sync::atomic::Ordering::Relaxed)
}
/// The plugin in folder `p` was changed: its menu bar item is looked at again, and so is when it runs next.
/// Called after the change, so whoever looks finds it.
fn touched(p: &Path) {
    TURNS.lock().unwrap_or_else(|e| e.into_inner()).retain(|known, _| known.file_name() != p.file_name());
    CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// One plugin's status item.
struct PluginTray {
    id: String,
    tray: TrayIcon,
    /// What it shows, as `bar_plugins` gave it.
    shows: Value,
}

thread_local! {
    static PLUGIN_TRAYS: RefCell<Vec<PluginTray>> = const { RefCell::new(Vec::new()) };
    static PLUGIN_LINK_TARGETS: RefCell<HashMap<String,String>> = RefCell::new(HashMap::new());
}

/// Forgets the links of one plugin's dropdown.
fn drop_links(id: &str) {
    let prefix = format!("plugin-link:{id}:");
    PLUGIN_LINK_TARGETS.with(|links| links.borrow_mut().retain(|key, _| !key.starts_with(&prefix)));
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

/// Everything one plugin's status item needs: tooltip text, dropdown menu and face.
type TrayParts = (String, Menu<Wry>, crate::widget::Img);

/// What `plugin` puts on the bar. Its dropdown's links replace the ones it had.
fn tray_parts(app: &AppHandle, id: &str, plugin: &Value) -> tauri::Result<Option<TrayParts>> {
    drop_links(id);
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
    menu.append(&MenuItem::new(app, crate::fmt::menu_text(&name), false, None::<&str>)?)?;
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
        let item = MenuItem::with_id(app, &item_id, crate::fmt::menu_text(&title), href.is_some(), None::<&str>)?;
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
    Ok(Some((name, menu, face)))
}

/// Puts a new status item on the bar.
fn build_tray(app: &AppHandle, id: &str, (name, menu, face): TrayParts) -> tauri::Result<TrayIcon> {
    let (template, icon) = (face.template, Image::new_owned(face.rgba, face.w, face.h));
    let builder = TrayIconBuilder::with_id(format!("plugin-{id}"));
    let builder = if template { builder.icon_templated(icon) } else { builder.icon(icon) };
    builder.tooltip(&name).menu(&menu).show_menu_on_left_click(true).build(app)
}

/// Remove every plugin status item. Used when the whole layout has to be re-created.
fn reset_trays(app: &AppHandle) {
    PLUGIN_TRAYS.with(|trays| {
        for shown in trays.borrow_mut().drain(..) {
            app.remove_tray_by_id(shown.tray.id());
        }
    });
    PLUGIN_LINK_TARGETS.with(|links| links.borrow_mut().clear());
}

/// Remove one plugin's status item, leaving every other item alone.
///
/// Re-creating Top Frame's whole bar at once is what wedged macOS 27's menu bar agent, so
/// `move <plugin> visible` changes exactly the item it was asked about. Returns whether an
/// item was there to remove.
pub fn remove_one(app: &AppHandle, id: &str) -> bool {
    let shown = PLUGIN_TRAYS.with(|trays| {
        let mut trays = trays.borrow_mut();
        let pos = trays.iter().position(|shown| shown.id == id)?;
        Some(trays.remove(pos))
    });
    let Some(shown) = shown else { return false };
    app.remove_tray_by_id(shown.tray.id());
    // The rows of this plugin's dropdown go with it; other plugins keep their links.
    drop_links(id);
    true
}

/// Create (or re-create) one plugin's status item and nothing else. Call after `remove_one`
/// and a short pause, so macOS sees one item go and one item arrive rather than a burst.
pub fn place_one(app: &AppHandle, list: &Value, id: &str) -> tauri::Result<bool> {
    let visible = bar_plugins(list);
    let order: Vec<&str> = visible.iter().filter_map(|p| p["id"].as_str()).collect();
    let Some(plugin) = visible.iter().find(|p| p["id"].as_str() == Some(id)) else { return Ok(false) };
    let Some(parts) = tray_parts(app, id, plugin)? else { return Ok(false) };
    placing(app, || {
        let shown = PluginTray { id: id.to_string(), tray: build_tray(app, id, parts)?, shows: plugin.clone() };
        PLUGIN_TRAYS.with(|trays| {
            let mut trays = trays.borrow_mut();
            trays.retain(|t| t.id != id);
            let place = |of: &str| order.iter().position(|o| *o == of);
            let at = place(id).and_then(|mine| trays.iter().position(|t| place(&t.id).is_none_or(|other| other > mine)));
            let at = at.unwrap_or(trays.len());
            trays.insert(at, shown);
        });
        Ok(true)
    })
}

/// Runs `make`, which creates status items, and sees to it that macOS places them when an allow-list is held.
fn placing<T>(app: &AppHandle, make: impl FnOnce() -> tauri::Result<T>) -> tauri::Result<T> {
    let made = make();
    if crate::hide::is_active() {
        crate::app::hide_after_placed(app, crate::hide::mode());
    }
    made
}

/// Synchronize xbar-style menu bar items from the plugin output snapshot. Call on the main thread.
/// Only an item whose plugin says something else is touched, and in place, because macOS places a
/// re-created item leftmost (under the overflow chevron). Creation order decides where an item lands: the
/// newest item is the leftmost, so plugin items are created before Top Frame's own items to keep them on
/// the visible side of the bar.
pub fn sync_trays(app: &AppHandle, list: &Value) -> tauri::Result<()> {
    let visible = bar_plugins(list);
    let ids: Vec<&str> = visible.iter().map(|p| p["id"].as_str().unwrap_or("plugin")).collect();
    // One that went leaves the others where they are.
    let shown: Vec<String> = PLUGIN_TRAYS.with(|trays| trays.borrow().iter().map(|t| t.id.clone()).collect());
    shown.iter().filter(|id| !ids.contains(&id.as_str())).for_each(|id| {
        remove_one(app, id);
    });
    let reuse = PLUGIN_TRAYS.with(|trays| trays.borrow().iter().map(|t| t.id.as_str()).eq(ids.iter().copied()));
    if reuse {
        return PLUGIN_TRAYS.with(|trays| {
            for (shown, plugin) in trays.borrow_mut().iter_mut().zip(&visible).filter(|(shown, plugin)| shown.shows != **plugin) {
                let Some((name, menu, face)) = tray_parts(app, &shown.id, plugin)? else { continue };
                shown.tray.set_menu(Some(menu))?;
                shown.tray.set_tooltip(Some(name))?;
                set_face(&shown.tray, face);
                shown.shows = plugin.clone();
            }
            Ok(())
        });
    }
    placing(app, || {
        reset_trays(app);
        let mut built = Vec::new();
        let made = visible.iter().zip(&ids).rev().try_for_each(|(plugin, id)| {
            if let Some(parts) = tray_parts(app, id, plugin)? {
                built.push(PluginTray { id: id.to_string(), tray: build_tray(app, id, parts)?, shows: plugin.clone() });
            }
            Ok(())
        });
        // Stored in display order: the reuse check compares ids position by position. Items made before a
        // failure are kept too, so the next look replaces them.
        built.reverse();
        PLUGIN_TRAYS.with(|trays| *trays.borrow_mut() = built);
        // Created last = leftmost = first into the overflow. Give the built-in items to macOS
        // after the plugin items so the plugins keep the visible end of the bar.
        crate::app::rebuild_own_bar(app);
        made
    })
}

/// Changes the picture of a status item that is on the bar.
fn set_face(tray: &TrayIcon, face: crate::widget::Img) {
    #[cfg(target_os = "macos")]
    crate::bar::set_picture(tray, face);
    #[cfg(not(target_os = "macos"))]
    let _ = tray.set_icon(Some(Image::new_owned(face.rgba, face.w, face.h)));
}

/// Where macOS put each plugin status item, for diagnostics (`topframe plugin_rects`).
pub fn rects() -> Vec<Value> {
    PLUGIN_TRAYS.with(|trays| trays.borrow().iter().map(|t| json!({"id": t.id, "rect": t.tray.rect().ok().flatten()})).collect())
}

/// The plugins whose status item macOS has not placed (see `bar::unplaced_modules`). Main thread only.
pub fn unplaced() -> Vec<String> {
    PLUGIN_TRAYS.with(|trays| trays.borrow().iter().filter(|t| !crate::bar::tray_placed(&t.tray)).map(|t| t.id.clone()).collect())
}

/// Resolve only links validated during the latest tray synchronization.
pub fn link_for_menu_id(id: &str) -> Option<String> {
    PLUGIN_LINK_TARGETS.with(|links| links.borrow().get(id).cloned())
}

/// The URL a plugin's Settings "Open" button should launch: its manifest `open`, or the first
/// dropdown row that carries an `href`. Both are checked against the scheme the plugin declared,
/// so the button can never open anything the dropdown itself could not.
pub fn open_target(base: &Path, id: &str) -> Result<Option<String>, String> {
    let (p, m) = installed(base, id)?;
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
    /// The read allowlist must include the timezone database, or every plugin sees UTC.
    #[test]
    fn plugins_see_the_host_time_zone_not_utc() {
        let host = std::process::Command::new("/bin/date").arg("+%z").output().unwrap();
        let host = String::from_utf8_lossy(&host.stdout).trim().to_owned();
        if host == "+0000" {
            return; // the host is UTC, so there is nothing to distinguish
        }
        let (root, source) = fixture(5, &[], "#!/bin/sh\n/bin/date +%z\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        set_enabled(&base, "runner-test", true).unwrap();
        let output = run(&base, "runner-test").expect("installed script should run inside sandbox");
        let output = output["output"].as_str().unwrap();
        assert!(output.contains(&host), "plugin clock is not on the host timezone: got {output:?}, host offset {host}");
    }

    // `serve_once` is macOS-only, so this test only builds where the sandbox helper exists.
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

    // "Ask my Mac" reads the recordings the app already writes, so a plugin has to be able to reach
    // them — but only to read. A plugin that could rewrite `battery_history.jsonl` would make every
    // reading the app shows untrustworthy, so the permission opens `file-read*` and nothing else.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_granted_data_permission_reads_the_recordings_and_cannot_rewrite_them() {
        let script = "#!/bin/sh\n\
if /bin/cat \"$TOPFRAME_CONFIG_DIR/battery_history.jsonl\" > \"$TOPFRAME_CACHE/probe\" 2>/dev/null; then printf 'DATA_READ_OK '; else printf 'DATA_READ_BLOCKED '; fi\n\
if printf forged > \"$TOPFRAME_CONFIG_DIR/battery_history.jsonl\" 2>/dev/null; then printf 'DATA_WRITE_ALLOWED '; else printf 'DATA_WRITE_BLOCKED '; fi\n\
for f in plugins/other/.env.json clipboard.json clipboard.json.bad scratchpad.txt mcp.token settings.json settings.json.bad settings.json.unknown settings-backups/settings-1.json; do if /bin/cat \"$TOPFRAME_CONFIG_DIR/$f\" >/dev/null 2>&1; then printf 'SECRET_READ '; else printf 'SECRET_BLOCKED '; fi; done\n";
        let (root, source) = fixture(9, &[], script);
        let mut manifest: Value = serde_json::from_slice(&fs::read(source.join("plugin.json")).unwrap()).unwrap();
        manifest["permissions"] = json!({"data": true});
        fs::write(source.join("plugin.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
        let base = root.join("plugins");
        // `base` is `<data_dir>/plugins`, so the data directory the permission opens is `root`.
        fs::create_dir_all(base.join("other")).unwrap();
        fs::write(base.join("other/.env.json"), "{}").unwrap();
        fs::write(root.join("clipboard.json"), "[]").unwrap();
        fs::write(root.join("clipboard.json.bad"), "[").unwrap();
        fs::write(root.join("scratchpad.txt"), "note").unwrap();
        fs::write(root.join("mcp.token"), "token").unwrap();
        fs::create_dir_all(root.join("settings-backups")).unwrap();
        for name in ["settings.json", "settings.json.bad", "settings.json.unknown", "settings-backups/settings-1.json"] {
            fs::write(root.join(name), "{}").unwrap();
        }
        let history = root.join("battery_history.jsonl");
        fs::write(&history, "{\"day\":\"2026-12-17\"}\n").unwrap();
        install(&base, source.to_str().unwrap()).unwrap();
        assert!(list(&base).unwrap()[0]["permissions"]["data"].as_bool().unwrap());
        set_enabled(&base, "runner-test", true).unwrap();
        let output = run(&base, "runner-test").expect("installed script should run inside sandbox");
        let output = output["output"].as_str().unwrap().to_owned();
        assert!(output.contains("DATA_READ_OK"), "the granted data permission did not open the recordings: {output}");
        assert!(output.contains("DATA_WRITE_BLOCKED"), "a plugin rewrote the recordings: {output}");
        assert_eq!(fs::read_to_string(&history).unwrap(), "{\"day\":\"2026-12-17\"}\n", "the recordings changed");
        assert_eq!(output.matches("SECRET_BLOCKED").count(), 9, "a plugin read what is not a recording: {output}");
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
            plain_settings: vec![],
            setting_info: Default::default(),
            permissions: Permissions::default(),
            render: "menu-bar".into(),
            url_scheme: Some("KIOSK".into()),
            description: None,
            guide: None,
            open: None,
            quality: None,
            ram_mb: None,
            icon: None,
            category: None,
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
            plain_settings: vec![],
            setting_info: Default::default(),
            permissions: Permissions::default(),
            render: "menu-bar".into(),
            url_scheme: Some("kiosk".into()),
            description: Some("  Kiosk launcher  ".into()),
            guide: Some("https://example.com/guide".into()),
            open: Some("kiosk://open".into()),
            quality: None,
            ram_mb: None,
            icon: None,
            category: None,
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

    #[test]
    fn a_plugin_is_due_by_its_own_clock() {
        let (root, source) = fixture(5, &[], "#!/bin/sh\necho hi\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        let dir = base.join("runner-test");
        assert_eq!(due_in(&dir, 1_000_000), None, "off");
        let save = |v: Value| write_state(&dir, &v).unwrap();
        save(json!({"enabled":true}));
        assert_eq!(due_in(&dir, 1_000_000), Some(0), "on and never ran");
        save(json!({"enabled":true,"lastRunMs":1_000_000}));
        assert_eq!(due_in(&dir, 1_010_000), Some(50_000), "it runs every minute");
        assert_eq!(due_in(&dir, 1_060_000), Some(0), "the same file, a minute later");
        assert_eq!(due_in(&dir, 900_000), Some(0), "a clock set back does not hold it");
        save(json!({"enabled":true,"paused":true,"lastRunMs":1_000_000}));
        assert_eq!(due_in(&dir, 9_000_000), None, "paused");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn leftovers_of_a_cut_short_update_are_no_plugins() {
        let (root, source) = fixture(5, &[], "#!/bin/sh\necho hi\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        let ids = |v: Value| v.as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let own = base.join("runner-test");
        for left in [".previous-runner-test-0-1", ".reinstall-runner-test-0-1"] {
            fs::create_dir(base.join(left)).unwrap();
            fs::copy(own.join("plugin.json"), base.join(left).join("plugin.json")).unwrap();
        }
        let ours = base.join(format!(".reinstall-other-{}-1", std::process::id()));
        fs::create_dir(&ours).unwrap();
        assert_eq!(ids(list(&base).unwrap()), ["runner-test"], "listed once, and no broken entries");
        tidy(&base);
        assert!(ours.is_dir(), "an update of this process may still be running");
        assert_eq!(folders(&base), std::slice::from_ref(&own));
        assert!(!base.join(".previous-runner-test-0-1").exists() && !base.join(".reinstall-runner-test-0-1").exists());
        // The app went away between the two moves: the old copy is the plugin.
        fs::rename(&own, base.join(".previous-runner-test-0-2")).unwrap();
        tidy(&base);
        assert_eq!(ids(list(&base).unwrap()), ["runner-test"]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_plugin_is_found_by_its_id_also_in_a_renamed_folder() {
        let (root, source) = fixture(5, &[], "#!/bin/sh\necho hi\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        assert_eq!(installed(&base, "runner-test").unwrap().0, base.join("runner-test"));
        fs::rename(base.join("runner-test"), base.join("mine")).unwrap();
        assert_eq!(installed(&base, "runner-test").unwrap().0, base.join("mine"));
        assert!(installed(&base, "mine").is_err() && installed(&base, "../store").is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_bar_reads_only_what_it_shows() {
        let (root, source) = fixture(5, &[], "#!/bin/sh\necho hi\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        write_state(&base.join("runner-test"), &json!({"enabled":true,"output":"hi","items":[{"title":"hi"}]})).unwrap();
        let want = json!([{"id":"runner-test","name":"Runner Test","enabled":true,"render":"dashboard","urlScheme":null,"items":[{"title":"hi"}]}]);
        assert_eq!(bar_list(&base), want);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_lock_left_by_a_crash_does_not_block_a_plugin_for_good() {
        let (root, source) = fixture(5, &[], "#!/bin/sh\necho hi\n");
        let base = root.join("store");
        install(&base, source.to_str().unwrap()).unwrap();
        let lock = base.join("runner-test").join(".running");
        let held = fs::File::create(&lock).unwrap();
        assert!(set_enabled(&base, "runner-test", true).is_err(), "a run is in progress");
        held.set_modified(SystemTime::now() - Duration::from_secs(120)).unwrap();
        assert!(set_enabled(&base, "runner-test", true).is_ok(), "no run lasts two minutes");
        held.set_modified(SystemTime::now() + Duration::from_secs(3600)).unwrap();
        assert!(set_enabled(&base, "runner-test", false).is_ok(), "a clock set back does not hold it either");
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_enabled_and_due_plugins_run() {
        let (root, source) = fixture(5, &[], "#!/bin/sh\necho hi\n");
        let base = root.join("store");
        assert_eq!(run_due(&base), (false, None), "nothing installed");
        install(&base, source.to_str().unwrap()).unwrap();
        assert_eq!(run_due(&base), (false, None), "installed but off");
        set_enabled(&base, "runner-test", true).unwrap();
        assert!(take_changed(), "switching it on is a change the menu bar has to follow");
        let (ran, next) = run_due(&base);
        assert!(ran, "on and never ran");
        assert!(next.is_some_and(|t| t > Duration::from_secs(50) && t <= Duration::from_secs(60)), "next in a minute: {next:?}");
        assert!(!run_due(&base).0, "ran a moment ago");
        // The clock was set back since the last run: run now instead of waiting for the old time.
        let dir = base.join("runner-test");
        let mut s = state(&dir);
        s["lastRunMs"] = json!(u64::MAX);
        write_state(&dir, &s).unwrap();
        assert!(run_due(&base).0);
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

    // ---- B7: cache cap and clear cache ------------------------------------------------

    #[test]
    fn the_cache_cap_drops_the_oldest_files_first() {
        let dir = std::env::temp_dir().join(format!("topframe-plugin-cachecap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // Three 8 MiB files: 24 MiB, over the 16 MiB cap. The oldest two go, leaving 8 MiB.
        for (i, name) in ["a.bin", "b.bin", "c.bin"].iter().enumerate() {
            let path = dir.join(name);
            fs::write(&path, vec![0u8; 8 * 1024 * 1024]).unwrap();
            // Modified times an hour apart, oldest first: the filesystem may have a coarse clock.
            let t = std::time::SystemTime::now() - std::time::Duration::from_secs(3600 * (3 - i as u64));
            let f = fs::OpenOptions::new().write(true).open(&path).unwrap();
            let _ = f.set_modified(t);
        }
        assert_eq!(cache_bytes(&dir), 24 * 1024 * 1024);
        let removed = trim_cache(&dir);
        assert!(removed >= 8 * 1024 * 1024, "removed {removed}");
        assert!(cache_bytes(&dir) <= CACHE_CAP, "under the cap now");
        assert!(dir.join("c.bin").exists(), "the newest file is kept");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_cache_empties_the_folder_and_reports_the_bytes() {
        let (root, source) = fixture(10, &[], "#!/bin/sh\nprintf ok\n");
        let store = root.join("store");
        let rec = install_dir(&store, &source).unwrap();
        let id = rec["id"].as_str().unwrap();
        let cache = store.join(id).join("cache");
        fs::create_dir_all(cache.join("sub")).unwrap();
        fs::write(cache.join("one.bin"), vec![0u8; 5000]).unwrap();
        fs::write(cache.join("sub/two.bin"), vec![0u8; 7000]).unwrap();
        let listed = list(&store).unwrap();
        assert_eq!(listed[0]["cacheBytes"], 12000);
        let out = clear_cache(&store, id).unwrap();
        assert_eq!(out["cleared_bytes"], 12000);
        assert_eq!(cache_bytes(&cache), 0);
        assert!(cache.exists(), "the cache folder itself is recreated by the next run");
        // Unknown id and traversal attempts are refused.
        assert!(clear_cache(&store, "no-such").is_err());
        assert!(clear_cache(&store, "../store").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    // ---- B17: a corrupt plugin stays visible -------------------------------------------

    #[test]
    fn a_plugin_with_a_broken_manifest_is_listed_and_removable() {
        let (root, source) = fixture(10, &[], "#!/bin/sh\nprintf ok\n");
        let store = root.join("store");
        install_dir(&store, &source).unwrap();
        // A second folder whose plugin.json is not JSON at all.
        let bad = store.join("half-installed");
        fs::create_dir_all(&bad).unwrap();
        fs::write(bad.join("plugin.json"), "{ not json").unwrap();
        let listed = list(&store).unwrap();
        let arr = listed.as_array().unwrap();
        let broken = arr.iter().find(|r| r["id"] == "half-installed").expect("the broken plugin is listed");
        assert_eq!(broken["broken"], true);
        assert!(broken["error"].as_str().unwrap().contains("plugin.json"), "{broken}");
        // It can be removed by its folder name, even though that name is not a manifest id.
        remove(&store, "half-installed").unwrap();
        assert!(!bad.exists());
        // ...and remove still refuses anything that could leave the store.
        assert!(remove(&store, "../store").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_store_lists_every_bundled_plugin_with_a_preview_icon_category_and_readme() {
        let entries = store_entries();
        let arr = entries.as_array().unwrap();
        assert!(arr.len() >= 30, "the repo's plugins/ folder is the store: {}", arr.len());
        let mut seen = std::collections::HashSet::new();
        for e in arr {
            let id = e["id"].as_str().unwrap();
            assert!(seen.insert(id), "{id} appears once: ids are unique so plugins can be installed side by side");
            assert_eq!(e["bundled"], true, "{id}");
            assert_eq!(e["verified"], true, "{id} is a verified store plugin");
            assert_eq!(e["addsRamMb"], 0, "{id} adds 0 MB to Top Frame (a run is a short child process)");
            assert!(e["icon"].as_str().is_some_and(valid_icon_name), "{id} has a line-icon name, not an emoji");
            assert!(e["category"].as_str().is_some(), "{id} has a category");
            assert!(e["quality"].as_u64().is_some_and(|q| (1..=5).contains(&q)), "{id} has a quality 1-5");
            assert!(e["ramMb"].as_u64().is_some(), "{id} has a measured RAM figure");
            assert!(e["preview"].as_str().is_some_and(|p| p.starts_with("<svg") && p.ends_with("</svg>")), "{id} has an SVG preview");
        }
        // The detail page reads the plugin's own README; path-like or unknown ids are refused.
        let text = readme("thermal").unwrap();
        assert!(text["text"].as_str().is_some_and(|t| t.starts_with("# ")), "README text: {text}");
        assert!(readme("../etc").is_err());
        assert!(readme("no-such-plugin").is_err());
    }

    #[test]
    fn a_preview_truncates_long_lines_and_escapes_xml() {
        let mut m = Manifest {
            id: "x".into(),
            name: "A & B <tag>".into(),
            entry: "x.sh".into(),
            refresh_seconds: 60,
            timeout_seconds: 5,
            environment: vec![],
            plain_settings: vec![],
            setting_info: Default::default(),
            permissions: Permissions::default(),
            render: "menu-bar".into(),
            url_scheme: None,
            description: None,
            guide: None,
            open: None,
            quality: Some(3),
            ram_mb: Some(4),
            icon: Some("cpu".into()),
            category: Some("system".into()),
        };
        let sample =
            sample_output("# X\n\n## Sample output\n\n```text\nfirst\n---\nsecond & <third>\n```\n\n## After\n\nnot in the sample\n");
        assert_eq!(sample, vec!["first", "---", "second & <third>"]);
        let svg = preview_svg(&m, &sample);
        assert!(svg.contains("second &amp; &lt;third&gt;"), "the sample is escaped: {svg}");
        assert!(!svg.contains("not in the sample"));
        assert!(svg.contains("A &amp; B &lt;tag&gt;"));
        // Long lines are clipped with an ellipsis instead of running out of the card.
        assert!(preview_svg(&m, &["x".repeat(200)]).contains('…'));
        // A manifest without store metadata still draws: no stars or RAM, and never an emoji.
        m.icon = None;
        m.quality = None;
        m.ram_mb = None;
        let bare = preview_svg(&m, &[]);
        assert!(!bare.contains('🧩') && bare.ends_with("</svg>"));
    }

    #[test]
    fn reinstalling_a_bundled_plugin_keeps_its_state_and_saved_env_values() {
        let root = std::env::temp_dir().join(format!("topframe-reinstall-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let base = root.join("store");
        fs::create_dir_all(&base).unwrap();
        let first = install_bundled(&base, "thermal").expect("thermal is a bundled plugin").unwrap();
        assert_eq!(first["id"], "thermal");
        set_enabled(&base, "thermal", true).unwrap();
        let dir = base.join("thermal");
        fs::write(dir.join(".env.json"), "{\"X\":\"1\"}").unwrap();
        // A plain install refuses a second copy...
        assert!(install_dir(&base, &dir).is_err());
        // ...but the store's reinstall replaces the files and keeps the user's state.
        let again = install_bundled(&base, "thermal").unwrap().unwrap();
        assert_eq!(again["enabled"], true, "it stays enabled after a reinstall");
        assert_eq!(fs::read_to_string(dir.join(".env.json")).unwrap(), "{\"X\":\"1\"}");
        assert!(install_bundled(&base, "no-such-plugin").is_none());
        let _ = fs::remove_dir_all(&root);
    }

    /// The store's promise, checked in one test: every bundled plugin installs beside the rest
    /// without colliding, is listed unbroken, and can be removed again leaving nothing behind.
    #[test]
    fn an_update_that_asks_for_a_new_permission_waits_for_consent() {
        let base = std::env::temp_dir().join(format!("topframe-consent-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        // A bundled plugin that uses the network, installed as an older copy that did not.
        let bundled = bundled_manifests();
        let (_, new) = bundled.iter().find(|(_, m)| m.permissions.network).expect("one bundled plugin uses the network");
        install_bundled(&base, &new.id).unwrap().unwrap();
        let dir = base.join(&new.id);
        let current = list(&base).unwrap()[0].clone();
        assert_eq!((&current["updateAvailable"], &current["newPermissions"]), (&json!(false), &json!([])));
        let old = Manifest { permissions: Permissions::default(), ..new.clone() };
        fs::write(dir.join("plugin.json"), serde_json::to_vec(&old).unwrap()).unwrap();
        fs::write(dir.join(".env.json"), "{}").unwrap();
        set_enabled(&base, &new.id, true).unwrap();
        let listed = list(&base).unwrap()[0].clone();
        assert_eq!(listed["updateAvailable"], true);
        assert!(listed["newPermissions"].as_array().unwrap().contains(&json!("network")));
        let updated = install_bundled(&base, &new.id).unwrap().unwrap();
        assert_eq!(updated["enabled"], false, "it runs again only once the user switches it on");
        assert!(updated["newPermissions"].as_array().unwrap().contains(&json!("network")));
        assert!(dir.join(".env.json").is_file(), "saved settings stay");
        // The next update asks for nothing new, so it stays on.
        set_enabled(&base, &new.id, true).unwrap();
        assert_eq!(install_bundled(&base, &new.id).unwrap().unwrap()["enabled"], true);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn every_bundled_setting_has_a_name_and_a_hint() {
        for (_, m) in bundled_manifests().iter() {
            for key in &m.environment {
                assert!(m.setting_info.get(key).is_some_and(|i| !i.label.is_empty() && !i.hint.is_empty()), "{}: {key}", m.id);
            }
        }
    }

    #[test]
    fn setting_info_belongs_to_a_declared_setting_and_stays_short() {
        let mut m = bundled_manifests().iter().find(|(_, m)| m.id == "port-check").expect("port-check is bundled").1.clone();
        validate_manifest(&mut m).unwrap();
        let mut long = m.clone();
        long.setting_info.get_mut("CHECK_HOST").unwrap().label = "x".repeat(41);
        assert!(validate_manifest(&mut long).unwrap_err().contains("CHECK_HOST"));
        m.setting_info.insert("OTHER".into(), SettingInfo { label: "Other".into(), hint: String::new() });
        assert!(validate_manifest(&mut m).unwrap_err().contains("OTHER"));
    }

    #[test]
    fn saving_the_settings_of_a_plugin_that_is_on_makes_it_due() {
        let base = std::env::temp_dir().join(format!("topframe-env-due-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        install_bundled(&base, "tls-expiry").unwrap().unwrap();
        let p = base.join("tls-expiry");
        let ran = json!({"enabled": true, "lastRunMs": 1_000_000});
        write_state(&p, &ran).unwrap();
        assert_eq!(due_in(&p, 1_001_000), Some(21_600_000 - 1000));
        set_env(&base, "tls-expiry", &json!({"TLS_HOST": "example.com"})).unwrap();
        assert_eq!(due_in(&p, 1_001_000 + 21_600_000), Some(0));
        assert_eq!(state(&p)["lastRunMs"], 0, "not at its next turn, hours away");
        // One that is off stays as it was.
        write_state(&p, &json!({"enabled": false, "lastRunMs": 1_000_000})).unwrap();
        set_env(&base, "tls-expiry", &json!({"TLS_HOST": "example.org"})).unwrap();
        assert_eq!((due_in(&p, 1_001_000), state(&p)["lastRunMs"].clone()), (None, json!(1_000_000)));
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn plain_settings_are_short_visible_and_not_redacted() {
        let (root, source) = fixture(5, &["CHECK_PORT", "CHECK_TOKEN"], "#!/bin/sh\necho \"port $CHECK_PORT token $CHECK_TOKEN\"\n");
        let path = source.join("plugin.json");
        let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        manifest["plainSettings"] = json!(["CHECK_HOST"]);
        fs::write(&path, manifest.to_string()).unwrap();
        let base = root.join("store");
        assert!(install(&base, source.to_str().unwrap()).unwrap_err().contains("CHECK_HOST"), "only names the plugin declares");
        manifest["plainSettings"] = json!(["CHECK_PORT"]);
        fs::write(&path, manifest.to_string()).unwrap();
        install(&base, source.to_str().unwrap()).unwrap();
        assert!(set_env(&base, "runner-test", &json!({"CHECK_TOKEN":"abc"})).is_err(), "a secret keeps the length rule");
        set_env(&base, "runner-test", &json!({"CHECK_PORT":"443","CHECK_TOKEN":"hush-hush"})).unwrap();
        set_enabled(&base, "runner-test", true).unwrap();
        run(&base, "runner-test").unwrap();
        let listed = list(&base).unwrap()[0].clone();
        assert_eq!(listed["output"].as_str().unwrap().trim(), "port 443 token [redacted]");
        assert_eq!(listed["settings"], json!({"CHECK_PORT":"443"}), "the secret's value never leaves its file");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn every_bundled_plugin_installs_side_by_side_and_removes_cleanly() {
        let root = std::env::temp_dir().join(format!("topframe-store-all-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let base = root.join("store");
        fs::create_dir_all(&base).unwrap();
        let entries = store_entries();
        let ids: Vec<String> = entries.as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap().to_string()).collect();
        assert!(ids.len() >= 30, "the repo's plugins/ folder is the store: {}", ids.len());
        for id in &ids {
            let rec = install_bundled(&base, id)
                .unwrap_or_else(|| panic!("{id} is in the store but has no bundled copy"))
                .unwrap_or_else(|e| panic!("{id} failed to install: {e}"));
            assert_eq!(rec["id"].as_str(), Some(id.as_str()), "{id} installed under its own id");
            assert_eq!(rec["enabled"], false, "{id} installs switched off");
        }
        let listed = list(&base).unwrap();
        let listed = listed.as_array().unwrap();
        assert_eq!(listed.len(), ids.len(), "every plugin is listed once: ids do not collide");
        for p in listed {
            assert!(p["broken"].is_null(), "{} is broken right after install: {}", p["id"], p["error"]);
        }
        assert!(list(&base).unwrap().as_array().unwrap().iter().all(|p| p["id"].as_str().is_some()));
        for id in &ids {
            remove(&base, id).unwrap_or_else(|e| panic!("{id} could not be removed: {e}"));
        }
        assert!(list(&base).unwrap().as_array().unwrap().is_empty(), "removing every plugin leaves the store empty");
        let _ = fs::remove_dir_all(&root);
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
