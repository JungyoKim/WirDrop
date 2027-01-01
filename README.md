<div align="center">

<img src="assets/banner.png" alt="WirDrop" width="600">

### AirDrop for Windows 11

Send files from File Explorer to an iPhone or iPad, and receive them from the iPhone's share sheet.<br>
No window to open: a tray icon, the right-click menu, and a Dynamic Island at the edge of the screen.

[![Latest release](https://img.shields.io/github/v/release/JungyoKim/WirDrop?label=release)](https://github.com/JungyoKim/WirDrop/releases/latest)
[![CI](https://github.com/JungyoKim/WirDrop/actions/workflows/ci.yml/badge.svg)](https://github.com/JungyoKim/WirDrop/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)

<a href="https://github.com/JungyoKim/WirDrop/releases/latest"><img src="https://img.shields.io/badge/Download_for_Windows-0078D4?style=for-the-badge" alt="Download for Windows" height="38"></a>

**English** · [한국어](readme/README.ko.md)

</div>

<table>
<tr>
<td width="40%">
<h3>Receive in one click</h3>
When an iPhone shares with this PC, a card pours out of the screen edge. Your own devices and the
people you trust go straight through. What arrives lands on the clipboard too, so Ctrl+V pastes it
into a chat or a document.
</td>
<td><img src="assets/screenshots/en/receive.png" alt="An AirDrop request on the island"></td>
</tr>
<tr>
<td>
<h3>Send from File Explorer</h3>
Right-click files or a folder, choose <b>AirDrop</b>, and pick an iPhone or iPad. Devices come and
go in the list as they're found. A link, a picture or text you've copied goes from the tray menu:
<b>Send clipboard</b>.
</td>
<td><img src="assets/screenshots/en/send.png" alt="AirDrop in File Explorer's menu, then the device list"></td>
</tr>
<tr>
<td>
<h3>Watch it go</h3>
Speed and time left while it runs, shrinking to a small pill so it stays out of the way. The stop
button cancels it.
</td>
<td><img src="assets/screenshots/en/progress.png" alt="Sending, the small pill, and sent"></td>
</tr>
<tr>
<td>
<h3>Everything in one menu</h3>
Who can send to you, where files go, how this PC looks on an iPhone, and where the island appears.
All from the tray icon.
</td>
<td><img src="assets/screenshots/en/menu.png" alt="The tray menu"></td>
</tr>
<tr>
<td>
<h3>Your Apple ID, if you like</h3>
Sign in on the island and this PC shows up as one of your own devices, with Contacts Only like a
Mac. Optional, and your password is never stored.
</td>
<td><img src="assets/screenshots/en/apple-id.png" alt="Signing in to an Apple ID on the island"></td>
</tr>
</table>

## What you need

- A Windows 11 PC (64-bit Intel or AMD) with Bluetooth
- A USB Wi-Fi adapter: an **ipTIME BE6500UA** or a **TP-Link Archer T3U Nano**. It becomes
  WirDrop's AirDrop radio while it's plugged in, so your usual Wi-Fi keeps the internet. You don't
  need the adapter's own driver.
- An iPhone or iPad with AirDrop

## Get started

1. Download **WirDrop-Setup** from [Releases](https://github.com/JungyoKim/WirDrop/releases/latest)
   and run it. It asks for administrator permission once. The app isn't code-signed yet, so
   SmartScreen may warn you first: choose **More info**, then **Run anyway**.
2. Plug in the adapter. The tray icon turns blue when WirDrop is ready.
3. On the iPhone, tap **Share**, then **AirDrop**, and pick this PC. To send the other way,
   right-click a file on the PC and choose **AirDrop**.

WirDrop follows the Windows display language: English, Korean, Japanese, Chinese (Simplified and
Traditional), German, French or Spanish.

Updates install themselves when nothing is being sent or received. The tray menu shows the version
it's running, and says when a new one is waiting or being installed.

<details>
<summary><b>Why does it need a USB adapter?</b></summary>

AirDrop runs over AWDL, Apple's own Wi-Fi link, which Windows Wi-Fi drivers can't speak. WirDrop
drives the adapter itself, from an ordinary app over Windows' built-in WinUSB driver. The one
kernel driver it adds is [Wintun](https://www.wintun.net), WireGuard's virtual network adapter,
which is signed, so Secure Boot stays on. Uninstalling WirDrop gives the USB adapter back to
Windows.
</details>

<details>
<summary><b>How fast is it?</b></summary>

With an iPhone 17 Pro close by, the BE6500UA receives a 1.26 GB video over 6 GHz in about 10 seconds
at best (120 MB/s), or in about 20 seconds (64 MB/s) where 6 GHz can't be used, and sends it in about
17 seconds (75 MB/s). The T3U Nano moves an 80 MB video in about 3 seconds either way (22 to 26 MB/s).

These were measured in Korea, where AirDrop uses channel 149. Keep the iPhone in the same room: from
the next room, big files broke off. See [How it works](docs/how-it-works.md#speed).
</details>

<details>
<summary><b>Is it safe to sign in with my Apple ID?</b></summary>

WirDrop signs in the way a Mac does and keeps only the session that renews its AirDrop
certificate, protected for your Windows account. The password is never stored. Signing in is
optional: without it, iPhones see the PC when they're set to Everyone. See
[Apple ID](docs/how-it-works.md#apple-id).
</details>

<details>
<summary><b>Can I use it with the keyboard or a screen reader?</b></summary>

Press **Win+Alt+A** while the island is showing to move to its buttons: Tab or the arrow keys to
choose, Enter or Space to press, Esc to go back. Screen readers read the island through UI
Automation.
</details>

<details>
<summary><b>Can several people share the PC?</b></summary>

Yes. Each person can add their own Apple ID, as each user on a Mac has one. Every phone lists the
PC once: as one of its own devices for its owner, by name for everyone else.
</details>

<details>
<summary><b>Something isn't working. What should I send?</b></summary>

Choose **Gather logs** in the tray menu. It puts `WirDrop-logs.zip` on your desktop, with names,
addresses and file names masked and your Apple ID sign-in left out. WirDrop doesn't send it
anywhere: look inside, then attach it to an [issue](https://github.com/JungyoKim/WirDrop/issues).
</details>

## Learn more

- [All screens](docs/screens.md): every card and menu WirDrop shows
- [How it works](docs/how-it-works.md): the AirDrop link, Apple ID sign-in, speed and limits
- [Building WirDrop](docs/building.md): building from source, releases, checks and licenses
- [Privacy policy](docs/privacy.md): what stays on your PC, and what Apple, GitHub and nearby devices get

> WirDrop is not affiliated with or endorsed by Apple. AirDrop is a trademark of Apple Inc.
> WirDrop is experimental and unrelated to WireDrop, the iOS and macOS USB transfer app.

## Thanks

[owly](https://github.com/t4t5/owly) by t4t5 implements AWDL and AirDrop, and
[omdrop-windows](https://github.com/ZyphrZero/omdrop-windows) first ported it to Windows. The radio
driver is ported from Linux [rtw89](https://github.com/torvalds/linux/tree/master/drivers/net/wireless/realtek/rtw89) and
[rtw88](https://github.com/torvalds/linux/tree/master/drivers/net/wireless/realtek/rtw88),
and OpenIPC's [devourer](https://github.com/OpenIPC/devourer) showed that a user-mode Realtek
driver could work. [Wintun](https://www.wintun.net) carries the network, and
[TranslucentTB](https://github.com/TranslucentTB/TranslucentTB)'s tray menu is the model for
WirDrop's. All of it builds on the [Open Wireless Link](https://owlink.org) project's reverse
engineering of AWDL and AirDrop, and the Apple ID sign-in follows public work by AltServer,
SideStore and pypush.

## License

MIT, see [LICENSE](LICENSE). The radio driver also carries BSD-3-Clause code from rtw88 and
rtw89, and Realtek's firmware under its own license; see
[crates/radio/NOTICE.md](crates/radio/NOTICE.md). The menus use measurements from Microsoft's
MIT-licensed WinUI ([crates/menu/NOTICE.md](crates/menu/NOTICE.md)). `wintun.dll` comes with WirDrop
under [WireGuard's license](https://git.zx2c4.com/wintun/tree/prebuilt-binaries-license.txt).
