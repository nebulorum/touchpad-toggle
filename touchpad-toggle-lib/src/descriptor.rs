//! HID report descriptor reading and enable feature report id extraction.
//!
//! The report id of the touchpad enable feature is assigned by the firmware
//! and differs between hardware revisions, so it is extracted from the device's
//! report descriptor instead of being hardcoded.

use std::{fs::File, os::fd::AsRawFd, ptr};

use nix::{ioctl_read, libc::c_int};

use crate::{
    error::{TPadError, TPadResult},
    HID_IOC_MAGIC,
};

// Request numbers from linux/hidraw.h:
// HIDIOCGRDESCSIZE: _IOR('H', 0x01, int)
// HIDIOCGRDESC:     _IOR('H', 0x02, struct hidraw_report_descriptor)
const HIDIOCGRDESCSIZE_NR: u8 = 0x01;
const HIDIOCGRDESC_NR: u8 = 0x02;

// HID_MAX_DESCRIPTOR_SIZE from linux/hid.h
const HID_MAX_DESCRIPTOR_SIZE: usize = 4096;

ioctl_read!(_desc_size, HID_IOC_MAGIC, HIDIOCGRDESCSIZE_NR, c_int);
ioctl_read!(_desc, HID_IOC_MAGIC, HIDIOCGRDESC_NR, RawReportDescriptor);

/// Byte sequence marking the digitizer collection that carries the touchpad
/// enable feature report:
///
/// ```text
/// Usage Page (Digitizer)
/// Usage (Finger)
/// Collection (Application)
/// Usage (Surface Switch)
/// Usage (Surface Button Switch)
/// ```
const SURFACE_SWITCH_PATTERN: &[u8] = &[
    0x05, 0x0d, // Usage Page (Digitizer)
    0x09, 0x22, // Usage (Finger)
    0xa1, 0x00, // Collection (Application)
    0x09, 0x57, // Usage (Surface Switch)
    0x09, 0x58, // Usage (Surface Button Switch)
];

/// HID short item tag for "Report ID", followed by one byte holding the id.
const REPORT_ID_TAG: u8 = 0x85;

/// `struct hidraw_report_descriptor` from linux/hidraw.h.
#[repr(C)]
#[derive(Debug)]
struct RawReportDescriptor {
    size: u32,
    value: [u8; HID_MAX_DESCRIPTOR_SIZE],
}

impl Default for RawReportDescriptor {
    fn default() -> Self {
        Self {
            size: 0,
            value: [0; HID_MAX_DESCRIPTOR_SIZE],
        }
    }
}

/// Reads the raw HID report descriptor of the device behind `file`.
///
/// # Errors
///
/// Returns an error if the ioctl calls fail or the reported descriptor
/// size is out of range.
pub fn read_report_descriptor(file: &File) -> TPadResult<Vec<u8>> {
    let fd = file.as_raw_fd();

    let mut raw_size: c_int = 0;
    unsafe { _desc_size(fd, ptr::addr_of_mut!(raw_size)) }?;

    let Ok(size) = usize::try_from(raw_size) else {
        return Err(TPadError::InvalidDescriptorSize(raw_size));
    };

    if size > HID_MAX_DESCRIPTOR_SIZE {
        return Err(TPadError::InvalidDescriptorSize(raw_size));
    }

    // The kernel reads `size` as the capacity of `value` (it is not written
    // back) and rejects capacities above HID_MAX_DESCRIPTOR_SIZE - 1.
    let capacity = size.min(HID_MAX_DESCRIPTOR_SIZE - 1);
    let size = u32::try_from(capacity).map_err(|_| TPadError::InvalidDescriptorSize(raw_size))?;
    let mut desc = RawReportDescriptor {
        size,
        ..Default::default()
    };

    unsafe { _desc(fd, ptr::addr_of_mut!(desc)) }?;

    Ok(desc.value[..capacity].to_vec())
}

/// Extracts the enable feature report id from a raw HID report descriptor.
///
/// Finds the surface switch collection ([`SURFACE_SWITCH_PATTERN`]) and
/// returns the id of the first `Report ID` item following it.
///
/// # Errors
///
/// Returns [`TPadError::ReportIdNotFound`] if the surface switch collection
/// or a `Report ID` item with a value byte is missing.
pub fn extract_report_id(descriptor: &[u8]) -> TPadResult<u8> {
    let pattern_end = SURFACE_SWITCH_PATTERN.len()
        + descriptor
            .windows(SURFACE_SWITCH_PATTERN.len())
            .position(|window| window == SURFACE_SWITCH_PATTERN)
            .ok_or(TPadError::ReportIdNotFound)?;

    let after = &descriptor[pattern_end..];
    let tag_pos = after
        .iter()
        .position(|&byte| byte == REPORT_ID_TAG)
        .ok_or(TPadError::ReportIdNotFound)?;

    after
        .get(tag_pos + 1)
        .copied()
        .ok_or(TPadError::ReportIdNotFound)
}

/// Reads the report descriptor of the device behind `file` and extracts
/// the enable feature report id from it.
///
/// # Errors
///
/// Returns an error if the descriptor cannot be read or does not contain
/// the surface switch report id. See [`read_report_descriptor`] and
/// [`extract_report_id`].
pub fn detect_report_id(file: &File) -> TPadResult<u8> {
    extract_report_id(&read_report_descriptor(file)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal stand-in for what the device descriptors look like:
    /// surface switch collection, then the Report ID item carrying the id.
    const SAMPLE: &[u8] = &[
        0x05, 0x01, 0x09, 0x02, // unrelated prefix (Generic Desktop, Mouse)
        0x05, 0x0d, 0x09, 0x22, 0xa1, 0x00, // surface switch collection start
        0x09, 0x57, 0x09, 0x58, // surface switch + surface button switch
        0x85, 0x06, // Report ID (6)
        0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x02, 0xb1, 0x02, // feature data
        0xc0, // End Collection
    ];

    #[test]
    fn extracts_report_id_after_surface_switch() {
        assert_eq!(extract_report_id(SAMPLE).unwrap(), 6);
    }

    #[test]
    fn ignores_report_ids_before_surface_switch() {
        let mut descriptor = vec![0x85, 0x99]; // decoy id before the pattern
        descriptor.extend_from_slice(SAMPLE);
        assert_eq!(extract_report_id(&descriptor).unwrap(), 6);
    }

    #[test]
    fn fails_without_surface_switch() {
        assert!(matches!(
            extract_report_id(&[0x05, 0x01, 0x09, 0x02]),
            Err(TPadError::ReportIdNotFound)
        ));
    }

    #[test]
    fn fails_without_report_id_tag() {
        let mut descriptor = SURFACE_SWITCH_PATTERN.to_vec();
        descriptor.extend_from_slice(&[0x15, 0x00]);
        assert!(matches!(
            extract_report_id(&descriptor),
            Err(TPadError::ReportIdNotFound)
        ));
    }

    #[test]
    fn fails_when_report_id_tag_is_last_byte() {
        let mut descriptor = SURFACE_SWITCH_PATTERN.to_vec();
        descriptor.push(REPORT_ID_TAG);
        assert!(matches!(
            extract_report_id(&descriptor),
            Err(TPadError::ReportIdNotFound)
        ));
    }
}
