//! Default audio output for the menu bar module and its popover: the device's name, its volume
//! percent and mute state, plus the output devices there are to switch to. macOS only.
//!
//! Everything is a CoreAudio property read (`AudioObjectGetPropertyData`), the same drop-in
//! pattern `system.rs` uses: no process is spawned and the framework is loaded on first use. The
//! `osascript` fallback is only reached when the device exposes no `kAudioDevicePropertyVolumeScalar`
//! (some digital outputs), and it is the "get volume settings" query the Mic toggle already uses.
//!
//! Reads and the mute toggle need no permission. Switching the default output changes it for the
//! whole Mac; if CoreAudio refuses, the caller shows Sound Settings instead.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Output {
    /// Full device name, e.g. "MacBook Air Speakers".
    pub name: String,
    /// Output volume 0..=100; `None` when the device has no software volume.
    pub volume: Option<u32>,
    pub muted: bool,
    /// Output-capable device names, in the order CoreAudio lists them.
    pub devices: Vec<String>,
}

/// Set by a switch or mute made here, taken by the sampler: it reads the output at once instead of
/// showing the old one until its next turn (up to a minute away).
static CHANGED: AtomicBool = AtomicBool::new(false);

/// Whether the output was changed from Top Frame since the last call.
pub fn take_changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Bar-sized device name: drop a Mac model prefix, then fit within 12 characters.
pub fn short_name(name: &str) -> String {
    let tail = ["MacBook Air ", "MacBook Pro ", "MacBook ", "Mac mini ", "iMac ", "Apple "]
        .iter()
        .find_map(|p| name.strip_prefix(p))
        .unwrap_or(name)
        .trim();
    if tail.chars().count() <= 12 {
        return tail.to_string();
    }
    // Prefer the part after the first word when that fits ("External Headphones" -> "Headphones").
    if let Some(rest) = tail.split_once(' ').map(|(_, r)| r).filter(|r| r.chars().count() <= 12) {
        return rest.to_string();
    }
    tail.chars().take(11).chain(['…']).collect()
}

/// A CoreAudio volume scalar (0.0..=1.0) as a percent, clamped so a device cannot read 105%.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn volume_pct(scalar: f32) -> u32 {
    if !scalar.is_finite() {
        return 0;
    }
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// `osascript -e 'get volume settings'`: `output volume:42, ..., output muted:true`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn parse_volume_settings(out: &str) -> (Option<u32>, bool) {
    let field = |key: &str| out.split(',').map(str::trim).find_map(|f| f.strip_prefix(key));
    let volume = field("output volume:").and_then(|v| v.trim().parse::<u32>().ok()).filter(|v| *v <= 100);
    (volume, field("output muted:").is_some_and(|v| v.trim() == "true"))
}

// ---- CoreAudio ------------------------------------------------------------------------------

/// The C `AudioBufferList`: a `u32` buffer count, 4 bytes of padding (the per-buffer record holds
/// a pointer, so it is 8-byte aligned), then one record per buffer. The first field of a record is
/// the channel count (`mNumberChannels`); every macOS build is 64-bit, so a record is 16 bytes.
/// A device with channels in this list can play sound. Pure so it is testable.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn buffer_list_has_output_channels(buf: &[u8]) -> bool {
    const BUFFERS_OFFSET: usize = 8;
    const RECORD_SIZE: usize = 16;
    let Some(count) = buf.get(0..4).map(|b| u32::from_ne_bytes(b.try_into().unwrap()) as usize) else { return false };
    (0..count).any(|i| {
        let at = BUFFERS_OFFSET + i * RECORD_SIZE;
        buf.get(at..at + 4).is_some_and(|b| u32::from_ne_bytes(b.try_into().unwrap()) > 0)
    })
}

#[cfg(target_os = "macos")]
mod ca {
    use super::{parse_volume_settings, volume_pct, Output};
    use core_foundation::{
        base::TCFType,
        string::{CFString, CFStringRef},
    };
    use std::{
        ffi::c_void,
        sync::{Mutex, OnceLock},
        time::{Duration, Instant},
    };

    const SYSTEM_OBJECT: u32 = 1;
    const SCOPE_GLOBAL: u32 = fourcc(b"glob");
    const SCOPE_OUTPUT: u32 = fourcc(b"outp");
    const DEFAULT_OUTPUT: u32 = fourcc(b"dOut");
    const DEVICES: u32 = fourcc(b"dev#");
    const NAME: u32 = fourcc(b"lnam");
    const STREAM_CONFIG: u32 = fourcc(b"slay");
    const VOLUME: u32 = fourcc(b"volm");
    const MUTE: u32 = fourcc(b"mute");

    const fn fourcc(s: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*s)
    }

    #[repr(C)]
    struct Addr {
        selector: u32,
        scope: u32,
        element: u32,
    }

    type Get = unsafe extern "C" fn(u32, *const Addr, u32, *const c_void, *mut u32, *mut c_void) -> i32;
    type GetSize = unsafe extern "C" fn(u32, *const Addr, u32, *const c_void, *mut u32) -> i32;
    type Set = unsafe extern "C" fn(u32, *const Addr, u32, *const c_void, u32, *const c_void) -> i32;

    /// `dlsym` of `name` in CoreAudio; looked up once.
    fn sym(name: &std::ffi::CStr) -> Option<*mut c_void> {
        // SAFETY: dlopen of a system framework and a lookup by name; the handle is never closed.
        static H: OnceLock<usize> = OnceLock::new();
        let h = *H.get_or_init(|| unsafe {
            libc::dlopen(c"/System/Library/Frameworks/CoreAudio.framework/CoreAudio".as_ptr(), libc::RTLD_LAZY) as usize
        });
        if h == 0 {
            return None;
        }
        // SAFETY: the handle is a live framework loaded above.
        unsafe {
            let p = libc::dlsym(h as *mut c_void, name.as_ptr());
            (!p.is_null()).then_some(p)
        }
    }

    fn get_fn() -> Option<Get> {
        static F: OnceLock<Option<usize>> = OnceLock::new();
        // SAFETY: AudioObjectGetPropertyData has this C signature (AudioHardware.h).
        F.get_or_init(|| sym(c"AudioObjectGetPropertyData").map(|p| p as usize)).map(|p| unsafe { std::mem::transmute::<usize, Get>(p) })
    }

    fn size_fn() -> Option<GetSize> {
        static F: OnceLock<Option<usize>> = OnceLock::new();
        // SAFETY: as above.
        F.get_or_init(|| sym(c"AudioObjectGetPropertyDataSize").map(|p| p as usize))
            .map(|p| unsafe { std::mem::transmute::<usize, GetSize>(p) })
    }

    fn set_fn() -> Option<Set> {
        static F: OnceLock<Option<usize>> = OnceLock::new();
        // SAFETY: AudioObjectSetPropertyData has this C signature.
        F.get_or_init(|| sym(c"AudioObjectSetPropertyData").map(|p| p as usize)).map(|p| unsafe { std::mem::transmute::<usize, Set>(p) })
    }

    fn prop_get<T: Copy>(obj: u32, selector: u32, scope: u32, element: u32, out: &mut T) -> bool {
        let Some(get) = get_fn() else { return false };
        let addr = Addr { selector, scope, element };
        let mut size = std::mem::size_of::<T>() as u32;
        // SAFETY: a property read into a buffer of the size CoreAudio expects for this type.
        unsafe { get(obj, &addr, 0, std::ptr::null(), &mut size, (out as *mut T).cast()) == 0 }
    }

    fn prop_set<T: Copy>(obj: u32, selector: u32, scope: u32, element: u32, value: &T) -> bool {
        let Some(set) = set_fn() else { return false };
        let addr = Addr { selector, scope, element };
        // SAFETY: a property write from a buffer of the property's size.
        unsafe { set(obj, &addr, 0, std::ptr::null(), std::mem::size_of::<T>() as u32, (value as *const T).cast()) == 0 }
    }

    fn default_output() -> Option<u32> {
        let mut id = 0u32;
        prop_get(SYSTEM_OBJECT, DEFAULT_OUTPUT, SCOPE_GLOBAL, 0, &mut id).then_some(id).filter(|id| *id != 0)
    }

    fn device_name(id: u32) -> Option<String> {
        let get = get_fn()?;
        let addr = Addr { selector: NAME, scope: SCOPE_GLOBAL, element: 0 };
        let mut s: CFStringRef = std::ptr::null();
        let mut size = std::mem::size_of::<CFStringRef>() as u32;
        // SAFETY: the name property returns a +1 CFString.
        let err = unsafe { get(id, &addr, 0, std::ptr::null(), &mut size, (&raw mut s).cast()) };
        if err != 0 || s.is_null() {
            return None;
        }
        // SAFETY: a create-rule CFString just returned.
        let name = unsafe { CFString::wrap_under_create_rule(s) }.to_string();
        (!name.is_empty()).then_some(name)
    }

    /// Every audio device id, from `kAudioHardwarePropertyDevices`.
    fn device_ids() -> Vec<u32> {
        let (Some(get), Some(size_of)) = (get_fn(), size_fn()) else { return vec![] };
        let addr = Addr { selector: DEVICES, scope: SCOPE_GLOBAL, element: 0 };
        let mut size = 0u32;
        // SAFETY: size then data, both into buffers sized by the framework's own answer.
        unsafe {
            if size_of(SYSTEM_OBJECT, &addr, 0, std::ptr::null(), &mut size) != 0 || size < 4 {
                return vec![];
            }
            let mut ids = vec![0u32; size as usize / 4];
            if get(SYSTEM_OBJECT, &addr, 0, std::ptr::null(), &mut size, ids.as_mut_ptr().cast()) != 0 {
                return vec![];
            }
            ids.truncate(size as usize / 4);
            ids
        }
    }

    /// Whether a device has at least one output channel (`kAudioDevicePropertyStreamConfiguration`).
    fn is_output(id: u32) -> bool {
        let (Some(get), Some(size_of)) = (get_fn(), size_fn()) else { return false };
        let addr = Addr { selector: STREAM_CONFIG, scope: SCOPE_OUTPUT, element: 0 };
        let mut size = 0u32;
        // SAFETY: the size query then the data, into a buffer exactly as large as CoreAudio asked.
        unsafe {
            if size_of(id, &addr, 0, std::ptr::null(), &mut size) != 0 || size < 8 {
                return false;
            }
            let mut buf = vec![0u8; size as usize];
            if get(id, &addr, 0, std::ptr::null(), &mut size, buf.as_mut_ptr().cast()) != 0 {
                return false;
            }
            super::buffer_list_has_output_channels(&buf)
        }
    }

    fn volume_scalar(id: u32) -> Option<f32> {
        let mut v = 0f32;
        if prop_get(id, VOLUME, SCOPE_OUTPUT, 0, &mut v) {
            return Some(v);
        }
        // Some devices only expose volume per channel (element 1, 2): average those.
        let mut vals = vec![];
        for el in [1u32, 2] {
            if prop_get(id, VOLUME, SCOPE_OUTPUT, el, &mut v) {
                vals.push(v);
            }
        }
        (!vals.is_empty()).then(|| vals.iter().sum::<f32>() / vals.len() as f32)
    }

    fn muted(id: u32) -> Option<bool> {
        let mut v = 0u32;
        prop_get(id, MUTE, SCOPE_OUTPUT, 0, &mut v)
            .then_some(v != 0)
            .or_else(|| prop_get(id, MUTE, SCOPE_OUTPUT, 1, &mut v).then_some(v != 0))
    }

    /// What macOS says about the volume of a device that has no volume property (most HDMI and
    /// DisplayPort outputs). The answer is nearly always "none", and each question is an `osascript`
    /// process: it is asked on its own thread, once a minute, and only the last answer is used.
    fn asked_volume(id: u32) -> (Option<u32>, bool) {
        /// The device, when it was asked about, and what came back.
        type Asked = Option<(u32, Instant, (Option<u32>, bool))>;
        static ASKED: Mutex<Asked> = Mutex::new(None);
        let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
        let known = asked.filter(|(device, ..)| *device == id);
        if known.is_none_or(|(_, at, _)| at.elapsed() >= Duration::from_secs(60)) {
            *asked = Some((id, Instant::now(), known.map_or((None, false), |k| k.2)));
            std::thread::spawn(move || {
                let Some(out) = crate::tools::run_ok("/usr/bin/osascript", &["-e", "get volume settings"], 6) else { return };
                let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
                if let Some((_, _, answer)) = asked.as_mut().filter(|(device, ..)| *device == id) {
                    *answer = parse_volume_settings(&out);
                }
            });
        }
        known.map_or((None, false), |k| k.2)
    }

    pub fn read() -> Option<Output> {
        let id = default_output()?;
        let name = device_name(id)?;
        let mut volume = volume_scalar(id).map(volume_pct);
        let mut muted = muted(id).unwrap_or(false);
        // Only when the device has no software volume at all: ask macOS itself.
        if volume.is_none() {
            let (v, m) = asked_volume(id);
            volume = v;
            muted |= m;
        }
        let mut devices = vec![];
        for dev in device_ids().into_iter().filter(|d| is_output(*d)) {
            if let Some(n) = device_name(dev) {
                if !devices.contains(&n) {
                    devices.push(n);
                }
            }
        }
        Some(Output { name, volume, muted, devices })
    }

    /// Makes `name` the default output. `Ok` once CoreAudio reports it back as the default.
    pub fn set_output(name: &str) -> Result<String, String> {
        let id = device_ids()
            .into_iter()
            .find(|d| is_output(*d) && device_name(*d).as_deref() == Some(name))
            .ok_or_else(|| format!("no output device named “{name}”"))?;
        if !prop_set(SYSTEM_OBJECT, DEFAULT_OUTPUT, SCOPE_GLOBAL, 0, &id) {
            return Err("CoreAudio refused to switch the output device".into());
        }
        Ok(device_name(id).unwrap_or_else(|| name.to_string()))
    }

    /// Sets the mute flag on the default output; falls back to `osascript` if CoreAudio refuses.
    pub fn set_mute(muted_flag: bool) -> Result<(), String> {
        let id = default_output().ok_or("no audio output device")?;
        let flag = muted_flag as u32;
        if prop_set(id, MUTE, SCOPE_OUTPUT, 0, &flag) || prop_set(id, MUTE, SCOPE_OUTPUT, 1, &flag) {
            return Ok(());
        }
        crate::tools::run_ok(
            "/usr/bin/osascript",
            &["-e", &format!("set volume output muted {}", if muted_flag { "true" } else { "false" })],
            6,
        )
        .map(|_| ())
        .ok_or_else(|| "macOS refused to change the output mute".into())
    }
}

#[cfg(target_os = "macos")]
pub use ca::read;

#[cfg(not(target_os = "macos"))]
pub fn read() -> Option<Output> {
    None
}

#[cfg(not(target_os = "macos"))]
mod ca {
    pub fn set_output(_name: &str) -> Result<String, String> {
        Err("changing the audio output needs macOS".into())
    }

    pub fn set_mute(_muted: bool) -> Result<(), String> {
        Err("the audio mute needs macOS".into())
    }
}

/// Makes `name` the default output and answers with the name CoreAudio then reports.
pub fn set_output(name: &str) -> Result<String, String> {
    ca::set_output(name).inspect(|_| CHANGED.store(true, Ordering::Relaxed))
}

/// Mutes or unmutes the default output.
pub fn set_mute(muted: bool) -> Result<(), String> {
    ca::set_mute(muted).inspect(|_| CHANGED.store(true, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_device_names_for_the_bar() {
        // Real name on this Mac (the only output device it reports).
        assert_eq!(short_name("MacBook Air Speakers"), "Speakers");
        assert_eq!(short_name("MacBook Air Microphone"), "Microphone");
        assert_eq!(short_name("External Headphones"), "Headphones");
        assert_eq!(short_name("Samuel's AirPods Pro"), "AirPods Pro");
        // A qualifier first word is dropped when the rest fits ("Studio Display" -> "Display").
        assert_eq!(short_name("Studio Display"), "Display");
        assert_eq!(short_name("SomeVeryLongDeviceName"), "SomeVeryLon…");
        assert!(short_name("SomeVeryLongDeviceName").chars().count() <= 12);
    }

    #[test]
    fn volume_scalar_maps_to_a_clamped_percent() {
        assert_eq!(volume_pct(0.423), 42);
        assert_eq!(volume_pct(0.0), 0);
        assert_eq!(volume_pct(1.0), 100);
        assert_eq!(volume_pct(1.4), 100, "a bad driver cannot read 140%");
        assert_eq!(volume_pct(-0.2), 0);
        assert_eq!(volume_pct(f32::NAN), 0);
    }

    #[test]
    fn parses_the_real_volume_settings_output() {
        // Real: `osascript -e 'get volume settings'` on this Mac.
        let (v, m) = parse_volume_settings("output volume:42, input volume:71, alert volume:100, output muted:true");
        assert_eq!(v, Some(42));
        assert!(m);
        let (v, m) = parse_volume_settings("output volume:100, input volume:0, alert volume:100, output muted:false");
        assert_eq!(v, Some(100));
        assert!(!m);
        assert_eq!(parse_volume_settings("nonsense").0, None, "never invents a volume");
    }

    /// The `AudioBufferList` layout CoreAudio uses to describe a device's channels: the buffer
    /// record is 8-byte aligned, so it starts 4 bytes after the count and is 16 bytes wide.
    #[test]
    fn a_buffer_list_is_an_output_only_with_channels() {
        let stereo = |channels: u32| {
            let mut b = vec![0u8; 24];
            b[0..4].copy_from_slice(&1u32.to_ne_bytes());
            b[8..12].copy_from_slice(&channels.to_ne_bytes());
            b
        };
        assert!(buffer_list_has_output_channels(&stereo(2)), "stereo speakers are an output");
        assert!(!buffer_list_has_output_channels(&stereo(0)), "a device with no channels is not");
        // No buffers, or nothing to read at all: never an output.
        assert!(!buffer_list_has_output_channels(&0u32.to_ne_bytes()));
        assert!(!buffer_list_has_output_channels(&[]));
    }

    /// Live: `cargo test -- --ignored live_audio --nocapture`.
    #[test]
    #[ignore]
    fn live_audio() {
        let o = read();
        println!("audio: {o:?}");
        let o = o.expect("an output device");
        println!("volume {} of {}", o.volume.map_or("—".to_string(), |v| v.to_string()), o.name);
        println!("devices: {:?}", o.devices);
    }
}
