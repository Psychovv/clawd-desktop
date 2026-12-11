//! Pedacinhos do sistema: configuração, iniciar com o Windows, tela cheia, animações, DPI.

use std::ffi::c_void;
use std::ptr::null_mut;

use serde_json::{json, Value};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};

use super::wide;

pub struct Config {
    /// Pixels de tela por pixel do sprite, a 100% de escala do Windows.
    pub size: u8,
    pub react: bool,
    pub paused: bool,
}

impl Config {
    fn path() -> std::path::PathBuf {
        crate::app_dir().join("config.json")
    }

    pub fn load() -> Config {
        let v: Value = std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
        Config {
            size: v["size"].as_u64().map(|n| n.clamp(2, 5) as u8).unwrap_or(3),
            react: v["react"].as_bool().unwrap_or(true),
            paused: v["paused"].as_bool().unwrap_or(false),
        }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(crate::app_dir());
        let v = json!({ "size": self.size, "react": self.react, "paused": self.paused });
        let _ = std::fs::write(Self::path(), serde_json::to_string_pretty(&v).unwrap_or_default());
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "Clawd";

pub fn autostart_enabled() -> bool {
    let (key, name) = (wide(RUN_KEY), wide(RUN_VALUE));
    let mut size = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size) == 0 }
}

pub fn set_autostart(on: bool) {
    let (key, name) = (wide(RUN_KEY), wide(RUN_VALUE));
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else { return };
            let data = wide(&format!("\"{}\"", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, data.as_ptr() as *const c_void, (data.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}

/// Jogo, vídeo ou apresentação em tela cheia: o Clawd se esconde.
pub fn fullscreen_app() -> bool {
    let mut state = 0;
    unsafe { SHQueryUserNotificationState(&mut state) == 0 && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE) }
}

/// "Mostrar animações no Windows" desligado = movimento reduzido.
pub fn reduced_motion() -> bool {
    let mut on: i32 = 1;
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut c_void, 0);
    }
    on == 0
}

/// Escala do monitor onde está o ponto (1.0 = 100%).
pub fn dpi_scale(x: f32, y: f32) -> f32 {
    let mut dx = 96u32;
    let mut dy = 96u32;
    unsafe {
        GetDpiForMonitor(super::desktop::monitor_at(x, y), MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    }
    dx as f32 / 96.0
}
