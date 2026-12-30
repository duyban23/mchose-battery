//! System-tray icon, tooltip, and message loop.

use std::ffi::c_void;
use std::io;
use std::mem::{size_of, zeroed};
use std::ptr;

use crate::ffi::*;
use crate::hid::probe;

static mut TRAY: Option<NotifyIconDataW> = None;
static mut TRAY_ICON: Handle = ptr::null_mut();

// Draw the percentage into a 32x32 icon so it is readable without hovering.
unsafe fn make_icon(percent: Option<u8>) -> Handle {
    let screen = GetDC(ptr::null_mut());
    let dc = CreateCompatibleDC(screen);
    let color = CreateCompatibleBitmap(screen, 32, 32);
    let old_bitmap = SelectObject(dc, color);
    let rect = Rect { left: 0, top: 0, right: 32, bottom: 32 };
    let brush = CreateSolidBrush(0x0050A010); // strong green, high contrast
    FillRect(dc, &rect, brush);
    // CLEARTYPE_QUALITY = 5, bold; short labels stay readable at tray size.
    let font = CreateFontW(22, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 5, 0, ptr::null());
    let old_font = SelectObject(dc, font);
    SetTextColor(dc, 0x00FFFFFF);
    SetBkMode(dc, 1); // TRANSPARENT
    let label = match percent {
        Some(p) => p.to_string(),
        None => "?".to_string(),
    };
    let text = wide(&label);
    let mut extent = Size { cx: 0, cy: 0 };
    GetTextExtentPoint32W(dc, text.as_ptr(), (text.len() - 1) as i32, &mut extent);
    let x = (32 - extent.cx) / 2;
    let y = (32 - extent.cy) / 2;
    TextOutW(dc, x, y, text.as_ptr(), (text.len() - 1) as i32);
    let mut mask_bits = [0u8; 128]; // 32x32, 1 bpp, all opaque
    let mask = CreateBitmap(32, 32, 1, 1, mask_bits.as_ptr() as *const c_void);
    let info = IconInfo { icon: 1, x_hotspot: 0, y_hotspot: 0, mask, color };
    let icon = CreateIconIndirect(&info);
    SelectObject(dc, old_font);
    SelectObject(dc, old_bitmap);
    DeleteObject(font);
    DeleteObject(brush);
    DeleteObject(mask);
    DeleteObject(color);
    DeleteDC(dc);
    ReleaseDC(ptr::null_mut(), screen);
    icon
}

fn set_status(text: &str, percent: Option<u8>) {
    unsafe {
        if let Some(ref mut nid) = TRAY {
            let icon = make_icon(percent);
            if icon != ptr::null_mut() {
                nid.icon = icon;
                if TRAY_ICON != ptr::null_mut() {
                    DestroyIcon(TRAY_ICON);
                }
                TRAY_ICON = icon;
            }
            nid.flags = NIF_ICON | NIF_TIP;
            nid.tip.fill(0);
            let chars: Vec<u16> = text.encode_utf16().take(127).collect();
            nid.tip[..chars.len()].copy_from_slice(&chars);
            Shell_NotifyIconW(NIM_MODIFY, nid);
        }
    }
}

fn refresh() {
    match probe() {
        Some((_, short, battery)) => set_status(&short, Some(battery)),
        None => set_status("MCHOSE: no mouse", None),
    }
}

extern "system" fn wnd_proc(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe {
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

pub(crate) fn run_tray() {
    unsafe {
        // One tray instance per session: a second launch must not add a duplicate icon.
        let mutex_name = wide("Local\\MCHOSE_Battery_SingleInstance");
        let mutex = CreateMutexW(ptr::null_mut(), 1, mutex_name.as_ptr());
        if mutex == ptr::null_mut() {
            return;
        }
        if io::Error::last_os_error().raw_os_error() == Some(ERROR_ALREADY_EXISTS) {
            CloseHandle(mutex);
            return;
        }
        // Keep the mutex handle for the lifetime of this process.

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
        let (initial, percent) = match probe() {
            Some((_, short, battery)) => (short, Some(battery)),
            None => ("MCHOSE: no mouse".to_string(), None),
        };
        let icon = make_icon(percent);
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
