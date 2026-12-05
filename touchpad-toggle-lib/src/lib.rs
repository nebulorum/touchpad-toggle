mod descriptor;
mod error;
mod state;

use std::{
    fs::{File, OpenOptions},
    os::fd::AsRawFd,
    path::{Component, Path, PathBuf},
};

pub use descriptor::{detect_report_id, extract_report_id, read_report_descriptor};
pub use error::{TPadError, TPadResult};
use nix::ioctl_readwrite_buf;
pub use state::TouchpadState;
use udev::{Device, Enumerator};

const HIDRAW_SUBSYSTEM: &str = "hidraw";
const TOUCHPAD_SYSNAME: &str = "i2c-UNIW0001:00";
const HID_IOC_MAGIC: u8 = b'H';

const HID_IOC_S_FEATURE: u8 = 6;
const HID_IOC_G_FEATURE: u8 = 7;

ioctl_readwrite_buf!(_touchpad_state, HID_IOC_MAGIC, HID_IOC_G_FEATURE, u8);
ioctl_readwrite_buf!(_touchpad_set_state, HID_IOC_MAGIC, HID_IOC_S_FEATURE, u8);

/// Options controlling how a [`Touchpad`] handle is opened.
///
/// Both fields are escape hatches for hardware the defaults cannot handle.
#[derive(Debug, Default)]
pub struct TouchpadConfig {
    /// Device node to use instead of the udev auto-discovery
    /// (`i2c-UNIW0001:00` below a `hidraw` subsystem device).
    pub device_path: Option<PathBuf>,

    /// Feature report id to use instead of extracting it from the device's
    /// HID report descriptor (see [`detect_report_id`]).
    pub report_id: Option<u8>,
}

/// Handle to the touchpad's `hidraw` device node.
#[derive(Debug)]
pub struct Touchpad {
    file: File,
    path: PathBuf,
    report_id: u8,
}

impl Touchpad {
    /// Discovers the touchpad through `udev` and auto-detects its enable
    /// feature report id from the HID report descriptor.
    ///
    /// # Errors
    ///
    /// Returns an error if the touchpad device/device node
    /// could not be identified through device enumeration,
    /// could not be opened, or the report id detection failed.
    pub fn new() -> TPadResult<Self> {
        Self::with_config(TouchpadConfig::default())
    }

    /// Opens the touchpad honouring the provided [`TouchpadConfig`] overrides.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested device node could not be opened or,
    /// when no overrides are given, behaves like [`Touchpad::new`].
    pub fn with_config(config: TouchpadConfig) -> TPadResult<Self> {
        let path = match config.device_path {
            Some(path) => path,
            None => discover_device_path()?,
        };

        let file = open_node(&path)?;

        let report_id = match config.report_id {
            Some(report_id) => report_id,
            None => detect_usable_report_id(&file)?,
        };

        Ok(Self {
            file,
            path,
            report_id,
        })
    }

    /// Returns the device node the touchpad is accessed through.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the feature report id used for enable/disable.
    pub fn report_id(&self) -> u8 {
        self.report_id
    }

    /// Returns the [`TouchpadState`].
    ///
    /// # Errors
    ///
    /// Returns an error if retrieving the state failed
    /// or the state is unknown.
    pub fn touchpad_state(&mut self) -> TPadResult<TouchpadState> {
        probe_state(&self.file, self.report_id)
    }

    /// Sets the [`TouchpadState`].
    ///
    /// # Errors
    ///
    /// Returns an error if setting the state failed.
    pub fn set_touchpad_state(&mut self, state: TouchpadState) -> TPadResult<()> {
        let fd = self.file.as_raw_fd();
        let mut data = [self.report_id, state as u8];
        unsafe { _touchpad_set_state(fd, &mut data) }?;
        Ok(())
    }

    /// Returns whether the `udev` device is one of the touchpad's nodes.
    pub fn device_matches(device: &Device) -> bool {
        device
            .syspath()
            .components()
            .any(Self::path_component_matches)
    }

    fn path_component_matches(comp: Component<'_>) -> bool {
        comp.as_os_str() == TOUCHPAD_SYSNAME
    }
}

/// Finds the touchpad's `hidraw` device node via `udev` enumeration.
fn discover_device_path() -> TPadResult<PathBuf> {
    let mut enumerator = Enumerator::new()?;
    enumerator.match_subsystem(HIDRAW_SUBSYSTEM)?;

    let Some(device) = enumerator.scan_devices()?.find(Touchpad::device_matches) else {
        return Err(TPadError::NoDevice);
    };

    device
        .devnode()
        .map(Path::to_path_buf)
        .ok_or(TPadError::NoDevNode(Box::new(device)))
}

fn open_node(path: &Path) -> TPadResult<File> {
    // hidraw never checks the file mode on its ioctls (only open() is
    // DAC-checked), so feature reports can be read and written through a
    // write-only fd. Prefer rw, but fall back to wo so the tool also works
    // on nodes without the shipped udev rule, e.g. mode 0222.
    let rw_error = match OpenOptions::new().read(true).write(true).open(path) {
        Ok(file) => return Ok(file),
        Err(error) => error,
    };

    OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|_| TPadError::OpenNode {
            path: path.to_path_buf(),
            source: rw_error,
        })
}

/// Extracts the enable feature report id from the descriptor and accepts it
/// only if the device answers on it with a state we understand.
fn detect_usable_report_id(file: &File) -> TPadResult<u8> {
    let detected = detect_report_id(file)?;

    match probe_state(file, detected) {
        Ok(_) => Ok(detected),
        Err(_) => Err(TPadError::UnusableReportId(detected)),
    }
}

fn probe_state(file: &File, report_id: u8) -> TPadResult<TouchpadState> {
    let fd = file.as_raw_fd();
    let mut data = [report_id, 0];
    unsafe { _touchpad_state(fd, &mut data) }?;
    data[1].try_into()
}
