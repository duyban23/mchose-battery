//! HKCU Run-key autostart registration (`--install` / `--uninstall`).

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::ptr;

use crate::ffi::*;

pub(crate) fn set_autostart(install: bool) -> io::Result<()> {
    let mut path = vec![0u16; 512];
    let len = unsafe { GetModuleFileNameW(ptr::null_mut(), path.as_mut_ptr(), path.len() as u32) } as usize;
    if len == 0 {
        return Err(last_error());
    }
    path.truncate(len);
    let exe = OsString::from_wide(&path).to_string_lossy().into_owned();
    let command = wide(&format!("\"{}\" --tray", exe));
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = wide("MCHOSE Battery");
    let mut key: Handle = ptr::null_mut();
    let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut key) };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(rc as i32));
    }
    let rc = if install {
        unsafe { RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, command.as_ptr() as *const u8, (command.len() * 2) as u32) }
    } else {
        unsafe { RegDeleteValueW(key, name.as_ptr()) }
    };
    unsafe { RegCloseKey(key) };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(rc as i32));
    }
    Ok(())
}
