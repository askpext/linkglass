use super::*;
use engine::{Access, Peer, Report};
const PAGE: usize = 5;
fn field(title: &str, value: impl Into<String>, width: f32) -> El {
    col()
        .size(width, 55.)
        .gap(6.)
        .child(label(title, 13., MUTED))
        .child(label(value, 17., WHITE))
}
fn entry(p: &Peer) -> El {
    let (name, color) = if p.reachable {
        ("Reachable", MINT)
    } else {
        ("Cached", MUTED)
    };
    row()
        .center_y()
        .child(
            el().size(280., 26.)
                .child(label(p.ip.to_string(), 16., WHITE)),
        )
        .child(el().size(394., 26.).child(label(p.mac.clone(), 15., BLUE)))
        .child(label(name, 15., color))
}
pub fn panel(s: &State, a: &Sample, r: &Report) -> El {
    let latency = match r.delay {
        None => "No reply".into(),
        Some(0) => "< 1 ms".into(),
        Some(n) => format!("{n} ms"),
    };
    let top = card(928., 143.)
        .child(
            row()
                .center_y()
                .child(
                    el().size(679., 32.)
                        .child(label(r.profile.name, 22., WHITE)),
                )
                .child(label(
                    format!("Updated {}s ago", r.updated.elapsed().as_secs()),
                    14.,
                    MINT,
                )),
        )
        .child(
            row()
                .child(field("Gateway", string(&a.gateway), 206.))
                .child(field(
                    "Router MAC",
                    r.router_mac.clone().unwrap_or_else(|| "Unavailable".into()),
                    260.,
                ))
                .child(field("Gateway latency", latency, 194.))
                .child(field("This PC", string(&a.local), 198.)),
        );
    let peers = r.peers.as_deref().unwrap_or_default();
    let page = s.page.min(peers.len().saturating_sub(1) / PAGE);
    let mut nav = row()
        .center_y()
        .gap(9.)
        .child(el().size(567., 30.).child(label(
            format!("Seen by this PC   /   {} addresses", peers.len()),
            20.,
            WHITE,
        )));
    if page > 0 {
        nav = nav.child(
            home::button("lanprev", "Previous")
                .on_press(|s: &mut State| s.page = s.page.saturating_sub(1)),
        );
    }
    if (page + 1) * PAGE < peers.len() {
        nav = nav.child(home::button("lannext", "Next").on_press(|s: &mut State| s.page += 1));
    }
    let mut rows = col().size(880., 155.).gap(5.);
    if peers.is_empty() {
        rows = rows.child(label(
            if r.peers.is_none() {
                "Windows neighbor table unavailable."
            } else {
                "Windows has no other local devices in its cache yet."
            },
            16.,
            WHITE,
        ));
    }
    for peer in peers.iter().skip(page * PAGE).take(PAGE) {
        rows = rows.child(entry(peer));
    }
    let list=card(928.,287.).child(nav).child(rows)
        .child(label("Windows IPv4 neighbor cache   ·   Cached devices may be offline. Devices this PC hasn't seen can be missing.",14.,MUTED));
    let access = match r.profile.clients {
        Access::Router => "Full client list requires router access",
        _ => "Full client list unavailable",
    };
    let quota = match r.profile.account {
        Access::Provider if s.portal_error => "Missing account window. Check app installation.",
        Access::Provider => "Open Jio account for My Plans and Check Usage",
        _ => "Plan usage unavailable from this gateway",
    };
    let limits = card(928., 78.).child(
        row()
            .center_y()
            .gap(24.)
            .child(label(access, 15., BLUE))
            .child(label(quota, 15., MUTED)),
    );
    col().gap(15.).child(top).child(list).child(limits)
}

pub fn preview(s: &mut State) {
    demo(s);
    s.router_open = true;
    let (_, a) = s.current.unwrap();
    s.report = Some(Report {
        network: engine::key(&a),
        profile: engine::identify(b"<title>Jio Centrum Home Gateway</title>"),
        delay: Some(3),
        router_mac: Some("02:00:00:00:00:01".into()),
        updated: Instant::now(),
        peers: Some(
            (2..9)
                .map(|i| Peer {
                    ip: std::net::Ipv4Addr::new(192, 0, 2, i),
                    mac: format!("02:00:00:00:00:{i:02X}"),
                    reachable: i < 5,
                })
                .collect(),
        ),
    });
}

#[test]
fn route_updates_clear_devices() {
    let mut s = State::default();
    preview(&mut s);
    let mut rt = rune::Runtime::new(
        s,
        view,
        (1010., 680.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    let (x, y) = rt.find("lannext").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
    assert_eq!(rt.state.page, 1);
    let (time, mut sample) = rt.state.current.unwrap();
    sample.index += 1;
    rt.state.update(time + Duration::from_secs(2), Some(sample));
    assert!(rt.state.report.is_none());
    assert_eq!(rt.state.page, 0);
}
