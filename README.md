# Linkglass

A Windows 11 network monitor built with [Rune](https://github.com/anomalyco/rune) and Rust. A small C++ bridge reads Windows IP Helper and Native Wi-Fi data. No telemetry, administrator privileges or stored passwords.

The dashboard prefers connected Wi-Fi, then Ethernet, with an IPv4 gateway. It shows local download and upload rates, adapter byte totals, Wi-Fi signal and channel where available, receive and transmit link speeds, Wi-Fi generation and security, local address, primary DNS, DHCP server and gateway. Windows may require location permission for radio details.

Rates are calculated from adapter counters every two seconds. The chart resets when the adapter, gateway or SSID changes, a counter resets or a long gap occurs. Adapter totals can include traffic from before the app started. Link speed is the negotiated rate.

## Home network

These are manual snapshots. Linkglass cannot sign in, sync in the background, or verify whether the list is complete. Windows traffic never counts toward your Jio balance here.

1. For [JioFiber usage](https://www.jio.com/help/faq/jiofiber/services/myjio/), sign in on Jio.com yourself. Open My Plans or Check Usage. Copy just the summary (up to three lines with KB, MB, GB or TB). Select **Home network → Paste usage**. Values retain the source units and wording.
2. Copy your gateway's connected client table, one device per line including an IP or MAC address. Select **Paste devices**. For [MyJio](https://www.jio.com/help/faq/jiofiber/manage-jiofiber/device/how-do-i-check-how-many-devices-are-connected-to-my-jio-home-gateway/), check Home → My Device → Connected Devices. If only names appear, use a detailed view with addresses. Check the row count against the original. Rows without addresses are skipped and duplicate addresses are not merged.
3. Paste again to replace a snapshot. The time indicates when you pasted it. **Clear both**, exiting, or a detected adapter, gateway or SSID change clears the in-memory snapshots. This does not clear Windows clipboard history. Never copy credentials, OTPs or whole account pages.

Try the synthetic home view with `--scene home`.

![Linkglass dashboard with synthetic network data](preview.png)

## Build on Windows 11 x64

Install stable Rust (MSVC), Visual Studio C++ Build Tools and a Windows SDK. Run `cargo test --locked` and `cargo run --locked`. For an optimized executable use `cargo build --release --locked`.

The Windows workflow renders a synthetic preview with `--scene demo`. No real network information is included in the preview.

MIT licensed.
