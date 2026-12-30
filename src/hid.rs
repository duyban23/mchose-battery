//! HID device enumeration and MCHOSE battery probing.

use std::ffi::OsString;
use std::io;
use std::mem::{size_of, MaybeUninit};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::ptr;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::ffi::*;

fn hid_guid() -> Guid {
    let mut g = MaybeUninit::<Guid>::uninit();
    unsafe {
        HidD_GetHidGuid(g.as_mut_ptr());
        g.assume_init()
    }
}

fn interface_paths() -> io::Result<Vec<OsString>> {
    let guid = hid_guid();
    let set = unsafe {
        SetupDiGetClassDevsW(&guid, ptr::null(), ptr::null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
    };
    if set == INVALID {
        return Err(last_error());
    }
    let mut result = Vec::new();
    let mut data = SpDeviceInterfaceData {
        cb_size: size_of::<SpDeviceInterfaceData>() as u32,
        guid,
        flags: 0,
        reserved: 0,
    };
    let mut index = 0u32;
    while unsafe { SetupDiEnumDeviceInterfaces(set, ptr::null_mut(), &guid, index, &mut data) } != 0 {
        index += 1;
        let mut required = 0u32;
        unsafe {
            SetupDiGetDeviceInterfaceDetailW(set, &data, ptr::null_mut(), 0, &mut required, ptr::null_mut());
        }
        if required == 0 {
            continue;
        }
        let mut buf = vec![0u8; required as usize];
        buf[..4].copy_from_slice(&8u32.to_ne_bytes());
        if unsafe { SetupDiGetDeviceInterfaceDetailW(set, &data, buf.as_mut_ptr(), required, &mut required, ptr::null_mut()) } == 0 {
            continue;
        }
        let mut chars = Vec::new();
        let mut i = 4;
        while i + 1 < buf.len() {
            let word = u16::from_ne_bytes([buf[i], buf[i + 1]]);
            i += 2;
            if word == 0 {
                break;
            }
            chars.push(word);
        }
        result.push(OsString::from_wide(&chars));
    }
    unsafe { SetupDiDestroyDeviceInfoList(set) };
    Ok(result)
}

struct Device {
    handle: Handle,
    vid: u16,
    pid: u16,
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.handle) };
    }
}

fn open_candidates() -> io::Result<Vec<Device>> {
    let mut found = Vec::new();
    for path in interface_paths()? {
        let mut name: Vec<u16> = path.encode_wide().collect();
        name.push(0);
        let handle = unsafe {
            CreateFileW(name.as_ptr(), GENERIC_READ_WRITE, FILE_SHARE_RW, ptr::null_mut(), OPEN_EXISTING, 0, ptr::null_mut())
        };
        if handle == INVALID {
            continue;
        }
        let mut attrs = HiddAttributes {
            size: size_of::<HiddAttributes>() as u32,
            ..Default::default()
        };
        if unsafe { HidD_GetAttributes(handle, &mut attrs) } == 0 || !VIDS.contains(&attrs.vendor_id) {
            unsafe { CloseHandle(handle) };
            continue;
        }
        let mut prepared: Handle = ptr::null_mut();
        if unsafe { HidD_GetPreparsedData(handle, &mut prepared) } == 0 {
            unsafe { CloseHandle(handle) };
            continue;
        }
        let mut caps = MaybeUninit::<HidpCaps>::uninit();
        let status = unsafe { HidP_GetCaps(prepared, caps.as_mut_ptr()) };
        if status != HIDP_STATUS_SUCCESS {
            unsafe { HidD_FreePreparsedData(prepared) };
            unsafe { CloseHandle(handle) };
            continue;
        }
        let caps = unsafe { caps.assume_init() };
        unsafe { HidD_FreePreparsedData(prepared) };
        if caps.usage_page != USAGE_PAGE_VENDOR || u32::from(caps.feature_len) < SHORT_LEN {
            unsafe { CloseHandle(handle) };
            continue;
        }
        found.push(Device { handle, vid: attrs.vendor_id, pid: attrs.product_id });
    }
    Ok(found)
}

#[derive(Debug)]
struct Identity {
    vid: u16,
    pid: u16,
    firmware: u32,
    connect_mode: u8,
    connected: bool,
    battery: u8,
    charging: u8,
}

fn pace(last: &mut Option<Instant>) {
    if let Some(t) = *last {
        let since = t.elapsed();
        if since < Duration::from_millis(25) {
            sleep(Duration::from_millis(25) - since);
        }
    }
    *last = Some(Instant::now());
}

fn read_identity(dev: &Device, last: &mut Option<Instant>) -> io::Result<Identity> {
    for attempt in 0..6 {
        pace(last);
        let mut request = vec![0xFFu8; SHORT_LEN as usize];
        request[0] = REPORT_SHORT;
        request[1] = 0x06 ^ 0xFF;
        if unsafe { HidD_SetFeature(dev.handle, request.as_mut_ptr(), SHORT_LEN) } == 0 {
            return Err(io::Error::new(io::ErrorKind::Other, format!("HidD_SetFeature: {}", last_error())));
        }
        sleep(Duration::from_millis(20));

        let mut reply = vec![0u8; SHORT_LEN as usize];
        let mut got = false;
        for _ in 0..40 {
            pace(last);
            reply.fill(0);
            reply[0] = REPORT_SHORT;
            if unsafe { HidD_GetFeature(dev.handle, reply.as_mut_ptr(), SHORT_LEN) } != 0 {
                got = true;
                break;
            }
            sleep(Duration::from_millis(10));
        }
        if !got {
            return Err(io::Error::new(io::ErrorKind::Other, format!("HidD_GetFeature: {}", last_error())));
        }
        if reply[0] != REPORT_SHORT || (reply[1] ^ 0xFF) != 0x06 {
            sleep(Duration::from_millis(30 * (attempt + 1)));
            continue;
        }
        let body: Vec<u8> = reply[2..].iter().map(|b| b ^ 0xFF).collect();
        if body.iter().all(|b| *b == 0) {
            sleep(Duration::from_millis(30 * (attempt + 1)));
            continue;
        }
        let vid = u16::from_le_bytes([body[0], body[1]]);
        if vid == 0 {
            sleep(Duration::from_millis(120));
            continue;
        }
        let flags = body[8];
        return Ok(Identity {
            vid,
            pid: u16::from_le_bytes([body[2], body[3]]),
            firmware: u32::from_le_bytes([body[4], body[5], body[6], body[7]]),
            connect_mode: flags & 0b111,
            connected: flags & 0b1000 != 0,
            battery: body[9],
            charging: body[10],
        });
    }
    Err(io::Error::new(io::ErrorKind::InvalidData, "no valid identity reply from mouse"))
}

pub(crate) struct Reading {
    pub(crate) long: String,
    pub(crate) short: String,
    pub(crate) battery: u8,
    pub(crate) charging: bool,
}

pub(crate) fn probe() -> Option<Reading> {
    let mut last = None;
    let devices = open_candidates().ok()?;
    for dev in devices {
        if let Ok(id) = read_identity(&dev, &mut last) {
            if id.connect_mode == 1 && !id.connected {
                continue;
            }
            let link = match id.connect_mode {
                1 => "2.4G",
                2 => "USB",
                3 => "BT",
                _ => "other",
            };
            let charging = id.charging != 0;
            let charge = if charging { " (charging)" } else { "" };
            let long = format!(
                "battery: {}%{}  link: {}  model: {:04x}:{:04x}  fw: {}",
                id.battery, charge, link, id.vid, id.pid, id.firmware
            );
            let short = format!("MCHOSE {}%{} {}", id.battery, charge, link);
            return Some(Reading { long, short, battery: id.battery, charging });
        }
    }
    None
}
