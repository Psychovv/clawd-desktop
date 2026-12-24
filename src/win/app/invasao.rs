//! A invasão no Windows: quando começa e quando vai embora, uma janelinha por criatura (e por
//! efeito), os cliques, o biscoito roubado e o recorde. A regra do jogo fica em `crate::invasion`.
//!
//! As janelinhas só existem enquanto a invasão dura. As dos corpos pegam clique nos pixels
//! desenhados; as dos efeitos deixam o clique passar sempre. Nenhuma rouba o foco.

use super::*;
use crate::invasion::draw::Piece;
use crate::invasion::when::{Signs, Surprise};
use crate::invasion::{Around, Event as Happened, Invasion, Kind as Foe, Loot};
use crate::sound::Sound;

/// De quanto em quanto tempo olha se é hora de uma de surpresa.
const CHECK_MS: u64 = 1000;
/// Teclas por segundo que contam como estar digitando.
const TYPING: f32 = 1.0;

/// Tudo da invasão que o app guarda (quase nada, quando não tem uma).
#[derive(Default)]
pub(super) struct Invasions {
    run: Option<Run>,
    surprise: Surprise,
    checked: u64,
}

struct Run {
    game: Invasion,
    wins: Vec<PieceWin>,
    /// Biscoitos da tela que estão com o Gatuno: a janela dele, escondida.
    stash: Vec<(u64, ToyWin)>,
    top_at: u64,
}

impl Invasions {
    /// Tem uma rolando (a fumacinha do fim não conta).
    pub(super) fn on(&self) -> bool {
        self.run.as_ref().is_some_and(|r| !r.game.leaving())
    }

    /// Ainda tem janelinha na tela: o relógio continua rápido.
    pub(super) fn busy(&self) -> bool {
        self.run.is_some()
    }

    pub(super) fn hwnds(&self) -> impl Iterator<Item = HWND> + '_ {
        self.run.iter().flat_map(|r| r.wins.iter().map(|w| w.hwnd))
    }
}

impl App {
    /// O que está acontecendo agora que não combina com invasão.
    fn invasion_signs(&self, now: u64) -> Signs {
        let sim = &self.home.sim;
        Signs {
            paused: self.cfg.paused,
            fullscreen: self.fullscreen,
            meeting: sim.senses.meeting,
            focus: self.focus.is_some(),
            silent: self.cfg.silent,
            still: self.cfg.reduced,
            game: self.duel.is_some() || self.war.is_some() || self.watch.is_some() || self.tourney.as_ref().is_some_and(|t| !t.over()),
            invite: self.duel_in.is_some() || self.duel_out.is_some() || self.war_in.is_some() || self.war_out.is_some(),
            calling: sim.calling(now) || self.ponto.nagging(),
            busy: self.away.is_some() || sim.is_away() || self.trip.is_some() || self.fight.is_some() || self.fight_wait.is_some() || self.playing.is_some() || self.tower.is_some(),
        }
    }

    /// Por que o botão do painel não funciona agora (`None`: funciona).
    pub(super) fn invasion_no(&self) -> Option<&'static str> {
        self.invasion_signs(self.now()).why()
    }

    /// Painel e menu: começa uma agora, ou encerra a que está rolando.
    pub(super) fn toggle_invasion(&mut self) {
        let now = self.now();
        if self.invasion.on() {
            self.stop_invasion(now);
            self.home.sim.chat("podem ir embora! 👋", now);
        } else if let Some(why) = self.invasion_no() {
            self.home.sim.say(&format!("agora não dá: {why}"), now);
        } else {
            self.start_invasion(now);
        }
        self.redraw_panel(false);
    }

    fn start_invasion(&mut self, now: u64) {
        self.drop_invasion(now);
        let seed = now ^ (((self.rng.next() * 1e9) as u64) << 8);
        let game = Invasion::start(&mut self.home.sim, seed, now);
        self.invasion.run = Some(Run { game, wins: Vec::new(), stash: Vec::new(), top_at: now });
        self.invasion.surprise.again(&mut self.rng, now);
        self.set_timer(16);
    }

    /// Manda todo mundo embora: param na hora, e só sobra a fumacinha.
    pub(super) fn stop_invasion(&mut self, now: u64) {
        let Some(mut run) = self.invasion.run.take() else { return };
        let events = run.game.call_off(&mut self.home.sim, now);
        self.invasion_events(&mut run, events, false, now);
        self.invasion.run = Some(run);
    }

    /// Fecha tudo sem nem a fumacinha (tela cheia, pausa, ou começou um duelo).
    pub(super) fn drop_invasion(&mut self, now: u64) {
        if self.invasion.run.is_none() {
            return;
        }
        self.stop_invasion(now);
        self.invasion.run = None;
        self.sync_own();
        self.redraw_panel(false);
    }

    /// Um passo: a que está rolando, ou a hora da próxima de surpresa.
    pub(super) fn run_invasion(&mut self, now: u64) {
        let typing = self.home.sim.senses.typing >= TYPING;
        if typing {
            self.invasion.surprise.typed(now);
        }
        if self.invasion.run.is_none() {
            if self.cfg.invasions && now >= self.invasion.checked + CHECK_MS {
                self.surprise_invasion(now);
            }
            return;
        }
        if self.invasion.on() && self.invasion_signs(now).why().is_some() {
            self.stop_invasion(now);
            self.redraw_panel(false);
        }
        let around = Around {
            cookies: self
                .toys
                .iter()
                .filter(|t| t.toy.kind == crate::toys::Kind::Cookie && t.toy.resting && !t.toy.gone && !t.toy.dragging())
                .map(|t| (t.hwnd as u64, t.toy.center().0, t.toy.y))
                .collect(),
            pocket: (0..self.cfg.collection.len() as u8).filter(|&i| self.cfg.collection[i as usize] > 0).collect(),
            typing,
        };
        let Some(mut run) = self.invasion.run.take() else { return };
        let events = run.game.tick(&mut self.home.sim, &self.desk, &around, now);
        self.invasion_events(&mut run, events, true, now);
        if run.game.done() {
            drop(run);
            self.sync_own();
            self.redraw_panel(false);
            return;
        }
        let (had, fresh) = (run.wins.len(), run.draw());
        if now >= run.top_at + 2000 {
            run.top_at = now;
            for w in &run.wins {
                w.keep_on_top();
            }
        }
        if fresh || run.top_at == now {
            // janela nova nasce por cima: o Clawd (e o balão dele) fica na frente
            self.home.keep_on_top();
        }
        let grew = run.wins.len() != had;
        self.invasion.run = Some(run);
        if grew {
            self.sync_own();
        }
    }

    fn surprise_invasion(&mut self, now: u64) {
        self.invasion.checked = now;
        let mut signs = self.invasion_signs(now);
        // reunião avisada e ainda não aberta: não é hora de surpresa
        signs.calling |= self.join.as_ref().is_some_and(|j| now < j.1);
        // nem no meio de um filme ou de um pulo
        signs.busy |= self.home.sim.senses.video || !self.home.sim.settled();
        let idle = self.desk.idle_ms();
        if self.invasion.surprise.due(true, &signs, idle, &mut self.rng, now) {
            self.start_invasion(now);
            self.redraw_panel(false);
        }
    }

    /// Chave do painel.
    pub(super) fn toggle_surprise(&mut self) {
        self.cfg.invasions = !self.cfg.invasions;
        self.cfg.save();
        // desligou e ligou: sorteia de novo
        self.invasion.surprise = Surprise::default();
        if self.cfg.invasions {
            let now = self.now();
            self.home.sim.chat("vou ficar de olho! 👀", now);
        }
    }

    /// Sons, biscoito que some e volta, recorde. `talk`: falso quando foi interrompida (o balão
    /// pode estar com um lembrete).
    fn invasion_events(&mut self, run: &mut Run, events: Vec<Happened>, talk: bool, now: u64) {
        for e in events {
            match e {
                Happened::Struck { click: Some(n) } => self.sfx = Some(Sound::Juggle(n.min(12))),
                Happened::Struck { click: None } | Happened::Hurt | Happened::Quake => self.sfx = Some(Sound::Hit),
                Happened::Cleared(_) | Happened::Down(Foe::King) => self.sfx = Some(Sound::Basket),
                Happened::Down(_) | Happened::Wave { .. } => {}
                Happened::Stole(Loot::Cookie(key)) => {
                    if let Some(i) = self.toys.iter().position(|t| t.hwnd as u64 == key) {
                        let mut t = self.toys.remove(i);
                        t.hide();
                        run.stash.push((key, t));
                    }
                }
                Happened::Back { loot: Loot::Cookie(key), x, y } => {
                    if let Some(i) = run.stash.iter().position(|s| s.0 == key) {
                        let (_, mut t) = run.stash.remove(i);
                        t.toy.x = x - t.toy.size().0 / 2.0;
                        t.toy.y = y;
                        t.toy.resting = false;
                        self.toys.push(t);
                    }
                }
                // da coleção é só o susto: no config ela nem mudou
                Happened::Stole(_) | Happened::Back { .. } => {}
                Happened::Over { waves, .. } => {
                    self.home.sim.life.play(now);
                    if waves > self.cfg.invasion_best {
                        self.cfg.invasion_best = waves;
                        self.cfg.save();
                        self.sfx = Some(Sound::Record);
                        if talk {
                            self.home.sim.say(&format!("recorde: {waves} {}! 🏆", if waves == 1 { "onda" } else { "ondas" }), now);
                        }
                    }
                }
            }
        }
    }

    /// Clicou numa janelinha da invasão? (Nas criaturas, bate.)
    pub(super) fn invasion_click(&mut self, hwnd: HWND, now: u64) -> bool {
        let Some(run) = self.invasion.run.as_mut() else { return false };
        let Some(w) = run.wins.iter().find(|w| w.hwnd == hwnd) else { return false };
        if let Some(id) = w.id {
            run.game.click(id, &mut self.home.sim, now);
        }
        true
    }
}

impl Run {
    /// Uma janelinha para cada pecinha: as que sobram ficam escondidas para a próxima. Devolve se
    /// alguma apareceu agora.
    fn draw(&mut self) -> bool {
        let pieces = self.game.pieces();
        for w in self.wins.iter_mut() {
            if !pieces.iter().any(|p| w.shows(p)) {
                w.hide();
            }
        }
        let mut fresh = false;
        for p in &pieces {
            let i = self.wins.iter().position(|w| w.shows(p)).or_else(|| self.wins.iter().position(|w| w.id.is_none() && w.solid == p.solid));
            let i = match i {
                Some(i) => i,
                None => {
                    let Some(w) = PieceWin::new(p.solid) else { continue };
                    self.wins.push(w);
                    self.wins.len() - 1
                }
            };
            fresh |= self.wins[i].draw(p);
        }
        fresh
    }
}

/// Janelinha em camadas de uma pecinha.
struct PieceWin {
    hwnd: HWND,
    /// Quem está nela agora (`None`: escondida, livre).
    id: Option<u32>,
    /// Pega clique; as outras deixam passar para o que estiver embaixo.
    solid: bool,
    canvas: Canvas,
    mem_dc: HDC,
    dib: HBITMAP,
    bits: *mut u32,
    dib_size: (i32, i32),
    last: (u64, i32, i32),
}

impl PieceWin {
    fn new(solid: bool) -> Option<PieceWin> {
        let hwnd = clawd_window();
        if hwnd.is_null() {
            return None;
        }
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_ACCEPTFILES as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, if solid { ex } else { ex | WS_EX_TRANSPARENT as isize });
        }
        Some(PieceWin { hwnd, id: None, solid, canvas: Canvas::new(1, 1), mem_dc: unsafe { CreateCompatibleDC(null_mut()) }, dib: null_mut(), bits: null_mut(), dib_size: (0, 0), last: (0, 0, 0) })
    }

    fn shows(&self, p: &Piece) -> bool {
        self.id == Some(p.id) && self.solid == p.solid
    }

    fn hide(&mut self) {
        if self.id.take().is_some() {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }

    /// Devolve se ela apareceu agora.
    fn draw(&mut self, p: &Piece) -> bool {
        p.draw(&mut self.canvas);
        let (w, h) = (self.canvas.w as i32, self.canvas.h as i32);
        let (left, top) = p.corner();
        let fp = self.canvas.fingerprint();
        let fresh = self.id.is_none();
        if !fresh && self.last == (fp, left, top) {
            return false;
        }
        self.last = (fp, left, top);
        unsafe {
            if self.dib_size != (w, h) {
                let mut bmi: BITMAPINFO = zeroed();
                bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = w;
                bmi.bmiHeader.biHeight = -h;
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                bmi.bmiHeader.biCompression = BI_RGB;
                let mut bits: *mut c_void = null_mut();
                let dib = CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                if dib.is_null() {
                    return false;
                }
                SelectObject(self.mem_dc, dib as HGDIOBJ);
                if !self.dib.is_null() {
                    DeleteObject(self.dib as HGDIOBJ);
                }
                (self.dib, self.bits, self.dib_size) = (dib, bits as *mut u32, (w, h));
            }
            std::ptr::copy_nonoverlapping(self.canvas.px.as_ptr(), self.bits, self.canvas.px.len());
            let (pos, size, src) = (POINT { x: left, y: top }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(self.hwnd, null_mut(), &pos, &size, self.mem_dc, &src, 0, &blend, ULW_ALPHA);
            if fresh {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
        self.id = Some(p.id);
        fresh
    }

    fn keep_on_top(&self) {
        if self.id.is_some() {
            unsafe {
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
        }
    }
}

impl Drop for PieceWin {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.mem_dc);
            if !self.dib.is_null() {
                DeleteObject(self.dib as HGDIOBJ);
            }
            DestroyWindow(self.hwnd);
        }
    }
}
