//! Sound, microphone, camera and full-screen readings on Windows and Linux, for the keep-awake triggers,
//! the rules and Meeting mode. Nothing is recorded or listened to: only whether a stream is open is read.
//!
//! Linux: ALSA writes the state of each sound card's streams under `/proc/asound`, whichever sound server
//! runs. Bluetooth headsets have no ALSA card, and there is no cheap reading for the camera or for a
//! full-screen window. Windows: the list behind its own microphone and camera icons (the registry's
//! `ConsentStore`), the output's level meter, and the state it holds notifications back in.
#![cfg_attr(target_os = "macos", allow(dead_code))]

/// Whether a stream of any card under an `/proc/asound` root runs. `kind` is `p` for playback and `c` for
/// capture, the last letter of `card0/pcm0p/sub0/status`.
#[cfg(any(target_os = "linux", test))]
fn stream_runs(root: &std::path::Path, kind: char) -> bool {
    let list = |dir: &std::path::Path, prefix: &str| -> Vec<std::path::PathBuf> {
        let named = |p: &std::path::PathBuf| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(prefix));
        std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(named).collect()).unwrap_or_default()
    };
    list(root, "card")
        .iter()
        // `card0` is the folder; an alias such as `PCH` links to it and is not read twice.
        .flat_map(|card| list(card, "pcm"))
        .filter(|pcm| pcm.to_string_lossy().ends_with(kind))
        .flat_map(|pcm| list(&pcm, "sub"))
        .any(|sub| std::fs::read_to_string(sub.join("status")).is_ok_and(|s| s.lines().any(|l| l.trim() == "state: RUNNING")))
}

/// Whether an entry of the Windows list is in use: started since the computer did, and not stopped. An app
/// that crashed leaves an entry without an end behind; the start time tells those of earlier days apart.
#[cfg(any(windows, test))]
fn in_use(start: u64, stop: u64, booted: u64) -> bool {
    stop == 0 && start >= booted
}

#[cfg(target_os = "linux")]
mod imp {
    use super::stream_runs;
    use std::path::Path;

    const ROOT: &str = "/proc/asound";

    pub fn readable() -> bool {
        Path::new(ROOT).is_dir()
    }

    pub fn microphone() -> bool {
        stream_runs(Path::new(ROOT), 'c')
    }

    pub fn camera() -> bool {
        false
    }

    pub fn playing() -> bool {
        stream_runs(Path::new(ROOT), 'p')
    }

    pub fn fullscreen() -> bool {
        false
    }
}

#[cfg(windows)]
mod imp {
    use super::in_use;
    use std::{
        ptr::{null, null_mut},
        sync::Mutex,
        time::{Duration, Instant},
    };
    use windows::Win32::{
        Media::Audio::{eMultimedia, eRender, Endpoints::IAudioMeterInformation, IMMDeviceEnumerator, MMDeviceEnumerator},
        System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED},
    };
    use windows_sys::Win32::{
        Foundation::{ERROR_SUCCESS, FILETIME},
        System::{
            Registry::{RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_QWORD},
            SystemInformation::{GetSystemTimeAsFileTime, GetTickCount64},
        },
        UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN},
    };

    const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// An open registry key, closed when it goes.
    struct Key(HKEY);

    impl Key {
        fn open(parent: HKEY, path: &str) -> Option<Self> {
            let mut key = null_mut();
            // SAFETY: a terminated path and one out-param.
            let opened = unsafe { RegOpenKeyExW(parent, wide(path).as_ptr(), 0, KEY_READ, &mut key) };
            (opened == ERROR_SUCCESS).then_some(Self(key))
        }

        fn children(&self) -> Vec<String> {
            let mut out = Vec::new();
            loop {
                // A key's name has at most 255 characters.
                let (mut name, mut len) = ([0u16; 256], 256u32);
                // SAFETY: the buffer holds `len` characters; the parameters left out are optional.
                let read = unsafe {
                    RegEnumKeyExW(self.0, out.len() as u32, name.as_mut_ptr(), &mut len, null(), null_mut(), null_mut(), null_mut())
                };
                if read != ERROR_SUCCESS {
                    return out;
                }
                out.push(String::from_utf16_lossy(&name[..len as usize]));
            }
        }

        fn number(&self, name: &str) -> Option<u64> {
            let (mut value, mut size) = (0u64, 8u32);
            // SAFETY: the flag admits eight-byte values only, which is what `value` holds.
            let read = unsafe {
                RegGetValueW(self.0, null(), wide(name).as_ptr(), RRF_RT_REG_QWORD, null_mut(), (&raw mut value).cast(), &mut size)
            };
            (read == ERROR_SUCCESS).then_some(value)
        }
    }

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: opened by `open`, closed once.
            unsafe { RegCloseKey(self.0) };
        }
    }

    /// When the computer started, in the units of the list: 100 ns since 1601.
    fn booted() -> u64 {
        let mut now = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        // SAFETY: one out-param, and a call without arguments.
        let up = unsafe {
            GetSystemTimeAsFileTime(&mut now);
            GetTickCount64()
        };
        (u64::from(now.dwHighDateTime) << 32 | u64::from(now.dwLowDateTime)).saturating_sub(up * 10_000)
    }

    /// Whether any app uses the `microphone` or the `webcam`. Store apps stand in the list itself, all others
    /// one level down under `NonPackaged`.
    fn used(what: &str) -> bool {
        let Some(list) = Key::open(HKEY_CURRENT_USER, &format!(r"{STORE}\{what}")) else { return false };
        let booted = booted();
        let any = |parent: &Key| {
            parent.children().iter().filter_map(|name| Key::open(parent.0, name)).any(|app| {
                matches!((app.number("LastUsedTimeStart"), app.number("LastUsedTimeStop")), (Some(start), Some(stop)) if in_use(start, stop, booted))
            })
        };
        any(&list) || Key::open(list.0, "NonPackaged").is_some_and(|apps| any(&apps))
    }

    pub fn readable() -> bool {
        true
    }

    pub fn microphone() -> bool {
        used("microphone")
    }

    pub fn camera() -> bool {
        used("webcam")
    }

    /// The level the default output plays at right now, from 0 to 1.
    fn level() -> Option<f32> {
        // SAFETY: documented COM calls; the interfaces release themselves. Starting COM again on a thread that
        // has it changes nothing.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let output = devices.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            output.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok()?.GetPeakValue().ok()
        }
    }

    /// Sound within the last half minute: music and speech have silent moments.
    pub fn playing() -> bool {
        static HEARD: Mutex<Option<Instant>> = Mutex::new(None);
        let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
        if level().is_some_and(|l| l > 0.0001) {
            *heard = Some(Instant::now());
        }
        heard.is_some_and(|at| at.elapsed() < Duration::from_secs(30))
    }

    pub fn fullscreen() -> bool {
        let mut state = 0;
        // SAFETY: one out-param.
        let read = unsafe { SHQueryUserNotificationState(&mut state) };
        read == 0 && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
    }
}

#[cfg(not(target_os = "macos"))]
pub use imp::{camera, fullscreen, microphone, playing, readable};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_stream_is_found_by_its_direction() {
        let root = std::env::temp_dir().join(format!("tf-asound-{}", std::process::id()));
        let status = |path: &str, text: &str| {
            let dir = root.join(path);
            std::fs::create_dir_all(&dir).expect("dir");
            std::fs::write(dir.join("status"), text).expect("status");
        };
        assert!(!stream_runs(&root, 'p'), "no sound card");
        status("card0/pcm0p/sub0", "closed\n");
        status("card0/pcm0c/sub0", "closed\n");
        status("card1/pcm3p/sub0", "state: PREPARED\nowner_pid   : 7\n");
        assert!(!stream_runs(&root, 'p') && !stream_runs(&root, 'c'));
        status("card1/pcm3p/sub0", "state: RUNNING\nowner_pid   : 7\n");
        assert!(stream_runs(&root, 'p') && !stream_runs(&root, 'c'));
        status("card0/pcm0c/sub1", "state: RUNNING\n");
        assert!(stream_runs(&root, 'c'));
        std::fs::remove_dir_all(&root).expect("clean up");
    }

    #[test]
    fn an_entry_left_by_a_crash_before_the_last_start_is_not_in_use() {
        assert!(in_use(500, 0, 100));
        assert!(!in_use(500, 600, 100), "stopped");
        assert!(!in_use(50, 0, 100), "from before the computer started");
    }
}
