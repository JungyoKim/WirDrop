# How WirDrop works

[← Back to the README](../README.md) · [한국어](ko/how-it-works.md)

AirDrop has two layers. Underneath is AWDL (Apple Wireless Direct Link), a Wi-Fi link that Apple
devices set up between themselves, hopping between their normal channel and a shared one. On top
of it run Bluetooth LE advertisements to wake nearby devices, mDNS to find them, and HTTPS (TLS
with each device's Apple-issued certificate) to ask and send. Windows Wi-Fi drivers can't do
AWDL, so WirDrop brings its own radio.

## The pieces

```mermaid
flowchart LR
    phone[iPhone] <-- "AWDL, 5 GHz channel 149 or 44,<br/>6 GHz channel 17 for big files" --> nano["BE6500UA or T3U Nano"]
    nano <-- "USB (WinUSB)" --> usbfwd["usbfwd (wirdrop-radio)<br/>RTL8912AU and RTL8812BU driver: ACK and Block Ack<br/>in hardware, A-MPDU, RX reordering, TCP ACK pacing"]
    usbfwd <-- "loopback UDP" --> node["owly-awdl<br/>AWDL node"]
    node <-- "IPv6" --> awdl0["Wintun adapter awdl0"]
    awdl0 <--> tcp["Windows TCP/IP"]
    tcp <--> app["owly-airdrop<br/>mDNS, TLS, /Discover /Ask /Upload"]
```

- **usbfwd** (`crates/radio`) drives the adapter with wirdrop-radio, WirDrop's user-mode driver
  for two Realtek chips: the RTL8912AU in the ipTIME BE6500UA (USB `0BDA:8912`) and the RTL8812BU
  in the TP-Link Archer T3U Nano (USB `2357:012E`). It talks to Windows' built-in WinUSB driver,
  so none of it runs in the kernel and Secure Boot stays on. The chip bring-up is ported from Linux
  [rtw89](https://github.com/torvalds/linux/tree/master/drivers/net/wireless/realtek/rtw89) and
  [rtw88](https://github.com/torvalds/linux/tree/master/drivers/net/wireless/realtek/rtw88) under
  their BSD-3-Clause license, with Realtek's redistributable firmware. The BE6500UA first shows up
  as a virtual CD with Realtek's Windows driver on it; WirDrop ejects it so the adapter comes back
  as Wi-Fi. If both adapters are plugged in, WirDrop uses the BE6500UA.
- **wirdrop** (`crates/wirdrop`) runs [owly](https://github.com/t4t5/owly)'s AWDL node between that
  radio and a [Wintun](https://www.wintun.net) adapter named awdl0, and owly's AirDrop sender and
  receiver over the resulting IPv6 link.
- **WirDrop.exe** (`crates/app`) is the tray app, the engine and the updater. The engine runs in
  the WirDropEngine service, so there's no administrator prompt each time it starts. The service
  uses its own rights only where they're needed: the adapter, awdl0, the firewall rules, the
  Bluetooth advert, reaching the tray app and installing updates. Your files are read and written
  with your rights (`crates/wirdrop/src/rights.rs`).
- **The island** (`crates/island`) draws its cards with Windows.UI.Composition and Direct2D: the
  outline is a compositor animation and the content is redrawn only when it changes, so it costs
  almost nothing while it moves. Text is Pretendard and icons are Framework7 Icons.
- **The menus** (`crates/menu`) of the tray icon and the device list look and behave like WinUI 3's,
  but WirDrop draws them itself, the way it draws the island. The sizes, colours and timing come from
  WinUI's source and were compared with the real one pixel by pixel. WinUI 3 would need the 125 MB
  Windows App Runtime and hold 65 MB of memory for one menu; these need nothing installed and take
  about 12 MB while open.
- **File Explorer's menu** gets its AirDrop entry from a small DLL (`crates/shell`).

## Apple ID

Without an Apple ID, iPhones see the PC only while they're set to receive from Everyone for 10
minutes. Signing in from the tray menu (Apple ID, then Sign in with Apple ID) gets an AirDrop
identity the way a Mac does:

1. Apple's sign-in with the password and, if the account asks, a verification code.
2. The AirDrop certificate from Apple (aidc.apple.com).
3. Hashes of your iCloud contacts, so iPhones can check that you know each other.

The password is never stored. The session the sign-in leaves renews the certificate before it runs
out and the record once a week, so a sign-in Apple stops taking shows up weeks before the record
ends. It is kept protected for your Windows account (DPAPI). Apple's servers want
each request vouched for by the machine; iCloud for Windows' own component does that. WirDrop
downloads it from Apple at the first sign-in (about 160 MB) and unpacks it without installing
iCloud.

A PC that has never run iCloud for Windows or iTunes isn't registered with Apple yet, and the
component can't vouch for it. WirDrop registers it once, before the first sign-in, the way those
programs do: Apple sends a challenge, iCloud's own code answers it, and Apple records the PC. No
password is involved, and a PC registered earlier is left alone. Apple ties each sign-in to the PC
as it was registered, so registering again would end them all: WirDrop does it only when that
component says the PC isn't registered, and only while you sign in, never while renewing. Each
sign-in also keeps the device ID it was made with.

Several people sharing the PC can each add an Apple ID, as each user on a Mac has one. Every phone
lists the PC once: as one of its own devices for its owner, by name for everyone else.

## Channel

Apple devices meet for AirDrop on channel 149 in some countries and on 44 in others: 44 where 149
isn't allowed (Saudi Arabia, Japan) or only at low power (most of Europe). WirDrop picks one by the
country or region in Windows settings, and remembers the one devices were heard on. If nobody is
heard there while you look for a device, it listens on the other for a while, so a PC set to
another country finds the right one as well.

## Speed

A 1.26 GB video between the PC and an iPhone 17 Pro, with the BE6500UA. Both ways use Wi-Fi 6 (HE,
two streams):

| Direction | Time |
|---|---|
| iPhone → PC, close by, over 6 GHz | 9.2 to 12.2 s (103 to 136 MB/s) |
| iPhone → PC, 5 m away, over 6 GHz | 17 s (73 MB/s) |
| iPhone → PC, a metre away, on 149 only | 19 to 21 s (60 to 67 MB/s) |
| PC → iPhone, a metre away | 15.7 to 20.5 s (61 to 80 MB/s, usually 67 to 79); the iPhone accepts within a second |

The times close by over 6 GHz are the best case: the iPhone's own Wi-Fi network was on 149 too. With
that network on 161, where the iPhone then spends part of the transfer, a test build took 15 to 17 s
(74 and 83 MB/s). WirDrop has since learned to go there with it, which hasn't been measured.

On 149, WirDrop (usbfwd and the engine together) kept 70 to 85% of one CPU core busy receiving and
20 to 30% sending, which Task Manager shows as about 3% and 1% of a 24-thread CPU. That was version
0.2.12, receiving at 50 to 58 MB/s; it hasn't been measured over 6 GHz, where more arrives.

An 80 MB (79.75 MB) video with the T3U Nano:

| Direction | WirDrop | First working version |
|---|---|---|
| iPhone → PC | 3.1 to 3.6 s (22 to 26 MB/s) | 22 s |
| PC → iPhone | 3.1 to 3.3 s after the iPhone accepts (24 to 26 MB/s) | 14.1 s |

What limits it on 149 is the shared channel. The iPhone spends only part of a transfer on it (65 to
90% in our measurements), and nothing moves while it's away.

When an iPhone sends a big file to a PC with the BE6500UA, WirDrop asks it to move to 6 GHz (channel
17, 160 MHz), and the iPhone goes there within 0.3 seconds. Both then hop between 6 GHz and the 5 GHz
channel slot by slot, 3 to 4 ms a hop, so other devices still find them. It takes an iPhone with
6 GHz Wi-Fi, a country on channel 149, and rules that let devices use 6 GHz without a router: Korea
and the US have them, China doesn't. The iPhone decides, and with a weak signal it stays on 149.
Sending to the iPhone doesn't use 6 GHz. To turn it off, quit WirDrop, put `"six_ghz": false` in
`%LOCALAPPDATA%\WirDrop\settings.json` and start WirDrop again.

An iPhone on a Wi-Fi network spends part of each transfer on that network's channel. When it's
153, 157 or 161, in the same 80 MHz as 149, WirDrop follows the iPhone there for those slots
while a transfer runs, moving only the adapter's primary channel (under a millisecond). With an
iPhone 17 Pro on a network on 153 and the T3U Nano, a 1.26 GB video reached the PC in 51 s
(24.4 MB/s) instead of 173 s (7.3 MB/s), as fast as with the network on 149.

With the BE6500UA, WirDrop also follows it to 36, 40, 44 and 48, which is another 80 MHz: that hop
takes 3 ms. With the network on 36, a 1.26 GB video reached the PC at 52 MB/s and the iPhone at
67 MB/s, about as fast as with the network on 153. In a transfer that switched following on and
off every two seconds, receiving ran at 50 MB/s with it and 38 MB/s without. These, and the one on
100 below, were measured with 0.3.0; receiving has become 11 to 15% faster since.

WirDrop doesn't follow to 52-144, where a device has to watch for radar, and on 100, the one we
tried, there was nothing to follow. The slots the iPhone gives its network on 36 or 153 were empty:
it kept off AirDrop for that time. The same video still reached the PC at 37 MB/s.

## Known limits

- Two adapter models (BE6500UA and T3U Nano), on 5 GHz channel 149, and on 153, 157 or 161 with
  an iPhone during a transfer. The BE6500UA also uses 36, 40, 44 and 48 then. In countries on
  channel 44, on that, and on 36, 40 or 48. A user in Japan uses 44 with the T3U Nano, an iPhone
  and a Mac. It sends at lower power there than on 149: small files got through a thin sliding
  door a few meters away, but a bigger one to an iPhone in the bathroom didn't. The BE6500UA has
  been on 44 only without an iPhone so far. 6 GHz has been tried only with an iPhone 17 Pro in
  Korea.
- The iPhone has to be in the same room, more or less. In the next room it heard the PC too weakly,
  took it for gone after 12 seconds and ended the transfer, all five times we tried 1.26 GB.
- Speed depends on how long the iPhone stays on those channels, which the iPhone decides. An
  iPhone on a Wi-Fi network on any other channel is reached only while it's on 149 (or 44).
- Sometimes the iPhone's share sheet needs reopening before the PC appears.
