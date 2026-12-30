#![windows_subsystem = "windows"]

//! MCHOSE battery reader for Windows. No external crates: direct Win32 FFI.
//!
//! Modes:
//!   (none)      read battery once
//!   --watch     poll in console every 5 s
//!   --tray      system-tray icon, updates tooltip every 5 s
//!   --install   add --tray to HKCU Run (start at logon)
//!   --uninstall remove it

mod autostart;
mod ffi;
mod hid;
mod tray;

use std::thread::sleep;
use std::time::Duration;

use autostart::set_autostart;
use hid::probe;
use tray::run_tray;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--install") {
        match set_autostart(true) {
            Ok(()) => println!("autostart enabled"),
            Err(e) => eprintln!("autostart failed: {}", e),
        }
        return;
    }
    if args.iter().any(|a| a == "--uninstall") {
        match set_autostart(false) {
            Ok(()) => println!("autostart disabled"),
            Err(e) => eprintln!("autostart failed: {}", e),
        }
        return;
    }
    if args.iter().any(|a| a == "--tray") {
        run_tray();
        return;
    }
    let watch = args.iter().any(|a| a == "--watch" || a == "-w");
    loop {
        match probe() {
            Some((long, _, _)) => println!("{}", long),
            None => eprintln!("no responding MCHOSE mouse found"),
        }
        if !watch {
            break;
        }
        sleep(Duration::from_secs(5));
    }
}
