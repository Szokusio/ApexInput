<p align="center">
  <strong>🇬🇧 English</strong> | <a href="README_PL.md">🇵🇱 Polski</a>
</p>

<h1 align="center">
  <img src="packaging/swcc.png" width="84" alt=""><br>
  ApexInput
</h1>

<p align="center">
  Calibrate your racing wheel, tune pedal response and test gamepads on Linux.<br>
  Combine a wheel, USB pedals and a shifter into one virtual controller for games.
</p>

<p align="center">
  <a href="https://github.com/Szokusio/ApexInput/releases/tag/v1.2.0"><img alt="Version 1.2.0" src="https://img.shields.io/badge/version-1.2.0-49e2be?style=flat-square"></a>
  <a href="LICENSE"><img alt="GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-86cfff?style=flat-square"></a>
  <img alt="Linux x86_64" src="https://img.shields.io/badge/Linux-x86__64-ffbf70?style=flat-square&amp;logo=linux">
  <img alt="Windows Preview" src="https://img.shields.io/badge/Windows-Preview-829dff?style=flat-square">
  <a href="Cargo.toml"><img alt="Rust 2024 edition" src="https://img.shields.io/badge/Rust-2024-e4ecf8?style=flat-square&amp;logo=rust"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/Szokusio/ApexInput/releases/download/v1.2.0/apexinput-1.2.0-x86_64.AppImage">Download for Linux</a></strong> ·
  <a href="https://github.com/Szokusio/ApexInput/releases">All releases</a> ·
  <a href="docs/guide-en.md">User guide</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <img src="docs/dashboard-en.png" width="900" alt="ApexInput showing steering angle, throttle, brake and clutch on Linux"><br>
  <sub>Linux dashboard · Screenshot from a UI test with sample input</sub>
</p>

## Features on Linux

- Calibrate steering, throttle, brake and clutch independently.
- Change virtual steering range without recalibrating the wheel.
- Tune dead zones, response curves and jitter filters.
- Map buttons and link separate USB devices to **SWCC Virtual Wheel**.
- Switch profiles automatically for Linux and Proton games.
- Inspect live input, test gamepad sticks and export steering history to CSV.

## Platforms and devices

| Platform | Support |
| --- | --- |
| **Linux x86_64** · Wayland | Wheels, pedals and shifters via evdev. Gamepad adjustments are preview only. No force feedback. |
| **[Windows x64 Preview](https://github.com/Szokusio/ApexInput/releases/tag/windows-v1.0.3-preview.1)** · Experimental | Controller readings and local calibration only. No virtual output. |

Device support depends on the driver. **Experimental** rotation detection requires a HID driver that reports the range. You can also set it manually.

## Run on Linux

Download the AppImage above, close any older instance and run it as a regular user.

```sh
chmod +x apexinput-1.2.0-x86_64.AppImage
./apexinput-1.2.0-x86_64.AppImage --show
```

Choose **Ustawienia → English**, then **Devices → Configure**.
Virtual output requires write access to `/dev/uinput`. See [permissions and udev rules](docs/guide-en.md#permissions-and-tests).

## Build from source

With stable Rust and Cargo installed, run these commands on Linux.

```sh
git clone https://github.com/Szokusio/ApexInput.git
cd ApexInput
cargo build --release --locked
./target/release/apexinput --show
```

## License

© Szokusio1337 · [GPL-3.0-only](LICENSE) · [Archived photo credits and licenses](assets/pads/credits.txt)
