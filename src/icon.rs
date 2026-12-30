//! Tray icon rendering.
//!
//! The percentage is drawn in bold Segoe UI fitted to the icon's width, white-on-black so
//! that its luminance becomes per-pixel alpha (GDI text has no alpha channel of its own),
//! with a thin level bar underneath. Colours come from the Blood palette and follow the
//! taskbar's light/dark theme and the battery state: blood red normally, brighter alarm red
//! at or below [`LOW_BATTERY_PERCENT`], success green while charging, bone at 100% on
//! power, muted grey when there is no reading.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use crate::ffi::*;

pub(crate) const LOW_BATTERY_PERCENT: u8 = 15;

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

fn split(color: u32) -> (u8, u8, u8) {
    (color as u8, (color >> 8) as u8, (color >> 16) as u8)
}

// Blood palette (pi-theme-blood): dark / light variants.
fn normal_color(light: bool) -> u32 {
    if light { rgb(0xc0, 0x15, 0x30) } else { rgb(0xe6, 0x2a, 0x45) }
}

fn charging_color(light: bool) -> u32 {
    if light { rgb(0x4a, 0x6b, 0x36) } else { rgb(0x8f, 0xae, 0x7c) }
}

fn full_color(light: bool) -> u32 {
    if light { rgb(0x75, 0x56, 0x00) } else { rgb(0xd1, 0xbc, 0x8c) }
}

fn low_color(light: bool) -> u32 {
    if light { rgb(0xa8, 0x12, 0x2a) } else { rgb(0xff, 0x6a, 0x7f) }
}

fn unknown_color(light: bool) -> u32 {
    if light { rgb(0x57, 0x4f, 0x47) } else { rgb(0xa2, 0xa2, 0xa2) }
}

fn level_color(percent: Option<u8>, charging: bool, light: bool) -> u32 {
    match percent {
        None => unknown_color(light),
        Some(p) if charging => {
            if p >= 100 {
                full_color(light)
            } else {
                charging_color(light)
            }
        }
        Some(p) if p <= LOW_BATTERY_PERCENT => low_color(light),
        Some(_) => normal_color(light),
    }
}

/// Windows "apps / taskbar use light theme" setting for the taskbar.
pub(crate) fn taskbar_is_light() -> bool {
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value = wide("SystemUsesLightTheme");
    let mut enabled: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            &mut enabled as *mut u32 as *mut c_void,
            &mut size,
        )
    };
    rc == 0 && enabled != 0
}

/// Small-icon edge in physical pixels for the system DPI (16 at 100%, 24 at 150%, ...).
fn icon_size() -> i32 {
    unsafe {
        let dpi = GetDpiForSystem();
        let size = if dpi != 0 { GetSystemMetricsForDpi(SM_CXSMICON, dpi) } else { 0 };
        if size > 0 {
            return size;
        }
        let size = GetSystemMetrics(SM_CXSMICON);
        if size > 0 { size } else { 16 }
    }
}

fn premul(r: u8, g: u8, b: u8, a: u8) -> u32 {
    let m = |c: u8| (c as u32 * a as u32 / 255) & 0xFF;
    (a as u32) << 24 | m(r) << 16 | m(g) << 8 | m(b)
}

/// Turns the white-on-black GDI text pixels into premultiplied ARGB in `color`, then draws
/// the level bar at the bottom (faint track plus filled part) when `percent` is known.
fn finish_pixels(px: &mut [u32], size: i32, color: u32, percent: Option<u8>, light: bool) {
    let (r, g, b) = split(color);
    for p in px.iter_mut() {
        // GDI writes white text on black; the channel average is the coverage.
        let a = ((*p & 0xFF) + ((*p >> 8) & 0xFF) + ((*p >> 16) & 0xFF)) / 3;
        *p = premul(r, g, b, a as u8);
    }
    if let Some(p) = percent {
        let bar_h = (size / 8).max(2);
        let (tr, tg, tb, ta) = if light { (0u8, 0u8, 0u8, 70u8) } else { (255, 255, 255, 70) };
        let level = i32::from(p.min(100));
        let fill_w = ((size - 2) * level + 50) / 100;
        for y in size - bar_h..size {
            for x in 1..size - 1 {
                let idx = (y * size + x) as usize;
                px[idx] = if level > 0 && x - 1 < fill_w.max(1) {
                    premul(r, g, b, 255)
                } else {
                    premul(tr, tg, tb, ta)
                };
            }
        }
    }
}

/// Renders the tray icon: `label` (the percentage, or `?`) in `color`, with a level bar at the
/// bottom when `percent` is known.
pub(crate) fn make_icon(label: &str, percent: Option<u8>, charging: bool, light: bool) -> Handle {
    unsafe {
        let size = icon_size();
        let dc = CreateCompatibleDC(ptr::null_mut());
        if dc.is_null() {
            return ptr::null_mut();
        }
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: size,
                height: -size, // top-down rows
                planes: 1,
                bit_count: 32,
                compression: BI_RGB,
                ..Default::default()
            },
            colors: [0],
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            DeleteDC(dc);
            return ptr::null_mut();
        }
        let old = SelectObject(dc, bitmap);
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        px.fill(0);

        // Leave room for the level bar at the bottom.
        let bar_h = (size / 8).max(2);
        let text_h = size - bar_h - 1;
        let face = wide("Segoe UI");
        let wide_label = wide(label);
        let label_len = (wide_label.len() - 1) as i32;
        let mut height = text_h + size / 6;
        let mut font = CreateFontW(-height, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, face.as_ptr());
        let mut prev = SelectObject(dc, font);
        while height > 6 {
            let mut extent = Size { cx: 0, cy: 0 };
            GetTextExtentPoint32W(dc, wide_label.as_ptr(), label_len, &mut extent);
            if extent.cx <= size {
                break;
            }
            SelectObject(dc, prev);
            DeleteObject(font);
            height -= 1;
            font = CreateFontW(-height, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, face.as_ptr());
            prev = SelectObject(dc, font);
        }
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, rgb(255, 255, 255));
        let mut rc = Rect { left: -2, top: -1, right: size + 2, bottom: text_h };
        DrawTextW(dc, wide_label.as_ptr(), label_len, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, prev);
        DeleteObject(font);

        finish_pixels(px, size, level_color(percent, charging, light), percent, light);

        SelectObject(dc, old);
        DeleteDC(dc);

        let mask = CreateBitmap(size, size, 1, 1, ptr::null());
        let icon_info = IconInfo { icon: 1, x_hotspot: 0, y_hotspot: 0, mask, color: bitmap };
        let icon = CreateIconIndirect(&icon_info);
        DeleteObject(bitmap);
        DeleteObject(mask);
        icon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_color_follows_state_and_theme() {
        assert_eq!(level_color(None, false, false), unknown_color(false));
        assert_eq!(level_color(None, false, true), unknown_color(true));
        assert_eq!(level_color(Some(15), false, false), low_color(false));
        assert_eq!(level_color(Some(16), false, false), rgb(0xe6, 0x2a, 0x45));
        assert_eq!(level_color(Some(16), false, true), rgb(0xc0, 0x15, 0x30));
        assert_eq!(level_color(Some(50), true, false), charging_color(false));
        assert_eq!(level_color(Some(100), true, false), full_color(false));
        assert_eq!(level_color(Some(100), true, true), full_color(true));
    }

    #[test]
    fn white_text_pixels_become_premultiplied_color() {
        let mut px = vec![0u32; 16];
        px[0] = 0x00FF_FFFF; // GDI white text pixel on black, BGR order
        px[1] = 0x0080_8080; // half coverage
        finish_pixels(&mut px, 4, rgb(255, 0, 0), None, false);
        assert_eq!(px[0], premul(255, 0, 0, 255));
        assert_eq!(px[1], premul(255, 0, 0, 128));
        assert_eq!(px[2], 0);
    }

    #[test]
    fn level_bar_fills_proportionally() {
        let mut px = vec![0u32; 16 * 16];
        finish_pixels(&mut px, 16, rgb(10, 20, 30), Some(50), false);
        let fill = premul(10, 20, 30, 255);
        let track = premul(255, 255, 255, 70);
        let row = 15 * 16;
        assert_eq!(px[row], 0);
        assert_eq!(px[row + 1], fill);
        assert_eq!(px[row + 7], fill);
        assert_eq!(px[row + 8], track);
        assert_eq!(px[row + 14], track);
        assert_eq!(px[row + 15], 0);
        // The row above the bar is untouched.
        assert_eq!(px[13 * 16 + 8], 0);
    }

    #[test]
    fn zero_percent_has_no_fill() {
        let mut px = vec![0u32; 16 * 16];
        finish_pixels(&mut px, 16, rgb(255, 0, 0), Some(0), true);
        let track = premul(0, 0, 0, 70);
        for x in 1..15 {
            assert_eq!(px[15 * 16 + x], track);
        }
    }

    #[test]
    fn unknown_level_has_no_bar() {
        let mut px = vec![0u32; 16 * 16];
        finish_pixels(&mut px, 16, rgb(255, 255, 255), None, false);
        assert!(px.iter().all(|&p| p == 0));
    }
}
