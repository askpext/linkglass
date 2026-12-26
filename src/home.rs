use super::*;
use std::net::IpAddr;

#[derive(Default)]
pub(super) struct Home {
    devices: Vec<(String, String, String)>,
    usage: Vec<String>,
    page: usize,
    error: &'static str,
    devices_at: Option<Instant>,
    usage_at: Option<Instant>,
}

fn mac(token: &str) -> bool {
    let parts = token.split([':', '-']);
    parts.clone().count() == 6
        && parts
            .into_iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn device(line: &str) -> Option<(String, String, String)> {
    let fields: Vec<_> = line
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '|'))
        .filter(|v| !v.is_empty())
        .collect();
    let ip = fields.iter().copied().find(|v| v.parse::<IpAddr>().is_ok());
    let hw = fields.iter().copied().find(|v| mac(v));
    if ip.is_none() && hw.is_none() {
        return None;
    }
    let name = fields
        .into_iter()
        .filter(|v| Some(*v) != ip && Some(*v) != hw)
        .collect::<Vec<_>>()
        .join(" ");
    Some((
        name.chars().take(24).collect(),
        ip.unwrap_or("—").into(),
        hw.unwrap_or("—").into(),
    ))
}

fn amount(line: &str) -> bool {
    let upper = line.to_ascii_uppercase();
    ["KB", "MB", "GB", "TB"].iter().any(|unit| {
        upper.match_indices(unit).any(|(i, _)| {
            let suffix = &upper[i + 2..];
            upper[..i]
                .trim_end()
                .ends_with(|c: char| c.is_ascii_digit())
                && !suffix.starts_with(|c: char| c.is_ascii_alphabetic())
                && !suffix.trim_start().starts_with("/S")
        })
    })
}

impl Home {
    fn import(&mut self, input: &str, usage: bool) {
        self.error = "";
        if input.len() > 131072 {
            self.error = "Selection too large. Copy only the summary or table.";
            return;
        }
        if usage {
            let lines: Vec<_> = input
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            let mut result = Vec::new();
            for (i, l) in lines.iter().enumerate() {
                if !amount(l) {
                    continue;
                }
                let mut value = l.split_whitespace().collect::<Vec<_>>().join(" ");
                if i > 0
                    && l.starts_with(|c: char| c.is_ascii_digit())
                    && !amount(lines[i - 1])
                    && lines[i - 1].len() < 32
                    && [
                        "used",
                        "balance",
                        "left",
                        "remaining",
                        "quota",
                        "data",
                        "available",
                        "usage",
                    ]
                    .iter()
                    .any(|k| lines[i - 1].to_lowercase().contains(k))
                {
                    value = format!("{}  {}", lines[i - 1], value);
                }
                if value.chars().count() > 70 {
                    self.error = "Copy a shorter usage summary.";
                    return;
                }
                result.push(value);
            }
            if result.is_empty() || result.len() > 3 {
                self.error = "Copy 1–3 usage lines with units such as MB or GB.";
                return;
            }
            self.usage = result;
            self.usage_at = Some(Instant::now());
        } else {
            let devices: Vec<_> = input.lines().filter_map(device).collect();
            if devices.is_empty() {
                self.error = "Copy one device per line with an IP or MAC address.";
                return;
            }
            self.devices = devices;
            self.page = 0;
            self.devices_at = Some(Instant::now());
        }
    }
}

fn age(at: Option<Instant>) -> String {
    at.map_or("No snapshot".into(), |at| {
        format!("Imported {} min ago", at.elapsed().as_secs() / 60)
    })
}
pub(super) fn button(key: &'static str, title: &'static str) -> El {
    el().key(key)
        .role("button")
        .focusable(true)
        .label(title)
        .size(144., 32.)
        .center()
        .radius(9.)
        .fill(rgb(0x2b4141))
        .child(label(title, 14., MINT))
}
fn paste(usage: bool) -> El {
    let (key, title) = if usage {
        ("usage", "Paste usage")
    } else {
        ("devices", "Paste devices")
    };
    button(key, title).on_press(move |s: &mut State, tx: &mut rune::Tx| {
        let version = s.version;
        tx.read_clipboard(move |s: &mut State, c, _| {
            if s.version == version && s.home_open {
                s.home.import(c.text(), usage);
            }
        });
    })
}
pub(super) fn panel(s: &State) -> El {
    let h = &s.home;
    let mut usage = card(928., 168.).child(
        row()
            .center_y()
            .child(
                el().size(545., 30.)
                    .child(label("JioFiber usage", 20., WHITE)),
            )
            .child(
                el().size(190., 24.)
                    .child(label(age(h.usage_at), 14., MUTED)),
            )
            .child(paste(true)),
    );
    if h.usage.is_empty() {
        usage = usage
            .child(label(
                "Sign in on Jio.com and open My Plans or Check Usage.",
                16.,
                WHITE,
            ))
            .child(label(
                "Copy just the balance or usage summary with units, then select Paste usage.",
                15.,
                MUTED,
            ));
    } else {
        let mut lines = col().gap(4.);
        for v in &h.usage {
            lines = lines.child(label(v.clone(), 16., MINT));
        }
        usage = usage.child(lines);
    }
    let mut table = card(928., 334.).child(
        row()
            .center_y()
            .child(el().size(545., 30.).child(label(
                format!("Connected devices   /   {} rows", h.devices.len()),
                20.,
                WHITE,
            )))
            .child(
                el().size(190., 24.)
                    .child(label(age(h.devices_at), 14., MUTED)),
            )
            .child(paste(false)),
    );
    if h.devices.is_empty() {
        table=table.child(label("Copy the connected clients table from your router, then select Paste devices.",16.,WHITE))
        .child(label("Each row needs an IP or MAC address. Use Windows Snipping Tool text actions for screenshots.",14.,MUTED))
        .child(label("In MyJio, look under Home  /  My Device  /  Connected Devices.",15.,BLUE));
    } else {
        let mut rows = col().size(880., 190.).gap(5.);
        for (name, ip, mac) in h.devices.iter().skip(h.page * 7).take(7) {
            rows = rows.child(
                row()
                    .child(el().size(265., 22.).child(label(
                        if name.is_empty() { "Unnamed" } else { name },
                        14.,
                        WHITE,
                    )))
                    .child(el().size(402., 22.).child(label(ip, 14., BLUE)))
                    .child(label(mac, 14., MUTED)),
            );
        }
        let mut nav = row().gap(12.).center_y().child(label(
            format!("Page {} of {}", h.page + 1, h.devices.len().div_ceil(7)),
            14.,
            MUTED,
        ));
        if h.page > 0 {
            nav = nav.child(
                button("prev", "Previous")
                    .on_press(|s: &mut State| s.home.page = s.home.page.saturating_sub(1)),
            );
        }
        if (h.page + 1) * 7 < h.devices.len() {
            nav = nav.child(button("next", "Next").on_press(|s: &mut State| s.home.page += 1));
        }
        table = table.child(rows).child(nav);
    }
    col().gap(14.).child(usage).child(table).child(if h.error.is_empty(){
        label("Manual snapshots   /   Only recognized rows appear. Paste again to refresh. Closing Linkglass clears both.",14.,MUTED)
    }else{label(h.error,15.,0xffad89)})
}
#[test]
fn import_rows_and_keep_units() {
    let mut h = Home::default();
    h.import(
        "Device\tIP\tMAC\r\nLiving room TV\t192.0.2.5\t02:00:00:00:00:05\nPhone 02-00-00-00-00-06",
        false,
    );
    assert_eq!(h.devices.len(), 2);
    assert_eq!(h.devices[0].0, "Living room TV");
    h.import(
        "Data remaining\n2,500.50 GB of 3,300 GB\nUsed 799.50GB",
        true,
    );
    assert_eq!(
        h.usage,
        ["Data remaining  2,500.50 GB of 3,300 GB", "Used 799.50GB"]
    );
    h.import("100 Mbps", true);
    assert!(!h.error.is_empty());
    assert_eq!(h.usage.len(), 2);
    h.import("TV", false);
    assert!(!h.error.is_empty());
    assert_eq!(h.devices.len(), 2);
}

pub(super) fn preview(s: &mut State) {
    demo(s);
    s.home_open = true;
    s.home
        .import("Used  184.25 GB\nRemaining  3,115.75 GB", true);
    s.home.import("Studio PC 192.0.2.42 02:00:00:00:00:42\nLiving room TV 192.0.2.10 02:00:00:00:00:10\nTablet 192.0.2.11 02:00:00:00:00:11\nOffice laptop 192.0.2.12 02:00:00:00:00:12\nPhone 192.0.2.13 02:00:00:00:00:13\nSpeaker 192.0.2.14 02:00:00:00:00:14\nConsole 192.0.2.15 02:00:00:00:00:15\nPrinter 192.0.2.16 02:00:00:00:00:16",false);
}

#[test]
fn paging_and_network_change() {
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
    let (x, y) = rt.find("next").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
    assert_eq!(rt.state.home.page, 1);
    assert!(rt.find("prev").is_some());
    let (time, mut sample) = rt.state.current.unwrap();
    sample.gateway[0] = b'2';
    rt.state.update(time + Duration::from_secs(2), Some(sample));
    assert!(rt.state.home.devices.is_empty());
    assert!(rt.state.home.usage.is_empty());
}
