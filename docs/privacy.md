# Privacy policy

[← Back to the README](../README.md) · [한국어](ko/privacy.md)

*Last changed: January 1, 2027*

WirDrop is a free, open-source app by [JungyoKim](https://github.com/JungyoKim). It has no server of
its own, no ads, no analytics and no crash reports, and its developer receives nothing from your PC.
What you send goes straight to the device you pick. The only servers WirDrop contacts are GitHub's,
for updates, and Apple's, if you sign in with an Apple ID.

## What nearby devices get

- **What you send** goes over an encrypted connection to the device you pick: the files or link,
  their names and sizes, and this PC's name. The clipboard is read for sending only when you choose
  **Send clipboard**.
- **This PC's name** and the Mac model it shows itself as go to nearby devices that look for AirDrop
  while receiving is on. With **Contacts only**, they go to your own devices and your contacts.
- **If you're signed in**, WirDrop also shows the record Apple issues for AirDrop. It identifies your
  Apple ID by an ID number and by hashes of its email addresses and phone numbers. While you receive,
  only your own devices and your contacts get it. While you look for a device to send to, the AirDrop
  devices around you get it, and a Bluetooth signal carries the first two bytes of some of those
  hashes. Without an Apple ID there is no record, and the signal carries zeros.
- **A radio address and a service ID**, both made up at random the first time WirDrop runs, stay the
  same so that other devices recognize the PC.

## What Apple gets

Nothing, unless you sign in with an Apple ID. Signing in is optional. If you do:

- Your Apple ID, and proof that you know its password, go to Apple's sign-in servers with the
  verification code if Apple asks for one. The password is never stored.
- Each request also carries what Apple asks of every device: a device ID WirDrop makes up for this PC,
  a one-time code from Apple's own iCloud component (downloaded from Apple at the first sign-in), the
  time, the time zone and the language.
- WirDrop asks Apple for an AirDrop certificate and record, and renews them while you stay signed in.
- It reads your iCloud contacts about every 6 hours to work out which nearby people you know. Only
  hashes of their phone numbers and email addresses are kept, on this PC, and they are never sent
  anywhere. Names and everything else on the cards are dropped right away.

Apple handles this under [its own privacy policy](https://www.apple.com/legal/privacy/).

## What GitHub gets

WirDrop checks GitHub for a new version when it starts and every hour, and downloads it from there.
The request says only that it comes from WirDrop, but like any website GitHub sees your IP address.
See [GitHub's privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement).
The developer sees only how many times each file was downloaded.

## What stays on your PC

WirDrop keeps these in `%LOCALAPPDATA%\WirDrop`:

| What | Why |
|---|---|
| Settings: this PC's name, the folder for received files, and the names and models of devices that asked to send to you or that you sent to | To fill the menu and remember whom you always accept or block. A sender's Apple ID is kept only as a hash |
| The Apple ID sign-in: your name and Apple ID, the session and tokens, the AirDrop certificate and its key, and the contact hashes | To stay signed in. The session and tokens are encrypted for your Windows account |
| Logs: times, device names and addresses, file names, errors | To find out what went wrong. WirDrop never sends them |
| Temporary files, in `cache`: text or pictures from the clipboard you chose to send, and previews of what someone offers you | For the transfer and the card on the screen. The clipboard ones are deleted after sending, or when WirDrop next starts; a preview can stay until you delete it |

Received files go to the folder you choose, and onto the clipboard unless you turn that off.

**Gather logs** in the tray menu puts a copy of the logs on your desktop, with names, addresses and
file names masked and the Apple ID sign-in left out. Look inside before you share it: anything
attached to a GitHub issue is public.

## Your choices

- **Turn receiving off** or to **Contacts only**, or **Copy to clipboard** off, in the tray menu.
- **Remove a sender** with **Remove from list** in the tray menu.
- **Sign out** in the tray menu to delete that Apple ID's files from this PC. This doesn't change
  anything at Apple; your devices and sign-ins there are at [account.apple.com](https://account.apple.com).
- **Uninstalling** leaves your settings and sign-in so they're there if you install again. To delete
  everything, sign out first, uninstall WirDrop, then delete `%LOCALAPPDATA%\WirDrop`. If you signed
  in to an Apple ID, Apple's component also leaves this PC's registration in
  `C:\ProgramData\Apple Computer\iTunes\adi`, which iTunes and iCloud share.

The developer holds no data about you, so there is nothing to ask for or have deleted there.

## Changes and questions

Changes are made on this page, and its
[history](https://github.com/JungyoKim/WirDrop/commits/main/docs/privacy.md) shows each one. Ask
questions in the [issues](https://github.com/JungyoKim/WirDrop/issues), which are public, so leave
out personal details.
