//! System-tray icon, tooltip, and message loop.

use std::ffi::c_void;
use std::io;
use std::mem::{size_of, zeroed};
use std::ptr;

use crate::ffi::*;
use crate::hid::probe;
use crate::icon::{make_icon, taskbar_is_light};

static mut TRAY: Option<NotifyIconDataW> = None;
static mut TRAY_ICON: Handle = ptr::null_mut();
static mut TASKBAR_CREATED: u32 = 0;

fn set_status(text: &str, percent: Option<u8>, charging: bool, light: bool) {
    unsafe {
        let Some(nid) = TRAY.as_mut() else { return };
        let label = match percent {
            Some(p) => p.to_string(),
            None => "?".to_string(),
        };
        let icon = make_icon(&label, percent, charging, light);
        if !icon.is_null() {
            if !TRAY_ICON.is_null() {
                DestroyIcon(TRAY_ICON);
            }
            TRAY_ICON = icon;
            nid.icon = icon;
        }
        nid.flags = NIF_ICON | NIF_TIP;
        nid.tip.fill(0);
        let chars: Vec<u16> = text.encode_utf16().take(127).collect();
        nid.tip[..chars.len()].copy_from_slice(&chars);
        Shell_NotifyIconW(NIM_MODIFY, nid);
    }
}

fn refresh() {
    let light = taskbar_is_light();
    match probe() {
        Some(r) => set_status(&r.short, Some(r.battery), r.charging, light),
        None => set_status("MCHOSE: no mouse", None, false, light),
    }
}

extern "system" fn wnd_proc(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe {
        if TASKBAR_CREATED != 0 && message == TASKBAR_CREATED {
            // Explorer restarted: its notification area forgets every icon, so add ours again.
            if let Some(nid) = TRAY.as_ref() {
                Shell_NotifyIconW(NIM_ADD, nid);
            }
            refresh();
            return 0;
        }
        match message {
            WM_TIMER if wparam == TIMER_ID => {
                refresh();
                0
            }
            WM_APP_TRAY => {
                match lparam as u32 {
                    WM_RBUTTONUP => {
                        let menu = CreatePopupMenu();
                        AppendMenuW(menu, MF_STRING, MENU_REFRESH, wide("Refresh").as_ptr());
                        AppendMenuW(menu, MF_STRING, MENU_EXIT, wide("Exit").as_ptr());
                        let mut pos = zeroed::<Point>();
                        GetCursorPos(&mut pos);
                        SetForegroundWindow(hwnd);
                        TrackPopupMenu(menu, TPM_RIGHTBUTTON, pos.x, pos.y, 0, hwnd, ptr::null());
                        DestroyMenu(menu);
                    }
                    WM_LBUTTONDBLCLK => refresh(),
                    _ => {}
                }
                0
            }
            WM_COMMAND => {
                match wparam & 0xFFFF {
                    MENU_REFRESH => refresh(),
                    MENU_EXIT => PostQuitMessage(0),
                    _ => {}
                }
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

#[repr(C)]
struct SidAndAttributes {
    sid: *mut c_void,
    attributes: u32,
}

#[repr(C)]
struct TokenUser {
    user: SidAndAttributes,
}

const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_USER_CLASS: u32 = 1;

/// Formats the SID that points into the token buffer as `S-1-5-21-...`. The bytes are read
/// from `buf` by offset, so no pointer handed out by the OS is dereferenced.
fn sid_to_string(buf: &[u64], sid: *const c_void) -> Option<String> {
    let start = (sid as usize).checked_sub(buf.as_ptr() as usize)?;
    let bytes: Vec<u8> = buf.iter().flat_map(|w| w.to_le_bytes()).collect();
    let s = bytes.get(start..)?;
    if s.len() < 8 {
        return None;
    }
    let revision = s[0];
    let sub_count = usize::from(s[1]);
    if s.len() < 8 + sub_count * 4 {
        return None;
    }
    let mut authority: u64 = 0;
    for &b in &s[2..8] {
        authority = (authority << 8) | u64::from(b);
    }
    let mut out = format!("S-{}-{}", revision, authority);
    for i in 0..sub_count {
        let v = u32::from_le_bytes([s[8 + i * 4], s[9 + i * 4], s[10 + i * 4], s[11 + i * 4]]);
        out.push_str(&format!("-{}", v));
    }
    Some(out)
}

// Per-user mutex name (CWE-667): a fixed name in Local\ can be pre-created by any process
// in the session to block startup. Scoping the name to the current user's SID stops another
// user in the same session from squatting it; the tray-window check in run_tray covers the
// remaining same-user case.
fn single_instance_name() -> String {
    const FALLBACK: &str = "Local\\MCHOSE_Battery_SingleInstance";
    unsafe {
        let mut token: Handle = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return FALLBACK.to_string();
        }
        let mut needed: u32 = 0;
        GetTokenInformation(token, TOKEN_USER_CLASS, ptr::null_mut(), 0, &mut needed);
        // u64 words keep the TOKEN_USER buffer pointer-aligned.
        let mut buf = vec![0u64; needed as usize / 8 + 1];
        if needed == 0
            || GetTokenInformation(token, TOKEN_USER_CLASS, buf.as_mut_ptr() as *mut c_void, needed, &mut needed) == 0
        {
            CloseHandle(token);
            return FALLBACK.to_string();
        }
        let sid = (*(buf.as_ptr() as *const TokenUser)).user.sid;
        let name = match sid_to_string(&buf, sid) {
            Some(sid_text) => format!("Local\\MCHOSE_Battery_{}", sid_text),
            None => FALLBACK.to_string(),
        };
        CloseHandle(token);
        name
    }
}

fn wide_eq_ignore_case(a: &[u16], b: &[u16]) -> bool {
    let fold = |c: u16| if (b'A' as u16..=b'Z' as u16).contains(&c) { c + 32 } else { c };
    a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| fold(x) == fold(y))
}

/// A window of the tray class counts as a running tray only when it belongs to another
/// process started from this same executable: any other window with that class must not
/// stop us from starting (CWE-290).
fn is_own_tray_window(hwnd: Handle) -> bool {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == GetCurrentProcessId() {
            return false;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut other = vec![0u16; 1024];
        let mut len = other.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, other.as_mut_ptr(), &mut len) != 0;
        CloseHandle(process);
        if !ok {
            return false;
        }
        other.truncate(len as usize);
        module_file_name().is_ok_and(|own| wide_eq_ignore_case(&own, &other))
    }
}

pub(crate) fn run_tray() {
    unsafe {
        // One tray instance per session: a second launch must not add a duplicate icon.
        let mutex_name = wide(&single_instance_name());
        // Not owned: the mutex only marks that an instance (or a squatter) is there.
        let mutex = CreateMutexW(ptr::null_mut(), 0, mutex_name.as_ptr());
        if !mutex.is_null() && io::Error::last_os_error().raw_os_error() == Some(ERROR_ALREADY_EXISTS) {
            // An existing mutex alone does not prove a legitimate instance is running (it
            // may have been pre-created to block startup, CWE-667). Only defer to our own
            // tray window; anything else does not stop us from starting.
            let class_name = wide("MCHOSE_BATTERY_TRAY");
            let other = FindWindowW(class_name.as_ptr(), ptr::null());
            if !other.is_null() && is_own_tray_window(other) {
                CloseHandle(mutex);
                return;
            }
        }
        // A conflicting kernel object with the same name makes CreateMutexW fail (NULL);
        // the tray must still start, guarded by the tray-window check alone.
        // Otherwise the handle is kept for the lifetime of this process.

        TASKBAR_CREATED = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        let class_name = wide("MCHOSE_BATTERY_TRAY");
        let instance = GetModuleHandleW(ptr::null());
        let class = WndClassW {
            style: 0,
            wnd_proc: Some(wnd_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: ptr::null_mut(),
            cursor: ptr::null_mut(),
            background: ptr::null_mut(),
            menu_name: ptr::null(),
            class_name: class_name.as_ptr(),
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(0, class_name.as_ptr(), wide("").as_ptr(), 0, 0, 0, 0, 0, ptr::null_mut(), ptr::null_mut(), instance, ptr::null_mut());
        if hwnd == ptr::null_mut() {
            eprintln!("cannot create tray window");
            return;
        }
        let mut nid: NotifyIconDataW = zeroed();
        nid.cb_size = size_of::<NotifyIconDataW>() as u32;
        nid.hwnd = hwnd;
        nid.uid = 1;
        nid.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.callback_message = WM_APP_TRAY;
        let (initial, percent, charging) = match probe() {
            Some(r) => (r.short, Some(r.battery), r.charging),
            None => ("MCHOSE: no mouse".to_string(), None, false),
        };
        let label = match percent {
            Some(p) => p.to_string(),
            None => "?".to_string(),
        };
        let icon = make_icon(&label, percent, charging, taskbar_is_light());
        nid.icon = icon;
        TRAY_ICON = icon;
        let chars: Vec<u16> = initial.encode_utf16().take(127).collect();
        nid.tip[..chars.len()].copy_from_slice(&chars);
        TRAY = Some(nid);
        let added = Shell_NotifyIconW(NIM_ADD, TRAY.as_ref().unwrap());
        if std::env::var_os("MCHOSE_DEBUG").is_some() {
            eprintln!("NIM_ADD={} tip={:?}", added, initial);
        }
        SetTimer(hwnd, TIMER_ID, 5000, None);

        let mut msg = zeroed::<Msg>();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(ref mut nid) = TRAY {
            Shell_NotifyIconW(NIM_DELETE, nid);
        }
        if TRAY_ICON != ptr::null_mut() {
            DestroyIcon(TRAY_ICON);
        }
        KillTimer(hwnd, TIMER_ID);
        DestroyWindow(hwnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf_from_bytes(bytes: &[u8]) -> Vec<u64> {
        let mut padded = bytes.to_vec();
        while padded.len() % 8 != 0 {
            padded.push(0);
        }
        padded.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect()
    }

    #[test]
    fn sid_becomes_sddl_string_at_its_buffer_offset() {
        let mut bytes = vec![0u8; 8]; // preceding bytes, SID starts at offset 8
        bytes.extend_from_slice(&[
            1, 4, // revision 1, 4 sub-authorities
            0, 0, 0, 0, 0, 5, // identifier authority 5
            21, 0, 0, 0, 100, 0, 0, 0, 200, 0, 0, 0, 232, 3, 0, 0, // 21, 100, 200, 1000
        ]);
        let buf = buf_from_bytes(&bytes);
        let sid = (buf.as_ptr() as usize + 8) as *const c_void;
        assert_eq!(sid_to_string(&buf, sid).as_deref(), Some("S-1-5-21-100-200-1000"));
    }

    #[test]
    fn sid_outside_or_truncated_buffer_is_rejected() {
        let buf = buf_from_bytes(&[1, 4, 0, 0]);
        let outside = (buf.as_ptr() as usize + 4096) as *const c_void;
        assert_eq!(sid_to_string(&buf, outside), None);
        let inside = buf.as_ptr() as *const c_void;
        assert_eq!(sid_to_string(&buf, inside), None);
    }

    #[test]
    fn paths_compare_ignoring_ascii_case() {
        let a: Vec<u16> = "C:\\Apps\\MCHOSE.exe".encode_utf16().collect();
        let b: Vec<u16> = "c:\\apps\\mchose.EXE".encode_utf16().collect();
        let c: Vec<u16> = "c:\\apps\\other.exe".encode_utf16().collect();
        assert!(wide_eq_ignore_case(&a, &b));
        assert!(!wide_eq_ignore_case(&a, &c));
    }
}
