# Linkglass

A Windows 11 network monitor built with [Rune](https://github.com/anomalyco/rune) and Rust. A small C++ bridge reads Windows IP Helper and Native Wi-Fi data. No telemetry, administrator privileges or stored passwords.

The dashboard prefers connected Wi-Fi, then Ethernet, with an IPv4 gateway. It shows local download and upload rates, adapter byte totals, Wi-Fi signal and channel where available, receive and transmit link speeds, Wi-Fi generation and security, local address, primary DNS, DHCP server and gateway. Windows may require location permission for radio details.

Rates are calculated from adapter counters every two seconds. The chart resets when the adapter, gateway or SSID changes, a counter resets or a long gap occurs. Adapter totals can include traffic from before the app started. Link speed is the negotiated rate.

## Home network

Linkglass Sync is an experimental Chrome companion for Windows. It reads the selected JioFiber allowance summary and the connected-client table on your gateway. The PC traffic chart is independent of the provider's data totals.

1. Build with `cargo build --locked` or extract the entire Windows workflow artifact. In that folder run `.\install.ps1` in PowerShell to register the native host for your user account. Start `target\debug\linkglass.exe` and choose **Home network**.
2. In Google Chrome open `chrome://extensions`, enable Developer mode, choose **Load unpacked**, then select the `extension` folder. Pin Linkglass Sync.
3. Sign in to [Jio.com](https://www.jio.com/) in a dedicated tab. Select the Fiber account and open [My Plans](https://www.jio.com/help/faq/jiofiber/services/jiocentrex/how-do-i-check-my-jiofiber-plan-balance-validity/). Highlight the summary including the Used or Remaining label and values. Choose **Pair JioFiber usage** in the extension.
4. Sign in to the current gateway in a second dedicated tab on your trusted network. Open the connected clients table, show all rows, highlight that table and choose **Pair router devices**. Compare the count to the gateway. The extension checks for a total when recognized. Entries need an IPv4 or MAC address. The count can be incomplete if a router paginates or hides devices.
5. Keep the tabs and Linkglass open. The extension reloads paired dashboards every two minutes. After four minutes without a successful reading, Linkglass marks the last sync stale. Look at the extension status if the dashboard changes. Use **Stop both** to stop reloads and **Clear both** in Linkglass to discard snapshots. To unregister, run `.\install.ps1 -Remove` and remove the extension in Chrome.

Pairing is scoped to the open tabs and browser session. After browser restart, pair again. The sites decide when to request sign-in again. Page reload must return to the selected view. Pages inside frames, app-only data, and gateways that reset to another screen on reload may not work. [MyJio](https://www.jio.com/help/faq/jiofiber/manage-jiofiber/device/how-do-i-check-how-many-devices-are-connected-to-my-jio-home-gateway/) is the reference for checking the full device list. This is an independent integration tested with synthetic fixtures. Compatibility with a particular firmware and account layout needs live verification.

**Privacy.** The extension uses temporary active-tab access, stores pairing metadata in Chrome session storage and sends parsed rows to the local app through native messaging. It does not read cookies, form values or login credentials. Select only the intended summary or table. The app holds snapshots in memory. The optional paste buttons work without Chrome.

Try the synthetic home view with `--scene home`.

![Linkglass dashboard with synthetic network data](preview.png)

## Build on Windows 11 x64

Install stable Rust (MSVC), Visual Studio C++ Build Tools and a Windows SDK. Run `cargo test --locked` and `cargo run --locked`. For an optimized executable use `cargo build --release --locked`.

The Windows workflow renders a synthetic preview with `--scene demo`. No real network information is included in the preview.

MIT licensed.
