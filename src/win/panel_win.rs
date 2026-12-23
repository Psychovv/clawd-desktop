//! A janela do painel de configurações (o desenho fica em `panel.rs`): em camadas, com os cantos
//! redondos e a sombra desenhados por nós, arrastável pela faixa de cima. Também deixa os menus
//! do app escuros.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::time::Instant;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::text::GdiText;
use super::{system, wide};
use crate::canvas::Canvas;
use crate::panel::{self, Act, Hit, State, Tab, Ui, View};

/// Relógio das animações (de quanto em quanto tempo, cada aba diz: `Ui::pace`).
pub const TIMER: usize = 7;

pub struct PanelWin {
    pub hwnd: HWND,
    canvas: Canvas,
    backdrop: Canvas,
    mem_dc: HDC,
    dib: HBITMAP,
    bits: *mut u32,
    dib_size: (i32, i32),
    text: GdiText,
    pub ui: Ui,
    hits: Vec<Hit>,
    /// Escala do monitor.
    scale: f32,
    /// Tamanho de antes de encher o monitor (clique duplo em cima).
    before: Option<RECT>,
    /// O tamanho que você escolheu, como num monitor a 100%. `None`: o de sempre.
    want: Option<(i32, i32)>,
    /// Os pixels que a gente mesmo deu à janela; se mudarem, foi você.
    placed: (i32, i32),
    /// Puxando uma borda: qual, onde o mouse estava e como a janela era.
    sizing: Option<((i32, i32), POINT, RECT)>,
    /// No meio da troca de zoom (o Windows pode avisar de outra enquanto a janela muda).
    rescaling: bool,
    last: String,
    /// Último quadro, o ritmo do relógio agora e quanto o último quadro custou (ms).
    ticked: Instant,
    pace: u64,
    cost: u64,
    tracking: bool,
    /// Clique começou em cima disto (só vale se soltar em cima do mesmo).
    pressed: Option<Act>,
    /// "Iniciar com o Windows" (lido do registro ao abrir e depois de mudar).
    pub autostart: bool,
}

impl PanelWin {
    /// Cria a janela no meio do monitor onde está o mouse, já na aba `tab`, com o tamanho que você
    /// deixou da última vez (`size`, como num monitor a 100%). Nula se falhar.
    pub fn new(class: &str, tab: Tab, size: Option<(i32, i32)>, icon: HICON) -> Option<PanelWin> {
        let mut p = POINT { x: 0, y: 0 };
        let mut mi: MONITORINFO = unsafe { zeroed() };
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        unsafe {
            GetCursorPos(&mut p);
            GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
        }
        let scale = system::dpi_scale(p.x as f32, p.y as f32).max(0.5);
        let work = mi.rcWork;
        let (w, h) = View::fit(size, scale, (work.right - work.left, work.bottom - work.top));
        let x = work.left + ((work.right - work.left - w) / 2).max(0);
        let y = work.top + ((work.bottom - work.top - h) / 2).max(0);
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_APPWINDOW,
                wide(class).as_ptr(),
                wide("Clawd").as_ptr(),
                WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
                x,
                y,
                w,
                h,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if hwnd.is_null() {
            return None;
        }
        let mut win = PanelWin {
            hwnd,
            canvas: Canvas::new(1, 1),
            backdrop: Canvas::new(1, 1),
            mem_dc: unsafe { CreateCompatibleDC(null_mut()) },
            dib: null_mut(),
            bits: null_mut(),
            dib_size: (0, 0),
            text: GdiText::with_cache(240),
            ui: Ui { tab, hover: None, t: 0 },
            hits: Vec::new(),
            scale,
            before: None,
            want: size,
            placed: (w, h),
            rescaling: false,
            sizing: None,
            last: String::new(),
            ticked: Instant::now(),
            pace: 0,
            cost: 0,
            tracking: false,
            pressed: None,
            autostart: system::autostart_enabled(),
        };
        win.set_icon(icon);
        win.beat();
        Some(win)
    }

    /// Ícone na barra de tarefas (o mesmo da bandeja, com a cor de agora).
    pub fn set_icon(&self, icon: HICON) {
        unsafe {
            SendMessageW(self.hwnd, WM_SETICON, ICON_BIG as WPARAM, icon as LPARAM);
            SendMessageW(self.hwnd, WM_SETICON, ICON_SMALL as WPARAM, icon as LPARAM);
        }
    }

    /// Acerta o relógio com o ritmo da aba aberta.
    fn beat(&mut self) {
        // janela enorme num PC lento: menos quadros, para não pesar
        let pace = self.ui.pace().max(self.cost * 3 / 16 * 16);
        if self.pace != pace {
            self.pace = pace;
            unsafe { SetTimer(self.hwnd, TIMER, self.pace as u32, None) };
        }
    }

    /// Desenha de novo se algo mudou (ou sempre, com `force`) e mostra na tela.
    pub fn draw(&mut self, st: &State, force: bool) {
        self.beat();
        let ms = self.ticked.elapsed().as_millis() as u64;
        // a partida das abas Guerra e Duelo espera quando o painel não está na frente (ou tem uma valendo)
        let front = || unsafe { GetForegroundWindow() } == self.hwnd;
        let held = match self.ui.tab {
            Tab::War => st.warring || !front(),
            Tab::Duel => st.dueling || !front(),
            _ => false,
        };
        if !held {
            self.ui.t += ms;
        }
        self.ticked = Instant::now();
        let rc = self.rect();
        let view = View::new(rc.right - rc.left, rc.bottom - rc.top);
        let key = format!("{st:?}|{:?}|{:?}|{}|{view:?}", self.ui.tab, self.ui.hover, self.ui.frame());
        if !force && key == self.last {
            return;
        }
        self.last = key;
        self.hits = panel::draw(&mut self.canvas, &mut self.backdrop, view, st, &self.ui, &mut self.text);
        let (w, h) = (self.canvas.w as i32, self.canvas.h as i32);
        unsafe {
            if self.dib_size != (w, h) {
                if !self.dib.is_null() {
                    DeleteObject(self.dib as HGDIOBJ);
                }
                let mut bmi: BITMAPINFO = zeroed();
                bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = w;
                bmi.bmiHeader.biHeight = -h;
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
                self.dib_size = (w, h);
            }
            std::ptr::copy_nonoverlapping(self.canvas.px.as_ptr(), self.bits, self.canvas.px.len());
            let pos = POINT { x: rc.left, y: rc.top };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(self.hwnd, null_mut(), &pos, &size, self.mem_dc, &src, 0, &blend, ULW_ALPHA);
        }
        self.cost = self.ticked.elapsed().as_millis() as u64;
    }

    fn rect(&self) -> RECT {
        let mut rc: RECT = unsafe { zeroed() };
        unsafe { GetWindowRect(self.hwnd, &mut rc) };
        rc
    }

    /// Mostra e traz para a frente.
    pub fn show(&self) {
        unsafe {
            if IsIconic(self.hwnd) != 0 {
                ShowWindow(self.hwnd, SW_RESTORE);
            } else {
                ShowWindow(self.hwnd, SW_SHOW);
            }
            SetForegroundWindow(self.hwnd);
            SetFocus(self.hwnd);
        }
    }

    /// O mouse mexeu: muda o que fica destacado. Devolve se mudou.
    pub fn mouse_move(&mut self, x: i32, y: i32) -> bool {
        if !self.tracking {
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
            unsafe { TrackMouseEvent(&mut tme) };
            self.tracking = true;
        }
        let hover = panel::hit_at(&self.hits, x, y);
        let changed = hover != self.ui.hover;
        self.ui.hover = hover;
        changed
    }

    pub fn mouse_leave(&mut self) {
        self.tracking = false;
        self.ui.hover = None;
        self.pressed = None;
    }

    pub fn mouse_down(&mut self, x: i32, y: i32) {
        self.pressed = panel::hit_at(&self.hits, x, y);
    }

    /// Soltou o botão: o que foi clicado (se soltou em cima do mesmo lugar).
    pub fn mouse_up(&mut self, x: i32, y: i32) -> Option<Act> {
        let act = panel::hit_at(&self.hits, x, y);
        let pressed = self.pressed.take();
        (act.is_some() && act == pressed).then_some(act).flatten()
    }

    /// Está em cima de algo clicável (mãozinha no cursor)?
    pub fn over_button(&self) -> bool {
        self.ui.hover.is_some()
    }

    /// O que o Windows deve fazer com o mouse neste ponto da tela: arrastar a janela ou deixar o
    /// clique com a gente (as bordas também: quem redimensiona somos nós).
    pub fn part_at_screen(&self, sx: i32, sy: i32) -> u32 {
        let rc = self.rect();
        let (view, x, y) = (View::new(rc.right - rc.left, rc.bottom - rc.top), sx - rc.left, sy - rc.top);
        if view.edge(x, y).is_none() && panel::grab(view, &self.hits, x, y) {
            HTCAPTION
        } else {
            HTCLIENT
        }
    }

    /// A borda que está sendo puxada, ou a que está debaixo do mouse (para o cursor).
    pub fn edge_now(&self) -> Option<(i32, i32)> {
        if let Some((edge, ..)) = self.sizing {
            return Some(edge);
        }
        let (rc, mut at) = (self.rect(), POINT { x: 0, y: 0 });
        unsafe { GetCursorPos(&mut at) };
        View::new(rc.right - rc.left, rc.bottom - rc.top).edge(at.x - rc.left, at.y - rc.top)
    }

    /// Apertou em cima de uma borda: começa a puxar. `false`: não era borda.
    pub fn start_sizing(&mut self) -> bool {
        let Some(edge) = self.edge_now() else { return false };
        let mut at = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut at) };
        self.sizing = Some((edge, at, self.rect()));
        self.pressed = None;
        true
    }

    /// O mouse andou puxando a borda: o lugar novo, com o lado oposto parado.
    pub fn stretch(&self) -> Option<RECT> {
        let ((ex, ey), from, start) = self.sizing?;
        let mut at = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut at) };
        let (least, most) = (self.least(), room(&self.work()));
        let size = |old: i32, pull: i32, least: i32, most: i32| (old + pull).min(most).max(least);
        let (ow, oh) = room(&start);
        let w = size(ow, ex * (at.x - from.x), least.0, most.0);
        let h = size(oh, ey * (at.y - from.y), least.1, most.1);
        let left = if ex < 0 { start.right - w } else { start.left };
        let top = if ey < 0 { start.bottom - h } else { start.top };
        Some(RECT { left, top, right: left + w, bottom: top + h })
    }

    /// Soltou a borda. `true`: estava puxando.
    pub fn end_sizing(&mut self) -> bool {
        self.sizing.take().is_some()
    }

    /// O menor tamanho que as bordas deixam.
    pub fn least(&self) -> (i32, i32) {
        View::least(self.scale, room(&self.work()))
    }

    /// A área livre (sem a barra de tarefas) do monitor onde a janela está.
    fn work(&self) -> RECT {
        work_of(unsafe { MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST) })
    }

    /// Se você mudou o tamanho (bordas, encaixe do Windows, clique duplo), o novo, como ficaria num
    /// monitor a 100%. Só arrastar não conta.
    pub fn resized(&mut self) -> Option<(i32, i32)> {
        let rc = self.rect();
        let now = (rc.right - rc.left, rc.bottom - rc.top);
        if now == self.placed {
            return None;
        }
        self.placed = now;
        let at = |v: i32| (v as f32 / self.scale).round() as i32;
        self.want = Some((at(now.0), at(now.1)));
        self.want
    }

    /// Está enchendo o monitor?
    pub fn filled(&self) -> bool {
        let (rc, work) = (self.rect(), room(&self.work()));
        rc.right - rc.left >= work.0 && rc.bottom - rc.top >= work.1 - 2
    }

    /// Clique duplo em cima: enche o monitor, ou volta ao tamanho de antes. O lugar novo.
    pub fn fill(&mut self) -> RECT {
        let now = self.rect();
        if let Some(old) = self.before.take() {
            return old;
        }
        let work = self.work();
        if self.filled() {
            // já abriu cheia: volta ao tamanho de sempre, no meio
            let (w, h) = View::fit(None, self.scale, room(&work));
            let (left, top) = (work.left + (room(&work).0 - w) / 2, work.top + (room(&work).1 - h) / 2);
            return RECT { left, top, right: left + w, bottom: top + h };
        }
        self.before = Some(now);
        // um tiquinho menor, para o Windows não achar que é um jogo em tela cheia
        RECT { bottom: work.bottom - 2, ..work }
    }

    /// Começou a arrastar a janela cheia, pegando em `(x, y)` da tela: como no Windows, ela volta ao
    /// tamanho de antes, continuando debaixo do mouse.
    pub fn unfill(&mut self, x: i32, y: i32) -> RECT {
        let now = self.rect();
        let (w, h) = match self.before.take() {
            Some(old) => (old.right - old.left, old.bottom - old.top),
            None => View::fit(None, self.scale, room(&self.work())),
        };
        let shrink = w as f32 / (now.right - now.left).max(1) as f32;
        let left = x - ((x - now.left) as f32 * shrink).round() as i32;
        let top = y - ((y - now.top) as f32 * shrink).round() as i32;
        RECT { left, top, right: left + w, bottom: top + h }
    }

    /// Puxou uma borda: o "antes" do clique duplo não vale mais.
    pub fn stretched(&mut self) {
        self.before = None;
    }

    /// Mudou de monitor com outro zoom: o lugar novo, no canto que o Windows sugeriu e sem passar da
    /// tela de lá. `None`: já está mudando.
    pub fn rescale(&mut self, dpi: u32, suggested: &RECT) -> Option<RECT> {
        self.scale = (dpi as f32 / 96.0).max(0.5);
        if self.rescaling {
            return None;
        }
        self.rescaling = true;
        self.before = None;
        let work = work_of(unsafe { MonitorFromRect(suggested, MONITOR_DEFAULTTONEAREST) });
        let (w, h) = View::fit(self.want, self.scale, room(&work));
        self.placed = (w, h);
        let (left, top) = (suggested.left, suggested.top);
        Some(RECT { left, top, right: left + w, bottom: top + h })
    }

    /// A janela já está no lugar novo.
    pub fn rescaled(&mut self) {
        self.rescaling = false;
    }
}

fn work_of(monitor: HMONITOR) -> RECT {
    let mut mi: MONITORINFO = unsafe { zeroed() };
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    unsafe { GetMonitorInfoW(monitor, &mut mi) };
    mi.rcWork
}

/// Largura e altura.
fn room(rc: &RECT) -> (i32, i32) {
    (rc.right - rc.left, rc.bottom - rc.top)
}

impl Drop for PanelWin {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.hwnd, TIMER);
            if !self.dib.is_null() {
                DeleteObject(self.dib as HGDIOBJ);
            }
            DeleteDC(self.mem_dc);
            DestroyWindow(self.hwnd);
        }
    }
}

/// Deixa os menus do app (o do ícone e o do clique direito) escuros, como os do Explorer no
/// tema escuro. Usa funções sem nome do uxtheme (Windows 10 1903 em diante); em versões sem elas,
/// não faz nada e o menu continua claro.
pub fn dark_menus(owner: HWND) {
    // antes do Windows 10 1903 esses números são outras funções (ou não existem)
    if system::windows_build() < 18362 {
        return;
    }
    unsafe {
        let lib = LoadLibraryW(wide("uxtheme.dll").as_ptr());
        if lib.is_null() {
            return;
        }
        let ordinal = |n: usize| GetProcAddress(lib, n as *const u8);
        // 135: SetPreferredAppMode(ForceDark = 2); 133: AllowDarkModeForWindow; 136: FlushMenuThemes
        if let Some(f) = ordinal(135) {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            set_mode(2);
        }
        if let Some(f) = ordinal(133) {
            let allow: unsafe extern "system" fn(HWND, i32) -> i32 = std::mem::transmute(f);
            allow(owner, 1);
        }
        if let Some(f) = ordinal(136) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(f);
            flush();
        }
    }
}
