//! Real sizes of the connected displays, and which one belongs to a laptop.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo,
    GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RegGetValueW};

use crate::wide;

pub struct Panel {
    /// The name that the captured layout uses.
    pub name: String,
    pub width_mm: i32,
    pub height_mm: i32,
    pub built_in: bool,
}

/// Displays whose size is unknown have 0 millimetres.
pub fn panels() -> Vec<Panel> {
    let built_in = built_in();
    crate::monitors()
        .into_iter()
        .map(|m| {
            let (width_mm, height_mm) = edid(&m.name).and_then(|e| size(&e)).unwrap_or((0, 0));
            Panel {
                built_in: built_in
                    .iter()
                    .any(|path| path.eq_ignore_ascii_case(&m.name)),
                name: m.name,
                width_mm,
                height_mm,
            }
        })
        .collect()
}

/// Device paths of the displays inside a laptop.
fn built_in() -> Vec<String> {
    let (mut path_count, mut mode_count) = (0, 0);
    // SAFETY: the counts are locals; the vectors are as long as the counts say, and every
    // request starts with a header that names its own type and size.
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count) != 0
        {
            return Vec::new();
        }
        let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = vec![zeroed(); path_count as usize];
        let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = vec![zeroed(); mode_count as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            null_mut(),
        ) != 0
        {
            return Vec::new();
        }
        paths.truncate(path_count as usize);
        paths
            .iter()
            .filter_map(|path| {
                let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = zeroed();
                target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
                target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
                target.header.adapterId = path.targetInfo.adapterId;
                target.header.id = path.targetInfo.id;
                let found = DisplayConfigGetDeviceInfo(&mut target.header) == 0;
                let inside = matches!(
                    target.outputTechnology,
                    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
                        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED
                );
                (found && inside).then(|| wide(&target.monitorDevicePath))
            })
            .collect()
    }
}

/// What the display says about itself. `name` looks like `\\\\?\\DISPLAY#AOC2402#5&1a2b&0&UID4353#{…}`.
fn edid(name: &str) -> Option<Vec<u8>> {
    let mut parts = name.split('#').skip(1);
    let key = format!(
        r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{}\{}\Device Parameters",
        parts.next()?,
        parts.next()?
    );
    let utf16 = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, value) = (utf16(&key), utf16("EDID"));
    let mut data = vec![0; 1024];
    let mut length = data.len() as u32;
    // SAFETY: both names end with NUL and `length` is the size of `data`.
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut length,
        )
    };
    data.truncate(length as usize);
    (result == 0).then_some(data)
}

/// Width and height in millimetres: from the preferred mode, else the rounded centimetres.
fn size(edid: &[u8]) -> Option<(i32, i32)> {
    let edid = edid.get(..128)?;
    let mode = &edid[54..72];
    let high = i32::from(mode[14]);
    let exact = (
        i32::from(mode[12]) | (high & 0xf0) << 4,
        i32::from(mode[13]) | (high & 0x0f) << 8,
    );
    let is_mode = mode[0] != 0 || mode[1] != 0;
    let rounded = (i32::from(edid[21]) * 10, i32::from(edid[22]) * 10);
    // Some displays state an aspect ratio such as 16 x 9 there.
    let plausible = |(w, h): &(i32, i32)| *w >= 100 && *h >= 100;
    Some(exact)
        .filter(|s| is_mode && plausible(s))
        .or(Some(rounded).filter(plausible))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_prefers_exact_millimetres() {
        let mut edid = [0; 128];
        assert_eq!(size(&edid), None);
        (edid[21], edid[22]) = (53, 30);
        assert_eq!(size(&edid), Some((530, 300)));
        // 527 x 296 mm: 0x20f and 0x128.
        edid[54] = 1;
        edid[54 + 12..54 + 15].copy_from_slice(&[0x0f, 0x28, 0x21]);
        assert_eq!(size(&edid), Some((527, 296)));
        edid[54 + 12..54 + 15].copy_from_slice(&[16, 9, 0]);
        assert_eq!(size(&edid), Some((530, 300)));
        assert_eq!(size(&edid[..100]), None);
    }

    #[test]
    fn asking_windows_does_not_fail() {
        assert_eq!(panels().len(), crate::monitors().len());
    }
}
