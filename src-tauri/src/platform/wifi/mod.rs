//! Wi-Fi details on Windows and Linux (macOS asks CoreWLAN, see `crate::wifi`).

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(any(windows, test))]
mod windows;

use crate::wifi::{Neighbour, Wifi};

/// `None` when this computer has no Wi-Fi, or nothing here can read it.
pub fn read() -> Option<Wifi> {
    #[cfg(target_os = "linux")]
    return linux::read();
    #[cfg(windows)]
    return windows::read();
    #[cfg(not(any(target_os = "linux", windows)))]
    None
}

/// The networks in range. Blocks for a few seconds.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn scan() -> Result<Vec<Neighbour>, String> {
    #[cfg(target_os = "linux")]
    return linux::scan();
    #[cfg(windows)]
    return windows::scan();
    #[cfg(not(any(target_os = "linux", windows)))]
    Err(super::unsupported("Wi-Fi scanning"))
}

/// Whether this build can read Wi-Fi. A computer without Wi-Fi is not short of a reader.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn readable() -> bool {
    #[cfg(target_os = "linux")]
    return linux::readable();
    #[cfg(not(target_os = "linux"))]
    cfg!(windows)
}

#[cfg(target_os = "linux")]
pub use linux::switch;

/// Channel and band (2, 5 or 6 GHz) of a centre frequency in MHz; zeros for one outside them.
fn channel_of(mhz: u32) -> (u32, u8) {
    match mhz {
        2484 => (14, 2),
        2412..=2472 => ((mhz - 2407) / 5, 2),
        5160..=5885 => ((mhz - 5000) / 5, 5),
        5935 => (2, 6),
        5955..=7115 => ((mhz - 5950) / 5, 6),
        _ => (0, 0),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn frequencies_have_their_channel_and_band() {
        let of = super::channel_of;
        assert_eq!([of(2412), of(2437), of(2472), of(2484)], [(1, 2), (6, 2), (13, 2), (14, 2)]);
        assert_eq!([of(5180), of(5500), of(5825)], [(36, 5), (100, 5), (165, 5)]);
        assert_eq!([of(5955), of(6135), of(7115)], [(1, 6), (37, 6), (233, 6)]);
        assert_eq!([of(0), of(900), of(60480)], [(0, 0); 3]);
    }

    /// Most test machines have no Wi-Fi: asking must still come back, with or without an answer.
    #[test]
    fn this_machine_answers() {
        if let Some(w) = super::read() {
            assert!(w.rssi <= 0, "{w:?}");
        }
    }
}
