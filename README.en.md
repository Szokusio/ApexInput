# ApexInput

[Polski](README.md) · **English**

> [!NOTE]
> **100% vibe coded.** I built the entire app with AI. It works well for me when I play on Linux, but you may still run into rough edges on other hardware. I’ll keep working on performance, usability and the way it looks. If something feels off, [let me know](https://github.com/Szokusio/ApexInput/issues)!

ApexInput helps you calibrate wheels and pedals, test gamepads and track down axis jitter. On Linux, you can also combine a wheel, USB pedals and a shifter into one virtual controller.

**[Download for Linux](https://github.com/Szokusio/ApexInput/releases/latest)** · **[Windows Preview](https://github.com/Szokusio/ApexInput/releases/tag/windows-v1.0.3-preview.1)** · [Changelog in Polish](CHANGELOG.md) · By [Szokusio1337](https://github.com/Szokusio)

## Open source and contributions

All ApexInput code is **open source** under [GPL-3.0-only](LICENSE). Feel free to [fork the project](https://github.com/Szokusio/ApexInput/fork), add controller support, improve the UI or fix a bug. I’d love to review your [pull request](https://github.com/Szokusio/ApexInput/pulls). If you test with hardware, include the model, OS and what you checked. Photos have separate licenses listed below.

## Windows 10/11 x64 · Preview 1

Download [ApexInput-Windows-x64-Preview-1.exe](https://github.com/Szokusio/ApexInput/releases/download/windows-v1.0.3-preview.1/ApexInput-Windows-x64-Preview-1.exe) and run it without installing. This unsigned preview has not yet been tested with a real wheel on a Windows PC.

1. Choose **EN** at the top and select a controller detected by Windows. Move one control to identify its axis. Buttons and POV switches appear below the axes.
2. Click **Min** at the lowest reading and **Max** at the highest. Straighten the wheel and click **Center**. For a pedal, select **Pedal** and use **Invert** if needed.
3. Adjust the dead zone. **Reset** restores one axis. The app remembers your per-device calibration, selected controller and language.

**Changes affect the preview only.** Games receive the original input. Windows Preview has no virtual output, exclusive mode or game profiles. To build on Windows, install Rust with the MSVC toolchain and C++ build tools, then run `cargo build --release --locked`.

## Linux · stable release

The following features and instructions apply to Linux.

| DualSense | Xbox Series |
| --- | --- |
| ![DualSense preview](docs/DualSense.png) | ![Xbox preview](docs/Xbox.png) |

These egui test previews use masked photos with overlays adapted from [Chris Woodrich](https://commons.wikimedia.org/wiki/File:Playstation_5_DualSense_controller_in_Midnight_Black%2C_2026-02-07_%28front%29.jpg) and [uKER](https://commons.wikimedia.org/wiki/File:Xbox_Series_Controller_Carbon_Black.jpg). Both adaptations are licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). See [all photo credits and licenses](assets/pads/credits.txt).

## Run the x86_64 AppImage

Download the AppImage from the stable release. Open a terminal in your downloads folder and run as a regular user.

```sh
chmod +x apexinput-1.0.3-x86_64.AppImage
./apexinput-1.0.3-x86_64.AppImage --show
```

If you used Szokusio Wheel Control Center, close the old instance in the tray after your game. ApexInput keeps your profiles and the **SWCC Virtual Wheel** device name. Choose **Ustawienia → English** to switch languages.

## Controller photos and customization

Under **Customization → Gamepad**, photo mode highlights buttons by default. Supported families include DualSense, DualSense Edge, DualShock 3 and 4, Xbox 360, One, Elite and Series X/S. Each family uses a representative photo. Color, shell and extra buttons may differ. The app loads 960 px photos offline and uses a vector view for other models. Stick dots show corrected positions. The D-pad, face buttons, stick clicks and center buttons light up with input.

- Pick a color preset or enter `#RRGGBB` values to create a custom theme. Export and import themes separately from controller profiles.
- Choose Classic, Sport, Formula, Drift, Truck or Minimal for the wheel. A local PNG logo can be up to 4 MiB and 2048 × 2048 pixels. Reload it after changing the file. The default graphic appears if the file is unavailable.
- Gamepad styles include Classic, Modern and Minimal. Reorder or hide dashboard panels and adjust scale or compact mode. Reset the layout alone or restore all appearance settings.

### Find a device and test a gamepad

Search by name, vendor, bus or VID:PID in the sidebar. Detection combines device IDs, names, evdev capabilities, udev and sysfs information. Controllers may expose several interfaces. Select the one whose values move with your controls.

**Gamepad corrections only affect the preview.** Gamepads cannot serve as virtual wheel sources or linked devices.

1. Select the pad and open **Gamepad lab**. Check the stick and trigger assignments if your controller uses unusual axis codes.
2. Release the sticks and set each center separately. Enable drift compensation and tune the inner and outer dead zones.
3. Clear the measurements, move each stick in full circles and squeeze both triggers. Compare raw and corrected positions. Changes are saved to the active pad profile.

## First wheel calibration

1. Select the wheel and open **Calibration**. Move the wheel to find its axis, often `ABS_WHEEL`, `ABS_X` or `ABS_RUDDER`.
2. Start calibration. Record the left stop, straight ahead and right stop. Keep the wheel still for each measurement. The center must lie between the endpoints.
3. Review the preview and apply. Repeat for throttle, brake and clutch, recording released and fully pressed positions. Check each pedal separately.
4. Set the actual lock-to-lock rotation under **Axis settings**. The initial 900° is an assumption. Restoring the evdev range replaces the limits in the form and clears inversion.

The displayed angle is an estimate. Calibration cannot increase sensor resolution or restore motion beyond a driver’s reported range.

## Steering response and USB device linking

Try **Balanced 12 ms** smoothing first. Anti-Jitter has a separate control. The input thread interpolates changes after calibration, stabilization and mapping, independently of GUI frames. Faster movement reduces interpolation. Smoothing changes the output between readings while raw sensor steps stay visible.

- Software range sets how much physical movement produces full input. Dead zones suppress small movements near center or rest.
- A curve exponent above 1 softens the initial response. Below 1 it sharpens it. Sensitivity scales the result. Values below 1 can limit maximum output and values above 1 can cause early saturation.
- For separate devices, calibrate pedals on their own interface. Map shifter buttons to numbers distinct from wheel buttons. Use a shifter that reports controller buttons.
- Stop output, select the wheel and open USB linking in **Virtual wheel**. Choose each pedal source and optionally a shifter. Release all controls before enabling output. Each source uses its active profile.

## Packages and configuration backups

Build with `cargo build --release --locked` and start `./target/release/apexinput --show`. For a local install run `./install.sh` with Cargo and desktop-file-utils available. It installs to `~/.local/bin/apexinput`, adds a menu item and updates the app’s XDG autostart path. No root access is required. Run `./uninstall.sh` to remove local app files and desktop entries while keeping profiles.

For Arch Linux or CachyOS x86_64, run `mkdir -p target` then `PKGDEST="$PWD/target" makepkg` from the checkout. The package includes example udev rules without enabling them. To build an AppImage run `./scripts/appimage.sh` with appimagetool available. Override tool and runtime paths with `APPIMAGETOOL` and `APPIMAGE_RUNTIME`.

Close ApexInput before transferring a complete configuration. Run these commands separately. Export requires a new file. Import replaces your configuration, so keep a backup first.

```sh
./target/release/apexinput --export-config swcc-backup.json
./target/release/apexinput --import-config swcc-backup.json
```

### Check idle steering

Run the 10-second stability test in **Diagnostics** or compare the current profile with Balanced without changing it. For the command line, find your actual event path first. It may change after reconnecting.

```sh
~/.local/bin/apexinput --list
~/.local/bin/apexinput --check-idle /dev/input/event16
```

Leave the wheel centered for 10 seconds. This reads evdev without grabbing the device, creating virtual output or saving settings. The projected ABS_X value is a preview.

## Virtual wheel

Check the percentages in **Virtual wheel**. Steering is required. Assign buttons to virtual numbers 1–32 or disable them. Start output before the game, choose **SWCC Virtual Wheel** in the game and remove duplicate physical bindings. Stop output to remove the virtual device.

| Control | Virtual axis | Range |
| --- | --- | --- |
| Steering | `ABS_X` | −32768 to 32767 |
| Throttle | `ABS_GAS` | 0 to 65535 |
| Brake | `ABS_BRAKE` | 0 to 65535 |
| Clutch | `ABS_Z` | 0 to 65535 |
| D-pad | `ABS_HAT0X`, `ABS_HAT0Y` | −1, 0, 1 |

Unused hat axes pass through automatically. Games may number buttons differently. Force feedback is unsupported.

### Reducing duplicate input

Shared access is the default. Select the physical interface under **Virtual wheel**. Manual exclusive mode uses EVIOCGRAB when enabling output from the window. **Auto Exclusive Mode** is stored per source and takes effect at the next output start, including tray and login starts.

ApexInput checks related evdev interfaces under the same USB parent. Review captured paths and skipped interfaces. **Emergency Stop** in the sidebar or tray stops output and releases grabs. [EVIOCGRAB](https://docs.kernel.org/driver-api/input.html#c.input_grab_device) cannot hide hidraw devices. Steam Input, SDL and Proton may still detect the physical controller.

## Stabilization, drift and idle events

New profiles start with Balanced stabilization. Older profiles without stabilization settings keep it off.

- For a `11ff:0511` wheel at 900°, Balanced enters center at 4° and leaves it above 5°. Other devices start at 0.6° and 0.9°. Straighten the wheel and set the current position as center. Verify the final ABS_X target is exactly zero in Diagnostics, even after a previous +2.44° reading.
- Center detection precedes Anti-Jitter. The throttle, brake and clutch have independent state. By default a pedal returns to zero at 1% and leaves rest above 1.5%. Optional button debounce ranges from 0 to 20 ms.
- The worker reads queued button and D-pad changes between samples and sends changes after quantization. If the mouse cursor disappears in Forza Horizon 5, compare input and output activity while idle, then repeat with output off. Each log holds up to 100 changes. Check other physical devices and Steam Input if the virtual log stays quiet.

### Adaptive center calibration

Calibrate manually and enter the actual steering rotation first. The app evaluates a three-second window every five seconds. Stable samples must remain within ±2.5° of manual center. Away from the immediate ±0.3° region, it looks for consistent rest positions after returns from opposite directions. A single axis cannot reliably distinguish slight sustained steering from drift.

Offset changes by at most 0.1° per second up to ±2°. Motion pauses adjustment. A center step larger than 2° also suspends correction, for example a 0–255 axis spanning 900°.

### Adaptive Anti-Jitter

Start with Low and increase only if needed. The automatic threshold adapts every five seconds. The filter follows the last accepted reading and passes movements larger than the threshold. Compare raw and filtered readings while making small deliberate corrections.

| Preset | Strength | Limit at 0–255 | Limit at −32768–32767 |
| --- | ---: | ---: | ---: |
| Low | 25% | 1 step | 132 steps |
| Balanced | 50% | 2 steps | 263 steps |
| Strong | 100% | 3 steps | 525 steps |

## Profiles and settings

Create a profile to copy the active settings for one interface. Edit its name and game, select it before playing and adjust calibration or axis response. Deletion requires confirmation and the final profile cannot be deleted. Stop output and center controls before resetting calibration, filters, bindings and links.

Settings live in `$XDG_CONFIG_HOME/szokusio-wheel-control-center/profiles.json` or `~/.config/szokusio-wheel-control-center/profiles.json`. The app backs up the previous valid configuration and preserves unreadable files. To exchange one profile use **Profiles** and a new JSON path in an existing directory. Single-profile files omit device identity and are limited to 1 MiB. Duplicate names receive a number.

## Linux and Proton games

Enable automatic switching in settings and create rules by executable name or Steam AppID. The game description alone does not activate a rule. The scanner checks your processes in `/proc` about every two seconds. The newest match wins, with profile order breaking ties. On exit, the next match or the original profile takes over. Release buttons and pedals and center steering for at least 300 ms. Helper processes can inherit a Steam ID. Use the executable name alone if switching back is delayed.

## Tray and session startup

The tray uses StatusNotifierItem over session D-Bus. On Hyprland enable Waybar’s `tray` module. Choose tray startup and XDG autostart in settings. If your session ignores XDG entries, use `exec-once = /home/user/.local/bin/apexinput` in your Hyprland config with your actual path. Use one startup method. The app keeps one GUI instance and `--show` brings it back. Check the version with `--version`.

## Diagnostics and sensor testing

Diagnostics reports evdev and uinput events per second excluding SYN. These figures do not measure USB polling frequency. Choose 5, 15, 30 or 60 seconds of history, limited to 4096 samples per interface. Pause to inspect the graph. Center the wheel before starting a 10-second stability test. Noise alone cannot establish sensor wear.

## Permissions and tests

Run as a regular user. Check input access using `--list`. Virtual output also requires writable `/dev/uinput`. Check with `test -w /dev/uinput && echo OK`. Preview and calibration remain available without virtual output. Avoid granting system-wide access. Ask an administrator to check the uinput module and session permissions. Review [the example rules](packaging/70-szokusio-wheel.rules) against your own USB IDs and joystick classification before using them.

Run `cargo test --locked` for hardware-free tests. The ignored Linux round-trip test uses a real controller and creates temporary virtual output. Only run it outside a game with your own verified event path.

```sh
SWCC_TEST_SOURCE=/dev/input/event16 cargo test real_wheel_round_trip -- --ignored --nocapture
```
