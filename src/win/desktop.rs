//! O mundo visto do Windows: monitores, janelas onde ele pode subir, cursor e inatividade.

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::geom::Rect;
use crate::sim::{Desktop, Win};

/// Terminais e editores onde os agentes rodam.
const HOSTS: [&str; 16] = [
    "windowsterminal.exe",
    "openconsole.exe",
    "conhost.exe",
    "claude.exe",
    "code.exe",
    "code - insiders.exe",
    "cursor.exe",
    "windsurf.exe",
    "zed.exe",
    "mintty.exe",
    "wezterm-gui.exe",
    "alacritty.exe",
    "hyper.exe",
    "tabby.exe",
    "warp.exe",
    "powershell.exe",
];

const SKIP_CLASSES: [&str; 6] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow", "XamlExplorerHostIslandWindow"];

pub struct WinDesktop {
    /// Janelas do próprio Clawd (o seu e os visitantes do modo online).
    pub own: Vec<HWND>,
    wins: Vec<Win>,
    hosts: HashMap<u32, bool>,
    mons: Vec<Rect>,
}

fn to_rect(r: RECT) -> Rect {
    Rect::new(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32)
}

fn wide_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

unsafe fn cloaked(hwnd: HWND) -> bool {
    let mut c: u32 = 0;
    DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as _, &mut c as *mut u32 as *mut c_void, 4) == 0 && c != 0
}

/// Retângulo visível da janela (sem as bordas invisíveis do Windows 10/11).
pub unsafe fn frame_rect(hwnd: HWND) -> Option<RECT> {
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || cloaked(hwnd) {
        return None;
    }
    let mut r: RECT = zeroed();
    if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as _, &mut r as *mut RECT as *mut c_void, size_of::<RECT>() as u32) != 0
        && GetWindowRect(hwnd, &mut r) == 0
    {
        return None;
    }
    Some(r)
}

unsafe extern "system" fn collect(hwnd: HWND, lp: LPARAM) -> BOOL {
    let list = &mut *(lp as *mut Vec<HWND>);
    list.push(hwnd);
    1
}

pub fn monitor_at(x: f32, y: f32) -> HMONITOR {
    unsafe { MonitorFromPoint(POINT { x: x as i32, y: y as i32 }, MONITOR_DEFAULTTONEAREST) }
}

impl WinDesktop {
    pub fn new(own: HWND) -> Self {
        WinDesktop { own: vec![own], wins: Vec::new(), hosts: HashMap::new(), mons: Vec::new() }
    }

    /// Relê as janelas abertas (de cima para baixo).
    pub fn refresh(&mut self) {
        let mut handles: Vec<HWND> = Vec::with_capacity(64);
        unsafe {
            EnumWindows(Some(collect), &mut handles as *mut Vec<HWND> as LPARAM);
        }
        self.wins.clear();
        for hwnd in handles {
            if self.own.contains(&hwnd) {
                continue;
            }
            if let Some(win) = unsafe { self.describe(hwnd) } {
                self.wins.push(win);
            }
        }
        if self.hosts.len() > 256 {
            self.hosts.clear();
        }
        self.mons = work_areas();
    }

    unsafe fn describe(&mut self, hwnd: HWND) -> Option<Win> {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 {
            return None;
        }
        if GetWindowTextLengthW(hwnd) == 0 {
            return None;
        }
        let r = frame_rect(hwnd)?;
        if r.right - r.left < 160 || r.bottom - r.top < 80 {
            return None;
        }
        let mut class = [0u16; 64];
        GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let class = wide_to_string(&class);
        if SKIP_CLASSES.contains(&class.as_str()) {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let host = *self.hosts.entry(pid).or_insert_with(|| is_host_process(pid));
        let host = if host {
            let mut title = [0u16; 256];
            GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            let title = wide_to_string(&title).to_lowercase();
            if title.contains('✳') || title.contains("claude") || title.contains("codex") || title.contains("cursor agent") {
                2
            } else {
                1
            }
        } else if class == "ConsoleWindowClass" {
            1
        } else {
            0
        };
        Some(Win { id: hwnd as usize as u64, rect: to_rect(r), host })
    }
}

fn is_host_process(pid: u32) -> bool {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(h);
        if !ok {
            return false;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
        let name = path.rsplit('\\').next().unwrap_or("");
        HOSTS.contains(&name)
    }
}

unsafe extern "system" fn collect_monitor(mon: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    let list = &mut *(lp as *mut Vec<Rect>);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(mon, &mut info) != 0 {
        list.push(to_rect(info.rcWork));
    }
    1
}

/// Área útil de cada monitor.
fn work_areas() -> Vec<Rect> {
    let mut list: Vec<Rect> = Vec::new();
    unsafe {
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(collect_monitor), &mut list as *mut Vec<Rect> as LPARAM);
    }
    list
}

pub fn monitor_rects(x: f32, y: f32) -> (Rect, Rect) {
    unsafe {
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor_at(x, y), &mut info) == 0 {
            let r = Rect::new(0.0, 0.0, 1920.0, 1040.0);
            return (r, r);
        }
        (to_rect(info.rcMonitor), to_rect(info.rcWork))
    }
}

impl Desktop for WinDesktop {
    fn work_area(&self, x: f32, y: f32) -> Rect {
        monitor_rects(x, y).1
    }

    fn windows(&self) -> &[Win] {
        &self.wins
    }

    fn window_rect(&self, id: u64) -> Option<Rect> {
        unsafe { frame_rect(id as usize as HWND).map(to_rect) }
    }

    fn is_spot_clear(&self, id: u64, x: f32, y: f32) -> bool {
        unsafe {
            let at = WindowFromPoint(POINT { x: x as i32, y: y as i32 });
            if at.is_null() {
                return false;
            }
            let root = GetAncestor(at, GA_ROOT);
            root == id as usize as HWND || self.own.contains(&root)
        }
    }

    fn cursor(&self) -> (f32, f32) {
        unsafe {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            (p.x as f32, p.y as f32)
        }
    }

    fn monitors(&self) -> Vec<Rect> {
        if self.mons.is_empty() {
            work_areas()
        } else {
            self.mons.clone()
        }
    }

    fn idle_ms(&self) -> u64 {
        unsafe {
            let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            if GetLastInputInfo(&mut info) == 0 {
                return 0;
            }
            GetTickCount().wrapping_sub(info.dwTime) as u64
        }
    }
}
