//! Devices on the local network: asking which ones offer a service (mDNS, no online service)
//! and talking to them over plain HTTP. Shared by the Philips Hue bridge and WLED devices.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

use serde_json::Value;

/// The mDNS group and port.
const MDNS: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(224, 0, 0, 251)), 5353);
/// The most of an answer read (a Hue bridge's light list or a WLED device's state is a few
/// kilobytes).
const MAX_BODY: usize = 1 << 20;
/// How long a request may take.
const TIMEOUT: Duration = Duration::from_secs(3);

/// An mDNS question for a service such as `["_hue", "_tcp", "local"]` (PTR, asking for a unicast
/// answer).
pub fn mdns_query(service: &[&str]) -> Vec<u8> {
    // Header: id 0, flags 0, one question.
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in service {
        q.push(u8::try_from(label.len()).unwrap_or(0));
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    // Type PTR (12), class IN with the unicast-response bit.
    q.extend_from_slice(&[0, 12, 0x80, 1]);
    q
}

/// Whether an mDNS packet is an answer that names a service whose first label is `label`
/// (`_hue`, `_wled`).
pub fn names_service(packet: &[u8], label: &str) -> bool {
    // A response (QR bit) with at least one answer, carrying the service's first label.
    let response = packet.get(2).is_some_and(|f| f & 0x80 != 0);
    let answers = packet.get(6..8).is_some_and(|n| n != [0, 0]);
    let mut wanted = vec![u8::try_from(label.len()).unwrap_or(0)];
    wanted.extend_from_slice(label.as_bytes());
    response && answers && packet.windows(wanted.len()).any(|w| w == wanted.as_slice())
}

/// Looks for devices offering `service` on the local network for `wait`; their addresses, in
/// the order they answered.
pub fn discover(service: &[&str], wait: Duration) -> Result<Vec<Ipv4Addr>, String> {
    let label = service.first().copied().unwrap_or_default();
    let query = mdns_query(service);
    // The question goes out on every network this computer is on: the system would send it only
    // on its first choice for multicast, which is often a VPN's adapter rather than the stage
    // network. Answers come back to the socket that asked.
    let mut sockets = Vec::new();
    let mut last_error = None;
    for local in ipv4_addresses() {
        match socket_on(local).and_then(|s| s.send_to(&query, MDNS).map(|_| s).map_err(|e| e.to_string())) {
            Ok(s) => sockets.push(s),
            Err(e) => last_error = Some(e),
        }
    }
    if sockets.is_empty() {
        // No adapter list (or none could send): the system's own choice.
        let s = socket_on(Ipv4Addr::UNSPECIFIED).map_err(|e| last_error.unwrap_or(e))?;
        s.send_to(&query, MDNS).map_err(|e| e.to_string())?;
        sockets.push(s);
    }
    let mut found = Vec::new();
    let mut buf = [0u8; 2048];
    let end = Instant::now() + wait;
    while Instant::now() < end {
        for socket in &sockets {
            let Ok((n, from)) = socket.recv_from(&mut buf) else { continue };
            if let (IpAddr::V4(ip), Some(packet)) = (from.ip(), buf.get(..n))
                && names_service(packet, label)
                && !found.contains(&ip)
                && found.len() < 256
            {
                found.push(ip);
            }
        }
    }
    Ok(found)
}

/// This computer's IPv4 addresses on its network adapters, without loopback and link-local
/// ones (at most 32).
pub fn ipv4_addresses() -> Vec<Ipv4Addr> {
    let mut out: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified() => Some(ip),
            _ => None,
        })
        .collect();
    out.sort();
    out.dedup();
    out.truncate(32);
    out
}

/// A UDP socket on `local` that sends multicast out of that address's adapter, waiting at most
/// 50 ms for each read.
fn socket_on(local: Ipv4Addr) -> Result<UdpSocket, String> {
    let s = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, Some(socket2::Protocol::UDP))
        .map_err(|e| e.to_string())?;
    s.bind(&SocketAddr::new(IpAddr::V4(local), 0).into()).map_err(|e| e.to_string())?;
    if !local.is_unspecified() {
        s.set_multicast_if_v4(&local).map_err(|e| e.to_string())?;
    }
    let s: UdpSocket = s.into();
    s.set_read_timeout(Some(Duration::from_millis(50))).map_err(|e| e.to_string())?;
    Ok(s)
}

/// Reads an HTTP answer: up to the end of its body when it says its length (`Content-Length`),
/// else until the device closes the connection. Small devices (WLED on an ESP8266) keep the
/// connection open after answering although they say `Connection: close`; waiting for the close
/// would end in a timeout every time.
fn read_answer(stream: &mut impl Read) -> Result<Vec<u8>, String> {
    let mut answer = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        if let Some(head_end) = answer.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(answer.get(..head_end).unwrap_or_default()).to_ascii_lowercase();
            let length = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|n| n.trim().parse::<usize>().ok());
            if length.is_some_and(|n| answer.len() >= head_end + 4 + n) {
                return Ok(answer);
            }
        }
        let n = match stream.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.to_string()),
        };
        if n == 0 {
            return Ok(answer);
        }
        if answer.len() + n > MAX_BODY {
            return Err("the device's answer is too long".to_owned());
        }
        answer.extend_from_slice(buf.get(..n).unwrap_or_default());
    }
}

/// One plain HTTP/1.1 request with an optional JSON body; the body of a 200 answer.
pub fn request(to: SocketAddr, method: &str, path: &str, body: Option<&Value>) -> Result<String, String> {
    let mut stream = TcpStream::connect_timeout(&to, TIMEOUT).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(TIMEOUT)).map_err(|e| e.to_string())?;
    stream.set_write_timeout(Some(TIMEOUT)).map_err(|e| e.to_string())?;
    let body = body.map(Value::to_string).unwrap_or_default();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        to.ip(),
        body.len()
    );
    // In one piece, so the device reads the whole request before it answers.
    stream.write_all(format!("{head}{body}").as_bytes()).map_err(|e| e.to_string())?;
    let answer = read_answer(&mut stream)?;
    let text = String::from_utf8_lossy(&answer);
    let (head, body) = text.split_once("\r\n\r\n").ok_or("the device's answer had no body")?;
    let status = head.split_whitespace().nth(1).unwrap_or_default();
    if status != "200" {
        return Err(format!("the device answered {status}"));
    }
    Ok(body.to_owned())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A device on this computer that answers each request with the next of `answers`; the
    /// thread gives back the requests it got.
    pub(crate) fn fake_device(
        answers: Vec<&'static str>,
    ) -> Option<(SocketAddr, std::thread::JoinHandle<Vec<String>>)> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
        let addr = listener.local_addr().ok()?;
        let thread = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for answer in answers {
                let Ok((mut s, _)) = listener.accept() else { break };
                // Everything the client sends, so closing doesn't cut it off.
                let _ = s.set_read_timeout(Some(Duration::from_millis(300)));
                let mut got = Vec::new();
                let mut buf = [0u8; 4096];
                while let Ok(n) = s.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    got.extend_from_slice(buf.get(..n).unwrap_or_default());
                    let text = String::from_utf8_lossy(&got);
                    let want = text
                        .lines()
                        .find_map(|l| l.strip_prefix("Content-Length: "))
                        .and_then(|n| n.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if text.split_once("\r\n\r\n").is_some_and(|(_, body)| body.len() >= want) {
                        break;
                    }
                }
                seen.push(String::from_utf8_lossy(&got).into_owned());
                let reply = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{answer}", answer.len());
                let _ = s.write_all(reply.as_bytes());
            }
            seen
        });
        Some((addr, thread))
    }

    /// WLED on an ESP8266 answers and keeps the connection open: the answer is read by its
    /// length, not by waiting for the close (which ended in a timeout on every device).
    #[test]
    fn an_answer_is_read_by_its_length_while_the_device_keeps_the_connection() {
        let Ok(listener) = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) else { return };
        let Ok(addr) = listener.local_addr() else { return };
        let device = std::thread::spawn(move || {
            let Ok((mut s, _)) = listener.accept() else { return };
            let mut buf = [0u8; 1024];
            let _ = s.read(&mut buf);
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nCONTENT-LENGTH: 11\r\nConnection: close\r\n\r\n{\"ver\":\"1\"}");
            // Open for longer than a request may take.
            std::thread::sleep(Duration::from_secs(4));
        });
        let started = Instant::now();
        assert_eq!(request(addr, "GET", "/json/info", None), Ok(r#"{"ver":"1"}"#.to_owned()));
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        let _ = device.join();
    }

    #[test]
    fn an_answer_without_a_length_is_read_to_the_close_and_bounded() {
        let mut short: &[u8] = b"HTTP/1.1 200 OK\r\n\r\nhello";
        assert_eq!(read_answer(&mut short).map(|a| a.len()), Ok(24));
        let long = [b'x'; MAX_BODY + 10];
        let mut long: &[u8] = &long;
        assert!(read_answer(&mut long).is_err(), "too long");
    }

    #[test]
    fn the_mdns_question_asks_for_the_service_and_answers_are_told_apart() {
        let q = mdns_query(&["_wled", "_tcp", "local"]);
        assert!(q.windows(6).any(|w| w == b"\x05_wled"));
        assert_eq!(q[q.len() - 4..], [0, 12, 0x80, 1]);
        assert!(!names_service(&q, "_wled"), "our own question is no answer");
        let mut answer = q.clone();
        answer[2] = 0x84;
        answer[7] = 1;
        assert!(names_service(&answer, "_wled"));
        assert!(!names_service(&answer, "_hue"), "another service");
        assert!(!names_service(&[0x00, 0x00, 0x84], "_wled"), "too short");
    }
}
