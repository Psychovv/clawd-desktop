//! A janela do Clawd: uma janelinha em camadas, sempre por cima, que anda junto com ele.
//! Pixels transparentes deixam o clique passar. Ícone perto do relógio com o menu.

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::desktop::WinDesktop;
use super::system::{self, Config};
use super::text::GdiText;
use super::{setup_win, wide};
use crate::agents::{parse_event, work_line, Mood};
use crate::behavior::{self, Action};
use crate::canvas::Canvas;
use crate::render::{self, Placed};
use crate::sim::{Desktop, Sim};
use crate::sprite::{self, Painter};

const WM_TRAY: u32 = WM_APP + 1;
const WM_SETUP_DONE: u32 = WM_APP + 2;
const TIMER: usize = 1;

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

mod cmd {
    pub const PAUSE: usize = 1;
    pub const REACT: usize = 2;
    pub const STILL: usize = 3;
    pub const MONITORS: usize = 4;
    pub const SILENT: usize = 5;
    pub const WHIP: usize = 6;
    pub const SIZE: usize = 10; // 10 + tamanho
    pub const CONNECT: usize = 20;
    pub const DISCONNECT: usize = 21;
    pub const AUTOSTART: usize = 30;
    pub const QUIT: usize = 99;
}

struct App {
    hwnd: HWND,
    tray: HWND,
    icon: HICON,
    whip_cursor: HCURSOR,
    desk: WinDesktop,
    sim: Sim,
    canvas: Canvas,
    text: GdiText,
    mem_dc: HDC,
    dib: HBITMAP,
    bits: *mut u32,
    dib_size: (i32, i32),
    last_fp: u64,
    last_place: (i32, i32, i32, i32),
    placed: Option<Placed>,
    cfg: Config,
    clock: Instant,
    inbox: PathBuf,
    last_inbox: u64,
    last_slow: u64,
    last_windows: u64,
    last_topmost: u64,
    fullscreen: bool,
    shown: bool,
    timer_ms: u32,
    setup: Arc<Mutex<Option<String>>>,
    setup_running: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Mexe no app se ninguém estiver mexendo (o Windows chama a janela de dentro de menus e caixas).
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn loword(v: isize) -> i32 {
    (v & 0xffff) as i16 as i32
}

fn hiword(v: isize) -> i32 {
    ((v >> 16) & 0xffff) as i16 as i32
}

pub fn run() {
    unsafe {
        let name = wide("Local\\ClawdDesktopApp");
        let _mutex = CreateMutexW(null(), 1, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            message("O Clawd já está rodando. Procure o ícone dele perto do relógio.");
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);

        let instance = GetModuleHandleW(null());
        let class = wide("ClawdDesktop");
        let icon = make_icon();
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let title = wide("Clawd");
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        let tray = CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        if hwnd.is_null() || tray.is_null() {
            message("Não consegui criar a janela do Clawd.");
            return;
        }

        let inbox = crate::inbox_dir();
        let _ = std::fs::create_dir_all(&inbox);
        let _ = crate::inbox::drain(&inbox);
        let cfg = Config::load();
        let mut desk = WinDesktop::new(hwnd);
        desk.refresh();
        let clock = Instant::now();
        let (cx, cy) = desk.cursor();
        let scale = scale_for(cfg.size, cx, cy);
        let seed = GetTickCount64() ^ (hwnd as usize as u64);
        let mut sim = Sim::new(&desk, scale, seed, 0);
        sim.react_to_agents = cfg.react;
        sim.reduced_motion = cfg.reduced;
        sim.multi_monitor = cfg.monitors;
        sim.silent = cfg.silent;
        sim.whip_mode = cfg.whip;

        let mem_dc = CreateCompatibleDC(null_mut());
        let app = App {
            hwnd,
            tray,
            icon,
            whip_cursor: make_whip_cursor(),
            desk,
            sim,
            canvas: Canvas::new(1, 1),
            text: GdiText::default(),
            mem_dc,
            dib: null_mut(),
            bits: null_mut(),
            dib_size: (0, 0),
            last_fp: 0,
            last_place: (0, 0, 0, 0),
            placed: None,
            cfg,
            clock,
            inbox,
            last_inbox: 0,
            last_slow: 0,
            last_windows: 0,
            last_topmost: 0,
            fullscreen: false,
            shown: false,
            timer_ms: 0,
            setup: Arc::new(Mutex::new(None)),
            setup_running: false,
        };
        APP.with(|c| *c.borrow_mut() = Some(app));
        add_tray(tray, icon, false);
        with_app(|a| {
            a.set_timer(33);
            a.tick();
        });

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        remove_tray(tray);
        APP.with(|c| c.borrow_mut().take());
    }
}

fn scale_for(size: u8, x: f32, y: f32) -> f32 {
    (size as f32 * system::dpi_scale(x, y)).round().max(1.0)
}

fn message(text: &str) {
    unsafe {
        MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Clawd").as_ptr(), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND | MB_TOPMOST);
    }
}

impl App {
    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn set_timer(&mut self, ms: u32) {
        if ms != self.timer_ms {
            self.timer_ms = ms;
            unsafe {
                SetTimer(self.hwnd, TIMER, ms, None);
            }
        }
    }

    fn tick(&mut self) {
        let now = self.now();
        if now - self.last_inbox >= 250 || self.last_inbox == 0 {
            self.last_inbox = now;
            for line in crate::inbox::drain(&self.inbox) {
                if let Some(ev) = parse_event(&line) {
                    self.sim.agent_event(&ev, now);
                }
            }
        }
        if now - self.last_slow >= 1000 {
            self.last_slow = now;
            self.fullscreen = system::fullscreen_app();
            let (w, h) = self.sim.size();
            let scale = scale_for(self.cfg.size, self.sim.x + w / 2.0, self.sim.feet - h / 2.0);
            if scale != self.sim.scale && !self.sim.dragging() {
                self.sim.scale = scale;
            }
        }

        let visible = !self.cfg.paused && !self.fullscreen;
        if !visible {
            if self.shown {
                unsafe { ShowWindow(self.hwnd, SW_HIDE) };
                self.shown = false;
            }
            self.set_timer(250);
            return;
        }

        if now - self.last_windows >= 300 {
            self.last_windows = now;
            self.desk.refresh();
        }
        self.sim.tick(&self.desk, now);
        self.draw();

        if now - self.last_topmost >= 2000 {
            self.last_topmost = now;
            unsafe {
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
        }

        let action = self.sim.action();
        let ms = if self.sim.dragging() || behavior::airborne(action) || action == Action::Walk {
            16
        } else if action == Action::Sleep {
            100
        } else {
            40
        };
        self.set_timer(ms);
    }

    fn draw(&mut self) {
        let frame = self.sim.frame(&self.desk);
        let (w, h) = self.sim.size();
        let work = self.desk.work_area(frame.x + w / 2.0, frame.feet - h / 2.0);
        let placed = render::render(&mut self.canvas, &frame, self.sim.scale, &work, &mut self.text);
        let fp = self.canvas.fingerprint();
        let place = (placed.left, placed.top, placed.w, placed.h);
        if fp == self.last_fp && place == self.last_place && self.shown {
            self.placed = Some(placed);
            return;
        }
        self.last_fp = fp;
        self.last_place = place;
        unsafe {
            if self.dib_size != (placed.w, placed.h) {
                if !self.dib.is_null() {
                    DeleteObject(self.dib as HGDIOBJ);
                }
                let mut bmi: BITMAPINFO = zeroed();
                bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = placed.w;
                bmi.bmiHeader.biHeight = -placed.h;
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                bmi.bmiHeader.biCompression = BI_RGB;
                let mut bits: *mut c_void = null_mut();
                self.dib = CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                if self.dib.is_null() {
                    self.dib_size = (0, 0);
                    return;
                }
                SelectObject(self.mem_dc, self.dib as HGDIOBJ);
                self.bits = bits as *mut u32;
                self.dib_size = (placed.w, placed.h);
            }
            std::ptr::copy_nonoverlapping(self.canvas.px.as_ptr(), self.bits, self.canvas.px.len());
            let pos = POINT { x: placed.left, y: placed.top };
            let size = SIZE { cx: placed.w, cy: placed.h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(self.hwnd, null_mut(), &pos, &size, self.mem_dc, &src, 0, &blend, ULW_ALPHA);
            if !self.shown {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.shown = true;
            }
        }
        self.placed = Some(placed);
    }

    fn mouse_down(&mut self, x: i32, y: i32) {
        let now = self.now();
        if let Some((x0, y0, x1, y1)) = self.placed.as_ref().and_then(|p| p.bubble) {
            if x >= x0 && x < x1 && y >= y0 && y < y1 {
                self.sim.hush();
                return;
            }
        }
        let c = self.desk.cursor();
        self.sim.grab(c, now);
        unsafe {
            SetCapture(self.hwnd);
        }
        self.set_timer(16);
    }

    fn mouse_up(&mut self) {
        let now = self.now();
        self.sim.release(&self.desk, now);
    }

    fn status_line(&self) -> String {
        match self.sim.mood() {
            Mood::Idle => "Clawd está passeando".into(),
            Mood::Working { agent, work } => format!("{}: {}", agent.name(), work_line(work)),
            Mood::NeedsYou { agent } => format!("{} precisa de você!", agent.name()),
        }
    }

    fn command(&mut self, id: usize) -> bool {
        let now = self.now();
        match id {
            cmd::PAUSE => {
                self.cfg.paused = !self.cfg.paused;
                self.cfg.save();
                if !self.cfg.paused {
                    self.sim.say("voltei!", now);
                    self.set_timer(33);
                }
            }
            cmd::STILL => {
                self.cfg.reduced = !self.cfg.reduced;
                self.sim.reduced_motion = self.cfg.reduced;
                self.cfg.save();
            }
            cmd::SILENT => {
                self.cfg.silent = !self.cfg.silent;
                self.sim.silent = self.cfg.silent;
                if self.cfg.silent {
                    self.sim.hush();
                }
                self.cfg.save();
            }
            cmd::WHIP => {
                self.cfg.whip = !self.cfg.whip;
                self.sim.whip_mode = self.cfg.whip;
                self.cfg.save();
                if self.cfg.whip {
                    self.sim.say("ih… o chicote não!", now);
                }
            }
            cmd::MONITORS => {
                self.cfg.monitors = !self.cfg.monitors;
                self.sim.multi_monitor = self.cfg.monitors;
                self.cfg.save();
            }
            cmd::REACT => {
                self.cfg.react = !self.cfg.react;
                self.sim.react_to_agents = self.cfg.react;
                self.cfg.save();
            }
            n if (cmd::SIZE + 2..=cmd::SIZE + 5).contains(&n) => {
                self.cfg.size = (n - cmd::SIZE) as u8;
                self.cfg.save();
                self.last_slow = 0;
            }
            cmd::CONNECT | cmd::DISCONNECT if !self.setup_running => {
                self.setup_running = true;
                let connect = id == cmd::CONNECT;
                self.sim.say(if connect { "conectando os agentes…" } else { "desconectando…" }, now);
                let slot = self.setup.clone();
                let tray = self.tray as isize;
                std::thread::spawn(move || {
                    let report = setup_win::run(connect);
                    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(report);
                    unsafe {
                        PostMessageW(tray as HWND, WM_SETUP_DONE, 0, 0);
                    }
                });
            }
            cmd::AUTOSTART => system::set_autostart(!system::autostart_enabled()),
            cmd::QUIT => return true,
            _ => {}
        }
        false
    }
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            if !self.dib.is_null() {
                DeleteObject(self.dib as HGDIOBJ);
            }
            DeleteDC(self.mem_dc);
            DestroyIcon(self.icon);
            DestroyCursor(self.whip_cursor);
        }
    }
}

/* ---------- Bandeja ---------- */

fn tray_data(tray: HWND, icon: HICON) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = tray;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = icon;
    let tip = wide("Clawd");
    nid.szTip[..tip.len()].copy_from_slice(&tip);
    nid
}

fn add_tray(tray: HWND, icon: HICON, again: bool) {
    let nid = tray_data(tray, icon);
    unsafe {
        if again {
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray(tray: HWND) {
    let nid = tray_data(tray, null_mut());
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

/// Transforma um desenho num ícone (ou cursor, com o ponto quente em `hot`). Nulo se falhar.
fn icon_from(canvas: &Canvas, is_icon: bool, hot: (u32, u32)) -> HICON {
    unsafe {
        let (w, h) = (canvas.w as i32, canvas.h as i32);
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut c_void = null_mut();
        let screen = GetDC(null_mut());
        let color = CreateDIBSection(screen, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ReleaseDC(null_mut(), screen);
        if color.is_null() || bits.is_null() {
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(canvas.px.as_ptr(), bits as *mut u32, canvas.px.len());
        let zeros = vec![0u8; ((w + 15) / 16 * 2 * h) as usize];
        let mask = CreateBitmap(w, h, 1, 1, zeros.as_ptr() as *const c_void);
        let info = ICONINFO { fIcon: is_icon as i32, xHotspot: hot.0, yHotspot: hot.1, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color as HGDIOBJ);
        DeleteObject(mask as HGDIOBJ);
        icon
    }
}

/// Ícone da bandeja: o próprio Clawd, desenhado na hora.
fn make_icon() -> HICON {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let mut canvas = Canvas::new(size as usize, size as usize);
    let s = size as f32 / 16.0;
    {
        let mut p = Painter::new(&mut canvas, -2.0 * s, (size as f32 - 10.0 * s) / 2.0 - 6.0 * s, s, false);
        sprite::draw(&mut p, Action::Idle, 0, (0.0, 0.0));
    }
    let icon = icon_from(&canvas, true, (0, 0));
    if icon.is_null() {
        unsafe { LoadIconW(null_mut(), IDI_APPLICATION) }
    } else {
        icon
    }
}

/// Cursor de chicotinho (modo Chicote), em pixel art. A ponta da corda é o ponto do clique.
fn make_whip_cursor() -> HCURSOR {
    let size = unsafe { GetSystemMetrics(SM_CXCURSOR) }.max(32);
    let u = size / 32;
    let mut c = Canvas::new(size as usize, size as usize);
    let px = |c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, color: u32| c.fill(x * u, y * u, (x + w) * u, (y + h) * u, color);
    // contorno escuro para aparecer em qualquer fundo, depois as cores
    let handle = [(2, 27), (3, 26), (4, 25), (5, 24), (6, 23), (7, 22), (8, 21)];
    let lash = [(10, 20), (12, 19), (14, 17), (15, 15), (16, 13), (18, 11), (20, 10), (22, 9), (24, 7), (25, 5), (26, 3)];
    for &(x, y) in &handle {
        px(&mut c, x - 1, y - 1, 4, 4, 0xff120b06);
    }
    for &(x, y) in &lash {
        px(&mut c, x - 1, y - 1, 4, 3, 0xff120b06);
    }
    for &(x, y) in &handle {
        px(&mut c, x, y, 2, 2, 0xff5c3a1e);
    }
    px(&mut c, 2, 28, 2, 1, 0xff3b2516);
    for &(x, y) in &lash {
        px(&mut c, x, y, 2, 1, 0xffb07a4a);
    }
    px(&mut c, 27, 2, 1, 1, 0xfffde68a);
    let cursor = icon_from(&c, false, ((27 * u) as u32, (2 * u) as u32));
    if cursor.is_null() {
        unsafe { LoadCursorW(null_mut(), IDC_HAND) }
    } else {
        cursor
    }
}

fn show_menu() {
    struct State {
        tray: HWND,
        status: String,
        paused: bool,
        react: bool,
        still: bool,
        monitors: bool,
        silent: bool,
        whip: bool,
        size: u8,
        busy: bool,
    }
    let Some(st) = with_app(|a| State {
        tray: a.tray,
        status: a.status_line(),
        paused: a.cfg.paused,
        react: a.cfg.react,
        still: a.cfg.reduced,
        monitors: a.cfg.monitors,
        silent: a.cfg.silent,
        whip: a.cfg.whip,
        size: a.cfg.size,
        busy: a.setup_running,
    }) else {
        return;
    };
    let autostart = system::autostart_enabled();
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        let sizes = CreatePopupMenu();
        let item = |m: HMENU, flags: u32, id: usize, text: &str| {
            let t = wide(text);
            AppendMenuW(m, flags, id, t.as_ptr());
        };
        let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        item(menu, MF_STRING | MF_GRAYED, 0, &st.status);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        item(menu, MF_STRING | check(st.paused), cmd::PAUSE, "Pausar (esconder o Clawd)");
        for (n, name) in [(2u8, "Pequeno"), (3, "Médio"), (4, "Grande"), (5, "Enorme")] {
            item(sizes, MF_STRING | check(st.size == n), cmd::SIZE + n as usize, name);
        }
        item(menu, MF_POPUP, sizes as usize, "Tamanho");
        item(menu, MF_STRING | check(st.still), cmd::STILL, "Ficar parado (sem andar nem pular)");
        item(menu, MF_STRING | check(st.monitors), cmd::MONITORS, "Pular entre monitores");
        item(menu, MF_STRING | check(st.silent), cmd::SILENT, "Silencioso");
        item(menu, MF_STRING | check(st.whip), cmd::WHIP, "Chicote (clique nele para ele ir mais rápido)");
        item(menu, MF_STRING | check(st.react), cmd::REACT, "Reagir aos agentes de IA");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let busy = if st.busy { MF_GRAYED } else { 0 };
        item(menu, MF_STRING | busy, cmd::CONNECT, "Conectar agentes (Claude Code, Cursor, Codex — Windows e WSL)");
        item(menu, MF_STRING | busy, cmd::DISCONNECT, "Desconectar agentes");
        item(menu, MF_STRING | check(autostart), cmd::AUTOSTART, "Iniciar com o Windows");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        item(menu, MF_STRING, cmd::QUIT, "Sair");

        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(st.tray);
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, st.tray, null());
        PostMessageW(st.tray, WM_NULL, 0, 0);
        DestroyMenu(menu);
        id as usize
    };
    if chosen != 0 && with_app(|a| a.command(chosen)) == Some(true) {
        unsafe { PostQuitMessage(0) };
    }
}

fn setup_done() {
    let report = with_app(|a| {
        a.setup_running = false;
        let report = a.setup.lock().unwrap_or_else(|e| e.into_inner()).take();
        let now = a.now();
        a.sim.say("pronto!", now);
        report
    })
    .flatten();
    if let Some(report) = report {
        message(&report);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            with_app(|a| a.tick());
            return 0;
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => {
            if let Some(Some(cursor)) = with_app(|a| (a.cfg.whip && hwnd == a.hwnd).then_some(a.whip_cursor)) {
                SetCursor(cursor);
                return 1;
            }
        }
        WM_LBUTTONDOWN => {
            with_app(|a| a.mouse_down(loword(lp), hiword(lp)));
            return 0;
        }
        WM_LBUTTONUP => {
            with_app(|a| a.mouse_up());
            if GetCapture() == hwnd {
                ReleaseCapture();
            }
            return 0;
        }
        WM_CAPTURECHANGED => {
            with_app(|a| {
                if a.sim.dragging() {
                    a.mouse_up();
                }
            });
            return 0;
        }
        WM_RBUTTONUP => {
            show_menu();
            return 0;
        }
        WM_TRAY => {
            let event = (lp as u32) & 0xffff;
            if event == WM_RBUTTONUP || event == WM_LBUTTONUP || event == WM_CONTEXTMENU {
                show_menu();
            }
            return 0;
        }
        WM_SETUP_DONE => {
            setup_done();
            return 0;
        }
        WM_DPICHANGED => return 0,
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            with_app(|a| a.last_slow = 0);
        }
        WM_CLOSE => return 0,
        WM_QUERYENDSESSION => return 1,
        WM_ENDSESSION => {
            if wp != 0 {
                with_app(|a| remove_tray(a.tray));
            }
            return 0;
        }
        _ => {
            let created = TASKBAR_CREATED.load(Ordering::Relaxed);
            if created != 0 && msg == created {
                with_app(|a| add_tray(a.tray, a.icon, true));
                return 0;
            }
        }
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
