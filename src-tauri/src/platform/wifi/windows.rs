//! Windows: signal, channel and radio state from the WLAN API, the network's name from WinRT.
//!
//! Since Windows 11 24H2 the WLAN API shares names, access points and nearby networks only with apps allowed
//! under Location, and the first such call makes Windows ask. The readings here use the calls that need no
//! permission, so only the Scan button can bring that question up. `wlanapi.dll` is missing on some Windows
//! Server installs, so it is loaded when it is first needed and not linked.
#![cfg_attr(not(windows), allow(dead_code))]

/// What a network's beacon says about how to join it: the capability bits and the information elements.
fn security(privacy: bool, elements: &[u8]) -> &'static str {
    let (mut rest, mut wpa, mut rsn) = (elements, false, None);
    while let [id, len, tail @ ..] = rest {
        let Some((body, next)) = tail.split_at_checked(usize::from(*len)) else { break };
        match id {
            48 => rsn = Some(key_kinds(body)),
            // Microsoft's own element, from before WPA2.
            221 => wpa |= body.starts_with(&[0x00, 0x50, 0xf2, 0x01]),
            _ => {}
        }
        rest = next;
    }
    match rsn {
        Some(kinds) => {
            let any = |of: &[u8]| kinds.iter().any(|k| of.contains(k));
            // 1, 3, 5, 11 to 13: 802.1X. 8, 9, 24, 25: SAE. 2, 4, 6: a password under WPA2. 18: encrypted, no password.
            let (enterprise, sae, psk) = (any(&[1, 3, 5, 11, 12, 13]), any(&[8, 9, 24, 25]), any(&[2, 4, 6]));
            match (enterprise, sae, psk) {
                (true, ..) => "Enterprise",
                (_, true, true) => "WPA2/WPA3",
                (_, true, false) => "WPA3",
                (_, false, true) => "WPA2",
                _ if any(&[18]) => "Open",
                _ => "Unknown",
            }
        }
        None if wpa => "WPA",
        None if privacy => "WEP",
        None => "Open",
    }
}

/// The key management kinds (00-0F-AC:n) of an RSN element: version, group cipher, pairwise ciphers, then these.
fn key_kinds(rsn: &[u8]) -> Vec<u8> {
    let count = |at: usize| rsn.get(at..at + 2).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])));
    let kinds = || {
        let at = 8 + 4 * count(6)?;
        let list = rsn.get(at + 2..at + 2 + 4 * count(at)?)?;
        Some(list.chunks(4).filter(|k| k[..3] == [0x00, 0x0f, 0xac]).map(|k| k[3]).collect())
    };
    kinds().unwrap_or_default()
}

/// The band a bare channel number belongs to, or 0: 1, 5, 9, 13 and 149 to 177 exist at 6 GHz as well.
fn band_of(channel: u32) -> u8 {
    match channel {
        2..=4 | 6..=8 | 10..=12 | 14 => 2,
        36..=144 if channel.is_multiple_of(2) => 5,
        _ => 0,
    }
}

#[cfg(windows)]
pub use api::{read, scan};

#[cfg(windows)]
mod api {
    use super::super::channel_of;
    use crate::wifi::{Neighbour, Wifi};
    use std::{ffi::c_void, ptr::null, sync::OnceLock, time::Duration};
    use windows_sys::{
        core::{s, w, BOOL, GUID},
        Win32::{
            Foundation::{ERROR_ACCESS_DENIED, HANDLE},
            NetworkManagement::WiFi::{
                dot11_BSS_type_any, dot11_radio_state_off, wlan_interface_state_connected, wlan_intf_opcode_channel_number,
                wlan_intf_opcode_radio_state, wlan_intf_opcode_rssi, DOT11_BSS_TYPE, DOT11_SSID, WLAN_BSS_LIST, WLAN_INTERFACE_INFO,
                WLAN_INTERFACE_INFO_LIST, WLAN_INTF_OPCODE, WLAN_OPCODE_VALUE_TYPE, WLAN_PHY_RADIO_STATE, WLAN_RAW_DATA,
            },
            System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
        },
    };

    type Open = unsafe extern "system" fn(u32, *const c_void, *mut u32, *mut HANDLE) -> u32;
    type Close = unsafe extern "system" fn(HANDLE, *const c_void) -> u32;
    type Enum = unsafe extern "system" fn(HANDLE, *const c_void, *mut *mut WLAN_INTERFACE_INFO_LIST) -> u32;
    type Query = unsafe extern "system" fn(
        HANDLE,
        *const GUID,
        WLAN_INTF_OPCODE,
        *const c_void,
        *mut u32,
        *mut *mut c_void,
        *mut WLAN_OPCODE_VALUE_TYPE,
    ) -> u32;
    type Free = unsafe extern "system" fn(*const c_void);
    type Scan = unsafe extern "system" fn(HANDLE, *const GUID, *const DOT11_SSID, *const WLAN_RAW_DATA, *const c_void) -> u32;
    type BssList = unsafe extern "system" fn(
        HANDLE,
        *const GUID,
        *const DOT11_SSID,
        DOT11_BSS_TYPE,
        BOOL,
        *const c_void,
        *mut *mut WLAN_BSS_LIST,
    ) -> u32;

    /// The functions used of `wlanapi.dll`.
    struct Api {
        open: Open,
        close: Close,
        interfaces: Enum,
        query: Query,
        free: Free,
        scan: Scan,
        bss_list: BssList,
    }

    fn api() -> Option<&'static Api> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        API.get_or_init(|| {
            // SAFETY: a system library from the system folder only, never unloaded; each function is given the
            // signature its documentation states.
            unsafe {
                let lib = LoadLibraryExW(w!("wlanapi.dll"), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
                if lib.is_null() {
                    return None;
                }
                Some(Api {
                    open: std::mem::transmute::<unsafe extern "system" fn() -> isize, Open>(GetProcAddress(lib, s!("WlanOpenHandle"))?),
                    close: std::mem::transmute::<unsafe extern "system" fn() -> isize, Close>(GetProcAddress(lib, s!("WlanCloseHandle"))?),
                    interfaces: std::mem::transmute::<unsafe extern "system" fn() -> isize, Enum>(GetProcAddress(
                        lib,
                        s!("WlanEnumInterfaces"),
                    )?),
                    query: std::mem::transmute::<unsafe extern "system" fn() -> isize, Query>(GetProcAddress(
                        lib,
                        s!("WlanQueryInterface"),
                    )?),
                    free: std::mem::transmute::<unsafe extern "system" fn() -> isize, Free>(GetProcAddress(lib, s!("WlanFreeMemory"))?),
                    scan: std::mem::transmute::<unsafe extern "system" fn() -> isize, Scan>(GetProcAddress(lib, s!("WlanScan"))?),
                    bss_list: std::mem::transmute::<unsafe extern "system" fn() -> isize, BssList>(GetProcAddress(
                        lib,
                        s!("WlanGetNetworkBssList"),
                    )?),
                })
            }
        })
        .as_ref()
    }

    /// A connection to the WLAN service, closed when it goes out of scope.
    struct Client(&'static Api, HANDLE);

    impl Drop for Client {
        fn drop(&mut self) {
            // SAFETY: the handle `open` gave, closed once.
            unsafe { (self.0.close)(self.1, null()) };
        }
    }

    impl Client {
        /// `None` without the library, or without the service (a PC that never had Wi-Fi).
        fn new() -> Option<Self> {
            let api = api()?;
            let (mut version, mut handle): (u32, HANDLE) = (0, std::ptr::null_mut());
            // SAFETY: two out-params; version 2 is the one since Vista.
            (unsafe { (api.open)(2, null(), &mut version, &mut handle) } == 0).then_some(Self(api, handle))
        }

        /// The connected interface, else the first one.
        fn interface(&self) -> Option<WLAN_INTERFACE_INFO> {
            let mut list = std::ptr::null_mut();
            // SAFETY: on success the service allocates a list with as many entries as it says, freed below.
            unsafe {
                if (self.0.interfaces)(self.1, null(), &mut list) != 0 || list.is_null() {
                    return None;
                }
                let first = (&raw const (*list).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>();
                let all = std::slice::from_raw_parts(first, (*list).dwNumberOfItems as usize);
                let found = all.iter().find(|i| i.isState == wlan_interface_state_connected).or(all.first()).copied();
                (self.0.free)(list.cast());
                found
            }
        }

        /// The bytes of one property of an interface.
        fn query(&self, iface: &GUID, what: WLAN_INTF_OPCODE) -> Option<Vec<u8>> {
            let (mut size, mut data) = (0u32, std::ptr::null_mut());
            // SAFETY: on success `data` holds `size` bytes, copied before they are freed.
            unsafe {
                if (self.0.query)(self.1, iface, what, null(), &mut size, &mut data, std::ptr::null_mut()) != 0 || data.is_null() {
                    return None;
                }
                let bytes = std::slice::from_raw_parts(data.cast::<u8>(), size as usize).to_vec();
                (self.0.free)(data);
                Some(bytes)
            }
        }

        fn number(&self, iface: &GUID, what: WLAN_INTF_OPCODE) -> Option<u32> {
            Some(u32::from_ne_bytes(self.query(iface, what)?.get(..4)?.try_into().ok()?))
        }

        /// Off when every radio of the interface is, by software or by a switch.
        fn radio_on(&self, iface: &GUID) -> bool {
            let Some(bytes) = self.query(iface, wlan_intf_opcode_radio_state) else { return true };
            let words: Vec<u32> = bytes.as_chunks::<4>().0.iter().map(|w| u32::from_ne_bytes(*w)).collect();
            // A count, then per radio its number, the software state and the hardware state.
            const { assert!(size_of::<WLAN_PHY_RADIO_STATE>() == 12) };
            let Some((&n, states)) = words.split_first() else { return true };
            let off = dot11_radio_state_off as u32;
            n == 0 || states.as_chunks::<3>().0.iter().take(n as usize).any(|s| s[1] != off && s[2] != off)
        }
    }

    /// The name of the connected network. This way needs no Location permission.
    fn name() -> Option<String> {
        use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
        let profiles = NetworkInformation::GetConnectionProfiles().ok()?;
        profiles
            .into_iter()
            .filter(|p| p.IsWlanConnectionProfile().unwrap_or(false))
            .filter(|p| p.GetNetworkConnectivityLevel().is_ok_and(|l| l != NetworkConnectivityLevel::None))
            .find_map(|p| Some(p.WlanConnectionProfileDetails().ok()?.GetConnectedSsid().ok()?.to_string()))
            .filter(|s| !s.is_empty())
    }

    pub fn read() -> Option<Wifi> {
        let client = Client::new()?;
        let iface = client.interface()?;
        let id = &iface.InterfaceGuid;
        if !client.radio_on(id) {
            return Some(Wifi::default());
        }
        let on = Wifi { on: true, name_access: "allowed", ..Default::default() };
        if iface.isState != wlan_interface_state_connected {
            return Some(on);
        }
        let channel = client.number(id, wlan_intf_opcode_channel_number).unwrap_or(0);
        let ssid = name();
        Some(Wifi {
            name_access: if ssid.is_some() { "" } else { "allowed" },
            ssid,
            rssi: client.number(id, wlan_intf_opcode_rssi).map_or(0, |v| (v as i32).min(0)),
            channel,
            band: super::band_of(channel),
            ..on
        })
    }

    /// Windows asks for Location the first time; without it both calls are refused.
    pub fn scan() -> Result<Vec<Neighbour>, String> {
        let client = Client::new().ok_or("This computer has no Wi-Fi")?;
        let iface = client.interface().ok_or("This computer has no Wi-Fi")?;
        let id = &iface.InterfaceGuid;
        if !client.radio_on(id) {
            return Err("Wi-Fi is off. Switch it on to scan.".into());
        }
        let failed = |code: u32| {
            match code {
            0 => None,
            ERROR_ACCESS_DENIED => Some(
                "Windows shows nearby networks only to apps allowed under Settings › Privacy & security › Location. Top Frame never reads your location."
                    .to_string(),
            ),
            code => Some(format!("The scan failed: {}", std::io::Error::from_raw_os_error(code as i32))),
        }
        };
        // SAFETY: a live client and interface; no filter, no extra data.
        if let Some(why) = failed(unsafe { (client.0.scan)(client.1, id, null(), null(), null()) }) {
            return Err(why);
        }
        // Drivers must finish a scan within 4 seconds.
        std::thread::sleep(Duration::from_secs(4));
        let joined = (iface.isState == wlan_interface_state_connected).then(name).flatten();
        let mut list: *mut WLAN_BSS_LIST = std::ptr::null_mut();
        // SAFETY: on success the service allocates the list, with as many entries as it says; the information elements
        // of an entry lie at `ulIeOffset` from that entry, inside the same allocation. Freed below.
        unsafe {
            if let Some(why) = failed((client.0.bss_list)(client.1, id, null(), dot11_BSS_type_any, 0, null(), &mut list)) {
                return Err(why);
            }
            if list.is_null() {
                return Ok(Vec::new());
            }
            let first = (&raw const (*list).wlanBssEntries).cast::<windows_sys::Win32::NetworkManagement::WiFi::WLAN_BSS_ENTRY>();
            let found = (0..(*list).dwNumberOfItems as usize)
                .map(|i| {
                    let at = first.add(i);
                    let e = &*at;
                    let name = &e.dot11Ssid.ucSSID[..(e.dot11Ssid.uSSIDLength as usize).min(32)];
                    // A hidden network sends no name, or zeros in its place.
                    let ssid = name.iter().any(|b| *b != 0).then(|| String::from_utf8_lossy(name).into_owned());
                    let elements = std::slice::from_raw_parts(at.cast::<u8>().add(e.ulIeOffset as usize), e.ulIeSize as usize);
                    let (channel, band) = channel_of(e.ulChCenterFrequency / 1000);
                    Neighbour {
                        joined: ssid.is_some() && ssid == joined,
                        ssid,
                        rssi: e.lRssi,
                        channel,
                        band,
                        security: super::security(e.usCapabilityInformation & 0x10 != 0, elements),
                    }
                })
                .collect();
            (client.0.free)(list.cast());
            Ok(found)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{band_of, security};

    /// An RSN element with these key management kinds, as a beacon carries it.
    fn rsn(kinds: &[u8]) -> Vec<u8> {
        let mut body = vec![1, 0, 0x00, 0x0f, 0xac, 4, 1, 0, 0x00, 0x0f, 0xac, 4, kinds.len() as u8, 0];
        kinds.iter().for_each(|k| body.extend([0x00, 0x0f, 0xac, *k]));
        body.extend([0, 0]);
        [vec![48, body.len() as u8], body].concat()
    }

    #[test]
    fn beacons_say_how_a_network_is_protected() {
        let name = [0u8, 4, b'H', b'o', b'm', b'e'];
        let of = |e: Vec<u8>| security(true, &[name.to_vec(), e].concat());
        assert_eq!(of(rsn(&[2])), "WPA2");
        assert_eq!(of(rsn(&[2, 8])), "WPA2/WPA3");
        assert_eq!(of(rsn(&[8])), "WPA3");
        assert_eq!(of(rsn(&[1])), "Enterprise");
        assert_eq!(of(rsn(&[18])), "Open");
        assert_eq!(of(vec![221, 6, 0x00, 0x50, 0xf2, 0x01, 1, 0]), "WPA");
        assert_eq!(security(true, &name), "WEP");
        assert_eq!(security(false, &name), "Open");
        // Cut short: nothing is read past the end, nothing is made up.
        assert_eq!(of(vec![48, 20, 1, 0]), "WEP");
        assert_eq!(of(vec![48, 2, 1, 0]), "Unknown");
    }

    #[test]
    fn a_channel_number_that_two_bands_share_names_none() {
        assert_eq!([band_of(6), band_of(11), band_of(36), band_of(100)], [2, 2, 5, 5]);
        assert_eq!([band_of(0), band_of(1), band_of(37), band_of(149)], [0; 4]);
    }
}
