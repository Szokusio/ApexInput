//! EVIOCGRAB affects a single input node. Never infer physical identity from VID:PID alone.
use crate::{
    input::Controller,
    output::{self, Fault},
};
use evdev::{AbsoluteAxisCode as Code, BusType, Device, PropType};
use std::{
    fs, io,
    os::{fd::AsFd, unix::fs::MetadataExt},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Shared,
    Manual,
    Auto,
}

pub fn eligible(d: &Device) -> bool {
    let props = d.properties();
    let pointer = [PropType::POINTER, PropType::DIRECT, PropType::ACCELEROMETER]
        .iter()
        .any(|&p| props.contains(p));
    !output::is_ours(d)
        && d.input_id().bus_type() != BusType::BUS_VIRTUAL
        && !pointer
        && d.supported_relative_axes().is_none()
        && d.supported_switches().is_none()
        && d.supported_absolute_axes()
            .is_none_or(|a| a.iter().all(|c| c.0 < 0x2f))
        && safe_keys(
            d.supported_keys()
                .into_iter()
                .flat_map(|keys| keys.iter().map(|k| k.0)),
            dedicated_axes(d),
        )
}
fn safe_keys(keys: impl Iterator<Item = u16>, dedicated: bool) -> bool {
    let mut game = dedicated;
    for key in keys {
        if !output::game_button(key) {
            return false;
        }
        game = true
    }
    game
}
fn dedicated_axes(d: &Device) -> bool {
    d.supported_absolute_axes().is_some_and(|axes| {
        axes.iter()
            .any(|a| matches!(a, Code::ABS_WHEEL | Code::ABS_GAS | Code::ABS_BRAKE))
    })
}

fn usb_parent(event: &Path) -> Option<PathBuf> {
    let node = fs::canonicalize(Path::new("/sys/class/input").join(event.file_name()?)).ok()?;
    node.ancestors()
        .find(|p| {
            p.join("idVendor").is_file()
                && p.join("idProduct").is_file()
                && p.join("busnum").is_file()
        })
        .map(Path::to_owned)
}

fn related(source: &Device, other: &Device) -> bool {
    let a = source.input_id();
    let b = other.input_id();
    if b.bus_type() != BusType::BUS_USB || a.vendor() != b.vendor() || a.product() != b.product() {
        return false;
    }
    if let (Some(x), Some(y)) = (source.unique_name(), other.unique_name())
        && !x.is_empty()
        && !y.is_empty()
        && x != y
    {
        return false;
    }
    let gamepad = other
        .supported_keys()
        .is_some_and(|keys| keys.iter().any(|k| matches!(k.0, 0x130..=0x13e)));
    wheel_interface(source.name(), other.name(), dedicated_axes(other), gamepad)
}
fn wheel_interface(
    source: Option<&str>,
    other: Option<&str>,
    dedicated: bool,
    gamepad: bool,
) -> bool {
    let name = other.unwrap_or_default().to_ascii_lowercase();
    let wheel_name = ["wheel", "racing", "steering", "pedal"]
        .iter()
        .any(|s| name.contains(s));
    !gamepad && (dedicated || (wheel_name && source == other))
}

#[derive(Default)]
pub struct Capture {
    // Device::drop releases the grab, including during partial acquisition.
    held: Vec<(String, Device)>,
    parent: Option<PathBuf>,
    inventory: Vec<(PathBuf, u64)>,
    pub skipped: Vec<String>,
}

fn inventory(parent: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    let mut nodes = vec![];
    for entry in fs::read_dir("/sys/class/input")? {
        let entry = entry?;
        if !entry.file_name().as_encoded_bytes().starts_with(b"event") {
            continue;
        }
        let path = Path::new("/dev/input").join(entry.file_name());
        if usb_parent(&path).as_deref() == Some(parent) {
            nodes.push((
                path.clone(),
                fs::metadata(path).map(|m| m.ino()).unwrap_or_default(),
            ));
        }
    }
    nodes.sort();
    Ok(nodes)
}

fn duplicate(device: &Device) -> io::Result<Device> {
    Device::from_fd(device.as_fd().try_clone_to_owned()?)
}
fn failure(path: &str, e: io::Error) -> Fault {
    Fault::Grab(format!("{path} — {e}"))
}
// Own the whole batch so a failed ioctl drops all successful grabs before returning.
fn acquire<T>(
    mut devices: Vec<(String, T)>,
    grab: impl Fn(&mut T) -> io::Result<()>,
) -> Result<Vec<(String, T)>, Fault> {
    for (label, device) in &mut devices {
        grab(device).map_err(|e| failure(label, e))?;
    }
    Ok(devices)
}
impl Capture {
    pub fn start(
        mode: Mode,
        source: &Controller,
        handle: &Device,
        devices: &[Controller],
        handles: &[Device],
    ) -> Result<Self, Fault> {
        let mut capture = Self::default();
        if mode == Mode::Shared {
            return Ok(capture);
        }
        if source.info.kind.pad() || !eligible(handle) {
            return Err(Fault::UnsafeGrab);
        }
        let primary = duplicate(handle).map_err(|e| failure(&source.path, e))?;
        capture.held.push((source.path.clone(), primary));
        if mode == Mode::Auto && handle.input_id().bus_type() == BusType::BUS_USB {
            let parent = usb_parent(Path::new(&source.path))
                .ok_or_else(|| Fault::Grab(format!("sysfs — {}", source.path)))?;
            capture.inventory = inventory(&parent).map_err(|e| failure("sysfs", e))?;
            if !capture
                .inventory
                .iter()
                .any(|(path, _)| path == Path::new(&source.path))
            {
                return Err(Fault::Disconnected);
            }
            for (path, _) in &capture.inventory {
                let label = path.display().to_string();
                if label == source.path {
                    continue;
                }
                if devices.iter().any(|d| d.path == label && d.info.kind.pad()) {
                    capture.skipped.push(label);
                    continue;
                }
                let opened = match devices.iter().zip(handles).find(|(d, _)| d.path == label) {
                    Some((_, device)) => duplicate(device),
                    None => Device::open(path),
                };
                let other = match opened {
                    Ok(d) => d,
                    Err(e) => {
                        capture.skipped.push(format!("{label} — {e}"));
                        continue;
                    }
                };
                if !eligible(&other) || !related(handle, &other) {
                    capture.skipped.push(label);
                    continue;
                }
                capture.held.push((label, other));
            }
            capture.parent = Some(parent);
        }
        // A node number may have been reused between enumeration and open.
        for (label, device) in &capture.held {
            let file = fs::File::from(
                device
                    .as_fd()
                    .try_clone_to_owned()
                    .map_err(|e| failure(label, e))?,
            );
            let opened = file.metadata().map_err(|e| failure(label, e))?;
            let current = fs::metadata(label).map_err(|e| failure(label, e))?;
            if opened.ino() != current.ino()
                || opened.dev() != current.dev()
                || opened.rdev() != current.rdev()
            {
                return Err(Fault::Disconnected);
            }
            if let Some(parent) = &capture.parent
                && usb_parent(Path::new(label)).as_ref() != Some(parent)
            {
                return Err(Fault::Disconnected);
            }
        }
        capture.verify()?;
        capture.held = acquire(capture.held, |device| {
            // grab() propagates the EVIOCGRAB ioctl result. is_grabbed is only
            // the local state of this descriptor, not a query about hidraw.
            device.grab()?;
            if !device.is_grabbed() {
                return Err(io::Error::other("EVIOCGRAB"));
            }
            Ok(())
        })?;
        Ok(capture)
    }
    pub fn paths(&self) -> Vec<String> {
        self.held.iter().map(|(p, _)| p.clone()).collect()
    }
    pub fn verify(&self) -> Result<(), Fault> {
        if let Some(parent) = &self.parent
            && inventory(parent).map_err(|e| failure("sysfs", e))? != self.inventory
        {
            return Err(Fault::Disconnected);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_mixed_interfaces() {
        assert!(!safe_keys([0x120, 30].into_iter(), true));
        assert!(!safe_keys([0x110].into_iter(), true));
        assert!(!safe_keys([0x14a].into_iter(), true));
        assert!(!safe_keys(std::iter::empty(), false));
        assert!(safe_keys(std::iter::empty(), true));
        assert!(safe_keys([0x120, 0x121].into_iter(), false));
    }

    #[test]
    fn sibling_classification() {
        assert!(wheel_interface(
            Some("USB Wheel"),
            Some("USB Wheel"),
            false,
            false
        ));
        assert!(wheel_interface(
            Some("USB Wheel"),
            Some("Pedals"),
            true,
            false
        ));
        assert!(!wheel_interface(
            Some("USB Wheel"),
            Some("Gamepad"),
            true,
            true
        ));
        assert!(!wheel_interface(
            Some("USB Wheel"),
            Some("Gamepad"),
            false,
            false
        ));
        assert!(!wheel_interface(None, None, false, false));
    }
    #[test]
    fn rollback_or_stop_releases_every_grab() {
        use std::cell::Cell;
        struct TestNode<'a> {
            count: &'a Cell<usize>,
            held: bool,
            busy: bool,
        }
        impl Drop for TestNode<'_> {
            fn drop(&mut self) {
                if self.held {
                    self.count.set(self.count.get() - 1)
                }
            }
        }
        let count = Cell::new(0);
        let batch = |busy| {
            vec![
                (
                    "event1".into(),
                    TestNode {
                        count: &count,
                        held: false,
                        busy: false,
                    },
                ),
                (
                    "event2".into(),
                    TestNode {
                        count: &count,
                        held: false,
                        busy,
                    },
                ),
            ]
        };
        let grab = |d: &mut TestNode<'_>| {
            if d.busy {
                return Err(io::ErrorKind::ResourceBusy.into());
            }
            d.held = true;
            count.set(count.get() + 1);
            Ok(())
        };
        assert!(matches!(acquire(batch(true),grab),Err(Fault::Grab(s)) if s.contains("event2")));
        assert_eq!(count.get(), 0);
        let held = acquire(batch(false), grab).unwrap();
        assert_eq!(count.get(), 2);
        drop(held);
        assert_eq!(count.get(), 0);
    }
}
