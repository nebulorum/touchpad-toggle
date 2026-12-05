use std::{io::Error as IoError, path::PathBuf};

use nix::Error as NixError;
use thiserror::Error as ThisError;
use udev::Device;

use crate::TOUCHPAD_SYSNAME;

pub type TPadResult<T> = Result<T, TPadError>;

#[derive(Debug, ThisError)]
pub enum TPadError {
    #[error(transparent)]
    Nix(#[from] NixError),
    #[error(transparent)]
    Io(#[from] IoError),
    #[error("could not open device node {}: {source} (check rw access, see udev rule)", .path.display())]
    OpenNode {
        path: PathBuf,
        #[source]
        source: IoError,
    },
    #[error("invalid touchpad state: {0}")]
    InvalidState(u8),
    #[error("found no device matching {TOUCHPAD_SYSNAME}")]
    NoDevice,
    #[error("no devnode for device: {0:#?}")]
    NoDevNode(Box<Device>),
    #[error("surface switch report id not found in the HID report descriptor (try --report-id)")]
    ReportIdNotFound,
    #[error("invalid report descriptor size: {0}")]
    InvalidDescriptorSize(i32),
    #[error(
        "detected feature report id {0}, but the device returned no valid state on it (try \
         --report-id)"
    )]
    UnusableReportId(u8),
}
