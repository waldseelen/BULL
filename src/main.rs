#![windows_subsystem = "windows"]
use bull::*;
use std::{
    mem::zeroed,
    ptr::{null, null_mut},
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
mod access;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, LibraryLoader::*, Threading::*},
    UI::{
        Controls::{EM_GETSEL, EM_SETSEL},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::{NIM_ADD, NIM_DELETE, NIM_MODIFY},
        WindowsAndMessaging::*,
    },
};
mod apps;
mod glass;
mod graphics;
mod icons;
mod native;
mod settings;
mod store;
mod style;
mod tray_menu;
mod win_space;
mod worker;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn isolated() -> bool {
    std::env::var_os("BULL_TEST_PROFILE").is_some()
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|i| *i == 0).unwrap_or(s.len())])
}
fn bitmap_info(w: i32, h: i32) -> BITMAPINFO {
    let mut b = BITMAPINFO::default();
    b.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    b.bmiHeader.biWidth = w;
    b.bmiHeader.biHeight = -h;
    b.bmiHeader.biPlanes = 1;
    b.bmiHeader.biBitCount = 32;
    b
}
const WAKE: u32 = WM_APP + 1;
mod looping;
mod paint;
mod preferences;
fn main() {
    std::panic::set_hook(Box::new(|info| {
        store::log(&format!("Fatal error at {:?}", info.location()))
    }));
    store::log("BULL started");
    if let Err(e) = looping::run() {
        store::log(&e);
        native::error(null_mut(), &e)
    }
}

#[cfg(test)]
mod acceptance;
mod effects;
mod fields;
mod input;
mod setting_edit;
mod state;
mod view;
