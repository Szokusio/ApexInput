# ApexInput · User guide

[Back to README](../README.md) · [Polski](guide-pl.md)

[Calibration](#first-wheel-calibration) · [Rotation](#wheel-rotation) · [Filters](#steering-filtering-on-linux-120) · [Virtual wheel](#virtual-wheel) · [Profiles](#profiles-and-settings) · [Permissions](#permissions-and-tests)

## Windows x64 · Preview 1 (experimental)

Download [ApexInput-Windows-x64-Preview-1.exe](https://github.com/Szokusio/ApexInput/releases/download/windows-v1.0.3-preview.1/ApexInput-Windows-x64-Preview-1.exe) and run it without installing. This unsigned preview has not yet been tested with a real wheel on a Windows PC.

1. Choose **EN** at the top and select a controller detected by Windows. Move one control to identify its axis. Buttons and POV switches appear below the axes.
2. Click **Min** at the lowest reading and **Max** at the highest. Straighten the wheel and click **Center**. For a pedal, select **Pedal** and use **Invert** if needed.
3. Adjust the dead zone. **Reset** restores one axis. The app remembers your per-device calibration, selected controller and language.

**Changes affect the preview only.** Games receive the original input. Windows Preview has no virtual output, exclusive mode or game profiles. To build on Windows, install Rust with the MSVC toolchain and C++ build tools, then run `cargo build --release --locked`.

## Linux · ApexInput 1.2.0

To run this checkout, use `cargo build --release --locked` followed by `./target/release/apexinput --show`. Close any older tray instance after your game.

Select a controller in **Devices**. **Dashboard** shows the active profile and live input. For wheels, it also provides per-axis calibration and output controls. The header keeps output status and **Emergency Stop** in reach. In narrow windows hover over a sidebar icon for its label.

## Run the x86_64 AppImage

This example uses 1.2.0. Substitute the filename of the downloaded or locally built image and run it as a regular user.

```sh
chmod +x apexinput-1.2.0-x86_64.AppImage
./apexinput-1.2.0-x86_64.AppImage --show
```

If you used Szokusio Wheel Control Center, close the old instance in the tray after your game. ApexInput keeps your profiles and the **SWCC Virtual Wheel** device name. Choose **Ustawienia → English** to switch languages.

## Controller drawings and customization

In **Customization → Gamepad**, keep automatic selection or choose DualShock 4, DualSense, Xbox 360, Xbox One, Xbox Series X/S or Generic. The choice only affects the drawing. Offline vector views replace the photo mode from 1.0.3. See [archived photo credits and licenses](../assets/pads/credits.txt) or **About → Photo credits and licenses**. The archived [DualSense](DualSense.png) and [Xbox](Xbox.png) previews use photos by [Chris Woodrich](https://commons.wikimedia.org/wiki/File:Playstation_5_DualSense_controller_in_Midnight_Black%2C_2026-02-07_%28front%29.jpg) and [uKER](https://commons.wikimedia.org/wiki/File:Xbox_Series_Controller_Carbon_Black.jpg) under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).

- Pick a color preset or enter `#RRGGBB` values to create a custom theme. Export and import themes separately from controller profiles.
- Choose Classic, Sport, Formula, Drift, Truck or Minimal for the wheel. A local PNG logo can be up to 4 MiB and 2048 × 2048 pixels. Reload it after changing the file. The default graphic appears if the file is unavailable.
- Gamepad styles include Classic, Modern and Minimal. Reorder or hide dashboard panels and adjust scale or compact mode. Reset the layout alone or restore all appearance settings.

### Find a device and test a gamepad

Search by name, vendor, bus or VID:PID in **Devices**. Detection combines device IDs, names, evdev capabilities, udev and sysfs information. Controllers may expose several interfaces. Select the one whose values move with your controls.

**Gamepad corrections only affect the preview.** Gamepads cannot serve as virtual wheel sources or linked devices.

1. Select the pad and open **Gamepad lab**. Check the stick and trigger assignments if your controller uses unusual axis codes.
2. Release the sticks and set each center separately. Enable drift compensation and tune the inner and outer dead zones.
3. Clear the measurements, move each stick in full circles and squeeze both triggers. Compare raw and corrected positions. Clearing measurements preserves the profile. Each stick retains up to 160 changes. **Diagnostics** shows the connection, driver and raw axes.

## First wheel calibration

1. Select the wheel and open **Calibration**. Move the wheel to find its axis, often `ABS_WHEEL`, `ABS_X` or `ABS_RUDDER`.
2. Start calibration. Record the left stop, straight ahead and right stop. Keep the wheel still for each measurement. The center must lie between the endpoints.
3. Review the preview and apply. Repeat for throttle, brake and clutch, recording released and fully pressed positions. Check each pedal separately.
4. Check **Physical rotation** under **Axis settings → Steering**. Restoring the evdev range replaces the limits in the calibration form and clears inversion.

## Wheel rotation

- New recognized wheels start in **Auto**. Automatic detection is experimental. ApexInput reads the current HID driver’s `range` attribute in sysfs if available. Changes detected during use wait for neutral axes and released buttons. Without a reading, the profile value stays in effect. The initial 900° is an assumption. Raw evdev counts alone cannot determine the angle.
- Choose **90°, 180°, 270°, 360°, 540°, 720°, 900°, 1080°** or **Custom** for 1–2520° lock to lock. Editing the number switches off Auto. Older profiles retain their manual angles.
- **Virtual range** can be narrower than physical travel. With 900° physical and 450° virtual, linear unfiltered input reaches full output at ±225°. Use **1 : 1** to match both ranges. Changing virtual travel preserves calibration. When physical travel changes, equal ranges stay linked and narrower ranges are capped at physical travel.
- The dashboard wheel shows the estimated physical angle after filtering. The mapped angle and percentage appear separately. Both ranges and Auto are saved per profile. ApexInput leaves hardware stops untouched and writes no settings to the wheel. Calibration cannot increase sensor resolution.

## Steering filtering on Linux 1.2.0

Open **Input filters → Advanced Steering Filtering** to choose a mode per device profile.

- **Balanced** is the default for new profiles. The center deadzone is 64 int16 units. After a turn the signal returns to zero at 32 units and stays there until it exceeds 64. Thresholds scale to each side of the calibrated center.
- **Precision** uses 48 and 96 with stronger smoothing. **Raw Input** bypasses steering filters while keeping calibration and mapping.
- **Legacy** preserves earlier settings including thresholds in degrees, adaptive centering and post-mapping interpolation. Existing profiles open in this mode.

Adaptive smoothing decreases as steering speed increases. Spike rejection waits for a large jump to be confirmed by further movement or a fresh reading after at least 5 ms. This can delay the start of a sudden turn. Filtering cannot increase sensor resolution.

Center the wheel and click **Calibrate Noise**. Leave it untouched for 4 s. Excessive spread or offset invalidates the measurement. Check the result and click **Apply measurement** to save the center and thresholds. The center stays fixed while driving.

The **Diagnostics** graph preserves extremes from every evdev batch. Rest jitter is the peak-to-peak span over the last 4 s in estimated degrees. Read it with the wheel stationary. Center error shows the current deviation before and after filtering. A dash under uinput means there is no active report. In the Balanced regression test the supplied sequence from −22 to +45 maps to zero at every ABS_X sample at both 270° and 900°.

## Steering response and USB device linking

In **Legacy** mode try **Balanced 12 ms** smoothing first. Anti-Jitter has a separate control. The input thread interpolates changes after calibration, stabilization and mapping, independently of GUI frames. Faster movement reduces interpolation. Smoothing changes the output between readings while raw sensor steps stay visible.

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

Check the percentages in **Virtual wheel**. Steering is required. Open **Button mapping** to assign buttons to virtual numbers 1–32 or disable them. Start output before the game, choose **SWCC Virtual Wheel** in the game and remove duplicate physical bindings. Stop output to remove the virtual device.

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

ApexInput checks related evdev interfaces under the same USB parent. Review captured paths and skipped interfaces. **Emergency Stop** in the header or tray stops output and releases grabs. [EVIOCGRAB](https://docs.kernel.org/driver-api/input.html#c.input_grab_device) cannot hide hidraw devices. Steam Input, SDL and Proton may still detect the physical controller.

## Stabilization, drift and idle events

New profiles start with Balanced stabilization. Older profiles without stabilization settings keep it off.

- In Legacy mode, for a `11ff:0511` wheel at 900°, Balanced enters center at 4° and leaves it above 5°. Other devices start at 0.6° and 0.9°. Straighten the wheel and set the current position as center. Verify the final ABS_X target is exactly zero in Diagnostics, even after a previous +2.44° reading.
- Center detection precedes Anti-Jitter. The throttle, brake and clutch have independent state. By default a pedal returns to zero at 1% and leaves rest above 1.5%. Optional button debounce ranges from 0 to 20 ms.
- The worker reads queued button and D-pad changes between samples and sends changes after quantization. If the mouse cursor disappears in Forza Horizon 5, compare input and output activity while idle, then repeat with output off. Each log holds up to 100 changes. Check other physical devices and Steam Input if the virtual log stays quiet.

### Adaptive center calibration (Legacy)

Calibrate manually and enter the actual steering rotation first. The app evaluates a three-second window every five seconds. Stable samples must remain within ±2.5° of manual center. Away from the immediate ±0.3° region, it looks for consistent rest positions after returns from opposite directions. A single axis cannot reliably distinguish slight sustained steering from drift.

Offset changes by at most 0.1° per second up to ±2°. Motion pauses adjustment. A center step larger than 2° also suspends correction, for example a 0–255 axis spanning 900°.

### Adaptive Anti-Jitter (Legacy)

Start with Low and increase only if needed. The automatic threshold adapts every five seconds. The filter follows the last accepted reading and passes movements larger than the threshold. Compare raw and filtered readings while making small deliberate corrections.

| Preset | Strength | Limit at 0–255 | Limit at −32768–32767 |
| --- | ---: | ---: | ---: |
| Low | 25% | 1 step | 132 steps |
| Balanced | 50% | 2 steps | 263 steps |
| Strong | 100% | 3 steps | 525 steps |

## Profiles and settings

A new profile copies the active axis bindings and rotation settings for one interface and starts with Balanced filtering. Edit its name and game, select it before playing and adjust calibration or axis response. Deletion requires confirmation and the final profile cannot be deleted. Stop output and center controls before resetting calibration, filters, bindings and links.

Settings live in `$XDG_CONFIG_HOME/szokusio-wheel-control-center/profiles.json` or `~/.config/szokusio-wheel-control-center/profiles.json`. The app backs up the previous valid configuration and preserves unreadable files. To exchange one profile use **Profiles** and a new JSON path in an existing directory. Single-profile files are limited to 1 MiB. Check linked source identifiers before sharing. Duplicate names receive a number.

## Linux and Proton games

Enable automatic switching in settings and create rules by executable name or Steam AppID. The game description alone does not activate a rule. The scanner checks your processes in `/proc` about every two seconds. The newest match wins, with profile order breaking ties. On exit, the next match or the original profile takes over. Release buttons and pedals and center steering for at least 300 ms. Helper processes can inherit a Steam ID. Use the executable name alone if switching back is delayed.

## Tray and session startup

The tray uses StatusNotifierItem over session D-Bus. On Hyprland enable Waybar’s `tray` module. Choose tray startup and XDG autostart in settings. If your session ignores XDG entries, use `exec-once = /home/user/.local/bin/apexinput` in your Hyprland config with your actual path. Use one startup method. The app keeps one GUI instance and `--show` brings it back. Check the version with `--version`.

## Diagnostics and sensor testing

Diagnostics shows the driver, VID:PID and evdev and uinput events per second excluding SYN. These figures do not measure USB polling frequency. Choose 5, 15, 30 or 60 seconds of history, limited to 16,384 samples (4096 in Legacy mode) per interface. Pause to inspect the graph or export the visible interval to a new CSV file. The virtual column stays empty without active output. Legacy charts use sampled readings and can miss brief peaks. Center the wheel before starting a 10-second stability test. Noise alone cannot establish sensor wear.

## Permissions and tests

Run as a regular user. Check input access using `--list`. Virtual output also requires writable `/dev/uinput`. Check with `test -w /dev/uinput && echo OK`. Preview and calibration remain available without virtual output. Avoid granting system-wide access. Ask an administrator to check the uinput module and session permissions. Review [the example rules](../packaging/70-szokusio-wheel.rules) against your own USB IDs and joystick classification before using them.

Run `cargo test --locked` for hardware-free tests. The ignored Linux round-trip test uses a real controller and creates temporary virtual output. Only run it outside a game with your own verified event path.

```sh
SWCC_TEST_SOURCE=/dev/input/event16 cargo test real_wheel_round_trip -- --ignored --nocapture
```
