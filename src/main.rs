#![windows_subsystem = "windows"]
mod engine;
mod home;
mod router;
mod sync;
use rune::{AppSpec, Color, Cx, El, TextStyle, col, el, row, text};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

#[repr(C)]
#[derive(Clone, Copy)]
struct Sample {
    received: u64,
    sent: u64,
    speed: u64,
    index: u64,
    signal: u32,
    channel: u32,
    gateway: [u8; 48],
    local: [u8; 48],
    dns: [u8; 48],
    ssid: [u8; 33],
    wireless: bool,
    dhcp: [u8; 48],
    security: [u8; 24],
    protocol: [u8; 16],
    transmit: u64,
}
unsafe extern "C" {
    fn read_network(out: *mut Sample) -> bool;
}
fn read() -> Option<Sample> {
    // The C++ reader populates a caller-owned POD record. Empty strings need zero padding.
    let mut sample: Sample = unsafe { std::mem::zeroed() };
    unsafe { read_network(&mut sample) }.then_some(sample)
}
fn string(bytes: &[u8]) -> String {
    let n = bytes.iter().position(|x| *x == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..n])
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}
#[derive(Default)]
struct State {
    rx: Option<mpsc::Receiver<(Instant, Option<Sample>)>>,
    current: Option<(Instant, Sample)>,
    history: Vec<(f32, f32)>,
    demo: bool,
    ready: bool,
    totals: bool,
    reports: Option<mpsc::Receiver<engine::Report>>,
    report: Option<engine::Report>,
    router_open: bool,
    portal_error: bool,
    page: usize,
    home: home::Home,
    home_open: bool,
    version: u64,
    inbox: Option<mpsc::Receiver<sync::Message>>,
}
impl State {
    fn update(&mut self, time: Instant, next: Option<Sample>) {
        self.ready = true;
        let identity = |a: Sample| engine::key(&a);
        if self.current.map(|(_, a)| identity(a)) != next.map(identity) {
            self.report = None;
            self.page = 0;
            self.home = home::Home::default();
            self.version += 1;
        }
        match (self.current, next) {
            (Some((then, a)), Some(b))
                if a.index == b.index
                    && a.gateway == b.gateway
                    && a.ssid == b.ssid
                    && b.received >= a.received
                    && b.sent >= a.sent
                    && time > then
                    && time.duration_since(then).as_secs() < 6 =>
            {
                let k = 8e-6 / time.duration_since(then).as_secs_f32();
                self.history.push((
                    (b.received - a.received) as f32 * k,
                    (b.sent - a.sent) as f32 * k,
                ));
                if self.history.len() > 30 {
                    self.history.remove(0);
                }
            }
            _ => self.history.clear(),
        }
        self.current = next.map(|s| (time, s));
    }
}
fn setup(s: &mut State, wake: rune::Waker) {
    if s.demo {
        return;
    }
    let (tx, rx) = mpsc::channel();
    s.rx = Some(rx);
    let (measure, reports) = engine::start();
    s.reports = Some(reports);
    if std::env::args().any(|a| a == "--companion") {
        s.inbox = Some(sync::listen());
        s.home_open = true;
    } else {
        s.router_open = true;
    }
    std::thread::spawn(move || {
        loop {
            let sample = read();
            let _ = measure.send(sample);
            if tx.send((Instant::now(), sample)).is_err() {
                break;
            }
            wake();
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}
fn demo(s: &mut State) {
    s.demo = true;
    let mut a: Sample = unsafe { std::mem::zeroed() };
    a.ssid[..9].copy_from_slice(b"Studio 05");
    a.gateway[..9].copy_from_slice(b"192.0.2.1");
    a.local[..10].copy_from_slice(b"192.0.2.42");
    a.dns = a.gateway;
    a.dhcp = a.gateway;
    a.protocol[..7].copy_from_slice(b"Wi-Fi 5");
    a.security[..13].copy_from_slice(b"WPA2 Personal");
    a.transmit = 780000000;
    a.signal = 82;
    a.channel = 44;
    a.speed = 866700000;
    a.wireless = true;
    s.update(Instant::now(), Some(a));
    s.history = (0..30)
        .map(|i| ((i * 37 % 19) as f32 + 5., (i * 13 % 7) as f32 + 1.))
        .collect();
}
fn rgb(v: u32) -> Color {
    // Rune takes linear RGB, while the palette uses sRGB hex values.
    let linear = |byte: u32| {
        let v = byte as f32 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    Color {
        r: linear(v >> 16),
        g: linear((v >> 8) & 255),
        b: linear(v & 255),
        a: 1.,
    }
}
const WHITE: u32 = 0xf1f5f4;
const MUTED: u32 = 0xa5b4b6;
const MINT: u32 = 0x7debc3;
const BLUE: u32 = 0x91baff;
fn label(t: impl Into<String>, size: f32, color: u32) -> El {
    text(t.into())
        .font(TextStyle::new(size, if size >= 18. { 650. } else { 500. }))
        .color(rgb(color))
}
fn card(w: f32, h: f32) -> El {
    col()
        .size(w, h)
        .fill(rgb(0x192326))
        .radius(18.)
        .padding(22.)
        .gap(14.)
}
fn pair(k: &str, v: String) -> El {
    row()
        .center_y()
        .child(el().size(121., 21.).child(label(k, 14., MUTED)))
        .child(label(if v.is_empty() { "—".into() } else { v }, 15., WHITE))
}
fn view(s: &State, _: &mut Cx<State>) -> El {
    let mut body = col().size(928., 606.).gap(18.);
    let brand = row()
        .center_y()
        .gap(10.)
        .child(el().size(14., 14.).radius(7.).fill(rgb(MINT)))
        .child(label("Linkglass", 22., WHITE))
        .child(label(
            if s.demo {
                "  /  DEMO"
            } else {
                "  /  LOCAL NETWORK"
            },
            12.,
            MINT,
        ));
    let mut header = row()
        .gap(12.)
        .center_y()
        .child(el().size(604., 32.).child(brand));
    if s.router_open
        && s.report
            .as_ref()
            .is_some_and(|r| r.profile.account == engine::Access::Provider)
        && !s.demo
    {
        header = header.child(
            home::button("jio", "Jio account").on_press(|s: &mut State| {
                s.portal_error = std::env::current_exe()
                    .and_then(|exe| {
                        let portal = exe.with_file_name("Linkglass.Jio.exe");
                        std::process::Command::new(portal).spawn()
                    })
                    .is_err();
            }),
        );
    }
    if s.home_open {
        header = header.child(
            home::button("clear", "Clear both").on_press(|s: &mut State| {
                s.home = home::Home::default();
                s.version += 1;
            }),
        );
    }
    body = body.child(
        header.child(
            home::button(
                "home",
                if s.router_open || s.home_open {
                    "This PC"
                } else if s.inbox.is_some() {
                    "Home network"
                } else {
                    "Router"
                },
            )
            .on_press(|s: &mut State| {
                if s.inbox.is_some() || s.home_open {
                    s.home_open = !s.home_open;
                } else {
                    s.router_open = !s.router_open;
                }
            }),
        ),
    );
    if s.home_open {
        body = body.child(home::panel(s));
    } else if s.router_open && s.current.is_some() {
        if let (Some((_, a)), Some(r)) = (s.current, &s.report) {
            body = body.child(router::panel(s, &a, r));
        } else {
            body = body.child(label("Reading gateway and local network…", 21., WHITE));
        }
    } else if let Some((_, a)) = s.current {
        let ssid = string(&a.ssid);
        let name = if !ssid.is_empty() {
            ssid
        } else if a.wireless {
            "Wi-Fi".into()
        } else {
            "Ethernet".into()
        };
        body = body.child(label(name, 34., WHITE));
        let peak = s.history.iter().fold(1f32, |p, (d, u)| p.max(*d).max(*u));
        let mut plot = el().size(506., 120.);
        for i in 0..4 {
            plot = plot.child(
                el().size(506., 1.)
                    .absolute(0., i as f32 * 39.)
                    .fill(rgb(0x314043)),
            );
        }
        for (i, (d, u)) in s.history.iter().rev().enumerate() {
            for (dx, val, c) in [(0., d, MINT), (7., u, BLUE)] {
                let h = (val / peak * 114.).max(1.);
                plot = plot.child(
                    el().size(6., h)
                        .absolute(492. - i as f32 * 16.9 + dx, 117. - h)
                        .radius(2.)
                        .fill(rgb(c)),
                );
            }
        }
        let metric = |down: bool| {
            let label_text = match (down, s.totals) {
                (true, true) => "Received",
                (false, true) => "Sent",
                (true, false) => "Download",
                _ => "Upload",
            };
            let value = if s.totals {
                format!(
                    "{:.2} GB",
                    if down { a.received } else { a.sent } as f64 / 1e9
                )
            } else {
                s.history.last().map_or("—".into(), |(d, u)| {
                    format!("{:.2} Mbps", if down { d } else { u })
                })
            };
            col()
                .size(246., 64.)
                .gap(4.)
                .child(label(label_text, 14., if down { MINT } else { BLUE }))
                .child(label(value, 24., WHITE))
        };
        let toggle = el()
            .key("toggle")
            .role("button")
            .label("Switch between rates and totals")
            .focusable(true)
            .size(130., 32.)
            .center()
            .radius(9.)
            .fill(rgb(0x2b4141))
            .on_press(|s: &mut State| s.totals = !s.totals)
            .child(label(
                if s.totals {
                    "Show rates"
                } else {
                    "Show totals"
                },
                13.,
                MINT,
            ));
        let traffic = card(556., 332.)
            .child(
                row()
                    .center_y()
                    .child(el().size(374., 30.).child(label("This PC", 20., WHITE)))
                    .child(toggle),
            )
            .child(row().child(metric(true)).child(metric(false)))
            .child(plot)
            .child(label(
                format!("Traffic   /   last 30 samples     ·     0 – {peak:.2} Mbps"),
                13.,
                MUTED,
            ));
        let connection = card(354., 332.)
            .child(label("Connection", 20., WHITE))
            .child(pair(
                "Adapter",
                if a.protocol[0] != 0 {
                    string(&a.protocol)
                } else if a.wireless {
                    "Wi-Fi".into()
                } else {
                    "Ethernet".into()
                },
            ))
            .child(pair(
                "Signal",
                if a.signal > 0 {
                    format!("{}%", a.signal)
                } else {
                    String::new()
                },
            ))
            .child(pair(
                "Channel",
                if a.channel > 0 {
                    a.channel.to_string()
                } else {
                    String::new()
                },
            ))
            .child(pair(
                "Receive link",
                format!("{:.1} Mbps", a.speed as f64 / 1e6),
            ))
            .child(pair(
                "Transmit link",
                format!("{:.1} Mbps", a.transmit as f64 / 1e6),
            ))
            .child(pair("Security", string(&a.security)))
            .child(pair("Local IPv4", string(&a.local)));
        let router = card(928., 114.)
            .child(
                row()
                    .gap(32.)
                    .child(pair("Gateway", string(&a.gateway)))
                    .child(pair("DHCP server", string(&a.dhcp)))
                    .child(pair("Primary DNS", string(&a.dns))),
            )
            .child(label(
                "Traffic totals on this screen cover this PC only.",
                14.,
                MUTED,
            ));
        body = body.child(row().gap(18.).child(traffic).child(connection))
            .child(router)
            .child(label("Windows adapter counters    ·    Updates every 2 seconds    ·    Wi-Fi details depend on Windows permissions",13.,MUTED));
    } else {
        body = body.child(label(
            if s.ready {
                "No active Wi-Fi or Ethernet IPv4 gateway"
            } else {
                "Reading Windows adapters…"
            },
            24.,
            WHITE,
        ));
    }
    col()
        .w_full()
        .h_full()
        .center()
        .fill(rgb(0x0e1619))
        .child(body)
}
fn main() {
    rune::run(AppSpec {
        min_size: Some((966., 650.)),
        scenes: &[
            ("demo", demo),
            ("home", home::preview),
            ("router", router::preview),
        ],
        setup: Some(setup),
        poll: Some(|s: &mut State, _, tx| {
            if s.demo {
                return false;
            }
            if let Some((t, a)) = s.rx.as_ref().and_then(|r| r.try_iter().last()) {
                s.update(t, a);
                if let Some(report) = s.reports.as_ref().and_then(|r| r.try_iter().last()) {
                    if a.is_some_and(|sample| engine::key(&sample) == report.network) {
                        s.page = s.page.min(
                            report
                                .peers
                                .as_ref()
                                .map_or(0, |p| p.len().saturating_sub(1) / 5),
                        );
                        s.report = Some(report);
                    }
                }
                if let Some(msg) = s.inbox.as_ref().and_then(|rx| rx.try_recv().ok()) {
                    let accepted = s
                        .current
                        .is_some_and(|(_, a)| s.home.sync(&msg.data, &string(&a.gateway)));

                    let _ = msg.reply.send(accepted);
                }
                tx.instant();
                return true;
            }
            false
        }),
        ..AppSpec::new("Linkglass", (1010., 680.), State::default, view)
    });
}
#[test]
fn rates_reset_on_network_change_or_counter_reset() {
    let mut s = State::default();
    let t = Instant::now();
    let mut a: Sample = unsafe { std::mem::zeroed() };
    s.update(t, Some(a));
    a.received = 2_000_000;
    a.sent = 1_000_000;
    s.update(t + Duration::from_secs(2), Some(a));
    assert_eq!(s.history, [(8., 4.)]);
    a.received = 0;
    s.update(t + Duration::from_secs(4), Some(a));
    assert!(s.history.is_empty());
    s.update(t + Duration::from_secs(6), Some(a));
    a.index = 2;
    s.update(t + Duration::from_secs(8), Some(a));
    assert!(s.history.is_empty());
}

#[test]
fn demo_switches_between_rates_and_adapter_totals() {
    let mut s = State::default();
    demo(&mut s);
    let env = rune::Env {
        system_dark: true,
        scale: 1.0,
    };
    let mut rt = rune::Runtime::new(s, view, (1010.0, 680.0), env);
    rt.frame(0.0);
    let (x, y) = rt.find("toggle").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
    assert!(rt.state.totals);
    assert_eq!(rt.state.history.len(), 30);
}

#[test]
fn windows_record_layout() {
    assert_eq!(std::mem::size_of::<Sample>(), 320);
    assert_eq!(std::mem::offset_of!(Sample, transmit), 312);
}
