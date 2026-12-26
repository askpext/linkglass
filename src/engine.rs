use super::{Sample, string};
use std::{
    net::Ipv4Addr,
    sync::mpsc,
    time::{Duration, Instant},
};

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct LanEntry {
    ip: [u8; 4],
    mac: [u8; 6],
    state: u8,
}

unsafe extern "C" {
    fn lan_entries(luid: u64, rows: *mut LanEntry, capacity: i32) -> i32;
    fn gateway_delay(s: *const Sample) -> i32;
    fn gateway_page(s: *const Sample, buf: *mut u8, capacity: u32) -> u32;
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub struct Network(u64, [u8; 48], [u8; 48], [u8; 33]);
pub fn key(s: &Sample) -> Network {
    Network(s.index, s.gateway, s.local, s.ssid)
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Access {
    Router,
    Provider,
    Unknown,
}
#[derive(Clone, Copy)]
pub struct Profile {
    pub name: &'static str,
    pub clients: Access,
    pub account: Access,
}
trait Adapter {
    fn matches(&self, title: &str) -> bool;
    fn profile(&self) -> Profile;
}
struct Generic;
impl Adapter for Generic {
    fn matches(&self, _: &str) -> bool {
        true
    }
    fn profile(&self) -> Profile {
        Profile {
            name: "Generic gateway",
            clients: Access::Router,
            account: Access::Unknown,
        }
    }
}
struct JioFiber;
impl Adapter for JioFiber {
    fn matches(&self, title: &str) -> bool {
        [
            "jio centrum home gateway",
            "jiofiber home gateway",
            "jio home gateway",
        ]
        .contains(&title)
    }
    fn profile(&self) -> Profile {
        Profile {
            name: "JioFiber  /  Home Gateway",
            clients: Access::Router,
            account: Access::Provider,
        }
    }
}
pub fn identify(body: &[u8]) -> Profile {
    let text = String::from_utf8_lossy(body).to_ascii_lowercase();
    let title = text
        .split_once("<title>")
        .and_then(|(_, v)| v.split_once("</title>"))
        .map(|(t, _)| {
            t.trim()
                .trim_end_matches(':')
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    let adapters: [&dyn Adapter; 2] = [&JioFiber, &Generic];
    adapters
        .into_iter()
        .find(|a| a.matches(&title))
        .unwrap()
        .profile()
}

#[derive(Debug)]
pub struct Peer {
    pub ip: Ipv4Addr,
    pub mac: String,
    pub reachable: bool,
}
pub struct Report {
    pub network: Network,
    pub profile: Profile,
    pub delay: Option<u32>,
    pub router_mac: Option<String>,
    pub peers: Option<Vec<Peer>>,
    pub updated: Instant,
}
fn normalize(s: &Sample, rows: &[LanEntry]) -> (Option<String>, Vec<Peer>) {
    let gateway = string(&s.gateway).parse::<Ipv4Addr>().ok();
    let local = string(&s.local).parse::<Ipv4Addr>().ok();
    let mut router = None;
    let mut peers = Vec::new();
    for row in rows {
        let ip = Ipv4Addr::from(row.ip);
        if Some(ip) == local
            || ip.is_loopback()
            || ip.is_multicast()
            || ip.is_unspecified()
            || ip.is_broadcast()
            || row.mac == [0; 6]
            || row.mac[0] & 1 != 0
        {
            continue;
        }
        let mac = row
            .mac
            .iter()
            .map(|v| format!("{v:02X}"))
            .collect::<Vec<_>>()
            .join(":");
        if Some(ip) == gateway {
            router = Some(mac);
            continue;
        }
        peers.push(Peer {
            ip,
            mac,
            reachable: row.state == 1,
        });
    }
    peers.sort_by_key(|p| (!p.reachable, p.ip));
    peers.dedup_by_key(|p| p.ip);
    (router, peers)
}
fn measure(s: &Sample, profile: Profile) -> Report {
    let delay = u32::try_from(unsafe { gateway_delay(s) }).ok();
    let mut entries = vec![LanEntry::default(); 1024];
    let count = unsafe { lan_entries(s.index, entries.as_mut_ptr(), entries.len() as i32) };
    let (router_mac, peers) = normalize(s, &entries[..count.max(0) as usize]);
    Report {
        network: key(s),
        profile,
        delay,
        router_mac,
        peers: (count >= 0).then_some(peers),
        updated: Instant::now(),
    }
}

pub fn start() -> (mpsc::Sender<Option<Sample>>, mpsc::Receiver<Report>) {
    let (tx, rx) = mpsc::channel::<Option<Sample>>();
    let (out, reports) = mpsc::channel();
    std::thread::spawn(move || {
        let mut last: Option<(Network, Instant, Profile, Instant)> = None;
        while let Ok(sample) = rx.recv() {
            let Some(s) = sample else {
                last = None;
                continue;
            };
            let now = Instant::now();
            let prev = last.filter(|(n, _, _, _)| *n == key(&s));
            if prev.is_some_and(|(_, t, _, _)| t.elapsed() < Duration::from_secs(9)) {
                continue;
            }
            let (profile, identified) = match prev {
                Some((_, _, p, t)) if t.elapsed() < Duration::from_secs(300) => (p, t),
                _ => {
                    let mut page = [0; 16384];
                    let size = unsafe { gateway_page(&s, page.as_mut_ptr(), page.len() as u32) };
                    (identify(&page[..size as usize]), now)
                }
            };
            last = Some((key(&s), now, profile, identified));
            if out.send(measure(&s, profile)).is_err() {
                break;
            }
        }
    });
    (tx, reports)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn select_by_title_only() {
        assert_eq!(
            identify(b"<TITLE>Jio  Centrum Home Gateway : </TITLE>").account,
            Access::Provider
        );
        for html in [
            "",
            "Jio Centrum Home Gateway",
            "<title>Other</title>Jio",
            "<title>Jio Centrum Home Gateway Fake</title>",
        ] {
            assert_eq!(identify(html.as_bytes()).account, Access::Unknown);
        }
    }
    #[test]
    fn separate_gateway_and_local_from_neighbors() {
        let mut s: Sample = unsafe { std::mem::zeroed() };
        s.gateway[..9].copy_from_slice(b"192.0.2.1");
        s.local[..9].copy_from_slice(b"192.0.2.2");
        let row = |n| LanEntry {
            ip: [192, 0, 2, n],
            mac: [2, 0, 0, 0, 0, n],
            state: u8::from(n == 4),
        };
        let (router, peers) = normalize(
            &s,
            &[row(1), row(2), row(3), row(4), row(4), LanEntry::default()],
        );
        assert_eq!(router.as_deref(), Some("02:00:00:00:00:01"));
        assert_eq!(peers.len(), 2);
        assert!(peers[0].reachable);
        assert!(!peers[1].reachable);
        s.local[8] = b'9';
        assert_ne!(key(&s).2[8], b'2');
    }
}
