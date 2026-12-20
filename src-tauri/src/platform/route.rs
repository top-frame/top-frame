//! The default route on Windows and Linux: which interface it leaves by and the gateway it uses.
//!
//! Linux reads `/proc/net/route`. Windows runs `route print -4 0.0.0.0` once per cache window, with
//! no console window. The parsers are pure so their tests run on every platform.
#![cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]

use std::{
    net::Ipv4Addr,
    sync::Mutex,
    time::{Duration, Instant},
};

/// The default route. `iface` is the interface name on Linux and the local IPv4 address of the
/// interface on Windows (its route table names interfaces that way); `gateway` is None when the
/// destination is on-link.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub iface: String,
    pub gateway: Option<String>,
}

/// `/proc/net/route`: the default route with the lowest metric. Addresses there are hex in the
/// host's byte order, which is little-endian on every machine Top Frame ships for.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_proc_net_route(text: &str) -> Option<Route> {
    text.lines()
        .skip(1)
        .filter_map(|line| {
            // Iface Destination Gateway Flags RefCnt Use Metric Mask MTU Window IRTT
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 8 || f[1] != "00000000" || f[7] != "00000000" {
                return None;
            }
            let metric: u32 = f[6].parse().ok()?;
            let gw = u32::from_str_radix(f[2], 16).ok()?.swap_bytes();
            let gateway = (gw != 0).then(|| Ipv4Addr::from(gw).to_string());
            Some((metric, Route { iface: f[0].to_string(), gateway }))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, route)| route)
}

/// `route print -4 0.0.0.0`: the default-route rows, `Network Destination, Netmask, Gateway,
/// Interface, Metric`. The lowest metric wins; `On-link` means no gateway.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_route_print(text: &str) -> Option<Route> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() != 5 || f[0] != "0.0.0.0" || f[1] != "0.0.0.0" {
                return None;
            }
            let metric: u32 = f[4].parse().ok()?;
            let gateway = (f[2] != "On-link").then(|| f[2].to_string());
            Some((metric, Route { iface: f[3].to_string(), gateway }))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, route)| route)
}

const TTL: Duration = Duration::from_secs(30);

/// The current default route, read at most once per `TTL`: the sampler asks on every tick.
pub fn default_route() -> Option<Route> {
    static CACHE: Mutex<Option<(Instant, Option<Route>)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, route)) = cache.as_ref() {
        if at.elapsed() < TTL {
            return route.clone();
        }
    }
    let route = read_now();
    *cache = Some((Instant::now(), route.clone()));
    route
}

#[cfg(target_os = "linux")]
fn read_now() -> Option<Route> {
    parse_proc_net_route(&std::fs::read_to_string("/proc/net/route").ok()?)
}

#[cfg(windows)]
fn read_now() -> Option<Route> {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW: the GUI build must not flash a console.
    let out = std::process::Command::new("route")
        .args(["print", "-4", "0.0.0.0"])
        .creation_flags(0x0800_0000)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    parse_route_print(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(not(any(target_os = "linux", windows)))]
fn read_now() -> Option<Route> {
    None
}

#[cfg(test)]
mod tests {
    use super::{parse_proc_net_route, parse_route_print, Route};

    #[test]
    fn proc_net_route_reads_the_lowest_metric_default_route() {
        let text = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                    wlan0\t00000000\t0102A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                    eth0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
                    eth0\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n";
        let r = parse_proc_net_route(text).unwrap();
        assert_eq!(r, Route { iface: "eth0".into(), gateway: Some("192.168.1.1".into()) });
    }

    #[test]
    fn a_tunnel_default_route_has_no_gateway_and_wins_on_metric() {
        let text = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n\
                    wlan0\t00000000\t0102A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                    tun0\t00000000\t00000000\t0001\t0\t0\t50\t00000000\t0\t0\t0\n";
        let r = parse_proc_net_route(text).unwrap();
        assert_eq!(r, Route { iface: "tun0".into(), gateway: None });
    }

    #[test]
    fn no_default_route_reads_none() {
        let text = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n\
                    eth0\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n";
        assert!(parse_proc_net_route(text).is_none());
        assert!(parse_proc_net_route("").is_none());
    }

    #[test]
    fn route_print_reads_the_default_row_and_on_link_has_no_gateway() {
        let text = "===========================================================================\n\
                    IPv4 Route Table\n\
                    ===========================================================================\n\
                    Active Routes:\n\
                    Network Destination        Netmask          Gateway       Interface  Metric\n\
                              0.0.0.0          0.0.0.0      192.168.1.1    192.168.1.50      35\n\
                              0.0.0.0          0.0.0.0         10.8.0.1       10.8.0.2      10\n\
                           10.8.0.0    255.255.255.0         On-link        10.8.0.2     291\n";
        let r = parse_route_print(text).unwrap();
        assert_eq!(r, Route { iface: "10.8.0.2".into(), gateway: Some("10.8.0.1".into()) });
        let on_link = "  0.0.0.0  0.0.0.0  On-link  10.8.0.2  291\n";
        assert_eq!(parse_route_print(on_link).unwrap().gateway, None);
        assert!(parse_route_print("Persistent Routes:\nNone\n").is_none());
    }
}
