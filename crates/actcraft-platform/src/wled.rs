//! WLED devices (LED strips and matrices running the open WLED firmware) on the local network:
//! finding them (mDNS `_wled._tcp`) and reading what each is (its JSON API, `/json/info` and
//! `/json/state`), and sending its LEDs colours over WLED's realtime UDP protocol, which a device
//! shows while packets come and leaves two seconds after the last one. WLED asks for no account
//! and no pairing. Nothing here changes a device's settings.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
    /// The presets saved on it: number (1-250) and name, by number.
    pub presets: Vec<(u16, String)>,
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
        // Presets are a nice-to-have: a device that can't list them is still listed.
        presets: presets(addr).unwrap_or_default(),
    })
}

/// The presets saved on the device at `addr` (`/presets.json`): number and name, by number.
/// Presets without a name are called by their number.
pub fn presets(addr: SocketAddr) -> Result<Vec<(u16, String)>, String> {
    let all: Value = serde_json::from_str(&local_net::request(addr, "GET", "/presets.json", None)?)
        .map_err(|_| "the device's presets are not WLED's".to_owned())?;
    let map = all.as_object().ok_or("the device's presets are not WLED's")?;
    let mut out: Vec<(u16, String)> = map
        .iter()
        .filter_map(|(id, p)| {
            let id = id.parse::<u16>().ok().filter(|n| (1..=250).contains(n))?;
            // Number 0 and empty slots hold nothing.
            p.as_object().filter(|o| !o.is_empty())?;
            let name = text(p, "n", 64);
            Some((id, if name.is_empty() { id.to_string() } else { name }))
        })
        .collect();
    out.sort_by_key(|(id, _)| *id);
    Ok(out)
}

/// Asks the device at `addr` to show its preset `preset` (1-250) now.
pub fn recall(addr: SocketAddr, preset: u16) -> Result<(), String> {
    let answer = local_net::request(addr, "POST", "/json/state", Some(&serde_json::json!({"ps": preset})))?;
    let answer: Value = serde_json::from_str(&answer).map_err(|_| "the device's answer is not WLED's".to_owned())?;
    match answer.get("success").and_then(Value::as_bool) {
        Some(false) => Err("the device did not take the preset".to_owned()),
        _ => Ok(()),
    }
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

/// WLED's realtime UDP port.
pub const REALTIME_PORT: u16 = 21324;
/// The realtime protocol that sets LEDs from a start index (DNRGB).
const DNRGB: u8 = 4;
/// Seconds a device waits after the last packet before it goes back to what it does by itself.
const HOLD_SECONDS: u8 = 2;
/// The most LEDs one DNRGB packet carries.
const PER_PACKET: u32 = 489;
/// How often the sender looks for changes.
const PACE: Duration = Duration::from_millis(25);
/// How often an unchanged colour is sent again, so the device stays with ActCraft.
const KEEP: Duration = Duration::from_millis(1000);

/// LEDs on a device that show one colour: its address, the first LED (from 0) and how many.
pub type WledLeds = (Ipv4Addr, u32, u32);

/// The realtime packets that set `count` LEDs from `start` to `rgb` (DNRGB: protocol, seconds
/// to hold, start index high and low byte, then red, green and blue per LED).
pub fn dnrgb_packets(start: u32, count: u32, rgb: [u8; 3]) -> Vec<Vec<u8>> {
    let end = start.saturating_add(count).min(65_536);
    (start..end)
        .step_by(PER_PACKET as usize)
        .map(|from| {
            let n = (end - from).min(PER_PACKET);
            let [hi, lo] = u16::try_from(from).unwrap_or(u16::MAX).to_be_bytes();
            let mut p = Vec::with_capacity(4 + 3 * n as usize);
            p.extend_from_slice(&[DNRGB, HOLD_SECONDS, hi, lo]);
            for _ in 0..n {
                p.extend_from_slice(&rgb);
            }
            p
        })
        .collect()
}

/// A colour (red, green, blue 0-1, brightness included) as LED levels.
pub fn levels_of(rgb: [f64; 3]) -> [u8; 3] {
    rgb.map(|c| if c.is_finite() { (c.clamp(0.0, 1.0) * 255.0).round() as u8 } else { 0 })
}

/// Colours for WLED LEDs, sent by a thread of its own over WLED's realtime UDP protocol: a
/// change at once (within 25 ms), an unchanged colour again each second so the device stays with
/// ActCraft. LEDs no longer wanted get nothing more and go back to what the device does by itself
/// two seconds later.
pub struct WledOut {
    wanted: Arc<Mutex<HashMap<WledLeds, [u8; 3]>>>,
    errors: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl WledOut {
    /// Starts sending to `port` on each device (WLED's is [`REALTIME_PORT`]).
    pub fn start(port: u16) -> Result<Self, String> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| e.to_string())?;
        let wanted: Arc<Mutex<HashMap<WledLeds, [u8; 3]>>> = Arc::default();
        let errors: Arc<Mutex<Vec<String>>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (w, errs, quit) = (Arc::clone(&wanted), Arc::clone(&errors), Arc::clone(&stop));
        let thread = std::thread::Builder::new()
            .name("actcraft-wled-out".into())
            .spawn(move || {
                let mut sent: HashMap<WledLeds, ([u8; 3], Instant)> = HashMap::new();
                while !quit.load(Ordering::Relaxed) {
                    std::thread::sleep(PACE);
                    let now = w.lock().map(|m| m.clone()).unwrap_or_default();
                    sent.retain(|leds, _| now.contains_key(leds));
                    for (leds, rgb) in now {
                        let due = sent.get(&leds).is_none_or(|(was, at)| *was != rgb || at.elapsed() >= KEEP);
                        if !due {
                            continue;
                        }
                        let (ip, start, count) = leds;
                        for packet in dnrgb_packets(start, count, rgb) {
                            if let Err(e) = socket.send_to(&packet, SocketAddr::new(IpAddr::V4(ip), port)) {
                                let e = format!("{ip}: {e}");
                                if let Ok(mut list) = errs.lock()
                                    && !list.contains(&e)
                                    && list.len() < 16
                                {
                                    list.push(e);
                                }
                            }
                        }
                        sent.insert(leds, (rgb, Instant::now()));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { wanted, errors, stop, thread: Some(thread) })
    }

    /// What each group of LEDs should show now.
    pub fn set(&self, colours: HashMap<WledLeds, [u8; 3]>) {
        if let Ok(mut w) = self.wanted.lock() {
            *w = colours;
        }
    }

    /// Problems since the last call, as text.
    pub fn take_errors(&self) -> Vec<String> {
        self.errors.lock().map(|mut e| std::mem::take(&mut *e)).unwrap_or_default()
    }
}

impl Drop for WledOut {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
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
            r#"{"0":{},"2":{"n":"Party Hard","on":true},"7":{"on":false},"9":{},"300":{"n":"x"},"abc":{"n":"y"}}"#,
        ]) else {
            return;
        };
        let got = read(addr, Ipv4Addr::new(192, 168, 1, 40));
        let seen = device.join().unwrap_or_default();
        assert!(seen[0].starts_with("GET /json/info HTTP/1.1"), "{seen:?}");
        assert!(seen[1].starts_with("GET /json/state HTTP/1.1"));
        assert!(seen[2].starts_with("GET /presets.json HTTP/1.1"));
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
                presets: vec![(2, "Party Hard".to_owned()), (7, "7".to_owned())],
            })
        );
    }

    #[test]
    fn a_preset_is_recalled_by_its_number() {
        let Some((addr, device)) = fake_device(vec![r#"{"success":true}"#, r#"{"success":false}"#]) else { return };
        assert_eq!(recall(addr, 2), Ok(()));
        assert!(recall(addr, 3).is_err());
        let seen = device.join().unwrap_or_default();
        assert!(seen[0].starts_with("POST /json/state HTTP/1.1"), "{seen:?}");
        assert!(seen[0].ends_with(r#"{"ps":2}"#));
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
    fn realtime_packets_set_leds_from_a_start_index() {
        let one = dnrgb_packets(60, 2, [255, 128, 0]);
        assert_eq!(one, vec![vec![4, 2, 0, 60, 255, 128, 0, 255, 128, 0]]);
        // More LEDs than one packet carries go in several, each starting where the last ended.
        let many = dnrgb_packets(300, 1000, [1, 2, 3]);
        assert_eq!(many.len(), 3);
        assert_eq!(many.iter().map(|p| (p.len() - 4) / 3).sum::<usize>(), 1000);
        assert_eq!(&many[1][..4], &[4, 2, 0x03, 0x15], "300 + 489 = 789");
        assert!(dnrgb_packets(65_535, 10, [0; 3]).iter().all(|p| p.len() == 7), "stops at the last LED index");
        assert!(dnrgb_packets(5, 0, [0; 3]).is_empty());
        assert_eq!(levels_of([1.0, 0.5, f64::NAN]), [255, 128, 0]);
        assert_eq!(levels_of([2.0, -1.0, 0.0]), [255, 0, 0]);
    }

    #[test]
    fn the_sender_sends_changes_and_lets_go_of_leds_no_longer_wanted() {
        let Ok(device) = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)) else { return };
        let _ = device.set_read_timeout(Some(Duration::from_millis(500)));
        let Ok(port) = device.local_addr().map(|a| a.port()) else { return };
        let Ok(out) = WledOut::start(port) else { return };
        let mut buf = [0u8; 2048];
        out.set(HashMap::from([((Ipv4Addr::LOCALHOST, 10, 3), [9, 8, 7])]));
        let got = device.recv(&mut buf).ok().and_then(|n| buf.get(..n).map(<[u8]>::to_vec));
        assert_eq!(got, Some(vec![4, 2, 0, 10, 9, 8, 7, 9, 8, 7, 9, 8, 7]));
        out.set(HashMap::from([((Ipv4Addr::LOCALHOST, 10, 3), [0, 0, 0])]));
        let got = device.recv(&mut buf).ok().and_then(|n| buf.get(..n).map(<[u8]>::to_vec));
        assert_eq!(got.as_deref().map(|p| &p[4..7]), Some(&[0u8, 0, 0][..]), "the change, at once");
        out.set(HashMap::new());
        std::thread::sleep(Duration::from_millis(100));
        // Whatever was on its way; then nothing more, not even the keep-alive.
        let _ = device.set_read_timeout(Some(Duration::from_millis(50)));
        while device.recv(&mut buf).is_ok() {}
        let _ = device.set_read_timeout(Some(Duration::from_millis(1300)));
        assert!(device.recv(&mut buf).is_err(), "let go");
        assert!(out.take_errors().is_empty());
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
