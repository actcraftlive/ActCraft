//! WLED devices (LED strips and matrices running the open WLED firmware) on the local network:
//! finding them (mDNS `_wled._tcp`) and reading what each is (its JSON API, `/json/info` and
//! `/json/state`). WLED asks for no account and no pairing. Nothing here changes a device.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use serde_json::Value;

use crate::local_net;

/// The service WLED devices announce.
const SERVICE: &[&str] = &["_wled", "_tcp", "local"];
/// The most segments read from one device (WLED itself keeps at most 32).
const MAX_SEGMENTS: usize = 32;

/// One part of a device's LEDs that WLED drives on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WledSegment {
    pub id: u32,
    /// Empty when the segment has no name of its own.
    pub name: String,
    /// The first LED and the one after the last.
    pub start: u32,
    pub stop: u32,
}

/// A WLED device: where it is, its name, firmware version, number of LEDs and segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WledDevice {
    pub address: Ipv4Addr,
    pub name: String,
    pub version: String,
    pub leds: u32,
    pub segments: Vec<WledSegment>,
}

/// Looks for WLED devices on the local network for `wait`; their addresses.
pub fn discover(wait: Duration) -> Result<Vec<Ipv4Addr>, String> {
    local_net::discover(SERVICE, wait)
}

/// The device's HTTP port.
pub fn device_at(ip: Ipv4Addr) -> SocketAddr {
    SocketAddr::new(IpAddr::V4(ip), 80)
}

/// A text field of an answer, cut to `max` characters.
fn text(v: &Value, key: &str, max: usize) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().chars().filter(|c| !c.is_control()).take(max).collect()
}

/// A count of an answer, bounded.
fn count(v: Option<&Value>) -> u32 {
    v.and_then(Value::as_u64).map_or(0, |n| u32::try_from(n.min(100_000)).unwrap_or(0))
}

/// Reads what the device at `addr` is (its info and its segments); `ip` is the address it is
/// listed under.
pub fn read(addr: SocketAddr, ip: Ipv4Addr) -> Result<WledDevice, String> {
    let info: Value = serde_json::from_str(&local_net::request(addr, "GET", "/json/info", None)?)
        .map_err(|_| "the device's answer is not WLED's".to_owned())?;
    if info.get("ver").and_then(Value::as_str).is_none() {
        return Err("the device's answer is not WLED's".to_owned());
    }
    let state: Value = serde_json::from_str(&local_net::request(addr, "GET", "/json/state", None)?)
        .map_err(|_| "the device's answer is not WLED's".to_owned())?;
    let segments = state
        .get("seg")
        .and_then(Value::as_array)
        .map(|segs| {
            segs.iter()
                .take(MAX_SEGMENTS)
                // A segment that is switched off in the list (`stop` 0) holds no LEDs.
                .filter(|s| count(s.get("stop")) > count(s.get("start")))
                .map(|s| WledSegment {
                    id: count(s.get("id")),
                    name: text(s, "n", 64),
                    start: count(s.get("start")),
                    stop: count(s.get("stop")),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(WledDevice {
        address: ip,
        name: text(&info, "name", 64),
        version: text(&info, "ver", 32),
        leds: count(info.get("leds").and_then(|l| l.get("count"))),
        segments,
    })
}

/// Finds WLED devices for `wait` and reads each, along with any `extra` addresses typed in
/// (for a network where mDNS does not get through). A device that does not answer as WLED
/// is left out; when none answers, why the last one did not.
pub fn find(wait: Duration, extra: &[Ipv4Addr]) -> Result<Vec<WledDevice>, String> {
    let mut addresses = discover(wait).unwrap_or_default();
    for ip in extra {
        if !addresses.contains(ip) {
            addresses.push(*ip);
        }
    }
    let mut found = Vec::new();
    let mut last_error = None;
    for ip in addresses {
        match read(device_at(ip), ip) {
            Ok(d) => found.push(d),
            Err(e) => last_error = Some(format!("{ip}: {e}")),
        }
    }
    found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.address.cmp(&b.address)));
    match (found.is_empty(), last_error) {
        (true, Some(e)) if !extra.is_empty() => Err(e),
        _ => Ok(found),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_net::tests::fake_device;

    #[test]
    fn a_device_says_its_name_leds_and_segments() {
        let Some((addr, device)) = fake_device(vec![
            r#"{"ver":"0.14.4","name":"Stage left","leds":{"count":120,"fps":42},"mac":"aabbccddeeff"}"#,
            r#"{"on":true,"bri":128,"seg":[{"id":0,"start":0,"stop":60,"n":"Front"},{"id":1,"start":60,"stop":120},{"id":2,"start":0,"stop":0}]}"#,
        ]) else {
            return;
        };
        let got = read(addr, Ipv4Addr::new(192, 168, 1, 40));
        let seen = device.join().unwrap_or_default();
        assert!(seen[0].starts_with("GET /json/info HTTP/1.1"), "{seen:?}");
        assert!(seen[1].starts_with("GET /json/state HTTP/1.1"));
        assert_eq!(
            got,
            Ok(WledDevice {
                address: Ipv4Addr::new(192, 168, 1, 40),
                name: "Stage left".to_owned(),
                version: "0.14.4".to_owned(),
                leds: 120,
                segments: vec![
                    WledSegment { id: 0, name: "Front".to_owned(), start: 0, stop: 60 },
                    WledSegment { id: 1, name: String::new(), start: 60, stop: 120 },
                ],
            })
        );
    }

    #[test]
    fn something_else_on_the_address_is_no_wled_device() {
        let Some((addr, device)) = fake_device(vec![r#"{"hello":"world"}"#]) else { return };
        assert_eq!(read(addr, Ipv4Addr::LOCALHOST), Err("the device's answer is not WLED's".to_owned()));
        let _ = device.join();
        let Some((addr, device)) = fake_device(vec!["<html>router</html>"]) else { return };
        assert!(read(addr, Ipv4Addr::LOCALHOST).is_err());
        let _ = device.join();
    }

    #[test]
    fn hostile_answers_stay_bounded() {
        let long = "x".repeat(10_000);
        let info = format!(r#"{{"ver":"{long}","name":"{long}\u0007","leds":{{"count":99999999999}}}}"#);
        let seg: Vec<String> = (0..100).map(|i| format!(r#"{{"id":{i},"start":0,"stop":10}}"#)).collect();
        let state = format!(r#"{{"seg":[{}]}}"#, seg.join(","));
        let (info, state): (&'static str, &'static str) = (info.leak(), state.leak());
        let Some((addr, device)) = fake_device(vec![info, state]) else { return };
        let got = read(addr, Ipv4Addr::LOCALHOST);
        let _ = device.join();
        assert!(got.is_ok(), "{got:?}");
        let Ok(d) = got else { return };
        assert_eq!((d.name.chars().count(), d.version.chars().count()), (64, 32));
        assert!(!d.name.contains('\u{7}'));
        assert_eq!(d.leds, 100_000);
        assert_eq!(d.segments.len(), MAX_SEGMENTS);
    }
}
