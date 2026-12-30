//! HKCU Run-key autostart registration (`--install` / `--uninstall`).

use std::io;

use crate::ffi::*;

pub(crate) fn set_autostart(install: bool) -> io::Result<()> {
    // Grow-until-it-fits, so a long path is never truncated into a bogus command (CWE-170).
    let exe = module_file_name()?;
    // Build the command in UTF-16 directly: the path is written back exactly as Windows
    // reported it, without a lossy UTF-8 round trip.
    let mut command: Vec<u16> = Vec::with_capacity(exe.len() + 10);
    command.push(b'"' as u16);
    command.extend_from_slice(&exe);
    command.extend("\" --tray".encode_utf16());
    command.push(0);
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = wide("MCHOSE Battery");
    let mut key: Handle = std::ptr::null_mut();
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
