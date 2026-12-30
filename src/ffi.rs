//! Win32/HID FFI declarations and shared helpers. No external crates.

use std::ffi::c_void;
use std::io;
use std::ptr;

pub(crate) type Handle = *mut c_void;
// Win32 BOOLEAN is 8-bit; only the low byte is defined by the HID ABI.
pub(crate) type Boolean = u8;
pub(crate) const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;
pub(crate) const INVALID: Handle = usize::MAX as Handle;
pub(crate) const HKEY_CURRENT_USER: Handle = 0x8000_0001_usize as Handle;

pub(crate) const GENERIC_READ_WRITE: u32 = 0x8000_0000 | 0x4000_0000;
pub(crate) const FILE_SHARE_RW: u32 = 1 | 2;
pub(crate) const OPEN_EXISTING: u32 = 3;
pub(crate) const DIGCF_PRESENT: u32 = 2;
pub(crate) const DIGCF_DEVICEINTERFACE: u32 = 0x10;
pub(crate) const VIDS: [u16; 2] = [0x5253, 0x3837];
pub(crate) const USAGE_PAGE_VENDOR: u16 = 0xFF01;
pub(crate) const REPORT_SHORT: u8 = 0x11;
pub(crate) const SHORT_LEN: u32 = 21;

pub(crate) const WM_TIMER: u32 = 0x0113;
pub(crate) const WM_COMMAND: u32 = 0x0111;
pub(crate) const WM_DESTROY: u32 = 0x0002;
pub(crate) const WM_APP_TRAY: u32 = 0x8000 + 1;
pub(crate) const WM_RBUTTONUP: u32 = 0x0205;
pub(crate) const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub(crate) const NIM_ADD: u32 = 0;
pub(crate) const NIM_MODIFY: u32 = 1;
pub(crate) const NIM_DELETE: u32 = 2;
pub(crate) const NIF_MESSAGE: u32 = 1;
pub(crate) const NIF_ICON: u32 = 2;
pub(crate) const NIF_TIP: u32 = 4;
pub(crate) const TIMER_ID: usize = 1;
pub(crate) const MENU_REFRESH: usize = 1;
pub(crate) const MENU_EXIT: usize = 2;
pub(crate) const MF_STRING: u32 = 0;
pub(crate) const TPM_RIGHTBUTTON: u32 = 2;
pub(crate) const KEY_SET_VALUE: u32 = 0x0002;
pub(crate) const REG_SZ: u32 = 1;
pub(crate) const ERROR_ALREADY_EXISTS: i32 = 183;
pub(crate) const RRF_RT_REG_DWORD: u32 = 0x10;
pub(crate) const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
pub(crate) const SM_CXSMICON: i32 = 49;
pub(crate) const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: Handle = (-4isize) as Handle;
pub(crate) const MAX_MODULE_PATH: usize = 32768;

pub(crate) const BI_RGB: u32 = 0;
pub(crate) const DIB_RGB_COLORS: u32 = 0;
pub(crate) const TRANSPARENT: i32 = 1;
pub(crate) const DEFAULT_CHARSET: u32 = 1;
pub(crate) const CLEARTYPE_QUALITY: u32 = 5;
pub(crate) const DT_CENTER: u32 = 0x0001;
pub(crate) const DT_VCENTER: u32 = 0x0004;
pub(crate) const DT_SINGLELINE: u32 = 0x0020;
pub(crate) const DT_NOPREFIX: u32 = 0x0800;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Guid {
    pub(crate) data1: u32,
    pub(crate) data2: u16,
    pub(crate) data3: u16,
    pub(crate) data4: [u8; 8],
}

#[repr(C)]
pub(crate) struct SpDeviceInterfaceData {
    pub(crate) cb_size: u32,
    pub(crate) guid: Guid,
    pub(crate) flags: u32,
    pub(crate) reserved: usize,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct HiddAttributes {
    pub(crate) size: u32,
    pub(crate) vendor_id: u16,
    pub(crate) product_id: u16,
    pub(crate) version_number: u16,
}

#[repr(C)]
pub(crate) struct HidpCaps {
    pub(crate) usage: u16,
    pub(crate) usage_page: u16,
    pub(crate) input_len: u16,
    pub(crate) output_len: u16,
    pub(crate) feature_len: u16,
    pub(crate) reserved: [u16; 17],
    pub(crate) counts: [u16; 10],
}

#[repr(C)]
pub(crate) struct Point {
    pub(crate) x: i32,
    pub(crate) y: i32,
}

#[repr(C)]
pub(crate) struct Rect {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

#[repr(C)]
pub(crate) struct Size {
    pub(crate) cx: i32,
    pub(crate) cy: i32,
}

#[repr(C)]
pub(crate) struct IconInfo {
    pub(crate) icon: i32,
    pub(crate) x_hotspot: u32,
    pub(crate) y_hotspot: u32,
    pub(crate) mask: Handle,
    pub(crate) color: Handle,
}

#[repr(C)]
pub(crate) struct Msg {
    pub(crate) hwnd: Handle,
    pub(crate) message: u32,
    pub(crate) wparam: usize,
    pub(crate) lparam: isize,
    pub(crate) time: u32,
    pub(crate) pt: Point,
    pub(crate) private: u32,
}

#[repr(C)]
pub(crate) struct WndClassW {
    pub(crate) style: u32,
    pub(crate) wnd_proc: Option<extern "system" fn(Handle, u32, usize, isize) -> isize>,
    pub(crate) cls_extra: i32,
    pub(crate) wnd_extra: i32,
    pub(crate) instance: Handle,
    pub(crate) icon: Handle,
    pub(crate) cursor: Handle,
    pub(crate) background: Handle,
    pub(crate) menu_name: *const u16,
    pub(crate) class_name: *const u16,
}

#[repr(C)]
pub(crate) struct NotifyIconDataW {
    pub(crate) cb_size: u32,
    pub(crate) hwnd: Handle,
    pub(crate) uid: u32,
    pub(crate) flags: u32,
    pub(crate) callback_message: u32,
    pub(crate) icon: Handle,
    pub(crate) tip: [u16; 128],
    pub(crate) state: u32,
    pub(crate) state_mask: u32,
    pub(crate) info: [u16; 256],
    pub(crate) timeout_or_version: u32,
    pub(crate) info_title: [u16; 64],
    pub(crate) info_flags: u32,
    pub(crate) guid_item: Guid,
    pub(crate) balloon_icon: Handle,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct BitmapInfoHeader {
    pub(crate) size: u32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) planes: u16,
    pub(crate) bit_count: u16,
    pub(crate) compression: u32,
    pub(crate) size_image: u32,
    pub(crate) x_pels_per_meter: i32,
    pub(crate) y_pels_per_meter: i32,
    pub(crate) clr_used: u32,
    pub(crate) clr_important: u32,
}

#[repr(C)]
pub(crate) struct BitmapInfo {
    pub(crate) header: BitmapInfoHeader,
    pub(crate) colors: [u32; 1],
}

#[link(name = "hid")]
extern "system" {
    pub(crate) fn HidD_GetHidGuid(guid: *mut Guid);
    pub(crate) fn HidD_GetAttributes(handle: Handle, attributes: *mut HiddAttributes) -> Boolean;
    pub(crate) fn HidD_GetPreparsedData(handle: Handle, preparsed: *mut Handle) -> Boolean;
    pub(crate) fn HidD_FreePreparsedData(preparsed: Handle) -> Boolean;
    pub(crate) fn HidD_SetFeature(handle: Handle, buffer: *mut u8, length: u32) -> Boolean;
    pub(crate) fn HidD_GetFeature(handle: Handle, buffer: *mut u8, length: u32) -> Boolean;
    pub(crate) fn HidP_GetCaps(preparsed: Handle, caps: *mut HidpCaps) -> i32;
}

#[link(name = "setupapi")]
extern "system" {
    pub(crate) fn SetupDiGetClassDevsW(guid: *const Guid, enumerator: *const u16, parent: Handle, flags: u32) -> Handle;
    pub(crate) fn SetupDiEnumDeviceInterfaces(set: Handle, info: *mut c_void, guid: *const Guid, index: u32, data: *mut SpDeviceInterfaceData) -> i32;
    pub(crate) fn SetupDiGetDeviceInterfaceDetailW(set: Handle, data: *const SpDeviceInterfaceData, detail: *mut u8, size: u32, required: *mut u32, info: *mut c_void) -> i32;
    pub(crate) fn SetupDiDestroyDeviceInfoList(set: Handle) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    pub(crate) fn CreateFileW(name: *const u16, access: u32, share: u32, security: *mut c_void, creation: u32, flags: u32, template: Handle) -> Handle;
    pub(crate) fn CloseHandle(handle: Handle) -> i32;
    pub(crate) fn GetModuleFileNameW(module: Handle, path: *mut u16, size: u32) -> u32;
    pub(crate) fn GetModuleHandleW(name: *const u16) -> Handle;
    pub(crate) fn CreateMutexW(security: *mut c_void, initial_owner: i32, name: *const u16) -> Handle;
    pub(crate) fn GetCurrentProcess() -> Handle;
    pub(crate) fn GetCurrentProcessId() -> u32;
    pub(crate) fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    pub(crate) fn QueryFullProcessImageNameW(process: Handle, flags: u32, name: *mut u16, size: *mut u32) -> i32;
}

#[link(name = "user32")]
extern "system" {
    pub(crate) fn RegisterClassW(class: *const WndClassW) -> u16;
    pub(crate) fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, instance: Handle, param: *mut c_void) -> Handle;
    pub(crate) fn DefWindowProcW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
    pub(crate) fn DestroyWindow(hwnd: Handle) -> i32;
    pub(crate) fn GetMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32) -> i32;
    pub(crate) fn TranslateMessage(msg: *const Msg) -> i32;
    pub(crate) fn DispatchMessageW(msg: *const Msg) -> isize;
    pub(crate) fn PostQuitMessage(code: i32);
    pub(crate) fn SetTimer(hwnd: Handle, id: usize, elapse: u32, proc: Option<extern "system" fn(Handle, u32, usize, u32)>) -> usize;
    pub(crate) fn KillTimer(hwnd: Handle, id: usize) -> i32;
    pub(crate) fn CreateIconIndirect(info: *const IconInfo) -> Handle;
    pub(crate) fn DestroyIcon(icon: Handle) -> i32;
    pub(crate) fn CreatePopupMenu() -> Handle;
    pub(crate) fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    pub(crate) fn GetCursorPos(point: *mut Point) -> i32;
    pub(crate) fn SetForegroundWindow(hwnd: Handle) -> i32;
    pub(crate) fn TrackPopupMenu(menu: Handle, flags: u32, x: i32, y: i32, reserved: i32, hwnd: Handle, rect: *const c_void) -> i32;
    pub(crate) fn DestroyMenu(menu: Handle) -> i32;
    pub(crate) fn FindWindowW(class: *const u16, window: *const u16) -> Handle;
    pub(crate) fn RegisterWindowMessageW(name: *const u16) -> u32;
    pub(crate) fn GetWindowThreadProcessId(hwnd: Handle, pid: *mut u32) -> u32;
    pub(crate) fn GetSystemMetrics(index: i32) -> i32;
    pub(crate) fn GetSystemMetricsForDpi(index: i32, dpi: u32) -> i32;
    pub(crate) fn GetDpiForSystem() -> u32;
    pub(crate) fn SetProcessDpiAwarenessContext(context: Handle) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    pub(crate) fn CreateCompatibleDC(dc: Handle) -> Handle;
    pub(crate) fn CreateBitmap(width: i32, height: i32, planes: u32, bits_per_pixel: u32, bits: *const c_void) -> Handle;
    pub(crate) fn CreateDIBSection(dc: Handle, info: *const BitmapInfo, usage: u32, bits: *mut *mut c_void, section: Handle, offset: u32) -> Handle;
    pub(crate) fn SelectObject(dc: Handle, object: Handle) -> Handle;
    pub(crate) fn DeleteObject(object: Handle) -> i32;
    pub(crate) fn DeleteDC(dc: Handle) -> i32;
    pub(crate) fn SetTextColor(dc: Handle, color: u32) -> u32;
    pub(crate) fn SetBkMode(dc: Handle, mode: i32) -> i32;
    pub(crate) fn GetTextExtentPoint32W(dc: Handle, text: *const u16, len: i32, size: *mut Size) -> i32;
    pub(crate) fn DrawTextW(dc: Handle, text: *const u16, len: i32, rect: *mut Rect, format: u32) -> i32;
    pub(crate) fn CreateFontW(
        height: i32, width: i32, escapement: i32, orientation: i32, weight: i32,
        italic: u32, underline: u32, strikeout: u32, charset: u32, out_precision: u32,
        clip_precision: u32, quality: u32, pitch: u32, face: *const u16,
    ) -> Handle;
}

#[link(name = "shell32")]
extern "system" {
    pub(crate) fn Shell_NotifyIconW(message: u32, data: *const NotifyIconDataW) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    pub(crate) fn RegOpenKeyExW(key: Handle, sub: *const u16, options: u32, access: u32, result: *mut Handle) -> i32;
    pub(crate) fn RegSetValueExW(key: Handle, name: *const u16, reserved: u32, kind: u32, data: *const u8, size: u32) -> i32;
    pub(crate) fn RegDeleteValueW(key: Handle, name: *const u16) -> i32;
    pub(crate) fn RegCloseKey(key: Handle) -> i32;
    pub(crate) fn RegGetValueW(key: Handle, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    // These return Win32 BOOL (i32), not the 8-bit BOOLEAN used by hid.dll.
    pub(crate) fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
    pub(crate) fn GetTokenInformation(token: Handle, class: u32, buffer: *mut c_void, size: u32, needed: *mut u32) -> i32;
}

pub(crate) fn last_error() -> io::Error {
    io::Error::last_os_error()
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Full path of this executable as UTF-16 without the trailing NUL. The buffer grows until
/// `GetModuleFileNameW` reports a length below it; Windows returns the buffer size when the
/// path does not fit, so a truncated path is never accepted (CWE-170).
pub(crate) fn module_file_name() -> io::Result<Vec<u16>> {
    let mut buf = vec![0u16; 260];
    loop {
        let len = unsafe { GetModuleFileNameW(ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if len == 0 {
            return Err(last_error());
        }
        if len < buf.len() {
            buf.truncate(len);
            return Ok(buf);
        }
        if buf.len() >= MAX_MODULE_PATH {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "module path too long"));
        }
        let next = (buf.len() * 2).min(MAX_MODULE_PATH);
        buf.resize(next, 0);
    }
}
