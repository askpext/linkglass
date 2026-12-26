# Linkglass

A Windows 11 network monitor built with [Rune](https://github.com/anomalyco/rune) and Rust. A small C++ bridge reads Windows IP Helper and Native Wi-Fi data. No telemetry, administrator privileges or stored passwords.

The dashboard prefers connected Wi-Fi, then Ethernet, with an IPv4 gateway. It shows local download and upload rates, adapter byte totals, Wi-Fi signal and channel where available, receive and transmit link speeds, Wi-Fi generation and security, local address, primary DNS, DHCP server and gateway. Windows may require location permission for radio details.

Rates are calculated from adapter counters every two seconds. The chart resets when the adapter, gateway or SSID changes, a counter resets or a long gap occurs. Adapter totals can include traffic from before the app started. Link speed is the negotiated rate.

Router-wide traffic, device lists, ISP quota and settings require separate router or ISP access. Use the gateway shown in the app in a browser on a trusted network. For JioFiber, check your plan in MyJio. Linkglass does not sign in to either service.

![Linkglass dashboard with synthetic network data](preview.png)

## Build on Windows 11 x64

Install stable Rust (MSVC), Visual Studio C++ Build Tools and a Windows SDK. Run `cargo test --locked` and `cargo run --locked`. For an optimized executable use `cargo build --release --locked`.

The Windows workflow renders a synthetic preview with `--scene demo`. No real network information is included in the preview.

MIT licensed.
