//! O painel do Clawd: janela de configurações escura e minimalista, com abas na lateral
//! (aparência e skins, comportamento, lembretes, online, duelo e sistema). Aqui fica só o desenho
//! e onde cada clique cai; quem abre a janela e faz o que foi clicado é `win/panel_win.rs`.
//!
//! Tudo é medido em "pontos" (pixels a 100% de zoom) e multiplicado pela escala do monitor.

use crate::behavior::Action;
use crate::canvas::{Canvas, Mask};
use crate::netcheck::{Check, Level};
use crate::render::TextRaster;
use crate::skins::{self, Record};
use crate::sprite::{self, Kind, Painter, Skin};
use crate::war::{self, Rules};

/// Tamanho do cartão (a janela tem ainda a sombra em volta).
pub const W: f32 = 780.0;
pub const H: f32 = 584.0;
/// Espaço da sombra em volta do cartão.
const MARGIN: f32 = 16.0;
const SIDEBAR: f32 = 212.0;
/// Coluna do conteúdo.
const CX: f32 = SIDEBAR + 32.0;
const CW: f32 = W - SIDEBAR - 64.0;
/// Onde começa o conteúdo de cada aba (abaixo do título).
const TOP: f32 = 100.0;
/// Faixa de cima por onde dá para arrastar a janela.
const GRAB_H: f32 = 84.0;
const RADIUS: f32 = 14.0;
const ROW: f32 = 60.0;

const SHADOW: u32 = 0x0a000000;
const BG: u32 = 0xff262624;
const SIDE_BG: u32 = 0xff1f1e1d;
const CARD: u32 = 0xff2f2f2c;
const BORDER: u32 = 0xff3e3d39;
const HOVER: u32 = 0xff383835;
const SELECTED: u32 = 0xff3a3936;
const TEXT: u32 = 0xfff5f4ef;
const MUTED: u32 = 0xffa8a59b;
const FAINT: u32 = 0xff6f6d66;
const ACCENT: u32 = 0xffd97757;
const ACCENT_HOVER: u32 = 0xffe58b6d;
const TRACK_OFF: u32 = 0xff57554f;
const TRACK_OFF_HOVER: u32 = 0xff66645d;
const KNOB: u32 = 0xfffaf9f5;
const BUTTON: u32 = 0xff3b3a37;
const BUTTON_HOVER: u32 = 0xff474642;
const DANGER: u32 = 0xfff2867a;
const GREEN: u32 = 0xff5fc48a;
const YELLOW: u32 = 0xffe5b454;
const DIM: u32 = 0xa82f2f2c;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Look,
    Behavior,
    Fun,
    Collection,
    Reminders,
    Online,
    Duel,
    War,
    Team,
    Medals,
    System,
}

pub const TABS: [Tab; 11] = [Tab::Look, Tab::Behavior, Tab::Fun, Tab::Collection, Tab::Medals, Tab::Reminders, Tab::Online, Tab::Team, Tab::Duel, Tab::War, Tab::System];

impl Tab {
    pub fn name(self) -> &'static str {
        match self {
            Tab::Look => "Aparência",
            Tab::Behavior => "Comportamento",
            Tab::Fun => "Diversão",
            Tab::Collection => "Coleção",
            Tab::Reminders => "Lembretes",
            Tab::Online => "Online",
            Tab::Duel => "Duelo",
            Tab::War => "Guerra",
            Tab::Team => "Equipe",
            Tab::Medals => "Conquistas",
            Tab::System => "Sistema",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Tab::Look => "O bichinho, a cor, o tamanho e as skins que você liberou.",
            Tab::Behavior => "Como o Clawd se mexe e fala pela tela.",
            Tab::Fun => "Brincadeiras, enfeites de época e seus recordes.",
            Tab::Collection => "Coisinhas que ele achou pela tela.",
            Tab::Reminders => "Avisos de ponto, água e reuniões.",
            Tab::Online => "Colegas na mesma rede: visitas, batalhas e duelos.",
            Tab::Duel => "Seu placar, o treino, o torneio e os controles da luta.",
            Tab::War => "Dois times, por turnos, numa janelinha. Escolha o mapa e contra quem.",
            Tab::Team => "O placar dos colegas na rede. Dá para assistir aos duelos deles.",
            Tab::Medals => "Medalhas pelas coisas que vocês fazem juntos.",
            Tab::System => "Agentes de IA, inicialização e atualizações.",
        }
    }
}

/// Chaves de liga/desliga.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Paused,
    Still,
    Monitors,
    Silent,
    Whip,
    React,
    Ponto,
    Saude,
    Meetings,
    Online,
    AutoVisit,
    Battle,
    Autostart,
    Seasons,
    Castle,
    Troll,
    Sounds,
}

/// O que um clique faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Tab(Tab),
    Close,
    /// Posição em `sprite::KINDS`.
    Kind(usize),
    /// Posição em `sprite::COLORS`.
    Color(usize),
    /// Tamanho (2 a 5, ou 8 = Troll).
    Size(u8),
    /// 0 = nenhuma; depois a posição em `sprite::SKINS` + 1.
    Skin(usize),
    Toggle(Switch),
    /// Treino contra o computador com tantos rounds.
    Practice(u8),
    QuitDuel,
    Name,
    AddIp,
    Visit(u64),
    Duel(u64),
    Connect,
    Disconnect,
    /// Procurar atualização ou instalar a que achou.
    Update,
    Quit,
    /// Dar um biscoito (cai perto dele).
    Cookie,
    /// Pôr ou tirar a cesta de basquete.
    Hoop,
    /// Torneio de 4 ou 8 (0 = sair do torneio).
    Tourney(u8),
    /// Guerra: mapa (0 = sorteado, depois a posição em `warmap::MAPS` + 1), tamanho da janela, jogar
    /// contra o computador (0 a 2), chamar um colega e sair.
    WarMap(u8),
    WarSize(u8),
    War(u8),
    WarAsk(u64),
    QuitWar,
    /// Jogar no mapa do dia.
    WarDaily,
    /// Jogar (0) ou regras e nomes (1).
    WarPage(u8),
    /// Regra (posição em `war::RULES`) e a opção; voltar às normais; os nomes do time.
    WarRule(u8, u8),
    WarRulesReset,
    WarNames,
    /// Assistir ao duelo de um colega (0 = parar de assistir).
    Watch(u64),
    /// Começar ou parar o modo foco (pomodoro).
    Focus,
    /// Testar a conexão, e o que dá para fazer com o resultado.
    NetTest,
    NetFix,
    NetCopy,
    NetBack,
}

/// Posição do mapa do dia na aba Guerra (depois do sorteado e dos mapas).
pub const WAR_DAILY: u8 = crate::warmap::MAPS.len() as u8 + 1;
/// E a da sua tela (no fim, para a configuração antiga continuar valendo).
pub const WAR_DESK: u8 = WAR_DAILY + 1;

/// Uma linha do placar da equipe.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TeamRow {
    pub name: String,
    pub wins: u32,
    pub juggle: u32,
    pub hoop: u32,
    pub titles: u32,
    /// Guerras contra colegas: ganhas e perdidas.
    pub war: u32,
    pub war_losses: u32,
    /// É você.
    pub me: bool,
    /// Está num duelo que dá para assistir (id de quem roda o duelo).
    pub watch: Option<u64>,
}

/// Uma linha do placar do mapa do dia.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DailyRow {
    pub name: String,
    pub score: u32,
    pub me: bool,
}

/// Um colega na lista do painel.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Peer {
    pub name: String,
    /// IP e o que está acontecendo ("seu Clawd está lá").
    pub detail: String,
    /// Só tem quando está online.
    pub id: Option<u64>,
}

/// O teste de conexão na aba Online.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct NetTest {
    pub busy: bool,
    pub checks: Vec<Check>,
    /// Dá para resolver com "Liberar no firewall".
    pub can_fix: bool,
}

/// Tudo que o painel mostra (uma foto das configurações, tirada a cada quadro).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct State {
    pub version: String,
    pub status: String,
    pub paused: bool,
    pub still: bool,
    pub monitors: bool,
    pub silent: bool,
    pub whip: bool,
    pub react: bool,
    pub ponto: bool,
    pub saude: bool,
    pub meetings: bool,
    pub cal_lines: Vec<String>,
    pub size: u8,
    pub color: usize,
    pub kind: Kind,
    pub skin: Skin,
    pub record: Record,
    pub online: bool,
    pub online_line: String,
    pub name: String,
    pub auto_visit: bool,
    pub battle: bool,
    pub people: Vec<Peer>,
    /// "192.168.0.36", para passar ao colega.
    pub my_ip: String,
    /// Por que o modo online não ligou da última vez.
    pub net_error: Option<Check>,
    /// Teste de conexão aberto (toma o lugar da lista de colegas).
    pub net_test: Option<NetTest>,
    /// Pode chamar colega para duelo agora (nada de luta ou convite no meio).
    pub can_duel: bool,
    pub dueling: bool,
    /// Guerra acontecendo, o mapa escolhido (0 = sorteado) e o tamanho da janela.
    pub warring: bool,
    pub war_map: u8,
    pub war_size: u8,
    /// Parte aberta da aba, as regras, os nomes do time e em que mapa cai o de hoje (posição em `MAPS`).
    pub war_page: u8,
    pub war_rules: Rules,
    pub war_names: [String; war::MAX_TEAM],
    pub war_today: u8,
    /// Placar do mapa de hoje, do maior para o menor.
    pub war_scores: Vec<DailyRow>,
    pub agents_busy: bool,
    pub autostart: bool,
    pub update_busy: bool,
    pub newer: Option<String>,
    /// Recorde de embaixadinhas.
    pub juggle_best: u32,
    /// Enfeites de datas comemorativas e o de agora ("" quando não tem).
    pub seasons: bool,
    pub season_now: &'static str,
    /// Jeito dele, fome, sono e alegria (0..1) e biscoitos comidos.
    pub personality: &'static str,
    pub needs: (f32, f32, f32),
    pub cookies: u32,
    /// Cesta na tela, recorde de cestas seguidas e total.
    pub hoop: bool,
    pub hoop_best: u32,
    pub baskets: u32,
    /// Quantas de cada coisinha (`toys::ITEMS`) ele já achou.
    pub collection: [u32; 10],
    /// Com quem ele mais brinca (memória dos colegas).
    pub best_friend: String,
    /// Recorde da embaixadinha em dupla.
    pub duo_best: u32,
    /// Castelinho (e quantos blocos tem hoje) e modo troll.
    pub castle: bool,
    pub castle_level: u8,
    pub troll: bool,
    pub sounds: bool,
    /// Placar da equipe (você incluído), do mais vitorioso para o menos.
    pub team: Vec<TeamRow>,
    /// Assistindo a um duelo agora.
    pub watching: bool,
    /// Como está o torneio ("" sem torneio) e se ainda está rolando.
    pub tourney: String,
    pub tourney_on: bool,
    /// Conquistas ganhas (ids de `achievements::ALL`).
    pub achieved: Vec<String>,
    /// Modo foco: trabalhando (true) ou na pausa, e segundos que faltam.
    pub focus: Option<(bool, u64)>,
    /// Resumo do dia dos agentes ("" sem nada ainda).
    pub agent_line: String,
}

impl State {
    fn on(&self, sw: Switch) -> bool {
        match sw {
            Switch::Paused => self.paused,
            Switch::Still => self.still,
            Switch::Monitors => self.monitors,
            Switch::Silent => self.silent,
            Switch::Whip => self.whip,
            Switch::React => self.react,
            Switch::Ponto => self.ponto,
            Switch::Saude => self.saude,
            Switch::Meetings => self.meetings,
            Switch::Online => self.online,
            Switch::AutoVisit => self.auto_visit,
            Switch::Battle => self.battle,
            Switch::Autostart => self.autostart,
            Switch::Seasons => self.seasons,
            Switch::Castle => self.castle,
            Switch::Troll => self.troll,
            Switch::Sounds => self.sounds,
        }
    }

    fn body(&self) -> u32 {
        sprite::COLORS.get(self.color).map_or(sprite::ORANGE, |c| c.1)
    }
}

/// O que muda só na janela: aba, o que está embaixo do mouse e o relógio das animações.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ui {
    pub tab: Tab,
    pub hover: Option<Act>,
    pub t: u64,
}

impl Ui {
    /// Muda só quando precisa redesenhar (na aba Aparência os bichinhos se mexem).
    pub fn frame(&self) -> u64 {
        if self.tab == Tab::Look {
            self.t / 66
        } else {
            0
        }
    }
}

/// Onde dá para clicar, em pixels da janela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub act: Act,
}

/// Tamanho da janela (cartão e sombra) em pixels.
pub fn size(scale: f32) -> (i32, i32) {
    (((W + 2.0 * MARGIN) * scale).ceil() as i32, ((H + 2.0 * MARGIN) * scale).ceil() as i32)
}

pub fn hit_at(hits: &[Hit], x: i32, y: i32) -> Option<Act> {
    hits.iter().rev().find(|h| x >= h.x0 && x < h.x1 && y >= h.y0 && y < h.y1).map(|h| h.act)
}

/// Dá para arrastar a janela por aqui? (a faixa de cima, fora dos botões)
pub fn grab(scale: f32, hits: &[Hit], x: i32, y: i32) -> bool {
    let (lx, ly) = (x as f32 / scale - MARGIN, y as f32 / scale - MARGIN);
    (0.0..W).contains(&lx) && (0.0..GRAB_H).contains(&ly) && hit_at(hits, x, y).is_none()
}

/// Ponto dentro do cartão (fora da sombra)?
#[cfg(test)]
fn inside(scale: f32, x: i32, y: i32) -> bool {
    let (lx, ly) = (x as f32 / scale - MARGIN, y as f32 / scale - MARGIN);
    (0.0..W).contains(&lx) && (0.0..H).contains(&ly)
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Primary,
    Secondary,
    Danger,
}

struct Ctx<'a, T: TextRaster> {
    c: &'a mut Canvas,
    s: f32,
    text: &'a mut T,
    ui: &'a Ui,
    hits: Vec<Hit>,
}

impl<T: TextRaster> Ctx<'_, T> {
    /// Ponto do cartão → pixel da janela.
    fn d(&self, v: f32) -> f32 {
        (MARGIN + v) * self.s
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32) {
        let (x0, y0, x1, y1) = (self.d(x), self.d(y), self.d(x + w), self.d(y + h));
        self.c.fill_round(x0, y0, x1, y1, r * self.s, color);
    }

    /// Retângulo com borda de 1 pixel.
    #[allow(clippy::too_many_arguments)]
    fn framed(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: u32, border: u32) {
        self.rect(x, y, w, h, r, border);
        let (x0, y0, x1, y1) = (self.d(x) + 1.0, self.d(y) + 1.0, self.d(x + w) - 1.0, self.d(y + h) - 1.0);
        self.c.fill_round(x0, y0, x1, y1, (r * self.s - 1.0).max(0.0), fill);
    }

    /// Linha fina horizontal.
    fn line(&mut self, x: f32, y: f32, w: f32, color: u32) {
        let (x0, x1, y0) = (self.d(x).round() as i32, self.d(x + w).round() as i32, self.d(y).round() as i32);
        self.c.fill(x0, y0, x1, y0 + 1, color);
    }

    fn mask(&mut self, s: &str, px: f32, bold: bool, max_w: Option<f32>) -> Mask {
        let size = (px * self.s).round().max(6.0) as i32;
        let max = max_w.map_or(4000, |w| (w * self.s).round().max(8.0) as i32);
        self.text.styled(s, size, max, bold)
    }

    /// Largura e altura do texto, em pontos.
    fn measure(&mut self, s: &str, px: f32, bold: bool) -> (f32, f32) {
        let m = self.mask(s, px, bold, None);
        (m.w as f32 / self.s, m.h as f32 / self.s)
    }

    /// Texto com o topo em `y`. Devolve a largura e a altura, em pontos.
    #[allow(clippy::too_many_arguments)]
    fn write(&mut self, s: &str, x: f32, y: f32, px: f32, color: u32, bold: bool, max_w: Option<f32>) -> (f32, f32) {
        let m = self.mask(s, px, bold, max_w);
        let (dx, dy) = (self.d(x).round() as i32, self.d(y).round() as i32);
        self.c.blit_mask(dx, dy, &m, color);
        (m.w as f32 / self.s, m.h as f32 / self.s)
    }

    /// Texto centralizado na altura `cy`.
    fn write_mid(&mut self, s: &str, x: f32, cy: f32, px: f32, color: u32, bold: bool) -> f32 {
        let m = self.mask(s, px, bold, None);
        let (dx, dy) = (self.d(x).round() as i32, (self.d(cy) - m.h as f32 / 2.0).round() as i32);
        self.c.blit_mask(dx, dy, &m, color);
        m.w as f32 / self.s
    }

    /// Texto centralizado nos dois sentidos em volta de (cx, cy).
    fn write_center(&mut self, s: &str, cx: f32, cy: f32, px: f32, color: u32, bold: bool) {
        let m = self.mask(s, px, bold, None);
        let dx = (self.d(cx) - m.w as f32 / 2.0).round() as i32;
        let dy = (self.d(cy) - m.h as f32 / 2.0).round() as i32;
        self.c.blit_mask(dx, dy, &m, color);
    }

    fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, act: Act) {
        let (x0, y0, x1, y1) = (self.d(x).round() as i32, self.d(y).round() as i32, self.d(x + w).round() as i32, self.d(y + h).round() as i32);
        self.hits.push(Hit { x0, y0, x1, y1, act });
    }

    fn hovered(&self, act: Act) -> bool {
        self.ui.hover == Some(act)
    }

    /// Botão com o texto; devolve a largura. `enabled` falso: apagado e sem clique.
    fn button(&mut self, x: f32, y: f32, label: &str, look: Look, act: Act, enabled: bool) -> f32 {
        let h = 32.0;
        let w = self.button_w(label);
        let hover = enabled && self.hovered(act);
        let (bg, fg) = match look {
            Look::Primary => (if hover { ACCENT_HOVER } else { ACCENT }, 0xffffffff),
            Look::Secondary => (if hover { BUTTON_HOVER } else { BUTTON }, TEXT),
            Look::Danger => (if hover { BUTTON_HOVER } else { BUTTON }, DANGER),
        };
        let (bg, fg) = if enabled { (bg, fg) } else { (BUTTON, FAINT) };
        self.rect(x, y, w, h, 8.0, bg);
        self.write_center(label, x + w / 2.0, y + h / 2.0, 13.0, fg, true);
        if enabled {
            self.hit(x, y, w, h, act);
        }
        w
    }

    fn button_w(&mut self, label: &str) -> f32 {
        self.measure(label, 13.0, true).0 + 28.0
    }

    /// Chave de liga/desliga com o lado direito em `right`, no meio da altura `cy`.
    fn switch(&mut self, right: f32, cy: f32, on: bool, hover: bool) {
        let (w, h) = (40.0, 22.0);
        let (x, y) = (right - w, cy - h / 2.0);
        let track = match (on, hover) {
            (true, false) => ACCENT,
            (true, true) => ACCENT_HOVER,
            (false, false) => TRACK_OFF,
            (false, true) => TRACK_OFF_HOVER,
        };
        self.rect(x, y, w, h, h / 2.0, track);
        let k = 16.0;
        let kx = if on { x + w - 3.0 - k } else { x + 3.0 };
        self.rect(kx, cy - k / 2.0, k, k, k / 2.0, KNOB);
    }

    /// Cartão com linhas; devolve o y de cada linha.
    fn card(&mut self, y: f32, rows: &[f32]) -> Vec<f32> {
        let h: f32 = rows.iter().sum();
        self.framed(CX, y, CW, h, 12.0, CARD, BORDER);
        let mut out = Vec::with_capacity(rows.len());
        let mut at = y;
        for (i, rh) in rows.iter().enumerate() {
            if i > 0 {
                self.line(CX + 16.0, at, CW - 32.0, BORDER);
            }
            out.push(at);
            at += rh;
        }
        out
    }

    /// Nome e explicação de uma linha, à esquerda; `room` é quanto sobra antes dos controles.
    fn label(&mut self, y: f32, h: f32, title: &str, about: &str, room: f32) {
        let x = CX + 18.0;
        let max = Some(room.max(80.0));
        let (_, th) = self.measure(title, 14.0, true);
        let am = if about.is_empty() { None } else { Some(self.mask(about, 12.0, false, max)) };
        let ah = am.as_ref().map_or(0.0, |m| m.h as f32 / self.s);
        let gap = if am.is_some() { 2.0 } else { 0.0 };
        let top = y + (h - th - gap - ah) / 2.0;
        self.write(title, x, top, 14.0, TEXT, true, max);
        if let Some(m) = am {
            let (dx, dy) = (self.d(x).round() as i32, self.d(top + th + gap).round() as i32);
            self.c.blit_mask(dx, dy, &m, MUTED);
        }
    }

    /// Linha inteira que liga/desliga ao clicar.
    fn switch_row(&mut self, y: f32, h: f32, title: &str, about: &str, sw: Switch, on: bool) {
        let act = Act::Toggle(sw);
        let hover = self.hovered(act);
        if hover {
            self.rect(CX + 4.0, y + 4.0, CW - 8.0, h - 8.0, 9.0, HOVER);
        }
        self.label(y, h, title, about, CW - 100.0);
        self.switch(CX + CW - 18.0, y + h / 2.0, on, hover);
        self.hit(CX, y, CW, h, act);
    }

    /// Título pequeno de uma seção.
    fn section(&mut self, y: f32, title: &str) {
        self.write(title, CX + 2.0, y, 13.0, MUTED, true, None);
    }

    /// O bichinho desenhado numa caixa (o que passa da caixa é cortado).
    #[allow(clippy::too_many_arguments)]
    fn pet(&mut self, x: f32, y: f32, w: f32, h: f32, zoom: f32, kind: Kind, body: u32, skin: Skin, action: Action, t: u64) {
        let (cw, ch) = ((w * self.s).round().max(1.0) as usize, (h * self.s).round().max(1.0) as usize);
        let mut tmp = Canvas::new(cw, ch);
        let k = zoom * self.s;
        let ox = (cw as f32 - sprite::W * k) / 2.0;
        let oy = ch as f32 - sprite::H * k - 2.0 * self.s;
        {
            let mut p = Painter::new(&mut tmp, ox.round(), oy.round(), k, false);
            p.body = body;
            p.kind = kind;
            p.skin = skin;
            sprite::draw(&mut p, action, t, (0.0, 0.0));
        }
        let (dx, dy) = (self.d(x).round() as i32, self.d(y).round() as i32);
        self.c.draw_over(&tmp, dx, dy);
    }

    /// Cadeado pequeno com o canto de cima/esquerdo em (x, y).
    fn lock(&mut self, x: f32, y: f32, color: u32, bg: u32) {
        self.rect(x + 2.0, y, 8.0, 9.0, 4.0, color);
        self.rect(x + 4.0, y + 2.0, 4.0, 6.0, 2.0, bg);
        self.rect(x, y + 5.0, 12.0, 9.0, 2.5, color);
    }

    /// "X" de fechar, centrado em (cx, cy).
    fn cross(&mut self, cx: f32, cy: f32, r: f32, color: u32) {
        let steps = (r * 2.0 * self.s).ceil() as i32 * 2;
        let t = 0.75;
        for i in 0..=steps {
            let q = -r + 2.0 * r * i as f32 / steps as f32;
            self.rect(cx + q - t, cy + q - t, 2.0 * t, 2.0 * t, t, color);
            self.rect(cx + q - t, cy - q - t, 2.0 * t, 2.0 * t, t, color);
        }
    }

    /// Tecla desenhada ("J"); devolve a largura.
    fn key(&mut self, x: f32, cy: f32, label: &str) -> f32 {
        let (tw, _) = self.measure(label, 12.0, true);
        let w = (tw + 12.0).max(22.0);
        self.framed(x, cy - 11.0, w, 22.0, 5.0, BUTTON, 0xff4b4a46);
        self.write_center(label, x + w / 2.0, cy, 12.0, TEXT, true);
        w
    }

    /// Controle segmentado (várias opções, uma escolhida).
    fn segments(&mut self, x: f32, y: f32, options: &[(&str, Act, bool)]) {
        let h = 30.0;
        let widths: Vec<f32> = options.iter().map(|(l, _, _)| self.measure(l, 13.0, true).0 + 26.0).collect();
        let total: f32 = widths.iter().sum::<f32>() + 6.0;
        self.rect(x, y, total, h, 9.0, SIDE_BG);
        let mut at = x + 3.0;
        for ((label, act, on), w) in options.iter().zip(widths) {
            let hover = self.hovered(*act);
            if *on {
                self.rect(at, y + 3.0, w, h - 6.0, 7.0, BUTTON_HOVER);
            } else if hover {
                self.rect(at, y + 3.0, w, h - 6.0, 7.0, HOVER);
            }
            self.write_center(label, at + w / 2.0, y + h / 2.0, 13.0, if *on || hover { TEXT } else { MUTED }, true);
            if !*on {
                self.hit(at, y, w, h, *act);
            }
            at += w;
        }
    }
}

/// Desenha o painel inteiro em `canvas` (que muda de tamanho se precisar) e devolve onde dá para
/// clicar. `backdrop` guarda o fundo (sombra, cartão, lateral), que só muda com a escala.
pub fn draw(canvas: &mut Canvas, backdrop: &mut Canvas, scale: f32, st: &State, ui: &Ui, text: &mut impl TextRaster) -> Vec<Hit> {
    let (w, h) = size(scale);
    if backdrop.w != w as usize || backdrop.h != h as usize {
        backdrop.resize(w as usize, h as usize);
        paint_backdrop(backdrop, scale);
    }
    if canvas.w != w as usize || canvas.h != h as usize {
        canvas.resize(w as usize, h as usize);
    }
    canvas.px.copy_from_slice(&backdrop.px);
    let mut cx = Ctx { c: canvas, s: scale, text, ui, hits: Vec::new() };

    sidebar(&mut cx, st);

    // título da aba e o X
    let tab = ui.tab;
    cx.write(tab.name(), CX, 30.0, 22.0, TEXT, true, None);
    cx.write(tab.about(), CX, 62.0, 13.0, MUTED, false, Some(CW));
    let (bx, by, bs) = (W - 48.0, 18.0, 30.0);
    let close_hover = cx.hovered(Act::Close);
    if close_hover {
        cx.rect(bx, by, bs, bs, 8.0, HOVER);
    }
    cx.cross(bx + bs / 2.0, by + bs / 2.0, 5.5, if close_hover { TEXT } else { MUTED });
    cx.hit(bx, by, bs, bs, Act::Close);

    match tab {
        Tab::Look => look(&mut cx, st),
        Tab::Behavior => behavior(&mut cx, st),
        Tab::Fun => fun(&mut cx, st),
        Tab::Collection => collection(&mut cx, st),
        Tab::Reminders => reminders(&mut cx, st),
        Tab::Online => online(&mut cx, st),
        Tab::Duel => duel(&mut cx, st),
        Tab::War => war(&mut cx, st),
        Tab::Team => team(&mut cx, st),
        Tab::Medals => medals(&mut cx, st),
        Tab::System => system(&mut cx, st),
    }
    cx.hits
}

fn paint_backdrop(c: &mut Canvas, scale: f32) {
    struct NoText;
    impl TextRaster for NoText {
        fn mask(&mut self, _: &str, _: i32, _: i32) -> Mask {
            Mask { w: 1, h: 1, alpha: vec![0] }
        }
    }
    let ui = Ui::default();
    let mut cx = Ctx { c, s: scale, text: &mut NoText, ui: &ui, hits: Vec::new() };
    // sombra suave em volta do cartão
    for i in 0..MARGIN as i32 {
        let g = MARGIN - i as f32;
        cx.rect(-g, -g + 3.0, W + 2.0 * g, H + 2.0 * g, RADIUS + g, SHADOW);
    }
    cx.framed(0.0, 0.0, W, H, RADIUS, BG, BORDER);
    // lateral: mesma borda, cantos redondos só do lado de fora
    cx.rect(1.0 / scale, 1.0 / scale, SIDEBAR, H - 2.0 / scale, RADIUS - 1.0, SIDE_BG);
    cx.rect(SIDEBAR - RADIUS, 1.0 / scale, RADIUS, H - 2.0 / scale, 0.0, SIDE_BG);
    let (sx, sy0, sy1) = (cx.d(SIDEBAR).round() as i32, cx.d(0.0).round() as i32 + 1, cx.d(H).round() as i32 - 1);
    cx.c.fill(sx, sy0, sx + 1, sy1, BORDER);
}

fn sidebar<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let skin = st.skin;
    cx.pet(18.0, 18.0, 52.0, 44.0, 2.2, st.kind, st.body(), skin, Action::Idle, 0);
    cx.write("Clawd", 76.0, 22.0, 17.0, TEXT, true, None);
    cx.write(&format!("versão {}", st.version), 76.0, 44.0, 12.0, MUTED, false, None);

    let mut y = 92.0;
    for tab in TABS {
        let act = Act::Tab(tab);
        let on = cx.ui.tab == tab;
        if on {
            cx.rect(12.0, y, SIDEBAR - 24.0, 33.0, 9.0, SELECTED);
            cx.rect(12.0, y + 8.0, 3.0, 17.0, 1.5, ACCENT);
        } else if cx.hovered(act) {
            cx.rect(12.0, y, SIDEBAR - 24.0, 33.0, 9.0, HOVER);
        }
        cx.write_mid(tab.name(), 28.0, y + 16.5, 14.0, if on { TEXT } else { MUTED }, on);
        if !on {
            cx.hit(12.0, y, SIDEBAR - 24.0, 33.0, act);
        }
        y += 37.0;
    }

    // como ele está agora, embaixo
    let (dot, line) = if st.paused { (FAINT, "Pausado (escondido)".to_string()) } else { (GREEN, st.status.clone()) };
    let m = cx.mask(&line, 12.0, false, Some(SIDEBAR - 56.0));
    let lh = m.h as f32 / cx.s;
    let top = H - 26.0 - lh;
    cx.rect(22.0, top + 6.0, 7.0, 7.0, 3.5, dot);
    let (dx, dy) = (cx.d(36.0).round() as i32, cx.d(top).round() as i32);
    cx.c.blit_mask(dx, dy, &m, MUTED);
}

fn look<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let body = st.body();
    let y = TOP;
    let ch = 196.0;
    cx.framed(CX, y, CW, ch, 12.0, CARD, BORDER);
    // prévia grande, se mexendo
    let (px, py, pw) = (CX + 12.0, y + 12.0, 172.0);
    cx.rect(px, py, pw, ch - 24.0, 10.0, SIDE_BG);
    let cycle = [(Action::Idle, 3200), (Action::Wave, 2400), (Action::Dance, 3200), (Action::Celebrate, 2400)];
    let total: u64 = cycle.iter().map(|c| c.1).sum();
    let mut t = cx.ui.t % total;
    let mut action = Action::Idle;
    for (a, ms) in cycle {
        if t < ms {
            action = a;
            break;
        }
        t -= ms;
    }
    cx.pet(px, py, pw, ch - 46.0, 6.0, st.kind, body, st.skin, action, t);

    let x = px + pw + 22.0;
    cx.write("Bichinho", x, y + 14.0, 12.0, MUTED, true, None);
    let kinds: Vec<(&str, Act, bool)> =
        sprite::KINDS.iter().enumerate().map(|(i, (_, k))| (if *k == Kind::Cat { "Gatinho" } else { "Clawd" }, Act::Kind(i), *k == st.kind)).collect();
    cx.segments(x, y + 34.0, &kinds);

    cx.write("Cor", x, y + 76.0, 12.0, MUTED, true, None);
    for (i, (_, color)) in sprite::COLORS.iter().enumerate() {
        let act = Act::Color(i);
        let (sx, sy, d) = (x + i as f32 * 36.0, y + 96.0, 26.0);
        if i == st.color {
            cx.rect(sx - 4.0, sy - 4.0, d + 8.0, d + 8.0, d / 2.0 + 4.0, TEXT);
            cx.rect(sx - 2.0, sy - 2.0, d + 4.0, d + 4.0, d / 2.0 + 2.0, CARD);
        } else if cx.hovered(act) {
            cx.rect(sx - 4.0, sy - 4.0, d + 8.0, d + 8.0, d / 2.0 + 4.0, BUTTON_HOVER);
            cx.rect(sx - 2.0, sy - 2.0, d + 4.0, d + 4.0, d / 2.0 + 2.0, CARD);
        }
        cx.rect(sx, sy, d, d, d / 2.0, *color);
        if i != st.color {
            cx.hit(sx - 4.0, sy - 4.0, d + 8.0, d + 8.0, act);
        }
    }

    cx.write("Tamanho", x, y + 136.0, 12.0, MUTED, true, None);
    let sizes: Vec<(&str, Act, bool)> = [(2u8, "P"), (3, "M"), (4, "G"), (5, "GG"), (8, "Troll")].iter().map(|(n, l)| (*l, Act::Size(*n), st.size == *n)).collect();
    cx.segments(x, y + 156.0, &sizes);

    // skins
    let sy = y + ch + 22.0;
    cx.write("Skins", CX + 2.0, sy, 15.0, TEXT, true, None);
    let title = skins::title(st.record.wins);
    let summary = format!(
        "{} contra colegas{} · {} no treino · vença duelos, guerras e faça embaixadinhas",
        plural(st.record.wins, "vitória", "vitórias"),
        if title.is_empty() { String::new() } else { format!(" ({title})") },
        st.record.practice_wins
    );
    cx.write(&summary, CX + 2.0, sy + 22.0, 12.0, MUTED, false, Some(CW));

    let (cols, gap) = (5usize, 6.0);
    let tw = (CW - gap * (cols as f32 - 1.0)) / cols as f32;
    let th = 62.0;
    let top = sy + 44.0;
    let all: Vec<Skin> = std::iter::once(Skin::None).chain(sprite::SKINS).collect();
    for (i, skin) in all.iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let (x, y) = (CX + col as f32 * (tw + gap), top + row as f32 * (th + gap));
        let act = Act::Skin(i);
        let on = st.skin == *skin;
        let progress = st.record.progress(*skin);
        let locked = progress.is_some();
        let hover = !locked && !on && cx.hovered(act);
        let fill = if hover { HOVER } else { CARD };
        if on {
            cx.framed(x, y, tw, th, 10.0, fill, ACCENT);
            cx.framed(x + 1.0, y + 1.0, tw - 2.0, th - 2.0, 9.0, fill, ACCENT);
        } else {
            cx.framed(x, y, tw, th, 10.0, fill, BORDER);
        }
        cx.pet(x + 4.0, y + 3.0, tw - 8.0, 32.0, 1.6, st.kind, body, *skin, Action::Idle, cx.ui.t);
        let name = if *skin == Skin::None { "Nenhuma" } else { skin.name() };
        if locked {
            cx.rect(x + 2.0, y + 2.0, tw - 4.0, 34.0, 8.0, DIM);
            cx.lock(x + tw - 20.0, y + 7.0, MUTED, CARD);
        }
        cx.write_center(name, x + tw / 2.0, y + 41.5, 11.5, if locked { MUTED } else { TEXT }, true);
        match progress {
            Some((have, need, what)) => {
                cx.write_center(&format!("{} de {need} {what}", have.min(need)), x + tw / 2.0, y + 53.5, 10.0, FAINT, false);
            }
            None if on => cx.write_center("Usando", x + tw / 2.0, y + 53.5, 10.0, ACCENT, true),
            None => {}
        }
        if !locked && !on {
            cx.hit(x, y, tw, th, act);
        }
    }
}

pub fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn behavior<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let rows = [
        ("Pausar", "Esconde o Clawd até você ligar de novo.", Switch::Paused),
        ("Ficar parado", "Sem andar nem pular pela tela.", Switch::Still),
        ("Pular entre monitores", "Passeia por todas as telas.", Switch::Monitors),
        ("Silencioso", "Sem balões de fala.", Switch::Silent),
        ("Chicote", "Clique nele para ele ir mais rápido.", Switch::Whip),
        ("Reagir aos agentes de IA", "Trabalha junto com o Claude Code, o Cursor e o Codex.", Switch::React),
        ("Sons", "Barulhinhos na embaixadinha, na cesta, nos golpes e nos recordes.", Switch::Sounds),
    ];
    let ys = cx.card(TOP, &[ROW; 7]);
    for ((title, about, sw), y) in rows.into_iter().zip(ys) {
        cx.switch_row(y, ROW, title, about, sw, st.on(sw));
    }
}

fn fun<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let season = if st.season_now.is_empty() { "Gorro no Natal, coelho na Páscoa, chapéu de palha em junho…".to_string() } else { format!("Agora: {}. Também tem Páscoa, festa junina, Halloween…", st.season_now) };
    let castle = if st.castle_level >= crate::toys::CASTLE_BLOCKS {
        "Castelo pronto hoje! 🏰 Arremesse ele em cima para derrubar.".to_string()
    } else {
        format!("Monta um castelinho de blocos ao longo do dia ({} de {}).", st.castle_level, crate::toys::CASTLE_BLOCKS)
    };
    let rows = [
        ("Datas comemorativas", season, Switch::Seasons),
        ("Castelinho", castle, Switch::Castle),
        ("Modo troll 😈", "Minimiza janela, senta no X, empurra… clique nele desfaz.".to_string(), Switch::Troll),
    ];
    let n = rows.len();
    let ys = cx.card(TOP, &vec![ROW; n]);
    for ((title, about, sw), y) in rows.into_iter().zip(ys) {
        cx.switch_row(y, ROW, title, &about, sw, st.on(sw));
    }

    // como ele está e os brinquedos
    let y = TOP + n as f32 * ROW + 20.0;
    let ys = cx.card(y, &[76.0, ROW]);
    let about = if st.personality.is_empty() { String::new() } else { format!("Jeito: {}", st.personality) };
    if !st.best_friend.is_empty() {
        let friend: String = st.best_friend.chars().take(14).collect();
        cx.write(&format!("Amigo: {friend}"), CX + 18.0, ys[0] + 54.0, 12.0, FAINT, false, None);
    }
    cx.write("Como ele está", CX + 18.0, ys[0] + 14.0, 14.0, TEXT, true, None);
    cx.write(&about, CX + 18.0, ys[0] + 36.0, 12.0, MUTED, false, None);
    let (food, rest, joy) = st.needs;
    let bars = [("Fome", food), ("Sono", rest), ("Alegria", joy)];
    let bw = 96.0;
    for (i, (name, v)) in bars.into_iter().enumerate() {
        let x = CX + CW - 18.0 - (3 - i) as f32 * (bw + 14.0) + 14.0;
        cx.write(name, x, ys[0] + 16.0, 12.0, MUTED, false, None);
        cx.rect(x, ys[0] + 40.0, bw, 8.0, 4.0, TRACK_OFF);
        let v = v.clamp(0.0, 1.0);
        let color = if v < 0.3 { DANGER } else if v < 0.6 { 0xffe8b923 } else { GREEN };
        if v > 0.02 {
            cx.rect(x, ys[0] + 40.0, (bw * v).max(8.0), 8.0, 4.0, color);
        }
    }
    let mut label = "Brinquedos".to_string();
    if st.cookies > 0 {
        label += &format!(" · {} 🍪", st.cookies);
    }
    if st.baskets > 0 {
        label += &format!(" · {} 🏀", st.baskets);
    }
    cx.label(ys[1], ROW, &label, "Arraste o biscoito até ele; arremesse ele na cesta.", CW - 300.0);
    let hoop = if st.hoop { "Tirar a cesta" } else { "Cesta de basquete" };
    let w = cx.button_w(hoop);
    let hx = CX + CW - 18.0 - w;
    cx.button(hx, ys[1] + 14.0, hoop, Look::Secondary, Act::Hoop, true);
    let w = cx.button_w("Dar biscoito");
    cx.button(hx - 8.0 - w, ys[1] + 14.0, "Dar biscoito", Look::Primary, Act::Cookie, true);

    // recordes
    let y = y + 76.0 + ROW + 20.0;
    let ys = cx.card(y, &[ROW]);
    let third = CW / 3.0;
    cx.rect(CX + third, ys[0] + 12.0, 1.0, ROW - 24.0, 0.0, BORDER);
    cx.rect(CX + 2.0 * third, ys[0] + 12.0, 1.0, ROW - 24.0, 0.0, BORDER);
    let records = [
        ("Embaixadinhas", st.juggle_best, "seguida", "seguidas"),
        ("Em dupla", st.duo_best, "toque", "toques"),
        ("Cestas seguidas", st.hoop_best, "cesta", "cestas"),
    ];
    for (i, (title, best, one, many)) in records.into_iter().enumerate() {
        let x = CX + 18.0 + i as f32 * third;
        let value = if best == 0 { "Ainda nenhuma".to_string() } else { plural(best, one, many) };
        cx.write(title, x, ys[0] + 12.0, 12.0, MUTED, false, None);
        cx.write(&value, x, ys[0] + 30.0, 15.0, if best == 0 { MUTED } else { ACCENT }, true, None);
    }
}

fn collection<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let items = crate::toys::ITEMS;
    let (cols, gap, ch) = (5usize, 10.0, 112.0);
    let cw = (CW - gap * (cols - 1) as f32) / cols as f32;
    for (i, (name, emoji, _)) in items.iter().enumerate() {
        let n = st.collection.get(i).copied().unwrap_or(0);
        let x = CX + (i % cols) as f32 * (cw + gap);
        let y = TOP + (i / cols) as f32 * (ch + gap);
        cx.framed(x, y, cw, ch, 12.0, CARD, BORDER);
        if n == 0 {
            // ainda não achou: só o contorno
            let qw = cx.measure("?", 26.0, true).0;
            cx.write_mid("?", x + (cw - qw) / 2.0, y + 38.0, 26.0, FAINT, true);
            let qw = cx.measure("???", 12.0, false).0;
            cx.write_mid("???", x + (cw - qw) / 2.0, y + 78.0, 12.0, FAINT, false);
            continue;
        }
        let ew = cx.measure(emoji, 26.0, false).0;
        cx.write(emoji, x + (cw - ew) / 2.0, y + 18.0, 26.0, TEXT, false, None);
        let label: String = name.chars().take(12).collect();
        let lw = cx.measure(&label, 12.0, false).0;
        cx.write(&label, x + (cw - lw) / 2.0, y + 64.0, 12.0, TEXT, false, None);
        let count = format!("×{n}");
        let nw = cx.measure(&count, 13.0, true).0;
        cx.write(&count, x + (cw - nw) / 2.0, y + 84.0, 13.0, ACCENT, true, None);
    }
    let found = st.collection.iter().filter(|&&n| n > 0).count();
    let total: u32 = st.collection.iter().sum();
    let y = TOP + 2.0 * (ch + gap) + 14.0;
    let line = if total == 0 {
        "De vez em quando aparece uma coisinha pela tela: ele vai lá e guarda aqui.".to_string()
    } else if found == items.len() {
        format!("Coleção completa! 🏆 {} no total.", plural(total, "coisinha", "coisinhas"))
    } else {
        format!("{found} de {} tipos achados · {} no total. O trevo e o diamante são raros!", items.len(), plural(total, "coisinha", "coisinhas"))
    };
    cx.write(&line, CX + 2.0, y, 13.0, MUTED, false, Some(CW));
}

fn reminders<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let rows = [
        ("Ponto e card", "Avisa às 8h, no almoço, às 13h e às 17h.", Switch::Ponto),
        ("Água e alongar", "De hora em hora, no horário de trabalho.", Switch::Saude),
        ("Reuniões do Teams", "Avisa 5 min antes e na hora (lê o app do Teams).", Switch::Meetings),
    ];
    let ys = cx.card(TOP, &[ROW; 4]);
    for ((title, about, sw), y) in rows.into_iter().zip(ys.iter().copied()) {
        cx.switch_row(y, ROW, title, about, sw, st.on(sw));
    }
    let clock = |secs: u64| format!("{}:{:02}", secs / 60, secs % 60);
    let (about, label) = match st.focus {
        None => ("25 min quietinho focando com você, depois 5 de pausa.".to_string(), "Começar".to_string()),
        Some((true, left)) => (format!("Focando… faltam {}.", clock(left)), "Parar".to_string()),
        Some((false, left)) => (format!("Pausa! ☕ Volta em {}.", clock(left)), "Parar".to_string()),
    };
    let w = cx.button_w(&label);
    cx.label(ys[3], ROW, "Modo foco (pomodoro) 🍅", &about, CW - w - 60.0);
    let look = if st.focus.is_some() { Look::Secondary } else { Look::Primary };
    cx.button(CX + CW - 18.0 - w, ys[3] + (ROW - 32.0) / 2.0, &label, look, Act::Focus, true);
    let y = TOP + 4.0 * ROW + 26.0;
    cx.section(y, "Próximas reuniões");
    let lines: Vec<String> = if !st.meetings {
        vec!["Ligue os avisos de reuniões para ver a agenda aqui.".into()]
    } else if st.cal_lines.is_empty() {
        vec!["Nenhuma reunião por enquanto.".into()]
    } else {
        st.cal_lines.iter().take(4).cloned().collect()
    };
    let n = lines.len();
    let ys = cx.card(y + 24.0, &vec![40.0; n]);
    let quiet = !st.meetings || st.cal_lines.is_empty();
    for (line, ry) in lines.iter().zip(ys) {
        cx.write_mid(line, CX + 18.0, ry + 20.0, 13.0, if quiet { MUTED } else { TEXT }, false);
    }
}

fn online<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    if !st.online {
        let ys = cx.card(TOP, &[ROW]);
        cx.switch_row(ys[0], ROW, "Modo online", "Encontra colegas na mesma rede (porta UDP 47474).", Switch::Online, false);
        let y = TOP + ROW + 28.0;
        cx.write("Com o modo online ligado, o seu Clawd visita a tela dos colegas, leva recados,", CX + 2.0, y, 13.0, MUTED, false, Some(CW));
        cx.write("briga com o Clawd deles e vocês podem duelar pelo teclado.", CX + 2.0, y + 20.0, 13.0, MUTED, false, Some(CW));
        cx.write("Nada passa pela internet: só a rede local.", CX + 2.0, y + 48.0, 13.0, FAINT, false, Some(CW));
        if let Some(e) = &st.net_error {
            checks(cx, y + 88.0, std::slice::from_ref(e));
        }
        return;
    }
    if let Some(test) = &st.net_test {
        net_test(cx, test);
        return;
    }
    let rh = 56.0;
    let ys = cx.card(TOP, &[rh; 4]);
    cx.switch_row(ys[0], rh, "Modo online", &st.online_line, Switch::Online, true);

    let w = cx.button_w("Mudar");
    let me = if st.my_ip.is_empty() { st.name.clone() } else { format!("{} · seu IP: {}", st.name, st.my_ip) };
    cx.label(ys[1], rh, "Seu nome", &me, CW - w - 60.0);
    cx.button(CX + CW - 18.0 - w, ys[1] + (rh - 32.0) / 2.0, "Mudar", Look::Secondary, Act::Name, true);

    cx.switch_row(ys[2], rh, "Visitar colegas sozinho", "A cada 10 a 20 minutos, sem agente trabalhando.", Switch::AutoVisit, st.auto_visit);
    cx.switch_row(ys[3], rh, "Modo batalha", "Às vezes brigam quando se encontram.", Switch::Battle, st.battle);

    let y = TOP + 4.0 * rh + 22.0;
    cx.section(y + 6.0, "Colegas");
    let w = cx.button_w("Conectar por IP");
    cx.button(CX + CW - w, y, "Conectar por IP", Look::Secondary, Act::AddIp, true);
    let wt = cx.button_w("Testar conexão");
    cx.button(CX + CW - w - 8.0 - wt, y, "Testar conexão", if st.people.is_empty() { Look::Primary } else { Look::Secondary }, Act::NetTest, true);
    let y = y + 14.0;
    let shown = 3;
    if st.people.is_empty() {
        let ys = cx.card(y + 28.0, &[44.0]);
        cx.write_mid("Ninguém online ainda.", CX + 18.0, ys[0] + 22.0, 13.0, MUTED, false);
        return;
    }
    let extra = st.people.len().saturating_sub(shown);
    let n = st.people.len().min(shown) + usize::from(extra > 0);
    let ys = cx.card(y + 28.0, &vec![48.0; n]);
    for (p, ry) in st.people.iter().take(shown).zip(&ys) {
        let ry = *ry;
        cx.write(&p.name, CX + 18.0, ry + 7.0, 14.0, if p.id.is_some() { TEXT } else { MUTED }, true, Some(CW - 220.0));
        cx.write(&p.detail, CX + 18.0, ry + 26.0, 11.5, MUTED, false, Some(CW - 220.0));
        if let Some(id) = p.id {
            let wd = cx.button_w("Duelo");
            let wv = cx.button_w("Visitar");
            let bx = CX + CW - 18.0 - wd;
            cx.button(bx, ry + 8.0, "Duelo", Look::Primary, Act::Duel(id), st.can_duel);
            cx.button(bx - 8.0 - wv, ry + 8.0, "Visitar", Look::Secondary, Act::Visit(id), true);
        }
    }
    if extra > 0 {
        let ry = ys[n - 1];
        cx.write_mid(&format!("+{extra} no menu do ícone → Colegas"), CX + 18.0, ry + 24.0, 12.0, MUTED, false);
    }
}

/// Resultado do teste de conexão.
fn net_test<T: TextRaster>(cx: &mut Ctx<T>, test: &NetTest) {
    let mut x = CX;
    x += cx.button(x, TOP, "Voltar", Look::Secondary, Act::NetBack, true) + 8.0;
    x += cx.button(x, TOP, "Testar de novo", Look::Secondary, Act::NetTest, !test.busy) + 8.0;
    if !test.checks.is_empty() {
        x += cx.button(x, TOP, "Copiar", Look::Secondary, Act::NetCopy, true) + 8.0;
    }
    if test.can_fix {
        cx.button(x, TOP, "Liberar no firewall", Look::Primary, Act::NetFix, !test.busy);
    }
    let y = TOP + 48.0;
    if test.busy {
        let ys = cx.card(y, &[ROW]);
        cx.label(ys[0], ROW, "Testando…", "Firewall, ping e procurando Clawds na rede. Leva uns segundos.", CW - 40.0);
    } else {
        checks(cx, y, &test.checks);
    }
}

/// Lista de resultados a partir de `y`; o que não couber fica para o relatório copiado.
fn checks<T: TextRaster>(cx: &mut Ctx<T>, y: f32, list: &[Check]) {
    let room = Some(CW - 58.0);
    let bottom = H - 44.0;
    let mut rows = Vec::new();
    let mut at = y;
    for c in list {
        let title = if c.code.is_empty() { c.title.clone() } else { format!("{} · {}", c.code, c.title) };
        // problema em destaque; o que está certo ocupa pouco
        let title = cx.mask(&title, 13.0, c.level != Level::Ok, room);
        let fix = (!c.fix.is_empty()).then(|| cx.mask(&c.fix, 12.0, false, room));
        let th = title.h as f32 / cx.s;
        let h = th + fix.as_ref().map_or(0.0, |m| m.h as f32 / cx.s + 3.0) + 18.0;
        if at + h > bottom {
            break;
        }
        at += h;
        rows.push((c.level, title, th, fix, h));
    }
    if rows.is_empty() {
        return;
    }
    let ys = cx.card(y, &rows.iter().map(|r| r.4).collect::<Vec<_>>());
    for ((level, title, th, fix, _), ry) in rows.iter().zip(ys) {
        let color = match level {
            Level::Error => DANGER,
            Level::Warn => YELLOW,
            Level::Ok => GREEN,
        };
        cx.rect(CX + 18.0, ry + 14.0, 8.0, 8.0, 4.0, color);
        let dx = cx.d(CX + 38.0).round() as i32;
        let dy = cx.d(ry + 9.0).round() as i32;
        cx.c.blit_mask(dx, dy, title, TEXT);
        if let Some(m) = fix {
            let dy = cx.d(ry + 12.0 + th).round() as i32;
            cx.c.blit_mask(dx, dy, m, MUTED);
        }
    }
    let left = list.len() - rows.len();
    if left > 0 {
        cx.write(&format!("+{left} no relatório: clique em Copiar"), CX + 2.0, at + 8.0, 12.0, MUTED, false, Some(CW));
    }
}

fn duel<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let r = &st.record;
    let stats = [(r.wins, "vitórias"), (r.losses, "derrotas"), (r.streak, "seguidas agora"), (r.best_streak, "melhor sequência")];
    let gap = 10.0;
    let tw = (CW - 3.0 * gap) / 4.0;
    for (i, (n, what)) in stats.iter().enumerate() {
        let x = CX + i as f32 * (tw + gap);
        cx.framed(x, TOP, tw, 74.0, 12.0, CARD, BORDER);
        cx.write(&n.to_string(), x + 16.0, TOP + 10.0, 24.0, if i == 0 { ACCENT } else { TEXT }, true, None);
        cx.write(what, x + 16.0, TOP + 46.0, 12.0, MUTED, false, None);
    }
    let title = skins::title(r.wins);
    let line = if title.is_empty() {
        format!("Sem título ainda · {} no treino", plural(r.practice_wins, "vitória", "vitórias"))
    } else {
        format!("Título: {title} · {} no treino", plural(r.practice_wins, "vitória", "vitórias"))
    };
    cx.write(&line, CX + 2.0, TOP + 86.0, 12.0, MUTED, false, Some(CW));

    let y = TOP + 116.0;
    let ys = cx.card(y, &[96.0]);
    if st.dueling {
        cx.label(ys[0], 52.0, "Duelo acontecendo", "Esc no ringue também sai.", CW - 40.0);
        cx.button(CX + 18.0, ys[0] + 50.0, "Sair do duelo", Look::Danger, Act::QuitDuel, true);
    } else {
        cx.label(ys[0], 52.0, "Treinar contra o computador", "Vencer 5 treinos libera a Faixa de lutador.", CW - 40.0);
        let mut x = CX + 18.0;
        for (label, n) in [("Luta única", 1u8), ("Melhor de 3", 3), ("Melhor de 5", 5)] {
            x += cx.button(x, ys[0] + 50.0, label, if n == 1 { Look::Primary } else { Look::Secondary }, Act::Practice(n), st.can_duel) + 8.0;
        }
    }

    // torneio: chave com os colegas (e robôs para completar)
    let y = y + 96.0 + 10.0;
    let ys = cx.card(y, &[56.0]);
    if st.tourney_on {
        let w = cx.button_w("Sair");
        cx.label(ys[0], 56.0, "Torneio 🏆", &st.tourney, CW - w - 60.0);
        cx.button(CX + CW - 18.0 - w, ys[0] + 12.0, "Sair", Look::Secondary, Act::Tourney(0), true);
    } else {
        let about = if st.tourney.is_empty() { "Mata-mata com os colegas. Quem vence ganha skin.".to_string() } else { st.tourney.clone() };
        let (w4, w8) = (cx.button_w("4 lutadores"), cx.button_w("8 lutadores"));
        cx.label(ys[0], 56.0, "Torneio 🏆", &about, CW - w4 - w8 - 68.0);
        let bx = CX + CW - 18.0 - w8;
        cx.button(bx, ys[0] + 12.0, "8 lutadores", Look::Secondary, Act::Tourney(8), st.can_duel);
        cx.button(bx - 8.0 - w4, ys[0] + 12.0, "4 lutadores", Look::Primary, Act::Tourney(4), st.can_duel);
    }

    let y = y + 56.0 + 16.0;
    cx.section(y, "Controles");
    let ys = cx.card(y + 24.0, &[148.0]);
    let top = ys[0] + 18.0;
    let col = CW / 2.0;
    let left: [(&[&str], &str); 5] = [
        (&["A", "D"], "andar · para trás defende"),
        (&["S"], "agachar"),
        (&["W"], "pular"),
        (&["J", "K"], "soco · chute"),
        (&["U"], "agarrar"),
    ];
    let right: [(&[&str], &str); 5] = [
        (&["I"], "especial · 2 barras: super"),
        (&["L"], "bola de laser  ↓ → J"),
        (&["O"], "gancho  → ↓ → J"),
        (&["P"], "rasteira  ↓ ← K"),
        (&["Esc"], "sair"),
    ];
    for (c, list) in [left, right].iter().enumerate() {
        for (i, (keys, what)) in list.iter().enumerate() {
            let cy = top + i as f32 * 27.0;
            let mut x = CX + 18.0 + c as f32 * col;
            for k in keys.iter() {
                x += cx.key(x, cy, k) + 4.0;
            }
            cx.write_mid(what, x + 6.0, cy, 12.5, MUTED, false);
        }
    }
}

/// Miniaturas dos mapas, feitas uma vez por tamanho.
fn thumbs(w: usize, h: usize) -> std::sync::MutexGuard<'static, Vec<Canvas>> {
    static CACHE: std::sync::Mutex<Vec<Canvas>> = std::sync::Mutex::new(Vec::new());
    let mut list = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if list.first().is_none_or(|c| (c.w, c.h) != (w, h)) {
        *list = crate::warmap::PLACES.into_iter().map(|m| crate::field::thumb(m, w, h)).collect();
    }
    list
}

fn war<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let pages = [("Jogar", Act::WarPage(0), st.war_page == 0), ("Regras e nomes", Act::WarPage(1), st.war_page != 0)];
    let w = pages.iter().map(|(l, ..)| cx.measure(l, 13.0, true).0 + 26.0).sum::<f32>() + 6.0;
    cx.segments(W - 64.0 - w, 26.0, &pages);
    if st.war_page != 0 {
        return war_rules(cx, st);
    }
    // o mapa
    let (cols, gap, th, pic) = (6usize, 6.0, 58.0, 36.0);
    let tw = (CW - gap * (cols - 1) as f32) / cols as f32;
    let (pw, ph) = (((tw - 6.0) * cx.s).round() as usize, (pic * cx.s).round() as usize);
    // a sua tela vem logo depois do sorteado
    let order = [0, WAR_DESK].into_iter().chain(1..=WAR_DAILY).map(usize::from);
    for (place, i) in order.enumerate() {
        let (x, y) = (CX + (place % cols) as f32 * (tw + gap), TOP + (place / cols) as f32 * (th + gap));
        let (act, on) = (Act::WarMap(i as u8), st.war_map as usize == i);
        let hover = !on && cx.hovered(act);
        cx.framed(x, y, tw, th, 9.0, if hover { HOVER } else { CARD }, if on { ACCENT } else { BORDER });
        let name = if i == 0 {
            cx.rect(x + 3.0, y + 3.0, tw - 6.0, pic, 6.0, SIDE_BG);
            cx.write_center("🎲", x + tw / 2.0, y + 21.0, 18.0, TEXT, false);
            "Sorteado"
        } else {
            let daily = i == WAR_DAILY as usize;
            let map = if daily { st.war_today as usize % crate::warmap::MAPS.len() } else if i == WAR_DESK as usize { crate::warmap::MAPS.len() } else { i - 1 };
            let (dx, dy) = (cx.d(x + 3.0).round() as i32, cx.d(y + 3.0).round() as i32);
            cx.c.draw_over(&thumbs(pw, ph)[map], dx, dy);
            if daily {
                cx.rect(x + tw - 27.0, y + 5.0, 22.0, 18.0, 6.0, CARD);
                cx.write_center("📅", x + tw - 16.0, y + 14.0, 11.0, TEXT, false);
                "Mapa do dia"
            } else {
                crate::warmap::PLACES[map].name()
            }
        };
        cx.write_center(name, x + tw / 2.0, y + 48.0, 11.5, if on { ACCENT } else { TEXT }, on);
        if !on {
            cx.hit(x, y, tw, th, act);
        }
    }

    // jogar, e o tamanho da janelinha
    let y = TOP + 2.0 * (th + gap) + 4.0;
    let ys = cx.card(y, &[54.0]);
    if st.warring {
        cx.label(ys[0], 54.0, "Guerra acontecendo", "Esc na janelinha também sai; H recolhe.", CW - 160.0);
        let w = cx.button_w("Sair da guerra");
        cx.button(CX + CW - 18.0 - w, ys[0] + 11.0, "Sair da guerra", Look::Danger, Act::QuitWar, true);
    } else if st.war_map == WAR_DAILY {
        let best = st.war_scores.iter().find(|r| r.me).map_or(0, |r| r.score);
        let about = if best > 0 { format!("Seu melhor hoje: {best} pontos.") } else { "Igual para todos, contra o robô.".to_string() };
        cx.label(ys[0], 54.0, "Mapa do dia", &about, CW - 270.0);
        let w = cx.button_w("Jogar");
        cx.button(CX + CW - 146.0 - w, ys[0] + 11.0, "Jogar", Look::Primary, Act::WarDaily, st.can_duel);
        sizes(cx, st, ys[0]);
    } else {
        cx.write("Contra o robô", CX + 18.0, ys[0] + 18.0, 14.0, TEXT, true, None);
        let mut x = CX + 132.0;
        for (i, label) in ["Fácil", "Normal", "Difícil"].into_iter().enumerate() {
            x += cx.button(x, ys[0] + 11.0, label, if i == 1 { Look::Primary } else { Look::Secondary }, Act::War(i as u8), st.can_duel) + 6.0;
        }
        sizes(cx, st, ys[0]);
    }

    // colegas à esquerda, ranking à direita
    let y = y + 54.0 + 14.0;
    let (lw, rx) = (226.0, CX + 240.0);
    let rw = CW - 240.0;
    cx.write("Chamar um colega", CX + 2.0, y, 13.0, MUTED, true, None);
    let daily = st.war_map == WAR_DAILY;
    cx.write(if daily { "Placar de hoje" } else { "Ranking" }, rx + 2.0, y, 13.0, MUTED, true, None);
    let (top, rh, max) = (y + 24.0, 38.0, 4usize);
    let peers: Vec<&Peer> = st.people.iter().filter(|p| p.id.is_some()).take(max).collect();
    if peers.is_empty() {
        let line = if st.online { "Ninguém online agora." } else { "Ligue o modo online (aba Online) para jogar contra os colegas." };
        cx.write(line, CX + 2.0, top + 4.0, 12.0, FAINT, false, Some(lw));
    } else {
        cx.framed(CX, top, lw, rh * peers.len() as f32, 12.0, CARD, BORDER);
        for (i, p) in peers.iter().enumerate() {
            let ry = top + i as f32 * rh;
            let name: String = p.name.chars().take(14).collect();
            cx.write_mid(&name, CX + 14.0, ry + rh / 2.0, 13.0, TEXT, true);
            let w = cx.button_w("Chamar");
            cx.button(CX + lw - 8.0 - w, ry + 3.0, "Chamar", Look::Primary, Act::WarAsk(p.id.unwrap_or(0)), st.can_duel);
        }
    }
    // (nome, você, pontos, já pontuou)
    let rows: Vec<(&str, bool, String, bool)> = if daily {
        st.war_scores.iter().map(|d| (d.name.as_str(), d.me, format!("{} pts", d.score), true)).collect()
    } else {
        let mut rows: Vec<&TeamRow> = st.team.iter().collect();
        rows.sort_by(|a, b| b.war.cmp(&a.war).then(a.war_losses.cmp(&b.war_losses)).then(b.me.cmp(&a.me)));
        rows.iter().map(|r| (r.name.as_str(), r.me, format!("{}V {}D", r.war, r.war_losses), r.war > 0)).collect()
    };
    if daily && rows.is_empty() {
        cx.write("Ninguém jogou o mapa de hoje ainda.", rx + 2.0, top + 4.0, 12.0, FAINT, false, Some(rw));
    }
    // você sempre aparece, mesmo lá embaixo
    let mine = rows.iter().position(|r| r.1);
    let mut shown: Vec<usize> = (0..rows.len().min(max)).collect();
    if let (Some(m), Some(last)) = (mine.filter(|m| *m >= max), shown.last_mut()) {
        *last = m;
    }
    if !shown.is_empty() {
        cx.framed(rx, top, rw, rh * shown.len() as f32, 12.0, CARD, BORDER);
    }
    for (i, &place) in shown.iter().enumerate() {
        let ((name, me, score, scored), cy) = (&rows[place], top + (i as f32 + 0.5) * rh);
        let medal = ["🥇", "🥈", "🥉"].get(place).filter(|_| *scored).map_or(format!("{}.", place + 1), |m| m.to_string());
        cx.write_mid(&medal, rx + 12.0, cy, 13.0, MUTED, false);
        let name: String = name.chars().take(13).collect();
        let name = if *me { format!("{name} (você)") } else { name };
        cx.write_mid(&name, rx + 40.0, cy, 13.0, if *me { ACCENT } else { TEXT }, *me);
        let w = cx.measure(score, 12.0, true).0;
        cx.write_mid(score, rx + rw - 14.0 - w, cy, 12.0, MUTED, true);
    }
    let r = &st.record;
    let y = top + rh * max as f32 + 10.0;
    if st.war_map == WAR_DESK {
        // o que sai daqui, dito com todas as letras
        let line = "Só o lugar e o tamanho das suas janelas viram mapa, nunca o título nem o que tem dentro. Quem você chamar joga nesse mesmo mapa.";
        cx.write(line, CX + 2.0, y, 12.0, MUTED, false, Some(CW));
        return;
    }
    cx.write(&format!("Contra o robô: {} · 1, 5 e 10 vitórias liberam skins; vencer colegas também.", plural(r.war_practice, "vitória", "vitórias")), CX + 2.0, y, 12.0, MUTED, false, Some(CW));
    cx.write("A/D andar · W/S mirar · Enter pular (2× mortal) · Backspace pulo reto · Espaço atira · botão direito: armas", CX + 2.0, y + 20.0, 11.5, FAINT, false, Some(CW));
}

/// Tamanho da janelinha, à direita do cartão de jogar.
fn sizes<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let sizes: Vec<(&str, Act, bool)> = ["P", "M", "G"].iter().enumerate().map(|(i, l)| (*l, Act::WarSize(i as u8), st.war_size as usize == i)).collect();
    cx.segments(CX + CW - 134.0, y + 12.0, &sizes);
}

/// As regras da partida e os nomes do time.
fn war_rules<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let rh = 47.0;
    let ys = cx.card(TOP, &[rh; war::RULES.len()]);
    let picks = st.war_rules.picks();
    for (i, (rule, y)) in war::RULES.iter().zip(ys).enumerate() {
        let options: Vec<(&str, Act, bool)> = rule.options.iter().enumerate().map(|(n, l)| (*l, Act::WarRule(i as u8, n as u8), picks[i] as usize == n)).collect();
        let w = options.iter().map(|(l, ..)| cx.measure(l, 13.0, true).0 + 26.0).sum::<f32>() + 6.0;
        cx.label(y, rh, rule.name, rule.about, CW - w - 48.0);
        cx.segments(CX + CW - 18.0 - w, y + 8.5, &options);
    }
    let y = TOP + rh * war::RULES.len() as f32 + 10.0;
    let normal = st.war_rules == Rules::default();
    let w = cx.button_w("Voltar às normais");
    let twist = st.war_rules.twist().about();
    let line = match (normal, twist) {
        (true, _) => "Regras normais.".to_string(),
        (_, "") => "Valem contra o robô e quando você chama um colega.".to_string(),
        _ => format!("Regra {twist}."),
    };
    cx.write(&line, CX + 2.0, y + 8.0, 12.0, MUTED, false, Some(CW - w - 20.0));
    cx.button(CX + CW - w, y, "Voltar às normais", Look::Secondary, Act::WarRulesReset, !normal);

    let y = y + 46.0;
    let ys = cx.card(y, &[62.0]);
    let names: Vec<&str> = st.war_names.iter().zip(war::NAMES[0]).map(|(n, old)| if n.is_empty() { old } else { n }).collect();
    let w = cx.button_w("Trocar");
    cx.label(ys[0], 62.0, "Seu time", &names.join(", "), CW - w - 60.0);
    cx.button(CX + CW - 18.0 - w, ys[0] + 15.0, "Trocar", Look::Secondary, Act::WarNames, true);
    cx.write("O mapa do dia é sempre com as regras normais, para o placar ser justo.", CX + 2.0, y + 74.0, 12.0, FAINT, false, Some(CW));
}

fn system<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let rh = 68.0;
    let ys = cx.card(TOP, &[rh; 4]);

    let (wc, wd) = (cx.button_w("Conectar"), cx.button_w("Desconectar"));
    cx.label(ys[0], rh, "Agentes de IA", "Claude Code, Cursor e Codex (Windows e WSL).", CW - wc - wd - 64.0);
    let bx = CX + CW - 18.0 - wd;
    let by = ys[0] + (rh - 32.0) / 2.0;
    cx.button(bx, by, "Desconectar", Look::Secondary, Act::Disconnect, !st.agents_busy);
    cx.button(bx - 8.0 - wc, by, "Conectar", Look::Primary, Act::Connect, !st.agents_busy);

    cx.switch_row(ys[1], rh, "Iniciar com o Windows", "Abre sozinho quando você liga o PC.", Switch::Autostart, st.autostart);

    let (label, look) = match (&st.newer, st.update_busy) {
        (_, true) => ("Aguarde…".to_string(), Look::Secondary),
        (Some(tag), false) => (format!("Atualizar para {tag}"), Look::Primary),
        (None, false) => ("Procurar".to_string(), Look::Secondary),
    };
    let about = match &st.newer {
        Some(tag) => format!("Versão {tag} disponível (você está na {}).", st.version),
        None => format!("Você está na versão {}.", st.version),
    };
    let w = cx.button_w(&label);
    cx.label(ys[2], rh, "Atualização", &about, CW - w - 60.0);
    cx.button(CX + CW - 18.0 - w, ys[2] + (rh - 32.0) / 2.0, &label, look, Act::Update, !st.update_busy);

    let w = cx.button_w("Fechar");
    cx.label(ys[3], rh, "Fechar o Clawd", "Sai do app (ele volta quando você abrir de novo).", CW - w - 60.0);
    cx.button(CX + CW - 18.0 - w, ys[3] + (rh - 32.0) / 2.0, "Fechar", Look::Danger, Act::Quit, true);

    let mut y = TOP + 4.0 * rh + 24.0;
    if !st.agent_line.is_empty() {
        cx.write(&st.agent_line, CX + 2.0, y, 13.0, TEXT, false, Some(CW));
        y += 30.0;
    }
    cx.write("Dica: clique no ícone do Clawd perto do relógio para abrir este painel; com o botão", CX + 2.0, y, 12.0, FAINT, false, Some(CW));
    cx.write("direito sai o menu rápido (pausar, treinar, colegas).", CX + 2.0, y + 18.0, 12.0, FAINT, false, Some(CW));
}

fn team<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    if !st.online {
        cx.write("Ligue o modo online (aba Online) para ver o placar dos colegas.", CX + 2.0, TOP, 13.0, MUTED, false, Some(CW));
        return;
    }
    if st.watching {
        let ys = cx.card(TOP, &[ROW]);
        let w = cx.button_w("Parar de assistir");
        cx.label(ys[0], ROW, "Assistindo a um duelo 🍿", "Ele pega a pipoca e vocês torcem juntos.", CW - w - 60.0);
        cx.button(CX + CW - 18.0 - w, ys[0] + (ROW - 32.0) / 2.0, "Parar de assistir", Look::Secondary, Act::Watch(0), true);
    }
    let top = if st.watching { TOP + ROW + 16.0 } else { TOP };
    // cabeçalho das colunas
    let cols = [("vitórias", CX + CW - 250.0), ("embaixadinhas", CX + CW - 180.0), ("cestas", CX + CW - 80.0)];
    for (label, x) in cols {
        cx.write(label, x, top, 11.5, FAINT, false, None);
    }
    let rh = 46.0;
    let max = if st.watching { 6 } else { 7 };
    let rows: Vec<&TeamRow> = st.team.iter().take(max).collect();
    if rows.len() <= 1 {
        cx.write("Ninguém na rede ainda. Quando um colega abrir o Clawd, ele aparece aqui.", CX + 2.0, top + 24.0, 13.0, MUTED, false, Some(CW));
    }
    let ys = cx.card(top + 22.0, &vec![rh; rows.len()]);
    for (i, (row, y)) in rows.iter().zip(ys).enumerate() {
        let medal = match i {
            0 => "🥇",
            1 => "🥈",
            2 => "🥉",
            _ => "",
        };
        let place = if medal.is_empty() { format!("{}.", i + 1) } else { medal.to_string() };
        cx.write_mid(&place, CX + 16.0, y + rh / 2.0, 13.0, MUTED, false);
        let mut name = if row.me { format!("{} (você)", row.name) } else { row.name.clone() };
        if row.titles > 0 {
            name.push_str(&" 🏆".repeat(row.titles.min(3) as usize));
        }
        let name: String = name.chars().take(26).collect();
        let nw = cx.measure(&name, 13.0, row.me).0;
        cx.write_mid(&name, CX + 46.0, y + rh / 2.0, 13.0, if row.me { ACCENT } else { TEXT }, row.me);
        if let Some(host) = row.watch {
            let bx = CX + 54.0 + nw;
            if bx + 70.0 < cols[0].1 {
                cx.button(bx, y + 7.0, "Assistir", Look::Secondary, Act::Watch(host), !st.watching && !st.dueling);
            }
        }
        for (n, (_, x)) in [row.wins, row.juggle, row.hoop].into_iter().zip(cols) {
            cx.write_mid(&n.to_string(), x, y + rh / 2.0, 13.0, TEXT, true);
        }
    }
}

fn medals<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let all = &crate::achievements::ALL;
    let (cols, gap, ch) = (3usize, 7.0, 54.0);
    let cw = (CW - gap * (cols - 1) as f32) / cols as f32;
    for (i, a) in all.iter().enumerate() {
        let got = st.achieved.iter().any(|id| id == a.id);
        let x = CX + (i % cols) as f32 * (cw + gap);
        let y = TOP + (i / cols) as f32 * (ch + gap);
        cx.framed(x, y, cw, ch, 12.0, CARD, if got { ACCENT } else { BORDER });
        let emoji = if got { a.emoji } else { "🔒" };
        cx.write(emoji, x + 12.0, y + 13.0, 20.0, if got { TEXT } else { FAINT }, false, None);
        cx.write(a.name, x + 46.0, y + 9.0, 12.5, if got { TEXT } else { MUTED }, true, Some(cw - 54.0));
        cx.write(a.about, x + 46.0, y + 30.0, 11.0, if got { MUTED } else { FAINT }, false, Some(cw - 54.0));
    }
    let n = all.iter().filter(|a| st.achieved.iter().any(|id| id == a.id)).count();
    let y = TOP + (all.len().div_ceil(cols)) as f32 * (ch + gap) + 6.0;
    cx.write(&format!("{n} de {} conquistas", all.len()), CX + 2.0, y, 13.0, MUTED, false, Some(CW));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Texto de mentira: cada letra é um bloco de meia altura de largura.
    struct Blocks;
    impl TextRaster for Blocks {
        fn mask(&mut self, text: &str, px: i32, max_w: i32) -> Mask {
            let w = (text.chars().count() as i32 * px / 2).clamp(1, max_w.max(1)) as usize;
            let h = (px * 4 / 3).max(1) as usize;
            Mask { w, h, alpha: vec![255; w * h] }
        }
    }

    fn busy_state() -> State {
        State {
            version: "1.9".into(),
            status: "Claude Code: editando arquivos".into(),
            cal_lines: vec!["10:00 Daily".into(), "14:30 Planejamento".into()],
            size: 3,
            meetings: true,
            online: true,
            online_line: "Online: Ana, Bruno".into(),
            name: "Vini".into(),
            people: (0..5).map(|i| Peer { name: format!("Pessoa {i}"), detail: "192.168.0.2".into(), id: (i != 4).then_some(i) }).collect(),
            can_duel: true,
            war_scores: vec![DailyRow { name: "Ana".into(), score: 812, me: false }, DailyRow { name: "Vini".into(), score: 340, me: true }],
            team: vec![
                TeamRow { name: "Ana".into(), wins: 20, juggle: 9, hoop: 3, titles: 1, war: 1, war_losses: 0, me: false, watch: Some(7) },
                TeamRow { name: "Vini".into(), wins: 12, juggle: 4, hoop: 2, titles: 0, war: 0, war_losses: 0, me: true, watch: None },
                TeamRow { name: "Bruno".into(), wins: 1, juggle: 0, hoop: 0, titles: 0, war: 0, war_losses: 0, me: false, watch: None },
            ],
            achieved: vec!["carinho".into(), "duelo".into()],
            agent_line: "Resumo do dia: o agente trabalhou 2h10".into(),
            record: Record { wins: 12, losses: 4, practice_wins: 6, streak: 2, best_streak: 5, juggle_best: 0, titles: 0, ..Record::default() },
            seasons: true,
            season_now: "Natal",
            newer: Some("2.0".into()),
            ..State::default()
        }
    }

    fn render(st: &State, ui: &Ui, scale: f32) -> (Canvas, Vec<Hit>) {
        let mut c = Canvas::new(1, 1);
        let hits = draw(&mut c, &mut Canvas::new(1, 1), scale, st, ui, &mut Blocks);
        (c, hits)
    }

    #[test]
    fn every_tab_draws_and_its_hits_stay_on_the_card() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let page = |war_map, war_page| State { war_map, war_page, ..busy_state() };
            for st in [State::default(), busy_state(), page(WAR_DAILY, 0), page(WAR_DESK, 0), page(0, 1)] {
                // essas duas só mudam a aba Guerra
                let only = st.war_map >= WAR_DAILY || st.war_page > 0;
                for tab in TABS.into_iter().filter(|t| !only || *t == Tab::War) {
                    let ui = Ui { tab, hover: None, t: 1234 };
                    let (c, hits) = render(&st, &ui, scale);
                    assert_eq!((c.w as i32, c.h as i32), size(scale));
                    assert!(!hits.is_empty());
                    for h in &hits {
                        assert!(h.x0 < h.x1 && h.y0 < h.y1, "{h:?}");
                        let (mx, my) = ((h.x0 + h.x1) / 2, (h.y0 + h.y1) / 2);
                        assert!(inside(scale, h.x0, h.y0) && inside(scale, h.x1 - 1, h.y1 - 1), "{tab:?} {h:?} fora do cartão");
                        assert_eq!(hit_at(&hits, mx, my), Some(h.act), "{tab:?}: {h:?} coberto por outro");
                    }
                    // as abas da lateral sempre dão para clicar (menos a aberta)
                    for other in TABS {
                        assert_eq!(hits.iter().any(|h| h.act == Act::Tab(other)), other != tab);
                    }
                    assert!(hits.iter().any(|h| h.act == Act::Close));
                }
            }
        }
    }

    #[test]
    fn the_window_fits_small_screens() {
        // 1366 × 768 com a barra de tarefas, a 100%
        let (w, h) = size(1.0);
        assert!(w <= 1366 && h <= 720, "{w} × {h}");
    }

    #[test]
    fn the_new_tabs_offer_their_buttons() {
        let st = busy_state();
        let acts = |st: &State, tab| render(st, &Ui { tab, hover: None, t: 0 }, 1.0).1.into_iter().map(|h| h.act).collect::<Vec<_>>();
        assert!(acts(&st, Tab::Team).contains(&Act::Watch(7)), "assistir quem está duelando");
        let watching = State { watching: true, ..st.clone() };
        let team = acts(&watching, Tab::Team);
        assert!(team.contains(&Act::Watch(0)) && !team.contains(&Act::Watch(7)));
        let duel = acts(&st, Tab::Duel);
        assert!(duel.contains(&Act::Tourney(4)) && duel.contains(&Act::Tourney(8)));
        let on = State { tourney_on: true, tourney: "Semifinal: você x Ana".into(), ..st.clone() };
        assert!(acts(&on, Tab::Duel).contains(&Act::Tourney(0)));
        assert!(acts(&st, Tab::Reminders).contains(&Act::Focus));
        assert!(acts(&st, Tab::Behavior).contains(&Act::Toggle(Switch::Sounds)));
        let focusing = State { focus: Some((true, 1499)), ..st.clone() };
        assert_ne!(render(&focusing, &Ui { tab: Tab::Reminders, hover: None, t: 0 }, 1.0).0.fingerprint(), render(&st, &Ui { tab: Tab::Reminders, hover: None, t: 0 }, 1.0).0.fingerprint());
    }

    #[test]
    fn the_war_tab_starts_invites_and_ranks() {
        let acts = |st: &State| render(st, &Ui { tab: Tab::War, hover: None, t: 0 }, 1.0).1.into_iter().map(|h| h.act).collect::<Vec<_>>();
        let st = busy_state();
        let got = acts(&st);
        for a in [Act::WarMap(1), Act::WarMap(8), Act::WarMap(WAR_DESK), Act::War(0), Act::War(2), Act::WarSize(2), Act::WarAsk(0), Act::WarAsk(3)] {
            assert!(got.contains(&a), "{a:?}");
        }
        assert!(!got.contains(&Act::WarMap(0)), "o escolhido não clica de novo");
        let daily = State { war_map: WAR_DAILY, ..st.clone() };
        assert!(acts(&daily).contains(&Act::WarDaily) && !acts(&daily).contains(&Act::War(0)));
        let rules = State { war_page: 1, ..st.clone() };
        let got = acts(&rules);
        for a in [Act::WarPage(0), Act::WarRule(0, 0), Act::WarRule(4, 2), Act::WarRule(5, 4), Act::WarNames] {
            assert!(got.contains(&a), "{a:?}");
        }
        assert!(!got.contains(&Act::WarRulesReset), "já são as normais");
        let on = State { warring: true, ..st };
        assert!(acts(&on).contains(&Act::QuitWar) && !acts(&on).contains(&Act::War(0)));
    }

    #[test]
    fn each_tab_offers_its_settings() {
        let st = busy_state();
        let acts = |tab| render(&st, &Ui { tab, hover: None, t: 0 }, 1.0).1.into_iter().map(|h| h.act).collect::<Vec<_>>();
        let look = acts(Tab::Look);
        assert!(look.contains(&Act::Kind(1)) && !look.contains(&Act::Kind(0)), "o escolhido não clica de novo");
        assert!(look.contains(&Act::Color(3)) && look.contains(&Act::Size(8)));
        // 12 vitórias: liberou faixa (6 no treino), óculos e capa; não a coroa nem o dourado
        for i in [1, 2, 3] {
            assert!(look.contains(&Act::Skin(i)), "skin {i}");
        }
        assert!(!look.contains(&Act::Skin(0)), "nenhuma já está escolhida");
        for i in [5, 6] {
            assert!(!look.contains(&Act::Skin(i)), "skin {i} trancada");
        }
        let behavior = acts(Tab::Behavior);
        for sw in [Switch::Paused, Switch::Still, Switch::Monitors, Switch::Silent, Switch::Whip, Switch::React] {
            assert!(behavior.contains(&Act::Toggle(sw)));
        }
        let fun = acts(Tab::Fun);
        for a in [Act::Toggle(Switch::Seasons), Act::Toggle(Switch::Castle), Act::Toggle(Switch::Troll), Act::Cookie, Act::Hoop] {
            assert!(fun.contains(&a), "{a:?}");
        }
        let reminders = acts(Tab::Reminders);
        for sw in [Switch::Ponto, Switch::Saude, Switch::Meetings] {
            assert!(reminders.contains(&Act::Toggle(sw)));
        }
        let online = acts(Tab::Online);
        for a in [Act::Toggle(Switch::Online), Act::Name, Act::AddIp, Act::Toggle(Switch::AutoVisit), Act::Toggle(Switch::Battle), Act::Duel(0), Act::Visit(2)] {
            assert!(online.contains(&a), "{a:?}");
        }
        assert!(!online.contains(&Act::Visit(3)), "só os 3 primeiros colegas aparecem");
        let duel = acts(Tab::Duel);
        assert!(duel.contains(&Act::Practice(1)) && duel.contains(&Act::Practice(5)));
        let system = acts(Tab::System);
        for a in [Act::Connect, Act::Disconnect, Act::Toggle(Switch::Autostart), Act::Update, Act::Quit] {
            assert!(system.contains(&a), "{a:?}");
        }
    }

    #[test]
    fn the_connection_test_takes_over_the_online_tab() {
        let acts = |st: &State| render(st, &Ui { tab: Tab::Online, hover: None, t: 0 }, 1.5).1;
        let has = |st: &State, a: Act| acts(st).iter().any(|h| h.act == a);
        assert!(has(&busy_state(), Act::NetTest));
        let check = |level, code| Check { level, code, title: "x".repeat(60), fix: "y".repeat(120) };
        let list: Vec<Check> = (0..20).map(|_| check(Level::Error, "E04")).collect();
        let st = State { net_test: Some(NetTest { busy: false, checks: list, can_fix: true }), ..busy_state() };
        for a in [Act::NetBack, Act::NetTest, Act::NetCopy, Act::NetFix] {
            assert!(has(&st, a), "{a:?}");
        }
        assert!(!has(&st, Act::AddIp));
        for h in acts(&st) {
            assert!(inside(1.5, h.x0, h.y0) && inside(1.5, h.x1 - 1, h.y1 - 1), "{h:?}");
        }
        let busy = State { net_test: Some(NetTest { busy: true, ..NetTest::default() }), ..busy_state() };
        assert!(has(&busy, Act::NetBack) && !has(&busy, Act::NetTest) && !has(&busy, Act::NetFix));
        // não ligou: mostra o erro ali mesmo
        let off = State { online: false, ..busy_state() };
        let failed = State { net_error: Some(check(Level::Error, "E01")), ..off.clone() };
        let ui = Ui { tab: Tab::Online, hover: None, t: 0 };
        assert_ne!(render(&off, &ui, 1.0).0.fingerprint(), render(&failed, &ui, 1.0).0.fingerprint());
    }

    #[test]
    fn busy_things_cannot_be_clicked() {
        let st = State { agents_busy: true, update_busy: true, online: false, dueling: true, ..busy_state() };
        let acts = |tab| render(&st, &Ui { tab, hover: None, t: 0 }, 1.0).1.into_iter().map(|h| h.act).collect::<Vec<_>>();
        let system = acts(Tab::System);
        assert!(!system.contains(&Act::Connect) && !system.contains(&Act::Update));
        let online = acts(Tab::Online);
        assert!(online.contains(&Act::Toggle(Switch::Online)) && !online.contains(&Act::Name), "offline: só liga");
        let duel = acts(Tab::Duel);
        assert!(duel.contains(&Act::QuitDuel) && !duel.contains(&Act::Practice(1)));
    }

    #[test]
    fn the_top_strip_drags_but_not_over_buttons() {
        let st = busy_state();
        let (_, hits) = render(&st, &Ui::default(), 1.5);
        let px = |v: f32| ((MARGIN + v) * 1.5) as i32;
        assert!(grab(1.5, &hits, px(W / 2.0), px(20.0)));
        assert!(!grab(1.5, &hits, px(W - 33.0), px(33.0)), "o X fecha, não arrasta");
        assert!(!grab(1.5, &hits, px(W / 2.0), px(GRAB_H + 20.0)));
        assert!(!grab(1.5, &hits, 2, 2), "a sombra não arrasta");
    }

    #[test]
    fn hovering_changes_the_picture_and_animation_only_on_the_look_tab() {
        let st = busy_state();
        let ui = Ui { tab: Tab::Behavior, hover: None, t: 0 };
        let (a, _) = render(&st, &ui, 1.0);
        let (b, _) = render(&st, &Ui { hover: Some(Act::Toggle(Switch::Silent)), ..ui }, 1.0);
        assert_ne!(a.fingerprint(), b.fingerprint());
        assert_eq!(Ui { t: 5000, ..ui }.frame(), 0);
        assert_ne!(Ui { tab: Tab::Look, t: 5000, ..ui }.frame(), Ui { tab: Tab::Look, t: 0, ..ui }.frame());
    }

    #[test]
    fn corners_are_see_through_and_the_middle_is_solid() {
        let (c, _) = render(&State::default(), &Ui::default(), 1.0);
        let at = |x: f32, y: f32| c.px[((MARGIN + y) as usize) * c.w + (MARGIN + x) as usize] >> 24;
        assert!(at(0.0, 0.0) < 200, "canto redondo");
        assert_eq!(at(W / 2.0, H / 2.0), 255);
        assert_eq!(c.px[0] >> 24, 0, "longe da sombra é transparente");
    }
}
