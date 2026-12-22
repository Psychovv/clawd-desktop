//! A janela do Clawd: uma janelinha em camadas, sempre por cima, que anda junto com ele.
//! Pixels transparentes deixam o clique passar. Ícone perto do relógio com o menu.

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime, GetTickCount64};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::desktop::WinDesktop;
use super::system::{self, count, Config};
use super::panel_win::{self, PanelWin};
use super::ring_win::RingWin;
use super::war_win::WarWin;
use super::text::GdiText;
use super::toy_win::ToyWin;
use super::{lan_win, prompt, setup_win, updater, wide};
use crate::battle::{Battle, End};
use crate::play::{Game, Play};
use crate::duel::{Bot, Duel, Input, Key, Outcome, Pad, Rules, Stage, View};
use crate::panel::{self, Act, Switch, Tab};
use crate::ring;
use crate::field::{self, Field};
use crate::geom::Rect;
use crate::war::{self, War};
use crate::warmap;
use crate::skins;
use crate::agents::{parse_event, work_line, AgentEvent, Mood, Signal};
use crate::behavior::{self, Action};
use crate::canvas::Canvas;
use crate::net::{self, Event, Flight, Kind, Lan, Side};
use crate::netcheck::{self, Check};
use crate::render::{self, Placed};
use crate::rng::Rng;
use crate::update::{self, Release};
use crate::sim::{self, Desktop, Meet, Released, Sim};
use crate::sprite::{self, Painter};

const WM_TRAY: u32 = WM_APP + 1;
const WM_SETUP_DONE: u32 = WM_APP + 2;
const WM_UPDATE: u32 = WM_APP + 3;
/// Chegou convite para duelo: pergunta fora do relógio (a caixa de pergunta segura a janela).
const WM_DUEL_ASK: u32 = WM_APP + 4;
/// O mesmo para a Guerra de Clawds.
const WM_WAR_ASK: u32 = WM_APP + 40;
/// Acabou o teste de conexão.
const WM_NET_TEST: u32 = WM_APP + 5;
/// Procura atualização sozinho uma vez por dia (só avisa, não baixa).
const UPDATE_EVERY_S: u64 = 24 * 3600;
const TIMER: usize = 1;
/// O mouse saiu da janela (pedido com TrackMouseEvent).
const WM_MOUSELEAVE: u32 = 0x02A3;

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
/// Janela do painel aberta agora (para saber de quem é cada mensagem sem mexer no app).
static PANEL_HWND: AtomicIsize = AtomicIsize::new(0);

mod cmd {
    pub const PAUSE: usize = 1;
    pub const REACT: usize = 2;
    pub const STILL: usize = 3;
    pub const MONITORS: usize = 4;
    pub const SILENT: usize = 5;
    pub const WHIP: usize = 6;
    pub const PONTO: usize = 7;
    pub const SAUDE: usize = 8;
    pub const SIZE: usize = 10; // 10 + tamanho (2 a 5, e 8 = Troll)
    pub const CONNECT: usize = 20;
    pub const DISCONNECT: usize = 21;
    pub const AUTOSTART: usize = 30;
    pub const ADD_IP: usize = 42;
    pub const RECALL: usize = 43;
    pub const AUTO_VISIT: usize = 44;
    pub const BATTLE_MODE: usize = 45;
    pub const PRACTICE: usize = 46;
    pub const DUEL_QUIT: usize = 47;
    /// Treino em melhor de 3 e de 5.
    pub const PRACTICE3: usize = 48;
    pub const PRACTICE5: usize = 49;
    /// Guerra de Clawds contra o computador (fácil, normal, difícil) e sair dela.
    pub const WAR_EASY: usize = 90;
    pub const WAR_NORMAL: usize = 91;
    pub const WAR_HARD: usize = 92;
    pub const WAR_QUIT: usize = 93;
    pub const SKIN: usize = 80; // 80 + posição da skin (0 = nenhuma)
    pub const COLOR: usize = 50; // 50 + posição da cor
    pub const KIND: usize = 70; // 70 + posição do bichinho
    pub const UPDATE_CHECK: usize = 60;
    pub const UPDATE_INSTALL: usize = 61;
    /// Abrir o painel de configurações.
    pub const PANEL: usize = 62;
    /// Dar um biscoito e pôr/tirar a cesta.
    pub const COOKIE: usize = 63;
    pub const HOOP: usize = 64;
    /// Testar a conexão com os colegas.
    pub const NET_TEST: usize = 65;
    /// Ações por colega: PEER + SLOTS * posição na lista + ação.
    pub const PEER: usize = 1000;
    pub const SLOTS: usize = 20;
    pub const NOTE: usize = 0;
    pub const VISIT: usize = 1;
    pub const SEND_BACK: usize = 2;
    pub const FORGET: usize = 3;
    pub const CHALLENGE: usize = 4;
    pub const FIGHT: usize = 5;
    pub const DUEL: usize = 6;
    pub const DUEL3: usize = 7;
    pub const DUEL5: usize = 8;
    /// Chamar para a Guerra de Clawds.
    pub const WAR: usize = 9;
    pub const QUIT: usize = 99;
}

/// Quantos Clawds de colegas cabem na tela ao mesmo tempo.
const MAX_GUESTS: usize = 4;
/// Se o colega não devolver o seu Clawd nesse tempo, ele volta sozinho.
const AWAY_GIVE_UP_MS: u64 = 180_000;
/// De quanto em quanto tempo relê as placas de rede (Wi-Fi trocou, cabo entrou…).
const ADAPTERS_EVERY_MS: u64 = 30_000;
/// Sozinho na rede por esse tempo: sugere o teste de conexão.
const LONELY_MS: u64 = 15_000;
/// O teste espera pelo menos isso pelas respostas da busca.
const NET_TEST_MS: u64 = 4000;
/// Visitas sozinho: de quanto em quanto tempo (sorteado entre os dois).
const AUTO_VISIT_MIN_MS: u64 = 10 * 60_000;
const AUTO_VISIT_MAX_MS: u64 = 20 * 60_000;

/// O que a thread do teste de conexão descobriu.
struct NetFacts {
    nets: Vec<netcheck::NetIf>,
    firewall: netcheck::Firewall,
    targets: Vec<netcheck::Target>,
    /// O que deu errado ao liberar no firewall, se tentou.
    fix_error: Option<String>,
}

/// Uma linha da lista de colegas no menu.
struct Person {
    id: Option<u64>,
    name: String,
    label: String,
    /// "12 ms" (vazio se ainda não mediu).
    link: String,
    ip: Option<IpAddr>,
    by_ip: bool,
    guest_here: bool,
}

/// Visitante: o Clawd de um colega passeando na sua tela.
struct Guest {
    from: u64,
    pets: u32,
    whips: u32,
    throws: u32,
    /// Veio desafiar para uma batalha.
    challenge: bool,
    /// Resultado da batalha aqui (ganhou?), para contar ao dono.
    won: Option<bool>,
}

/// Batalha entre o seu Clawd (lutador 0) e um visitante (lutador 1).
struct Fight {
    battle: Battle,
    guest: u64,
    /// O visitante veio só para brigar: volta para casa logo depois.
    challenge: bool,
}

/// Brincadeira entre o seu Clawd (0) e um visitante (1): pega-pega, pedra-papel-tesoura…
struct Playing {
    play: Play,
    guest: u64,
    /// Quem chamou foi o seu Clawd (a brincadeira recebe os dois sempre na mesma ordem).
    home_first: bool,
}

/// Seu Clawd está na tela de um colega.
struct Away {
    to: u64,
    side: Side,
    since: u64,
    /// Levou um recado.
    note: bool,
    /// Desde quando o colega diz que não está com ele (sumiu lá).
    missing_since: Option<u64>,
    /// Chamado de volta pelo menu (se não voltar logo, volta sozinho).
    recalled_at: Option<u64>,
}

/// O colega não confirmou que está com ele por esse tempo: volta sozinho.
const LOST_AFTER_MS: u64 = 4000;
/// Chamado de volta e o colega não devolveu nesse tempo: volta sozinho.
const RECALL_WAIT_MS: u64 = 6000;

/// Seu Clawd está saindo para uma visita escolhida (talvez levando um recado).
struct Trip {
    to: u64,
    note: Option<String>,
    /// Vai desafiar para uma batalha.
    battle: bool,
}

/// Quem roda o duelo.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    /// Treino contra o computador: tudo aqui.
    Practice,
    /// Você convidou: o jogo roda aqui e vai para o colega.
    Host(u64),
    /// Você aceitou: o jogo vem do colega e as suas teclas vão para lá.
    Guest(u64),
}

impl Role {
    fn peer(self) -> Option<u64> {
        match self {
            Role::Practice => None,
            Role::Host(id) | Role::Guest(id) => Some(id),
        }
    }
}

/// Sem notícia do outro PC por esse tempo, o duelo acaba.
const DUEL_SILENCE_MS: u64 = 4000;
/// Convite para duelo sem resposta por esse tempo: desiste.
const DUEL_ASK_MS: u64 = 30_000;
/// Sem notícia do outro PC por esse tempo, a guerra acaba.
const WAR_SILENCE_MS: u64 = 6000;
/// Quem convidou continua mandando o resultado um pouco, para o outro não perder o fim.
const DUEL_LINGER_MS: u64 = 800;

/// Duelo acontecendo: o seu Clawd e o do outro na arena, comandados pelo teclado.
struct DuelRun {
    role: Role,
    /// O jogo (no treino e em quem convidou).
    game: Option<Duel>,
    bot: Option<Bot>,
    view: View,
    /// Quem convidou: quadros mandados. Quem aceitou: teclas mandadas.
    sent: u32,
    /// Último número recebido do outro PC (para ignorar pacote atrasado).
    got: u32,
    remote: Input,
    heard_at: u64,
    /// O Clawd do outro, desenhado aqui.
    foe: Body,
    ring: RingWin,
    pad: Pad,
    names: [String; 2],
    colors: [u32; 2],
    /// Título de cada um pelas vitórias ("Faixa preta").
    titles: [&'static str; 2],
    /// Qual lutador é o seu.
    me: usize,
    scale: f32,
    /// Começo do ringue (x de tela), começo da arena (x = 0 do duelo) e o chão.
    ring_left: i32,
    arena_left: f32,
    floor: f32,
    said: [u32; 2],
    over_at: Option<u64>,
    /// Aviso grande no ringue (ex.: "conectando…").
    notice: Option<String>,
    /// Os Clawds já foram postos por cima do ringue.
    stacked: bool,
    /// Vida de cada um no último quadro (para o som do golpe).
    hp: [f32; 2],
}

impl Drop for DuelRun {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.foe.hwnd) };
    }
}

/// Uma janela com um Clawd dentro (o seu ou o de um colega).
struct Body {
    hwnd: HWND,
    sim: Sim,
    canvas: Canvas,
    mem_dc: HDC,
    dib: HBITMAP,
    bits: *mut u32,
    dib_size: (i32, i32),
    last_fp: u64,
    last_place: (i32, i32, i32, i32),
    placed: Option<Placed>,
    shown: bool,
    guest: Option<Guest>,
    /// Tamanho escolhido pelo dono (visitante). O seu segue o menu.
    size: Option<u8>,
    /// Escondido atrás desta janela (espiando), fora do "sempre por cima".
    behind: Option<u64>,
}

impl Body {
    fn new(hwnd: HWND, sim: Sim, guest: Option<Guest>) -> Body {
        Body {
            hwnd,
            sim,
            canvas: Canvas::new(1, 1),
            mem_dc: unsafe { CreateCompatibleDC(null_mut()) },
            dib: null_mut(),
            bits: null_mut(),
            dib_size: (0, 0),
            last_fp: 0,
            last_place: (0, 0, 0, 0),
            placed: None,
            shown: false,
            guest,
            size: None,
            behind: None,
        }
    }

    fn hide(&mut self) {
        if self.shown {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
        }
    }

    fn draw(&mut self, desk: &WinDesktop, text: &mut GdiText) {
        if self.sim.is_away() {
            self.hide();
            self.placed = None;
            return;
        }
        let frame = self.sim.frame(desk);
        let (w, h) = self.sim.size();
        let work = desk.work_area(frame.x + w / 2.0, frame.feet - h / 2.0);
        let placed = render::render(&mut self.canvas, &frame, self.sim.scale, &work, text);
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

    /// Intervalo do relógio que esse Clawd precisa agora.
    fn timer_ms(&self) -> u32 {
        let action = self.sim.action();
        if self.sim.is_away() {
            250
        } else if self.sim.dragging() || self.sim.fighting() || behavior::airborne(action) || action == Action::Walk {
            16
        } else if action == Action::Sleep {
            100
        } else {
            40
        }
    }

    /// Espiando atrás de uma janela: desce para baixo dela; terminou, volta para cima de tudo.
    fn layer(&mut self) {
        let want = if self.sim.action() == Action::Peek { self.sim.peek_behind } else { None };
        if want == self.behind {
            return;
        }
        self.behind = want;
        unsafe {
            match want {
                // ficar logo depois de uma janela comum tira o "sempre por cima"
                Some(id) => SetWindowPos(self.hwnd, id as usize as HWND, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER),
                None => SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER),
            };
        }
    }

    fn keep_on_top(&self) {
        if self.shown && self.behind.is_none() {
            unsafe {
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
        }
    }
}

impl Drop for Body {
    fn drop(&mut self) {
        unsafe {
            if !self.dib.is_null() {
                DeleteObject(self.dib as HGDIOBJ);
            }
            DeleteDC(self.mem_dc);
            if self.guest.is_some() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

struct App {
    tray: HWND,
    icon: HICON,
    whip_cursor: HCURSOR,
    desk: WinDesktop,
    home: Body,
    guests: Vec<Body>,
    text: GdiText,
    cfg: Config,
    clock: Instant,
    inbox: PathBuf,
    last_inbox: u64,
    last_slow: u64,
    ponto: crate::ponto::Ponto,
    saude: crate::saude::Saude,
    /// Reuniões do Teams (calendário publicado).
    agenda: crate::agenda::Agenda,
    cal_slot: Arc<Mutex<Option<Result<Vec<crate::agenda::Meeting>, String>>>>,
    cal_busy: bool,
    /// Quando buscar o calendário de novo.
    cal_at: u64,
    /// Acabou de colar o link: fala o resultado da busca.
    cal_loud: bool,
    cal_error: Option<String>,
    /// Link da reunião avisada: clicar no balão entra (até um tempinho depois).
    join: Option<(String, u64)>,
    last_windows: u64,
    last_topmost: u64,
    last_adapters: u64,
    fullscreen: bool,
    timer_ms: u32,
    setup: Arc<Mutex<Option<String>>>,
    setup_running: bool,
    lan: Option<Lan>,
    lan_id: u64,
    /// Quando ligou o modo online, o IP daqui e por que não ligou (se não deu).
    lan_since: u64,
    my_ip: String,
    net_error: Option<Check>,
    /// Teste de conexão: o que aparece no painel, o relatório e o que a thread descobriu.
    net_test: Option<panel::NetTest>,
    net_busy: bool,
    net_report: String,
    net_slot: Arc<Mutex<Option<NetFacts>>>,
    away: Option<Away>,
    next_peer: usize,
    trip: Option<Trip>,
    next_auto: u64,
    rng: Rng,
    /// Próxima brincadeira entre o seu Clawd e um visitante.
    next_meet: u64,
    first_meet: bool,
    fight: Option<Fight>,
    playing: Option<Playing>,
    ghost_check_at: u64,
    /// Batalha pedida, esperando os dois ficarem no chão: (visitante, prazo).
    fight_wait: Option<(u64, u64)>,
    duel: Option<DuelRun>,
    /// Convite de duelo que você mandou: (para quem, prazo).
    duel_out: Option<(u64, u64)>,
    /// Quantos rounds no convite que você mandou.
    duel_rounds: u8,
    /// Convite que chegou e ainda não foi respondido: (de quem, cor e tamanho, prazo, rounds).
    duel_in: Option<(u64, Option<net::Look>, u64, u8)>,
    update: Arc<Mutex<Option<UpdateMsg>>>,
    update_busy: bool,
    /// Procura pedida no menu (mostra o resultado mesmo se não tiver nada novo).
    update_manual: bool,
    /// Versão nova encontrada (ainda não instalada).
    newer: Option<Release>,
    /// Painel de configurações, quando aberto, e a última aba vista.
    panel: Option<PanelWin>,
    panel_tab: Tab,
    /// Dia (AAAAMMDD) em que escolheu o enfeite e falou a frase da data.
    season_day: u32,
    /// Brinquedos soltos pela tela (biscoitos, cesta).
    toys: Vec<ToyWin>,
    /// De quem ele lembra (carinho, arremesso, saudade).
    memory: crate::memory::Memory,
    /// Quando salvou a fome, o sono e a alegria pela última vez.
    life_saved: u64,
    /// Teclado (só a contagem), som e janela da frente.
    feel: super::feel::Feel,
    /// Quando aparece a próxima coisinha para a coleção.
    item_at: u64,
    /// Torre de três: a brincadeira e os dois visitantes.
    tower: Option<(crate::play::Tower, u64, u64)>,
    /// Modo troll: o que ele aprontou (janela e, se empurrou, onde ela estava).
    trolled: Vec<(HWND, Option<RECT>)>,
    /// Próximo bloco do castelinho, o último posto e quando vem o passarinho.
    castle_at: u64,
    castle_built: u64,
    bird_at: u64,
    /// Quem está assistindo ao seu duelo: (colega, até quando).
    watchers: Vec<(u64, u64)>,
    /// Você assistindo ao duelo de um colega.
    watch: Option<WatchRun>,
    /// Guerra de Clawds.
    war: Option<WarRun>,
    /// Convite de guerra que você mandou: (para quem, prazo, o que ofereceu).
    war_out: Option<(u64, u64, net::WarOffer)>,
    /// Onde você deixou a janelinha da guerra (canto de cima, à direita).
    war_at: Option<(i32, i32)>,
    /// Convite que chegou: (de quem, visual, prazo, o que ofereceu).
    war_in: Option<(u64, Option<net::Look>, u64, net::WarOffer)>,
    /// Torneio, quando começa a próxima luta (0 = esperando a atual) e contra quem é a luta
    /// de agora (`Some(0)`: um robô).
    tourney: Option<crate::tourney::Tourney>,
    tourney_at: u64,
    tourney_match: Option<u64>,
    /// Recordes dos colegas que já avisou: (colega, embaixadinhas).
    beaten: Vec<(u64, u32)>,
    /// Modo foco: trabalhando (true) ou na pausa, e até quando.
    focus: Option<(bool, u64)>,
    /// Resumo do dia dos agentes.
    agent_day: crate::summary::Day,
    /// Som tocando agora (o Windows lê daqui) e o próximo a tocar.
    sound: Vec<u8>,
    sfx: Option<crate::sound::Sound>,
    /// Embaixadinhas da sequência de agora (para o som de cada toque).
    juggles: u32,
    /// Quando conferiu as conquistas pela última vez.
    medals_at: u64,
}

/// Guerra pela rede: com quem, quem roda o jogo e o que chegou.
struct WarLink {
    peer: u64,
    /// Este PC roda o jogo (foi ele que convidou).
    host: bool,
    sent: u32,
    got: u32,
    heard_at: u64,
    sent_at: u64,
    /// Teclas de quem aceitou.
    order: crate::warnet::Order,
    /// O outro saiu: o resto (só o resultado) roda aqui.
    gone: bool,
    /// Turno em que você escolheu a arma (a escolha vai junto até ele acabar).
    turn: u32,
}

/// O que o mouse está fazendo na janelinha.
#[derive(Clone, Copy, PartialEq)]
enum WarDrag {
    None,
    /// Arrastando a janela: distância do cursor até o canto.
    Window(i32, i32),
    /// Arrastando o mapa: último ponto.
    Map(i32, i32),
    /// Olhando pelo minimapa.
    Mini,
    /// Atirando com uma arma de clicar.
    Fire,
}

/// Guerra de Clawds acontecendo: o jogo, o computador e a janelinha.
struct WarRun {
    game: War,
    bot: war::Bot,
    /// Contra um colega.
    link: Option<WarLink>,
    /// Seu time.
    me: usize,
    field: Field,
    canvas: Canvas,
    win: WarWin,
    text: GdiText,
    sides: [field::Side; 2],
    /// Teclas apertadas agora.
    keys: war::Input,
    cam: field::Cam,
    /// Canto de cima, à direita, da janela (recolher e abrir não tira ela do lugar).
    corner: (i32, i32),
    drag: WarDrag,
    /// Último lugar do mouse na janela.
    mouse: Option<(i32, i32)>,
    /// O clique segura o tiro até aqui, para um toque rápido não se perder na rede.
    fire_until: u64,
    /// Recolhida na tirinha.
    folded: bool,
    /// Até quando o jogo já andou (o resto vai para o próximo quadro).
    at: u64,
    drawn_at: u64,
    focused: bool,
}

/// Assistindo ao duelo de um colega: o ringue e os dois lutadores, tudo vindo da rede.
struct WatchRun {
    host: u64,
    ring: RingWin,
    bodies: [Body; 2],
    names: [String; 2],
    colors: [u32; 2],
    titles: [&'static str; 2],
    view: View,
    got: u32,
    heard_at: u64,
    asked_at: u64,
    scale: f32,
    ring_left: i32,
    arena_left: f32,
    floor: f32,
    said: [u32; 2],
    over_at: Option<u64>,
    notice: Option<String>,
    stacked: bool,
    hp: [f32; 2],
}

impl Drop for WatchRun {
    fn drop(&mut self) {
        for b in &self.bodies {
            unsafe { DestroyWindow(b.hwnd) };
        }
    }
}

enum UpdateMsg {
    Checked(Result<Option<Release>, String>),
    Installed(Result<(), String>),
}

/// Hora local do Windows, para o lembrete do ponto.
fn local_now() -> crate::ponto::Local {
    let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    crate::ponto::Local {
        day: st.wYear as u32 * 10_000 + st.wMonth as u32 * 100 + st.wDay as u32,
        weekday: st.wDayOfWeek as u8,
        minute: st.wHour * 60 + st.wMinute,
    }
}

/// Quanto o relógio daqui está à frente do UTC (segundos; Brasília: -3 h).
fn local_offset() -> i64 {
    let secs = |st: &windows_sys::Win32::Foundation::SYSTEMTIME| {
        crate::agenda::days_from_civil(st.wYear as i64, st.wMonth as i64, st.wDay as i64) * 86_400
            + st.wHour as i64 * 3600
            + st.wMinute as i64 * 60
            + st.wSecond as i64
    };
    let mut local: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    let mut utc: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe {
        GetLocalTime(&mut local);
        GetSystemTime(&mut utc);
    }
    // arredonda para 15 min (os dois relógios são lidos em instantes um pouquinho diferentes)
    ((secs(&local) - secs(&utc)) as f64 / 900.0).round() as i64 * 900
}

/// Abre um link (o do Teams abre o app do Teams).
fn open_url(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(url).as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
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

const CLASS: &str = "ClawdDesktop";

/// Janela em camadas, sempre por cima, que não rouba o foco.
fn clawd_window() -> HWND {
    unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_ACCEPTFILES,
            wide(CLASS).as_ptr(),
            wide("Clawd").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    }
}

pub fn run() {
    unsafe {
        let name = wide("Local\\ClawdDesktopApp");
        // Logo depois de atualizar, a versão antiga ainda está fechando: espera ela sair.
        let updated = std::env::args().any(|a| a == updater::ARG_UPDATED);
        let mut tries = if updated { 50 } else { 1 };
        let _mutex = loop {
            let m = CreateMutexW(null(), 1, name.as_ptr());
            if GetLastError() != ERROR_ALREADY_EXISTS {
                break m;
            }
            CloseHandle(m);
            tries -= 1;
            if tries == 0 {
                message("O Clawd já está rodando. Procure o ícone dele perto do relógio.");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        };
        updater::clean_up();
        super::setup_win::refresh_hook_exe();
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);

        let instance = GetModuleHandleW(null());
        let class = wide(CLASS);
        let mut cfg = Config::load();
        let icon = make_icon(cfg.body(), cfg.kind);
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: make_icon(sprite::ORANGE, sprite::Kind::Clawd),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let hwnd = clawd_window();
        let tray = CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), wide("Clawd").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        if hwnd.is_null() || tray.is_null() {
            message("Não consegui criar a janela do Clawd.");
            return;
        }

        let inbox = crate::inbox_dir();
        let _ = std::fs::create_dir_all(&inbox);
        let _ = crate::inbox::drain(&inbox);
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
        sim.body = cfg.body();
        sim.kind = cfg.kind;
        if !cfg.record.unlocked(cfg.skin) {
            cfg.skin = sprite::Skin::None;
        }
        sim.skin = cfg.skin;
        sim.juggle_best = cfg.record.juggle_best;
        {
            let away_ms = unix_now().saturating_sub(cfg.life_at).min(7 * 86_400) * 1000;
            let away_ms = if cfg.life_at == 0 { 0 } else { away_ms };
            let mut rng = Rng::new(seed ^ 0x11fe);
            sim.life = crate::life::Life::load(&cfg.life, away_ms, &mut rng, 0);
        }
        let lan_id = (seed ^ ((std::process::id() as u64) << 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let online = cfg.online;

        let memory = crate::memory::Memory::load(&cfg.memory);
        let agent_day = crate::summary::Day::load(&cfg.agent_day);
        let app = App {
            tray,
            icon,
            whip_cursor: make_whip_cursor(),
            desk,
            home: Body::new(hwnd, sim, None),
            guests: Vec::new(),
            text: GdiText::default(),
            cfg,
            clock,
            inbox,
            last_inbox: 0,
            last_slow: 0,
            ponto: Default::default(),
            saude: Default::default(),
            agenda: Default::default(),
            cal_slot: Arc::new(Mutex::new(None)),
            cal_busy: false,
            cal_at: 0,
            cal_loud: false,
            cal_error: None,
            join: None,
            last_windows: 0,
            last_topmost: 0,
            last_adapters: 0,
            fullscreen: false,
            timer_ms: 0,
            setup: Arc::new(Mutex::new(None)),
            setup_running: false,
            lan: None,
            lan_id,
            lan_since: 0,
            my_ip: String::new(),
            net_error: None,
            net_test: None,
            net_busy: false,
            net_report: String::new(),
            net_slot: Arc::new(Mutex::new(None)),
            away: None,
            next_peer: 0,
            trip: None,
            next_auto: 0,
            rng: Rng::new(seed ^ 0x5eed),
            next_meet: 0,
            first_meet: false,
            fight: None,
            playing: None,
            ghost_check_at: 0,
            fight_wait: None,
            duel: None,
            duel_out: None,
            duel_rounds: 1,
            duel_in: None,
            update: Arc::new(Mutex::new(None)),
            update_busy: false,
            update_manual: false,
            newer: None,
            panel: None,
            panel_tab: Tab::Look,
            season_day: 0,
            toys: Vec::new(),
            memory,
            life_saved: 0,
            feel: super::feel::Feel::new(),
            item_at: 0,
            tower: None,
            trolled: Vec::new(),
            castle_at: 2 * 60_000,
            castle_built: 0,
            bird_at: 8 * 60_000,
            watchers: Vec::new(),
            watch: None,
            war: None,
            war_out: None,
            war_at: None,
            war_in: None,
            tourney: None,
            tourney_at: 0,
            tourney_match: None,
            beaten: Vec::new(),
            focus: None,
            agent_day,
            sound: Vec::new(),
            sfx: None,
            juggles: 0,
            medals_at: 0,
        };
        APP.with(|c| *c.borrow_mut() = Some(app));
        panel_win::dark_menus(tray);
        add_tray(tray, icon, false);
        let failed = if online { with_app(|a| a.go_online()).flatten() } else { None };
        if let Some(err) = failed {
            message(&err);
        }
        with_app(|a| {
            if updated {
                let now = a.now();
                a.home.sim.say(&format!("atualizei! versão {}", update::VERSION), now);
            }
            a.set_timer(33);
            a.tick();
        });

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with_app(|a| {
            a.close_panel();
            a.go_offline();
        });
        remove_tray(tray);
        APP.with(|c| c.borrow_mut().take());
    }
}

/// Modo foco: trabalho e pausa.
const FOCUS_WORK_MS: u64 = 25 * 60_000;
const FOCUS_BREAK_MS: u64 = 5 * 60_000;
/// Quem assiste pede de novo a cada tanto; sem pedido por `WATCH_KEEP_MS`, para de mandar.
const WATCH_ASK_MS: u64 = 2000;
const WATCH_KEEP_MS: u64 = 5000;

impl App {
    /* ---------- Equipe: placar, assistir, torneio ---------- */

    /// O que os colegas veem de você no placar, e se você está num duelo que dá para assistir.
    fn sync_board(&mut self) {
        let board = net::Board {
            wins: self.cfg.record.wins,
            juggle: self.cfg.record.juggle_best,
            hoop: self.cfg.hoop_best,
            duo: self.cfg.duo_best,
            titles: self.cfg.record.titles,
            war_wins: self.cfg.record.war_wins,
            war_losses: self.cfg.record.war_losses,
        };
        let dueling = self.duel.as_ref().and_then(|d| match d.role {
            Role::Host(foe) => Some((self.lan_id, foe)),
            Role::Guest(host) => Some((host, self.lan_id)),
            Role::Practice => None,
        });
        let Some(lan) = self.lan.as_mut() else { return };
        lan.board = board;
        lan.dueling = dueling;
    }

    /// Placar da equipe para o painel (você incluído), do mais vitorioso para o menos.
    fn team_rows(&self) -> Vec<panel::TeamRow> {
        let mut rows = vec![panel::TeamRow {
            name: self.cfg.name.clone(),
            wins: self.cfg.record.wins,
            juggle: self.cfg.record.juggle_best,
            hoop: self.cfg.hoop_best,
            titles: self.cfg.record.titles,
            war: self.cfg.record.war_wins,
            war_losses: self.cfg.record.war_losses,
            me: true,
            watch: None,
        }];
        if let Some(lan) = &self.lan {
            for p in lan.peers() {
                let b = p.board.unwrap_or_default();
                rows.push(panel::TeamRow {
                    name: p.name.clone(),
                    wins: b.wins,
                    juggle: b.juggle,
                    hoop: b.hoop,
                    titles: b.titles,
                    war: b.war_wins,
                    war_losses: b.war_losses,
                    me: false,
                    // não dá para assistir a um duelo seu
                    watch: p.duel.map(|(host, _)| host).filter(|&h| h != self.lan_id),
                });
            }
        }
        rows.sort_by(|a, b| b.wins.cmp(&a.wins).then(b.juggle.cmp(&a.juggle)).then(b.me.cmp(&a.me)));
        rows
    }

    /// Colega bateu o seu recorde de embaixadinhas: avisa (uma vez por recorde).
    fn check_beaten(&mut self, now: u64) {
        let mine = self.cfg.record.juggle_best;
        let Some(lan) = &self.lan else { return };
        let mut line = None;
        for p in lan.peers() {
            let theirs = p.board.map_or(0, |b| b.juggle);
            if theirs <= mine || theirs < 3 {
                continue;
            }
            match self.beaten.iter_mut().find(|(id, _)| *id == p.id) {
                Some((_, seen)) if *seen >= theirs => {}
                Some((_, seen)) => {
                    *seen = theirs;
                    line = Some(format!("{} bateu seu recorde de embaixadinhas: {theirs}! bora treinar? ⚽", p.name));
                }
                None => {
                    // a primeira vez que vê o colega não é "bateu": só guarda
                    self.beaten.push((p.id, theirs));
                }
            }
        }
        if let Some(line) = line {
            self.home.sim.chat(&line, now);
        }
    }

    /// Um colega quer assistir ao seu duelo: manda quem está lutando e passa a mandar os quadros.
    fn watch_asked(&mut self, from: u64, now: u64) {
        let Some(d) = self.duel.as_ref().filter(|d| matches!(d.role, Role::Host(_))) else { return };
        let mine = self.cfg.look();
        let foe = net::Look { color: d.foe.sim.body, size: self.cfg.size, kind: d.foe.sim.kind, skin: d.foe.sim.skin, wins: 0 };
        let names = d.names.clone();
        let new = !self.watchers.iter().any(|(id, _)| *id == from);
        self.watchers.retain(|(id, _)| *id != from);
        self.watchers.push((from, now + WATCH_KEEP_MS));
        if let Some(lan) = &self.lan {
            lan.send_duel_info(from, names, [Some(mine), Some(foe)]);
        }
        if new {
            let line = format!("{} está assistindo! 🍿", self.peer_name(from));
            self.home.sim.say(&line, now);
        }
    }

    /// Painel: assistir ao duelo de um colega (`host`: quem roda o duelo).
    fn start_watch(&mut self, host: u64) {
        let now = self.now();
        if self.watch.is_some() {
            return;
        }
        if let Some(why) = self.duel_busy() {
            self.home.sim.say(why, now);
            return;
        }
        let Some(ring) = RingWin::new(CLASS) else { return };
        let hwnds = [clawd_window(), clawd_window()];
        if hwnds.iter().any(|h| h.is_null()) {
            for h in hwnds.into_iter().filter(|h| !h.is_null()) {
                unsafe { DestroyWindow(h) };
            }
            return;
        }
        let (w, h) = self.home.sim.size();
        let work = self.desk.work_area(self.home.sim.x + w / 2.0, self.home.sim.feet - h / 2.0);
        let fit = ((work.width() - 16.0) / ring::layout(1.0).w as f32).floor().max(1.0);
        let scale = (self.cfg.size as f32).min(fit).max(1.0);
        let layout = ring::layout(scale);
        let ring_left = (work.left + (work.width() - layout.w as f32) / 2.0).round() as i32;
        let names = ["…".to_string(), "…".to_string()];
        let looks = [foe_look(host, None), foe_look(host.rotate_left(7), None)];
        let bodies = hwnds.map(|hwnd| {
            let mut sim = Sim::new(&self.desk, scale, now ^ hwnd as u64, now);
            sim.set_puppet(true, now);
            sim.hush();
            sim.silent = self.cfg.silent;
            Body::new(hwnd, sim, None)
        });
        let view = Duel::with_rules(Rules::new(3), now).view();
        let mut run = WatchRun {
            host,
            ring,
            bodies,
            names,
            colors: [looks[0].color, looks[1].color],
            titles: ["", ""],
            hp: [view.fighters[0].hp, view.fighters[1].hp],
            view,
            got: 0,
            heard_at: now,
            asked_at: now,
            scale,
            ring_left,
            arena_left: ring_left as f32 + layout.arena_x as f32,
            floor: work.bottom,
            said: [0; 2],
            over_at: None,
            notice: Some("conectando…".to_string()),
            stacked: false,
        };
        for (b, look) in run.bodies.iter_mut().zip(looks) {
            b.sim.body = look.color;
            b.sim.kind = look.kind;
        }
        if let Some(lan) = &self.lan {
            lan.watch(host);
        }
        self.watch = Some(run);
        self.sync_own();
        self.home.sim.act(Action::Popcorn, now);
        self.home.sim.say(&format!("bora assistir {}! 🍿", self.peer_name(host)), now);
        self.set_timer(16);
    }

    /// Chegou quem está lutando no duelo que você assiste.
    fn watch_info(&mut self, from: u64, names: [String; 2], looks: [Option<net::Look>; 2]) {
        let Some(w) = self.watch.as_mut().filter(|w| w.host == from) else { return };
        for i in 0..2 {
            let look = foe_look(from.rotate_left(i as u32 * 7), looks[i]);
            let gold = look.skin == sprite::Skin::Gold;
            w.colors[i] = if gold { 0xffe8b923 } else { look.color };
            w.titles[i] = skins::title(look.wins);
            let b = &mut w.bodies[i].sim;
            b.body = look.color;
            b.kind = look.kind;
            b.skin = look.skin;
            b.tag = Some(names[i].clone());
        }
        w.names = names;
    }

    fn end_watch(&mut self, line: Option<String>, now: u64) {
        if self.watch.take().is_none() {
            return;
        }
        self.sync_own();
        self.last_slow = 0;
        if let Some(line) = line {
            self.home.sim.say(&line, now);
        }
    }

    /// Um passo de quem assiste: pede de novo, põe os lutadores onde o duelo diz, acaba no fim.
    fn run_watch(&mut self, now: u64) {
        let Some(w) = self.watch.as_mut() else { return };
        if now.saturating_sub(w.asked_at) >= WATCH_ASK_MS {
            w.asked_at = now;
            if let Some(lan) = &self.lan {
                lan.watch(w.host);
            }
        }
        if now.saturating_sub(w.heard_at) > DUEL_SILENCE_MS + if w.got == 0 { 4000 } else { 0 } {
            let line = if w.got == 0 { "o duelo já tinha acabado…" } else { "a transmissão caiu…" };
            self.end_watch(Some(line.into()), now);
            return;
        }
        for i in 0..2 {
            let f = &w.view.fighters[i];
            let body = &mut w.bodies[i];
            let x = w.arena_left + (f.x + w.view.shake) * w.scale;
            let feet = w.floor - f.y * w.scale;
            body.sim.pose(x, feet, f.facing, f.action, f.t, Some(f.hp), now);
            if f.hp < w.hp[i] - 0.001 {
                self.sfx = Some(crate::sound::Sound::Hit);
            }
            w.hp[i] = f.hp;
            if f.say_n != w.said[i] {
                w.said[i] = f.say_n;
                if !f.say.is_empty() {
                    body.sim.say(&f.say, now);
                }
            }
        }
        // o seu Clawd fica de pipoca na mão, torcendo
        if self.home.sim.free() && self.home.sim.action() != Action::Popcorn {
            self.home.sim.act(Action::Popcorn, now);
        }
        if w.view.stage == Stage::Over {
            let over_at = *w.over_at.get_or_insert(now);
            if now >= over_at + 2500 {
                let line = match w.view.outcome {
                    Some(Outcome::Winner(i)) => format!("{} venceu! que luta! 👏", w.names[i]),
                    Some(Outcome::Draw) => "empate! que luta! 👏".to_string(),
                    None => "acabou!".to_string(),
                };
                self.end_watch(Some(line), now);
            }
        }
    }

    fn draw_watch(&mut self) {
        let Some(w) = self.watch.as_mut() else { return };
        for b in w.bodies.iter_mut() {
            b.draw(&self.desk, &mut self.text);
        }
        let names = [w.names[0].as_str(), w.names[1].as_str()];
        // me = 2: nenhum dos dois é você
        let info = ring::Info { names, colors: w.colors, titles: w.titles, me: 2, focused: true, notice: w.notice.as_deref() };
        let shake = (w.view.shake * w.scale).round() as i32;
        w.ring.draw(w.scale, &w.view, &info, &mut self.text, w.ring_left + shake, w.floor.round() as i32);
        if !w.stacked {
            w.stacked = true;
            for b in &w.bodies {
                b.keep_on_top();
            }
        }
    }

    /// Painel: começa um torneio de 4 ou 8 (0 = sai do torneio).
    fn start_tourney(&mut self, size: u8) {
        let now = self.now();
        if size == 0 {
            if self.tourney.take().is_some() {
                self.tourney_match = None;
                self.home.sim.say("saí do torneio…", now);
            }
            return;
        }
        if let Some(why) = self.duel_busy() {
            self.home.sim.say(why, now);
            return;
        }
        let colleagues: Vec<(u64, String, u32)> =
            self.lan.as_ref().map(|l| l.peers().iter().map(|p| (p.id, p.name.clone(), p.board.map_or(0, |b| b.wins))).collect()).unwrap_or_default();
        let t = crate::tourney::Tourney::new(&self.cfg.name, self.cfg.record.wins, &colleagues, size as usize, now ^ self.lan_id);
        let people = t.players.iter().filter(|p| p.peer.is_some()).count();
        let line = if people == 0 { format!("torneio de {size}! hoje é contra os robôs 🤖") } else { format!("torneio de {size} com {}! 🏆", panel::plural(people as u32, "colega", "colegas")) };
        self.home.sim.say(&line, now);
        self.tourney = Some(t);
        self.tourney_match = None;
        self.tourney_at = now + 4000;
    }

    /// Hora da próxima luta do torneio: chama o colega (ou o robô).
    fn tourney_tick(&mut self, now: u64) {
        let Some(t) = self.tourney.as_ref() else { return };
        if t.over() || self.tourney_at == 0 || now < self.tourney_at {
            return;
        }
        if self.duel_busy().is_some() || self.duel_out.is_some() || self.duel_in.is_some() || self.watch.is_some() {
            return;
        }
        let Some(next) = t.next() else { return };
        self.tourney_at = 0;
        let round = t.round();
        match next {
            crate::tourney::Next::Bot { name } => {
                self.home.sim.say(&format!("{round}: contra o {name}!"), now);
                self.tourney_match = Some(0);
                self.practice_named(3, &name);
                if self.duel.is_none() {
                    self.tourney_match = None;
                    self.tourney_at = now + 5000;
                }
            }
            crate::tourney::Next::Peer { id, name } => {
                let online = self.lan.as_ref().is_some_and(|l| l.peer(id).is_some());
                if !online {
                    self.tourney_match = Some(id);
                    self.tourney_result(true, Some(format!("{name} saiu da rede: W.O.!")), now);
                    return;
                }
                self.tourney_match = Some(id);
                self.invite_duel(id, 3);
                if self.duel_out.is_none() {
                    self.tourney_result(true, Some(format!("{name} não deu para chamar: W.O.!")), now);
                } else {
                    self.home.sim.say(&format!("{round} do torneio: chamei {name}! (melhor de 3)"), now);
                }
            }
        }
    }

    /// Resultado da sua luta do torneio (`why`: W.O., quando não teve luta).
    fn tourney_result(&mut self, won: bool, why: Option<String>, now: u64) {
        self.tourney_match = None;
        let Some(t) = self.tourney.as_mut() else { return };
        let mut lines = t.report(won);
        if let Some(why) = why {
            lines.insert(0, why);
        }
        let state = t.state.clone();
        let summary = t.summary();
        match state {
            crate::tourney::State::Champion => {
                self.cfg.record.titles += 1;
                self.cfg.save();
                self.sync_look();
                self.sfx = Some(crate::sound::Sound::Record);
                let skin = if self.cfg.record.titles == 1 { " liberei a skin Campeão! (painel → Aparência)" } else { "" };
                self.home.sim.say(&format!("🏆 CAMPEÃO DO TORNEIO!{skin}"), now);
                self.home.sim.act(Action::Celebrate, now);
            }
            crate::tourney::State::Out { .. } => {
                lines.push(summary);
                self.home.sim.say(&lines.join(" · "), now);
            }
            crate::tourney::State::Waiting => {
                lines.push(format!("próxima: {summary}"));
                self.home.sim.say(&lines.join(" · "), now);
                self.tourney_at = now + 6000;
            }
        }
        self.redraw_panel(false);
    }

    /* ---------- Conquistas, sons, foco, resumo do dia ---------- */

    fn medal_stats(&self) -> crate::achievements::Stats {
        let c = &self.cfg.counts;
        let r = &self.cfg.record;
        crate::achievements::Stats {
            pets: self.home.sim.life.pets.max(c[count::PETS]),
            throws: c[count::THROWS],
            notes: c[count::NOTES],
            visits: c[count::VISITS],
            cookies: self.home.sim.life.cookies.max(c[count::COOKIES]),
            wins: r.wins,
            practice_wins: r.practice_wins,
            juggle_best: r.juggle_best,
            duo_best: self.cfg.duo_best,
            baskets: self.cfg.baskets,
            hoop_best: self.cfg.hoop_best,
            found: self.cfg.collection.iter().filter(|&&n| n > 0).count() as u32,
            castles: c[count::CASTLES],
            titles: r.titles,
            friendship: self.memory.friends.iter().map(|f| self.memory.friendship(&f.name)).max().unwrap_or(0),
            focus: c[count::FOCUS],
            war_practice: r.war_practice,
            war_wins: r.war_wins,
        }
    }

    /// Ganhou conquista nova? Guarda e conta.
    fn check_medals(&mut self, now: u64) {
        let new: Vec<(&str, &str, &str)> = crate::achievements::new_ones(&self.medal_stats(), &self.cfg.achieved).into_iter().map(|a| (a.id, a.emoji, a.name)).collect();
        if new.is_empty() {
            return;
        }
        for (id, _, _) in &new {
            self.cfg.achieved.push(id.to_string());
        }
        self.cfg.counts[count::PETS] = self.home.sim.life.pets.max(self.cfg.counts[count::PETS]);
        self.cfg.counts[count::COOKIES] = self.home.sim.life.cookies.max(self.cfg.counts[count::COOKIES]);
        self.cfg.save();
        let line = match new.as_slice() {
            [(_, emoji, name)] => format!("🏅 conquista: {emoji} {name}!"),
            many => format!("🏅 {} conquistas novas! (painel → Conquistas)", many.len()),
        };
        if self.duel.is_none() {
            self.home.sim.say(&line, now);
        }
        self.redraw_panel(false);
    }

    /// Toca um som (se os sons estiverem ligados). Para o anterior antes de trocar o buffer.
    fn play(&mut self, s: crate::sound::Sound) {
        if !self.cfg.sounds || self.cfg.paused || self.fullscreen {
            return;
        }
        unsafe {
            PlaySoundW(null(), null_mut(), 0);
        }
        self.sound = crate::sound::wav(s);
        unsafe {
            PlaySoundW(self.sound.as_ptr() as *const u16, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }

    /// Painel: começa ou para o modo foco.
    fn toggle_focus(&mut self) {
        let now = self.now();
        if self.focus.take().is_some() {
            self.home.sim.say("modo foco desligado", now);
        } else {
            self.focus = Some((true, now + FOCUS_WORK_MS));
            self.home.sim.say("modo foco! 25 minutos quietinho 🍅", now);
            self.home.sim.act(Action::Computer, now);
        }
        self.redraw_panel(false);
    }

    fn focus_tick(&mut self, now: u64) {
        let Some((work, until)) = self.focus else { return };
        if now < until {
            return;
        }
        if work {
            self.cfg.counts[count::FOCUS] += 1;
            self.cfg.save();
            self.focus = Some((false, now + FOCUS_BREAK_MS));
            self.home.sim.remind("pausa! ☕ 5 minutinhos", now);
        } else {
            self.focus = None;
            self.home.sim.remind("bora voltar? 🍅 (painel → Lembretes)", now);
        }
        self.redraw_panel(false);
    }

    /// Às 18h, uma vez por dia: quanto o agente trabalhou hoje.
    fn summary_tick(&mut self, now: u64) {
        let l = local_now();
        if l.minute < 18 * 60 || self.agent_day.day != l.day || self.agent_day.told || self.duel.is_some() {
            return;
        }
        if let Some(line) = self.agent_day.line() {
            self.agent_day.told = true;
            self.cfg.agent_day = self.agent_day.save();
            self.cfg.save();
            self.home.sim.say(&line, now);
        }
    }

    fn agent_line(&self) -> String {
        if self.agent_day.day != local_now().day {
            return String::new();
        }
        self.agent_day.line().map(|l| capitalize(&l)).unwrap_or_default()
    }

    /// A cada segundo: placar, torneio, conquistas, foco e resumo.
    fn team_tick(&mut self, now: u64) {
        self.sync_board();
        self.check_beaten(now);
        self.tourney_tick(now);
        self.focus_tick(now);
        self.summary_tick(now);
        if now >= self.medals_at {
            self.medals_at = now + 5000;
            self.check_medals(now);
        }
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn scale_for(size: u8, x: f32, y: f32) -> f32 {
    (size as f32 * system::dpi_scale(x, y)).round().max(1.0)
}

/// Dois visitantes diferentes ao mesmo tempo.
fn two_mut(v: &mut [Body], i: usize, j: usize) -> (&mut Body, &mut Body) {
    assert_ne!(i, j);
    if i < j {
        let (l, r) = v.split_at_mut(j);
        (&mut l[i], &mut r[0])
    } else {
        let (l, r) = v.split_at_mut(i);
        (&mut r[0], &mut l[j])
    }
}

fn message(text: &str) {
    unsafe {
        MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Clawd").as_ptr(), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND | MB_TOPMOST);
    }
}

/// Saída de emergência para devolver um visitante (sem saber por onde ele ia).
const PLAIN_EXIT: Flight = Flight { side: Side::Right, y: 0.5, vx: 0.8, vy: -0.4 };

impl App {
    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn set_timer(&mut self, ms: u32) {
        if ms != self.timer_ms {
            self.timer_ms = ms;
            unsafe {
                SetTimer(self.home.hwnd, TIMER, ms, None);
            }
        }
    }

    fn bodies_mut(&mut self) -> impl Iterator<Item = &mut Body> {
        std::iter::once(&mut self.home).chain(self.guests.iter_mut())
    }

    fn body_mut(&mut self, hwnd: HWND) -> Option<&mut Body> {
        self.bodies_mut().find(|b| b.hwnd == hwnd)
    }

    fn is_ours(&self, hwnd: HWND) -> bool {
        self.home.hwnd == hwnd || self.guests.iter().any(|g| g.hwnd == hwnd)
    }

    fn sync_own(&mut self) {
        let duel = self.duel.as_ref().map(|d| [d.foe.hwnd, d.ring.hwnd]);
        let watch = self.watch.as_ref().map(|w| [w.bodies[0].hwnd, w.bodies[1].hwnd, w.ring.hwnd]);
        self.desk.own = std::iter::once(self.home.hwnd)
            .chain(self.guests.iter().map(|g| g.hwnd))
            .chain(duel.into_iter().flatten())
            .chain(watch.into_iter().flatten())
            .chain(self.war.as_ref().map(|w| w.win.hwnd))
            .collect();
    }

    fn tick(&mut self) {
        let now = self.now();
        let juggles = self.home.sim.juggles();
        if juggles > self.juggles {
            self.sfx = Some(crate::sound::Sound::Juggle(juggles));
        }
        self.juggles = juggles;
        if let Some(best) = self.home.sim.take_juggle_best() {
            self.sfx = Some(crate::sound::Sound::Record);
            let before = self.cfg.record;
            self.cfg.record.juggle_best = best;
            self.cfg.save();
            for skin in sprite::SKINS.into_iter().filter(|s| self.cfg.record.unlocked(*s) && !before.unlocked(*s)) {
                self.home.sim.say(&format!("liberei a skin {}! 🏆 (painel → Aparência)", skin.name()), now);
            }
        }
        if now - self.last_inbox >= 250 || self.last_inbox == 0 {
            self.last_inbox = now;
            for line in crate::inbox::drain(&self.inbox) {
                if let Some(ev) = parse_event(&line) {
                    let before = self.agent_day.clone();
                    self.agent_day.event(&ev.signal, local_now().day, now);
                    if self.agent_day.prompts != before.prompts || self.agent_day.done != before.done || self.agent_day.day != before.day {
                        self.cfg.agent_day = self.agent_day.save();
                        self.cfg.save();
                    }
                    self.home.sim.agent_event(&ev, now);
                    self.forward_agent(&ev);
                }
            }
        }
        if now - self.last_slow >= 1000 {
            self.last_slow = now;
            if now > 20_000 && !self.update_busy && unix_now().saturating_sub(self.cfg.update_checked) >= UPDATE_EVERY_S {
                self.start_update_check(false);
            }
            self.fullscreen = system::fullscreen_app();
            // só confere com ele na tela: escondido, o aviso espera ele voltar (até uma hora)
            if self.cfg.ponto && !self.cfg.paused && !self.fullscreen && self.duel.is_none() {
                if let Some(text) = self.ponto.tick(local_now(), now) {
                    self.home.sim.remind(text, now);
                }
            }
            self.calendar(now);
            self.seasons(now, true);
            self.life_tick(now);
            self.team_tick(now);
            if !self.cfg.paused && !self.fullscreen {
                self.castle_tick(now);
                self.bird_tick(now);
            }
            if self.cfg.saude && !self.cfg.paused && !self.fullscreen && self.duel.is_none() && !self.ponto.nagging() {
                let away = self.desk.idle_ms() > crate::saude::AWAY_MS;
                if let Some((text, action)) = self.saude.tick(local_now(), away) {
                    self.home.sim.remind_doing(text, action, now);
                }
            }
            let size = self.cfg.size;
            for b in self.bodies_mut() {
                let (w, h) = b.sim.size();
                let scale = scale_for(b.size.unwrap_or(size), b.sim.x + w / 2.0, b.sim.feet - h / 2.0);
                if scale != b.sim.scale && !b.sim.dragging() && !b.sim.puppet() {
                    b.sim.scale = scale;
                }
            }
        }
        // a rede roda mesmo pausado, para não sumir da lista dos colegas
        self.poll_lan(now);

        let visible = !self.cfg.paused && !self.fullscreen;
        if !visible && self.duel.is_some() {
            self.quit_duel(true, now);
        }
        if !visible && self.watch.is_some() {
            self.end_watch(None, now);
        }
        if !visible {
            if let Some(w) = self.war.as_mut() {
                // contra o computador espera escondida; contra um colega não dá para parar o jogo
                w.win.hide();
                w.at = now;
                if w.link.is_some() {
                    self.quit_war(None, now);
                }
            }
        }
        if !visible {
            // escondido (pausa, tela cheia): visitantes não ficam presos aqui, voltam para casa
            if !self.guests.is_empty() {
                for guest in std::mem::take(&mut self.guests) {
                    self.send_guest_home(&guest, PLAIN_EXIT, now);
                }
                self.sync_own();
            }
            for b in self.bodies_mut() {
                b.hide();
            }
            for t in self.toys.iter_mut() {
                t.hide();
            }
            self.set_timer(250);
            return;
        }

        if now - self.last_windows >= 300 {
            self.last_windows = now;
            self.desk.refresh();
        }

        self.run_war(now);

        let has_peers = self.lan.as_ref().is_some_and(|l| !l.peers().is_empty());
        self.home.sim.online = has_peers && self.away.is_none() && self.duel.is_none();
        self.expire_duel_invites(now);
        if !self.home.sim.online {
            // sem ninguém para visitar: desiste de sair
            self.home.sim.stay();
            if let Some(trip) = self.trip.take() {
                if trip.note.is_some() {
                    self.home.sim.say("não achei ninguém para entregar o recado…", now);
                }
            }
        }
        self.auto_visit(now);
        let unix = unix_now() as i64;
        let in_meeting = self.cfg.meetings && self.agenda.list.iter().any(|m| m.start <= unix && unix < m.end && m.end - m.start <= 4 * 3600);
        let mut senses = self.feel.sense(in_meeting, now);
        senses.quiet = self.focus.is_some_and(|(work, _)| work);
        for b in self.bodies_mut() {
            b.sim.senses = senses;
        }
        self.home.sim.troll = self.cfg.troll && !self.fullscreen && self.duel.is_none();
        self.home.sim.tick(&self.desk, now);
        if let Some(t) = self.home.sim.take_troll() {
            self.do_troll(t);
        }
        if let Some(flight) = self.home.sim.take_exit() {
            self.throw_away(flight, now);
        }

        let mut i = 0;
        while i < self.guests.len() {
            let g = &mut self.guests[i];
            g.sim.tick(&self.desk, now);
            if let Some(flight) = g.sim.take_exit() {
                let guest = self.guests.remove(i);
                self.send_guest_home(&guest, flight, now);
                self.sync_own();
                continue;
            }
            i += 1;
        }

        self.try_pending_fight(now);
        self.run_fight(now);
        self.run_play(now);
        self.run_tower(now);
        self.run_duel(now);
        self.run_watch(now);

        // física entre eles: trombadas, quique na cabeça, não ficar um dentro do outro
        // e prestam atenção um no outro: carona, colo, desvio, pula-sela, olhar, tirar satisfação
        for g in self.guests.iter_mut() {
            sim::together(&mut self.home.sim, &mut g.sim, &self.desk, now);
        }
        for i in 0..self.guests.len() {
            let (left, right) = self.guests.split_at_mut(i + 1);
            for other in right {
                sim::together(&mut left[i].sim, &mut other.sim, &self.desk, now);
            }
        }

        self.drop_item(now);
        self.run_toys(now);

        self.home.draw(&self.desk, &mut self.text);
        self.home.layer();
        for g in self.guests.iter_mut() {
            g.draw(&self.desk, &mut self.text);
            g.layer();
        }
        for t in self.toys.iter_mut() {
            t.draw();
        }
        self.draw_duel();
        self.draw_watch();
        if let Some(s) = self.sfx.take() {
            self.play(s);
        }

        self.meet(now);

        if now - self.last_topmost >= 2000 {
            self.last_topmost = now;
            // o ringue fica por baixo dos Clawds
            if let Some(d) = &self.duel {
                d.ring.keep_on_top();
                d.foe.keep_on_top();
            }
            if let Some(w) = &self.watch {
                w.ring.keep_on_top();
                for b in &w.bodies {
                    b.keep_on_top();
                }
            }
            for b in self.bodies_mut() {
                b.keep_on_top();
            }
            for t in &self.toys {
                t.keep_on_top();
            }
            if let Some(w) = &self.war {
                w.win.keep_on_top();
            }
        }

        let mut ms = std::iter::once(&self.home).chain(self.guests.iter()).map(Body::timer_ms).min().unwrap_or(40);
        if self.war.is_some() || self.watch.is_some() || self.toys.iter().any(|t| t.toy.dragging() || !t.toy.resting) {
            ms = 16;
        }
        self.set_timer(ms);
    }

    fn mouse_down(&mut self, hwnd: HWND, x: i32, y: i32) {
        let now = self.now();
        let c = self.desk.cursor();
        if let Some(t) = self.toys.iter_mut().find(|t| t.hwnd == hwnd) {
            t.toy.grab(c);
            unsafe {
                SetCapture(hwnd);
            }
            self.set_timer(16);
            return;
        }
        // duelo: clicar no ringue ou num lutador devolve o teclado para o jogo
        if let Some(d) = &self.duel {
            if hwnd == self.home.hwnd || hwnd == d.foe.hwnd || hwnd == d.ring.hwnd {
                d.ring.focus();
                return;
            }
        }
        if self.war.as_ref().is_some_and(|w| w.win.hwnd == hwnd) {
            self.war_mouse(x, y, false);
            return;
        }
        // lutando: o clique é torcida (o próximo golpe dele fica mais forte)
        if let Some(fight) = self.fight.as_mut() {
            let side = if self.home.hwnd == hwnd {
                Some(0)
            } else {
                self.guests.iter().find(|g| g.hwnd == hwnd && g.guest.as_ref().is_some_and(|x| x.from == fight.guest)).map(|_| 1)
            };
            if let Some(i) = side {
                fight.battle.cheer(i);
                let b = if i == 0 { Some(&mut self.home) } else { self.guests.iter_mut().find(|g| g.hwnd == hwnd) };
                if let Some(b) = b {
                    b.sim.chat(if i == 0 { "valeu!" } else { "uhuu, torcida!" }, now);
                }
                return;
            }
        }
        let Some(b) = self.body_mut(hwnd) else { return };
        if let Some((x0, y0, x1, y1)) = b.placed.as_ref().and_then(|p| p.bubble) {
            if x >= x0 && x < x1 && y >= y0 && y < y1 {
                b.sim.hush();
                if hwnd == self.home.hwnd {
                    self.ponto.ack();
                    if let Some((url, until)) = self.join.take() {
                        if now < until {
                            open_url(&url);
                        }
                    }
                }
                return;
            }
        }
        b.sim.grab(c, now);
        unsafe {
            SetCapture(hwnd);
        }
        self.set_timer(16);
    }

    fn mouse_up(&mut self, hwnd: HWND) {
        let now = self.now();
        if let Some(w) = self.war.as_mut().filter(|w| w.win.hwnd == hwnd) {
            w.drag = WarDrag::None;
            return;
        }
        if let Some(t) = self.toys.iter_mut().find(|t| t.hwnd == hwnd) {
            t.toy.release(now);
            return;
        }
        let Some(i) = std::iter::once(&self.home).chain(self.guests.iter()).position(|b| b.hwnd == hwnd) else { return };
        let b = if i == 0 { &mut self.home } else { &mut self.guests[i - 1] };
        let released = b.sim.release(&self.desk, now);
        if i == 0 && released == Released::Thrown {
            self.cfg.counts[count::THROWS] += 1;
            for t in self.toys.iter_mut() {
                t.toy.thrown();
            }
        }
        // clicou nele: desfaz as travessuras
        if i == 0 && released == Released::Pet && !self.trolled.is_empty() {
            self.undo_troll(true);
        }
        if i == 0 && released == Released::Pet && self.ponto.ack() {
            self.home.sim.say("boa! 👍", now);
        }
        // carinho no visitante: o seu fica com ciúmes
        if i > 0 && released == Released::Pet {
            let x = self.guests[i - 1].sim.center();
            self.home.sim.jealous(&self.desk, x, now);
        }
        let b = if i == 0 { &mut self.home } else { &mut self.guests[i - 1] };
        if let Some(g) = b.guest.as_mut() {
            match released {
                Released::Pet => g.pets += 1,
                Released::Whip => g.whips += 1,
                Released::Thrown => g.throws += 1,
                _ => {}
            }
        }
    }

    /* ---------- Online ---------- */

    /// Liga a rede. Devolve o erro para mostrar, se não der.
    fn go_online(&mut self) -> Option<String> {
        if self.lan.is_some() {
            return None;
        }
        match Lan::open(self.lan_id, &self.cfg.name, net::PORT) {
            Ok(mut lan) => {
                lan.look = self.cfg.look();
                for ip in &self.cfg.manual {
                    if let Ok(ip) = ip.parse::<IpAddr>() {
                        lan.add_manual(ip);
                    }
                }
                self.lan = Some(lan);
                self.lan_since = self.now();
                self.last_adapters = 0;
                self.net_error = None;
                None
            }
            Err(e) => {
                self.cfg.online = false;
                let why = netcheck::port_check(e.raw_os_error(), &e.to_string());
                let text = format!("Não consegui ligar o modo online.\n\n{}: {}\n\n{}", why.code, why.title, why.fix);
                self.net_error = Some(why);
                Some(text)
            }
        }
    }

    /// Desliga a rede: devolve os visitantes e chama o seu Clawd de volta.
    fn go_offline(&mut self) {
        let now = self.now();
        if self.duel.as_ref().is_some_and(|d| d.role != Role::Practice) {
            self.quit_duel(true, now);
        }
        self.duel_out = None;
        self.duel_in = None;
        if self.war.as_ref().is_some_and(|w| w.link.is_some()) {
            self.quit_war(Some("saí da guerra"), now);
        }
        self.war_out = None;
        self.war_in = None;
        for guest in std::mem::take(&mut self.guests) {
            self.send_guest_home(&guest, PLAIN_EXIT, now);
        }
        self.sync_own();
        if let Some(lan) = self.lan.take() {
            if let Some(away) = &self.away {
                lan.recall(away.to);
            }
            lan.bye();
        }
        self.net_test = None;
        if let Some(away) = self.away.take() {
            self.home.sim.come_back(&self.desk, away.side, now);
        }
        self.trip = None;
        self.home.sim.stay();
        self.fight_wait = None;
        if self.fight.take().is_some() {
            self.home.sim.set_fight(false, now);
        }
    }

    fn refresh_broadcasts(&mut self, now: u64) {
        let Some(lan) = self.lan.as_mut() else { return };
        if self.last_adapters != 0 && now - self.last_adapters < ADAPTERS_EVERY_MS {
            return;
        }
        self.last_adapters = now.max(1);
        let mut list = vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), net::PORT)];
        let nets = lan_win::networks();
        for ip in netcheck::usable(&nets).map(|n| n.broadcast()) {
            let addr = SocketAddr::new(IpAddr::V4(ip), net::PORT);
            if !list.contains(&addr) {
                list.push(addr);
            }
        }
        lan.broadcasts = list;
        self.my_ip = netcheck::usable(&nets).take(2).map(|n| n.ip.to_string()).collect::<Vec<_>>().join(" ou ");
    }

    /// "Testar conexão": procura Clawds IP por IP e, numa thread, olha o firewall e testa os
    /// colegas. `fix`: antes, libera o Clawd no firewall (o Windows pede permissão).
    fn start_net_test(&mut self, fix: bool) {
        if self.lan.is_none() {
            return;
        }
        if self.net_busy {
            // voltou para a lista e pediu de novo: mostra o que já está rodando
            self.net_test = Some(panel::NetTest { busy: true, ..Default::default() });
            return;
        }
        self.last_adapters = 0;
        let now = self.now();
        self.refresh_broadcasts(now);
        let nets = lan_win::networks();
        let Some(lan) = self.lan.as_mut() else { return };
        lan.search(netcheck::usable(&nets).flat_map(|n| n.neighbors()).collect::<Vec<_>>());
        let mut ips: Vec<(Ipv4Addr, Option<String>)> = Vec::new();
        let known = lan.peers().iter().map(|p| (p.addr.ip(), Some(p.name.clone())));
        for (ip, name) in known.chain(lan.manual().into_iter().map(|ip| (ip, None))) {
            if let IpAddr::V4(ip) = ip {
                if ips.len() < 8 && !ips.iter().any(|(x, _)| *x == ip) {
                    ips.push((ip, name));
                }
            }
        }
        self.net_busy = true;
        self.net_test = Some(panel::NetTest { busy: true, ..Default::default() });
        let (slot, tray, id) = (self.net_slot.clone(), self.tray as isize, self.lan_id);
        std::thread::spawn(move || {
            let fix_error = if fix { lan_win::open_firewall().err() } else { None };
            let start = Instant::now();
            let mut nets = nets;
            lan_win::fill_profiles(&mut nets);
            let firewall = lan_win::firewall(&nets);
            let targets = lan_win::test_targets(&ips, &nets, id);
            std::thread::sleep(std::time::Duration::from_millis(NET_TEST_MS).saturating_sub(start.elapsed()));
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(NetFacts { nets, firewall, targets, fix_error });
            unsafe { PostMessageW(tray as HWND, WM_NET_TEST, 0, 0) };
        });
    }

    /// A thread acabou: junta com o que a rede daqui viu. Devolve o erro para mostrar, se teve.
    fn finish_net_test(&mut self) -> Option<String> {
        self.net_busy = false;
        let facts = self.net_slot.lock().unwrap_or_else(|e| e.into_inner()).take()?;
        let now = self.now();
        let lan = self.lan.as_ref()?;
        let mut targets = facts.targets;
        for t in &mut targets {
            // pode ter aparecido durante o teste
            t.online = lan.peers().iter().find(|p| p.addr.ip() == IpAddr::V4(t.ip)).map(|p| p.name.clone());
        }
        let peers = lan.peers().iter().map(|p| (p.name.clone(), p.link.ms, p.link.lost_percent())).collect();
        let health = lan.health();
        let checks = netcheck::judge(&netcheck::Facts { nets: facts.nets, firewall: facts.firewall, targets, health, peers });
        self.net_report = netcheck::report(&checks, &health, &lan.history(now));
        if self.net_test.is_some() {
            self.net_test = Some(panel::NetTest { busy: false, can_fix: netcheck::can_fix(&checks), checks });
        }
        self.redraw_panel(true);
        facts.fix_error.map(|e| format!("Não consegui liberar no firewall: {e}."))
    }

    fn poll_lan(&mut self, now: u64) {
        self.refresh_broadcasts(now);
        let hosting: Vec<u64> = self.guests.iter().filter_map(|g| g.guest.as_ref().map(|x| x.from)).collect();
        let Some(lan) = self.lan.as_mut() else { return };
        lan.hosting = hosting;
        let events = lan.poll(now);
        for ev in events {
            self.on_net(ev, now);
        }
        self.check_away(now);
        self.check_ghosts(now);
    }

    /// Seu Clawd está fora: confere se ele ainda está mesmo lá. Se sumiu, volta sozinho.
    fn check_away(&mut self, now: u64) {
        let Some(lan) = &self.lan else { return };
        let my_id = lan.id;
        let Some(away) = self.away.as_mut() else { return };
        // o "oi" do colega diz quem está visitando ele (versões novas)
        let there = match lan.peer(away.to) {
            Some(p) if p.hosting_at > away.since + 2500 => p.hosting.as_ref().map(|list| list.contains(&my_id)),
            _ => None,
        };
        match there {
            Some(false) => {
                away.missing_since.get_or_insert(now);
            }
            Some(true) => away.missing_since = None,
            None => {}
        }
        let lost = away.missing_since.is_some_and(|t| now.saturating_sub(t) >= LOST_AFTER_MS);
        let recall_ignored = away.recalled_at.is_some_and(|t| now.saturating_sub(t) >= RECALL_WAIT_MS);
        let gave_up = now.saturating_sub(away.since) > AWAY_GIVE_UP_MS;
        if !(lost || recall_ignored || gave_up) {
            return;
        }
        let (to, side) = (away.to, away.side);
        lan.recall(to);
        self.away = None;
        self.home.sim.come_back(&self.desk, side, now);
        let line = if lost {
            "me perdi no caminho… voltei!"
        } else if recall_ignored {
            "voltei!"
        } else {
            "cansei de esperar… voltei!"
        };
        self.home.sim.say(line, now);
    }

    /// O colega diz que está com o seu Clawd, mas ele já está aqui: pede para soltar o fantasma.
    fn check_ghosts(&mut self, now: u64) {
        if now < self.ghost_check_at {
            return;
        }
        self.ghost_check_at = now + 5000;
        let Some(lan) = &self.lan else { return };
        let away_to = self.away.as_ref().map(|a| a.to);
        let ghosts: Vec<u64> = lan
            .peers()
            .iter()
            .filter(|p| Some(p.id) != away_to && now.saturating_sub(p.hosting_at) < 6000)
            .filter(|p| p.hosting.as_ref().is_some_and(|list| list.contains(&lan.id)))
            .map(|p| p.id)
            .collect();
        for id in ghosts {
            lan.recall(id);
        }
    }

    /// Seu Clawd e um visitante no mesmo chão: de vez em quando brincam juntos.
    fn meet(&mut self, now: u64) {
        if self.guests.is_empty() || now < self.next_meet || self.playing.is_some() || self.tower.is_some() {
            return;
        }
        let home = &self.home.sim;
        let ready: Vec<usize> = (0..self.guests.len())
            .filter(|&i| {
                let g = &self.guests[i].sim;
                home.can_meet(now) && g.can_meet(now) && sim::same_floor(home, g, &self.desk)
            })
            .collect();
        if ready.is_empty() {
            self.next_meet = now + 3000;
            return;
        }
        // três na tela: às vezes fazem uma torre
        if ready.len() >= 2 && !self.first_meet && self.fight.is_none() && self.rng.chance(0.2) {
            let (i, j) = (ready[0], ready[1]);
            let (gi, gj) = two_mut(&mut self.guests, i, j);
            let tower = crate::play::Tower::start(&mut self.home.sim, &mut gi.sim, &mut gj.sim, &self.desk, now);
            let ids = (gi.guest.as_ref().map_or(0, |g| g.from), gj.guest.as_ref().map_or(0, |g| g.from));
            self.tower = Some((tower, ids.0, ids.1));
            self.next_meet = now + 40_000 + (self.rng.next() * 30_000.0) as u64;
            return;
        }
        let i = ready[((self.rng.next() * ready.len() as f32) as usize).min(ready.len() - 1)];
        // melhores amigos brincam mais
        let close = self.guests[i].sim.tag.as_deref().is_some_and(|name| self.memory.friendship(name) >= 15);
        // veio desafiar, ou modo batalha ligado (às vezes): briga em vez de brincar
        let challenge = self.guests[i].guest.as_ref().is_some_and(|g| g.challenge);
        if self.fight.is_none() && (challenge || (self.cfg.battle && !self.first_meet && self.rng.chance(0.5))) {
            self.first_meet = false;
            self.start_fight(i, now);
            self.next_meet = now + 40_000 + (self.rng.next() * 30_000.0) as u64;
            return;
        }
        // às vezes uma brincadeira de verdade: pega-pega, pedra-papel-tesoura, pula-sela
        if !self.first_meet && self.rng.chance(if close { 0.65 } else { 0.45 }) {
            let game = Game::ALL[((self.rng.next() * Game::ALL.len() as f32) as usize).min(Game::ALL.len() - 1)];
            self.start_play(i, game, now);
            let wait = 40_000.0 + self.rng.next() * 30_000.0;
            self.next_meet = now + (if close { wait * 0.6 } else { wait }) as u64;
            return;
        }
        let kind = if self.first_meet {
            Meet::Hello
        } else {
            Meet::ALL[((self.rng.next() * Meet::ALL.len() as f32) as usize).min(Meet::ALL.len() - 1)]
        };
        self.first_meet = false;
        let guest = &mut self.guests[i];
        let guest_name = guest.sim.tag.clone().unwrap_or_default();
        // às vezes é o visitante que puxa a brincadeira
        if self.rng.chance(0.5) {
            sim::meet_up(&mut self.home.sim, &mut guest.sim, &self.desk, kind, (&self.cfg.name, &guest_name), now);
        } else {
            sim::meet_up(&mut guest.sim, &mut self.home.sim, &self.desk, kind, (&guest_name, &self.cfg.name), now);
        }
        self.next_meet = now + 25_000 + (self.rng.next() * 25_000.0) as u64;
    }

    /// Começa uma brincadeira entre o seu Clawd e o visitante `i` (às vezes é o visitante que chama).
    fn start_play(&mut self, i: usize, game: Game, now: u64) {
        let guest = &mut self.guests[i];
        let Some(from) = guest.guest.as_ref().map(|g| g.from) else { return };
        let name = guest.sim.tag.clone().unwrap_or_default();
        let seed = from ^ now.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let home_first = self.rng.chance(0.5);
        let mut play = if home_first {
            Play::start(game, &mut self.home.sim, &mut guest.sim, &self.desk, (&self.cfg.name, &name), seed, now)
        } else {
            Play::start(game, &mut guest.sim, &mut self.home.sim, &self.desk, (&name, &self.cfg.name), seed, now)
        };
        play.record = self.cfg.duo_best;
        self.playing = Some(Playing { play, guest: from, home_first });
    }

    /// Um quadro da brincadeira (se tiver).
    fn run_play(&mut self, now: u64) {
        let Some(p) = self.playing.as_mut() else { return };
        let Some(guest) = self.guests.iter_mut().find(|g| g.guest.as_ref().is_some_and(|x| x.from == p.guest)) else {
            // o visitante foi embora no meio
            self.home.sim.set_script(false, Action::Idle, now);
            self.playing = None;
            return;
        };
        let done = if p.home_first {
            p.play.tick(&mut self.home.sim, &mut guest.sim, &self.desk, now)
        } else {
            p.play.tick(&mut guest.sim, &mut self.home.sim, &self.desk, now)
        };
        let ball = if done { None } else { p.play.ball(now) };
        let name = guest.sim.tag.clone().unwrap_or_default();
        self.sync_ball(ball, now);
        if !done {
            return;
        }
        let Some(p) = self.playing.take() else { return };
        if p.play.game == Game::Juggle && p.play.count > self.cfg.duo_best {
            self.cfg.duo_best = p.play.count;
            self.sfx = Some(crate::sound::Sound::Record);
            self.cfg.save();
            self.redraw_panel(false);
        }
        // brincaram juntos: a amizade sobe
        if !name.is_empty() {
            if let Some(line) = self.memory.played(&name) {
                self.home.sim.say(&line, now);
            }
        }
    }

    /// A bola das brincadeiras: uma janelinha que a brincadeira põe no lugar.
    fn sync_ball(&mut self, at: Option<(f32, f32)>, now: u64) {
        let is_ball = |t: &ToyWin| t.toy.kind == crate::toys::Kind::Ball;
        let Some((cx, cy)) = at else {
            self.toys.retain(|t| !is_ball(t));
            return;
        };
        if !self.toys.iter().any(is_ball) {
            self.new_toy(crate::toys::Kind::Ball, cx, cy, now);
        }
        let scale = self.home.sim.scale;
        if let Some(t) = self.toys.iter_mut().find(|t| is_ball(t)) {
            let (w, h) = crate::toys::Kind::Ball.size();
            t.toy.x = cx - w * scale / 2.0;
            t.toy.y = cy + h * scale / 2.0;
            t.toy.resting = true;
        }
    }

    /// Torre de três (seu Clawd embaixo).
    fn run_tower(&mut self, now: u64) {
        let Some((tower, gi, gj)) = self.tower.as_mut() else { return };
        let (gi, gj) = (*gi, *gj);
        let find = |guests: &[Body], id: u64| guests.iter().position(|g| g.guest.as_ref().is_some_and(|x| x.from == id));
        let (Some(i), Some(j)) = (find(&self.guests, gi), find(&self.guests, gj)) else {
            // um foi embora no meio
            self.home.sim.set_script(false, Action::Idle, now);
            for g in self.guests.iter_mut() {
                if g.sim.puppet() {
                    g.sim.set_puppet(false, now);
                }
                g.sim.set_script(false, Action::Idle, now);
            }
            self.tower = None;
            return;
        };
        let (b, c) = two_mut(&mut self.guests, i, j);
        if tower.tick(&mut self.home.sim, &mut b.sim, &mut c.sim, &self.desk, now) {
            self.tower = None;
        }
    }

    /// Para a brincadeira (vai começar uma batalha ou um duelo).
    fn end_play(&mut self, now: u64) {
        let Some(p) = self.playing.take() else { return };
        self.sync_ball(None, now);
        self.home.sim.set_script(false, Action::Idle, now);
        if let Some(g) = self.guests.iter_mut().find(|g| g.guest.as_ref().is_some_and(|x| x.from == p.guest)) {
            g.sim.set_script(false, Action::Idle, now);
        }
    }

    /// Começa a batalha entre o seu Clawd e o visitante `i`.
    fn start_fight(&mut self, i: usize, now: u64) {
        self.end_play(now);
        let guest = &mut self.guests[i];
        let Some((from, challenge)) = guest.guest.as_mut().map(|g| (g.from, std::mem::take(&mut g.challenge))) else {
            return;
        };
        let name = guest.sim.tag.clone().unwrap_or_default();
        let seed = from ^ now.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let battle = Battle::start(&mut self.home.sim, &mut guest.sim, &self.desk, (&self.cfg.name, &name), seed, now);
        self.fight = Some(Fight { battle, guest: from, challenge });
    }

    /// Menu: "Batalhar com o Clawd de…" (ele está aqui).
    fn fight_now(&mut self, from: u64) {
        let now = self.now();
        if self.fight.is_none() && self.duel.is_none() {
            self.fight_wait = Some((from, now + 8000));
        }
    }

    /// Batalha pedida: quem está em cima de janela desce; começa quando os dois estão no chão.
    fn try_pending_fight(&mut self, now: u64) {
        let Some((from, deadline)) = self.fight_wait else { return };
        if self.fight.is_some() {
            self.fight_wait = None;
            return;
        }
        let Some(i) = self.guests.iter().position(|g| g.guest.as_ref().is_some_and(|x| x.from == from)) else {
            self.fight_wait = None;
            return;
        };
        // brincando: para a brincadeira e vai brigar
        self.end_play(now);
        self.home.sim.come_down(now);
        self.guests[i].sim.come_down(now);
        let ready = {
            let (h, g) = (&self.home.sim, &self.guests[i].sim);
            h.can_fight() && g.can_fight() && sim::same_floor(h, g, &self.desk)
        };
        if ready {
            self.fight_wait = None;
            self.start_fight(i, now);
        } else if now >= deadline {
            self.fight_wait = None;
            let line = if self.home.sim.is_away() { "tô fora de casa agora!" } else { "não deu pra brigar agora… tenta de novo" };
            self.home.sim.say(line, now);
        }
    }

    /// Um quadro da batalha (se tiver).
    fn run_fight(&mut self, now: u64) {
        let Some(fight) = self.fight.as_mut() else { return };
        let Some(guest) = self.guests.iter_mut().find(|g| g.guest.as_ref().is_some_and(|x| x.from == fight.guest)) else {
            // o visitante foi embora no meio
            self.home.sim.set_fight(false, now);
            self.fight = None;
            return;
        };
        let Some(end) = fight.battle.tick(&mut self.home.sim, &mut guest.sim, &self.desk, now) else { return };
        if let (End::Winner(w), Some(g)) = (end, guest.guest.as_mut()) {
            g.won = Some(w == 1);
        }
        if fight.challenge {
            // veio só para brigar: volta para casa contar
            guest.sim.leave(now + 1500);
        }
        self.fight = None;
    }

    /* ---------- Duelo (vocês controlam) ---------- */

    /// Por que não dá para duelar agora (ou `None` se dá).
    fn duel_busy(&self) -> Option<&'static str> {
        if self.duel.is_some() {
            Some("já tô num duelo!")
        } else if self.war.is_some() {
            Some("tô no meio da guerra! 💣")
        } else if self.watch.is_some() {
            Some("tô assistindo um duelo! 🍿")
        } else if self.away.is_some() || self.home.sim.is_away() {
            Some("tô fora de casa agora!")
        } else if self.trip.is_some() {
            Some("tô saindo para uma visita…")
        } else if self.fight.is_some() {
            Some("tô no meio de uma batalha!")
        } else if self.cfg.paused || self.fullscreen {
            Some("tô escondido agora")
        } else {
            None
        }
    }

    /// Menu: treino contra o computador (`rounds`: 1, 3 ou 5).
    fn practice(&mut self, rounds: u8) {
        self.practice_named(rounds, "Computador");
    }

    fn practice_named(&mut self, rounds: u8, name: &str) {
        let now = self.now();
        if let Some(why) = self.duel_busy() {
            self.home.sim.say(why, now);
            return;
        }
        let mine = self.cfg.body();
        let color = sprite::PALETTE.iter().copied().find(|&c| c != mine).unwrap_or(sprite::PALETTE[0]);
        // o computador luta com o outro bichinho
        let kind = if self.cfg.kind == sprite::Kind::Cat { sprite::Kind::Clawd } else { sprite::Kind::Cat };
        let look = net::Look { color, size: self.cfg.size, kind, skin: sprite::Skin::None, wins: 0 };
        self.start_duel(Role::Practice, name.into(), look, Rules::new(rounds), now);
    }

    /// Menu: chama um colega para um duelo (`rounds`: 1, 3 ou 5).
    fn invite_duel(&mut self, to: u64, rounds: u8) {
        let now = self.now();
        if let Some(why) = self.duel_busy() {
            self.home.sim.say(why, now);
            return;
        }
        let name = self.peer_name(to);
        let rules = Rules::new(rounds);
        let Some(lan) = self.lan.as_mut() else { return };
        if lan.send_duel_ask(to, rules.rounds, now) {
            self.duel_out = Some((to, now + DUEL_ASK_MS));
            self.duel_rounds = rules.rounds;
            self.home.sim.say(&format!("chamei {name} pro duelo ({})! esperando…", rules.label()), now);
        }
    }

    fn expire_duel_invites(&mut self, now: u64) {
        if let Some((to, ..)) = self.war_out.take_if(|(_, until, ..)| now >= *until) {
            let line = format!("{} não aceitou a guerra…", self.peer_name(to));
            self.home.sim.say(&line, now);
        }
        self.war_in.take_if(|(_, _, until, _)| now >= *until);
        if let Some((to, _)) = self.duel_out.take_if(|(_, until)| now >= *until) {
            if self.tourney_match == Some(to) {
                let line = format!("{} não apareceu: W.O.!", self.peer_name(to));
                self.tourney_result(true, Some(line), now);
            } else {
                let line = format!("{} não aceitou o duelo…", self.peer_name(to));
                self.home.sim.say(&line, now);
            }
        }
        if self.duel_in.as_ref().is_some_and(|(_, _, until, _)| now >= *until) {
            self.duel_in = None;
        }
    }

    /// Chegou convite: se dá, pergunta (fora do relógio); se não, recusa na hora.
    fn duel_asked(&mut self, from: u64, name: &str, look: Option<net::Look>, rounds: u8, version: u8, now: u64) {
        let busy = self.duel_busy().is_some() || self.duel_in.is_some() || self.duel_out.is_some();
        if busy || version < net::DUEL_VERSION {
            if let Some(lan) = self.lan.as_mut() {
                lan.send_duel_reply(from, false, now);
            }
            let line = if busy {
                format!("{name} me chamou pro duelo, mas agora não dá")
            } else {
                format!("{name} me chamou pro duelo, mas o Clawd de lá precisa ser atualizado")
            };
            self.home.sim.chat(&line, now);
            return;
        }
        self.duel_in = Some((from, look, now + DUEL_ASK_MS, Rules::new(rounds).rounds));
        self.home.sim.say(&format!("{name} chamou pro duelo!"), now);
        unsafe { PostMessageW(self.tray, WM_DUEL_ASK, 0, 0) };
    }

    /// Respondeu a caixa do convite.
    fn answer_duel(&mut self, from: u64, accept: bool) {
        let now = self.now();
        let name = self.peer_name(from);
        let Some((_, look, _, rounds)) = self.duel_in.take_if(|(id, _, _, _)| *id == from) else {
            if accept {
                self.home.sim.say(&format!("o convite de {name} expirou…"), now);
            }
            return;
        };
        let busy = self.duel_busy();
        let ok = accept && busy.is_none() && self.lan.as_ref().is_some_and(|l| l.peer(from).is_some());
        if let Some(lan) = self.lan.as_mut() {
            lan.send_duel_reply(from, ok, now);
        }
        if !ok {
            if let (true, Some(why)) = (accept, busy) {
                self.home.sim.say(why, now);
            }
            return;
        }
        self.start_duel(Role::Guest(from), name, foe_look(from, look), Rules::new(rounds), now);
    }

    fn duel_replied(&mut self, from: u64, name: &str, accept: bool, look: Option<net::Look>, version: u8, now: u64) {
        let asked = self.duel_out.take_if(|(id, _)| *id == from).is_some();
        if !accept {
            if asked && self.tourney_match == Some(from) {
                self.tourney_result(true, Some(format!("{name} não veio: W.O.!")), now);
            } else if asked {
                self.home.sim.say(&format!("{name} não quis duelar agora…"), now);
            }
            return;
        }
        if asked && version < net::DUEL_VERSION {
            // versão antiga do outro lado: não dá para jogar o duelo novo
            if let Some(lan) = self.lan.as_mut() {
                lan.send_duel_quit(from, now);
            }
            self.home.sim.say(&format!("{name} precisa atualizar o Clawd para o duelo novo!"), now);
            return;
        }
        if !asked || self.duel_busy().is_some() {
            // o convite já tinha acabado: avisa o outro para não ficar esperando
            if let Some(lan) = self.lan.as_mut() {
                lan.send_duel_quit(from, now);
            }
            return;
        }
        let rules = Rules::new(self.duel_rounds);
        self.start_duel(Role::Host(from), name.to_string(), foe_look(from, look), rules, now);
    }

    /// Monta a arena em cima da barra de tarefas (no monitor onde o seu Clawd está) e começa.
    fn start_duel(&mut self, role: Role, foe_name: String, foe_look: net::Look, rules: Rules, now: u64) {
        let (foe_color, foe_kind) = (foe_look.color, foe_look.kind);
        let Some(ring) = RingWin::new(CLASS) else { return };
        let foe_hwnd = clawd_window();
        if foe_hwnd.is_null() {
            return;
        }
        self.fight_wait = None;
        self.end_play(now);
        unsafe {
            if GetCapture() == self.home.hwnd {
                ReleaseCapture();
            }
        }
        let (w, h) = self.home.sim.size();
        let work = self.desk.work_area(self.home.sim.x + w / 2.0, self.home.sim.feet - h / 2.0);
        // cabe no monitor: se o Clawd for grande demais (Troll), a luta fica num tamanho menor
        let fit = ((work.width() - 16.0) / ring::layout(1.0).w as f32).floor().max(1.0);
        let scale = self.home.sim.scale.min(fit).max(1.0);
        let layout = ring::layout(scale);
        let ring_left = (work.left + (work.width() - layout.w as f32) / 2.0).round() as i32;
        let me = if matches!(role, Role::Guest(_)) { 1 } else { 0 };
        let mut names = [self.cfg.name.clone(), foe_name.clone()];
        let mut colors = [self.cfg.body(), foe_color];
        let mut titles = [skins::title(self.cfg.record.wins), skins::title(foe_look.wins)];
        if foe_look.skin == sprite::Skin::Gold {
            colors[1] = 0xffe8b923;
        }
        if self.cfg.skin == sprite::Skin::Gold {
            colors[0] = 0xffe8b923;
        }
        if me == 1 {
            names.swap(0, 1);
            colors.swap(0, 1);
            titles.swap(0, 1);
        }
        let seed = now ^ (self.lan_id.rotate_left(17));
        let mut sim = Sim::new(&self.desk, scale, seed, now);
        sim.set_puppet(true, now);
        sim.hush();
        sim.body = foe_color;
        sim.kind = foe_kind;
        sim.skin = foe_look.skin;
        sim.tag = Some(foe_name);
        sim.silent = self.cfg.silent;
        let foe = Body::new(foe_hwnd, sim, None);
        self.home.sim.set_puppet(true, now);
        self.home.sim.hush();
        self.home.sim.scale = scale;
        self.home.sim.tag = Some(self.cfg.name.clone());
        let host = !matches!(role, Role::Guest(_));
        let game = host.then(|| Duel::with_rules(rules, now));
        let view = Duel::with_rules(rules, now).view();
        let hp = [view.fighters[0].hp, view.fighters[1].hp];
        self.watchers.clear();
        let run = DuelRun {
            role,
            game,
            bot: (role == Role::Practice).then(|| Bot::new(seed)),
            view,
            sent: 0,
            got: 0,
            remote: Input::default(),
            heard_at: now,
            foe,
            ring,
            pad: Pad::default(),
            names,
            colors,
            titles,
            me,
            scale,
            ring_left,
            arena_left: ring_left as f32 + layout.arena_x as f32,
            floor: work.bottom,
            said: [0; 2],
            over_at: None,
            notice: (!host).then(|| "conectando…".to_string()),
            stacked: false,
            hp,
        };
        self.duel = Some(run);
        self.sync_own();
        self.pose_duel(now);
        self.draw_duel();
        if let Some(d) = &self.duel {
            d.ring.focus();
            d.foe.keep_on_top();
        }
        self.home.keep_on_top();
        self.set_timer(16);
    }

    /// Um passo do duelo: teclas, jogo, rede.
    fn run_duel(&mut self, now: u64) {
        let Some(d) = self.duel.as_mut() else { return };
        // o teclado só vale com o ringue em primeiro plano (o Windows nem sempre avisa a tempo)
        let focused = unsafe { GetForegroundWindow() } == d.ring.hwnd;
        if !focused {
            d.pad.release_all();
        }
        d.ring.focused = focused;
        // os comandos (↓ → + soco) dependem de para que lado o seu Clawd está virado
        d.pad.facing = d.view.fighters[d.me].facing;
        let input = d.pad.input();
        let silent = now.saturating_sub(d.heard_at) > DUEL_SILENCE_MS;
        match d.role {
            Role::Practice => {
                if let (Some(game), Some(bot)) = (d.game.as_mut(), d.bot.as_mut()) {
                    let cpu = bot.input(game, 1, now);
                    game.tick([input, cpu], now);
                    d.view = game.view();
                }
            }
            Role::Host(to) => {
                if let Some(game) = d.game.as_mut() {
                    if silent && matches!(game.stage(), Stage::Countdown | Stage::Fight) {
                        game.forfeit(1, now);
                        d.notice = Some("a conexão caiu".into());
                    }
                    game.tick([input, d.remote], now);
                    d.view = game.view();
                    d.sent += 1;
                    if let Some(lan) = &self.lan {
                        lan.send_duel_state(to, d.sent, &d.view);
                        // quem está assistindo recebe o mesmo quadro
                        self.watchers.retain(|(_, until)| now < *until);
                        for (w, _) in &self.watchers {
                            lan.send_duel_state(*w, d.sent, &d.view);
                        }
                    }
                }
            }
            Role::Guest(to) => {
                d.sent += 1;
                if let Some(lan) = &self.lan {
                    lan.send_duel_input(to, d.sent, &input);
                }
                if silent {
                    let name = d.names[1 - d.me].clone();
                    let line = if d.view.outcome.is_some() { None } else { Some(format!("perdi a conexão com {name}…")) };
                    self.end_duel(line, now);
                    return;
                }
            }
        }
        self.pose_duel(now);
        let Some(d) = self.duel.as_mut() else { return };
        if d.view.stage == Stage::Over {
            let over_at = *d.over_at.get_or_insert(now);
            let linger = if matches!(d.role, Role::Host(_)) { DUEL_LINGER_MS } else { 0 };
            if now >= over_at + linger {
                self.end_duel(None, now);
            }
        }
    }

    /// Põe os dois Clawds onde o duelo diz (o seu e o do outro).
    fn pose_duel(&mut self, now: u64) {
        let Some(d) = self.duel.as_mut() else { return };
        for i in 0..2 {
            let f = &d.view.fighters[i];
            let body = if i == d.me { &mut self.home } else { &mut d.foe };
            // golpe forte: a arena treme
            let x = d.arena_left + (f.x + d.view.shake) * d.scale;
            let feet = d.floor - f.y * d.scale;
            body.sim.pose(x, feet, f.facing, f.action, f.t, Some(f.hp), now);
            if f.hp < d.hp[i] - 0.001 {
                self.sfx = Some(crate::sound::Sound::Hit);
            }
            d.hp[i] = f.hp;
            if f.say_n != d.said[i] {
                d.said[i] = f.say_n;
                if !f.say.is_empty() {
                    body.sim.say(&f.say, now);
                }
            }
        }
    }

    fn draw_duel(&mut self) {
        let Some(d) = self.duel.as_mut() else { return };
        d.foe.draw(&self.desk, &mut self.text);
        let names = [d.names[0].as_str(), d.names[1].as_str()];
        let info = ring::Info { names, colors: d.colors, titles: d.titles, me: d.me, focused: d.ring.focused, notice: d.notice.as_deref() };
        let shake = (d.view.shake * d.scale).round() as i32;
        d.ring.draw(d.scale, &d.view, &info, &mut self.text, d.ring_left + shake, d.floor.round() as i32);
        if !d.stacked {
            // o ringue acabou de aparecer: os Clawds vão para cima dele
            d.stacked = true;
            d.foe.keep_on_top();
            self.home.keep_on_top();
        }
    }

    /* ---------- Guerra de Clawds ---------- */

    /// O mapa escolhido no painel (ou um sorteado).
    fn war_map(&self, seed: u64) -> warmap::Map {
        let pick = self.cfg.war_map as u64;
        let any = (seed ^ seed >> 17) % warmap::MAPS.len() as u64;
        warmap::Map::from_code(pick.checked_sub(1).unwrap_or(any)).unwrap_or(warmap::Map::Isles)
    }

    /// Menu e painel: 3 contra 3 por turnos contra o computador.
    fn start_war(&mut self, level: war::Level) {
        let now = self.now();
        if let Some(why) = self.duel_busy() {
            self.home.sim.say(why, now);
            return;
        }
        let foe = sprite::PALETTE.iter().copied().find(|&c| c != self.war_side().color).unwrap_or(sprite::PALETTE[0]);
        let foe_kind = if self.cfg.kind == sprite::Kind::Cat { sprite::Kind::Clawd } else { sprite::Kind::Cat };
        let sides = [self.war_side(), field::Side { name: "Robô".into(), color: foe, kind: foe_kind, skin: sprite::Skin::None }];
        let seed = now ^ self.lan_id.rotate_left(23) ^ unix_now();
        self.open_war(War::new(self.war_map(seed), seed), war::Bot::new(level, seed), None, 0, sides, now);
    }

    /// O seu lado na guerra.
    fn war_side(&self) -> field::Side {
        let color = if self.cfg.skin == sprite::Skin::Gold { 0xffe8b923 } else { self.cfg.body() };
        field::Side { name: self.cfg.name.clone(), color, kind: self.cfg.kind, skin: self.cfg.skin }
    }

    /// O monitor onde o Clawd está, sem a barra de tarefas.
    fn war_work(&self) -> Rect {
        let (w, h) = self.home.sim.size();
        self.desk.work_area(self.home.sim.x + w / 2.0, self.home.sim.feet - h / 2.0)
    }

    /// Escala da janelinha: 2 pixels de tela por pixel do sprite, mais em telas com zoom, sempre
    /// cabendo no monitor.
    fn war_cam(&self, size: u8) -> field::Cam {
        let work = self.war_work();
        let zoom = system::dpi_scale(work.left + 50.0, work.top + 50.0);
        let mut s = ((2.0 * zoom).round() as i32).clamp(2, 6);
        loop {
            let cam = field::Cam::new(size as usize, s);
            let (w, h) = cam.size();
            if s <= 1 || ((w as f32) < work.width() * 0.8 && (h as f32) < work.height() * 0.8) {
                return cam;
            }
            s -= 1;
        }
    }

    /// O canto da janelinha sem deixar ela sair do monitor.
    fn war_corner(&self, (right, top): (i32, i32), cam: &field::Cam) -> (i32, i32) {
        let (w, h) = cam.size();
        let work = self.desk.work_area((right - w / 2) as f32, (top + h / 2) as f32);
        let (x0, x1) = (work.left as i32 + w, work.right as i32);
        let (y0, y1) = (work.top as i32, work.bottom as i32 - h - 16);
        (right.min(x1).max(x0), top.min(y1).max(y0))
    }

    fn open_war(&mut self, game: War, bot: war::Bot, link: Option<WarLink>, me: usize, sides: [field::Side; 2], now: u64) -> bool {
        let Some(win) = WarWin::new(CLASS) else { return false };
        let cam = self.war_cam(self.cfg.war_size);
        let work = self.war_work();
        // no canto de baixo, à direita, ou onde você deixou da última vez
        let corner = self.war_corner(self.war_at.unwrap_or((work.right as i32 - 16, work.bottom as i32)), &cam);
        self.war = Some(WarRun {
            field: Field::new(&game, &cam),
            game,
            bot,
            link,
            me,
            canvas: Canvas::new(1, 1),
            win,
            text: GdiText::with_cache(64),
            sides,
            keys: war::Input::default(),
            cam,
            corner,
            drag: WarDrag::None,
            mouse: None,
            fire_until: 0,
            folded: false,
            at: now,
            drawn_at: 0,
            focused: true,
        });
        self.sync_own();
        self.run_war(now);
        if let Some(w) = &self.war {
            w.win.focus();
        }
        self.set_timer(16);
        true
    }

    /// Painel: troca o tamanho da janelinha (vale na hora).
    fn set_war_size(&mut self, size: u8) {
        self.cfg.war_size = size.min(2);
        self.cfg.save();
        let cam = self.war_cam(self.cfg.war_size);
        let Some(corner) = self.war.as_ref().map(|w| self.war_corner(w.corner, &cam)) else { return };
        if let Some(w) = self.war.as_mut() {
            w.cam = cam;
            w.corner = corner;
            w.field = Field::new(&w.game, &cam);
        }
    }

    /// Menu e painel: chama um colega para a guerra, no mapa escolhido.
    fn invite_war(&mut self, to: u64) {
        let now = self.now();
        if let Some(why) = self.duel_busy() {
            self.home.sim.say(why, now);
            return;
        }
        let seed = now ^ self.lan_id.rotate_left(23) ^ unix_now();
        let offer = net::WarOffer { map: self.war_map(seed), seed };
        let name = self.peer_name(to);
        let Some(lan) = self.lan.as_mut() else { return };
        if lan.send_war_ask(to, offer, now) {
            self.war_out = Some((to, now + DUEL_ASK_MS, offer));
            self.home.sim.say(&format!("chamei {name} pra guerra! 💣 esperando…"), now);
        }
    }

    /// Chegou um convite para a guerra.
    fn war_asked(&mut self, from: u64, name: &str, look: Option<net::Look>, v: u8, offer: net::WarOffer, now: u64) {
        let busy = self.duel_busy().is_some() || self.duel_in.is_some() || self.duel_out.is_some() || self.war_in.is_some() || self.war_out.is_some();
        if busy || v != net::WAR_VERSION {
            if let Some(lan) = self.lan.as_mut() {
                lan.send_war_reply(from, false, now);
            }
            let why = if busy { "mas agora não dá" } else { "mas as nossas versões do Clawd são diferentes" };
            self.home.sim.say(&format!("{name} me chamou pra guerra, {why}"), now);
            return;
        }
        self.war_in = Some((from, look, now + DUEL_ASK_MS, offer));
        self.home.sim.say(&format!("{name} chamou pra guerra! 💣"), now);
        unsafe { PostMessageW(self.tray, WM_WAR_ASK, 0, 0) };
    }

    /// Resposta da caixa de pergunta.
    fn answer_war(&mut self, from: u64, accept: bool) {
        let now = self.now();
        let Some((_, look, _, offer)) = self.war_in.take_if(|(id, ..)| *id == from) else {
            if accept {
                self.home.sim.say("o convite já tinha acabado…", now);
            }
            return;
        };
        let busy = self.duel_busy();
        let ok = accept && busy.is_none();
        let Some(lan) = self.lan.as_mut() else { return };
        lan.send_war_reply(from, ok, now);
        if ok {
            self.start_net_war(from, false, look, offer, now);
        } else if let Some(why) = busy.filter(|_| accept) {
            self.home.sim.say(why, now);
        }
    }

    /// O colega respondeu.
    fn war_replied(&mut self, from: u64, name: &str, accept: bool, look: Option<net::Look>, v: u8, now: u64) {
        let asked = self.war_out.take_if(|(id, ..)| *id == from);
        let ready = asked.filter(|_| accept && v == net::WAR_VERSION && self.duel_busy().is_none());
        if let Some((_, _, offer)) = ready {
            self.start_net_war(from, true, look, offer, now);
            return;
        }
        if accept {
            // aceitou tarde demais (ou aqui já não dá): avisa para não ficar esperando
            if let Some(lan) = self.lan.as_mut() {
                lan.send_war_quit(from, now);
            }
        } else if asked.is_some() {
            let line = if v == net::WAR_VERSION { format!("{name} não pode guerrear agora…") } else { format!("{name} precisa atualizar o Clawd pra guerra!") };
            self.home.sim.say(&line, now);
        }
    }

    /// Começa a guerra pela rede: os dois geram o mesmo mapa.
    fn start_net_war(&mut self, peer: u64, host: bool, look: Option<net::Look>, offer: net::WarOffer, now: u64) {
        let me = usize::from(!host);
        let look = foe_look(peer, look);
        let mine = self.war_side();
        let mut color = if look.skin == sprite::Skin::Gold { 0xffe8b923 } else { look.color };
        if color == mine.color {
            color = sprite::PALETTE.iter().copied().find(|&c| c != color).unwrap_or(color);
        }
        let foe = field::Side { name: self.peer_name(peer), color, kind: look.kind, skin: look.skin };
        let sides = if host { [mine, foe] } else { [foe, mine] };
        let link = WarLink { peer, host, sent: 0, got: 0, heard_at: now, sent_at: 0, order: Default::default(), gone: false, turn: 0 };
        let bot = war::Bot::new(war::Level::Easy, offer.seed);
        if !self.open_war(War::new(offer.map, offer.seed), bot, Some(link), me, sides, now) {
            if let Some(lan) = self.lan.as_mut() {
                lan.send_war_quit(peer, now);
            }
        }
    }

    /// O outro saiu, sumiu ou não respondeu.
    fn war_gone(&mut self, from: u64, now: u64) {
        self.war_in.take_if(|(id, ..)| *id == from);
        self.war_out.take_if(|(id, ..)| *id == from);
        let Some(w) = self.war.as_mut() else { return };
        let me = w.me;
        let Some(l) = w.link.as_mut().filter(|l| l.peer == from && !l.gone) else { return };
        l.gone = true;
        if !l.host && l.got == 0 {
            self.end_war(Some("a guerra foi cancelada…"), now);
            return;
        }
        w.game.forfeit(1 - me);
    }

    /// Sair no meio: avisa o colega (ele ganha).
    fn quit_war(&mut self, line: Option<&str>, now: u64) {
        // desistiu com o jogo rolando contra um colega: conta como derrota
        let gave_up = self.war.as_ref().is_some_and(|w| {
            let playing = !matches!(w.game.phase, war::Phase::Over { .. });
            playing && w.link.as_ref().is_some_and(|l| !l.gone && l.got > 0 && now.saturating_sub(l.heard_at) < WAR_SILENCE_MS)
        });
        if gave_up {
            self.count_war(false, skins::Result::Loss, now);
        }
        let peer = self.war.as_ref().and_then(|w| w.link.as_ref()).filter(|l| !l.gone).map(|l| l.peer);
        if let (Some(to), Some(lan)) = (peer, self.lan.as_mut()) {
            lan.send_war_quit(to, now);
        }
        self.end_war(line, now);
    }

    /// Um quadro da guerra (o Clawd da tela segue a vida dele do lado).
    fn run_war(&mut self, now: u64) {
        let Some(w) = self.war.as_mut() else { return };
        w.focused = !w.folded && unsafe { GetForegroundWindow() } == w.win.hwnd;
        if !w.focused {
            w.keys = war::Input::default();
        }
        // o alvo das armas de clicar anda com o mouse
        w.keys.target = w.mouse.filter(|_| w.focused).map(|(x, y)| w.cam.world(x, y));
        let mut keys = w.keys;
        keys.fire |= w.drag == WarDrag::Fire || now < w.fire_until;
        let me = w.me;
        // o jogo roda aqui? (não, para quem aceitou o convite: só mostra o que chega)
        let mut runs = true;
        let mut waits = !w.focused;
        let mut lost = false;
        if let Some(l) = w.link.as_mut() {
            waits = false;
            let silent = now.saturating_sub(l.heard_at);
            let over = matches!(w.game.phase, war::Phase::Over { .. });
            runs = l.host || l.gone || (over && silent > 300);
            lost = !l.gone && !over && silent > WAR_SILENCE_MS;
            if l.turn != w.game.turn {
                l.turn = w.game.turn;
                if !l.host {
                    w.keys.weapon = None;
                }
            }
            if l.host {
                // o estado vai depois do passo
            } else if let Some(lan) = self.lan.as_ref().filter(|_| !l.gone) {
                l.sent += 1;
                lan.send_war_order(l.peer, l.sent, crate::warnet::Order { input: keys, holes: w.game.holes.len() });
            }
        }
        if lost {
            self.quit_war(Some("perdi a conexão no meio da guerra…"), now);
            return;
        }
        // contra o computador, sem o teclado o jogo espera (travou um pouco: não tenta recuperar tudo)
        w.at = if waits || !runs { now } else { w.at.max(now.saturating_sub(100)) };
        while w.at + war::STEP_MS <= now {
            w.at += war::STEP_MS;
            // quem comanda: você, o colega ou o computador
            let input = if w.game.acting().team == me {
                war::Input { weapon: w.keys.weapon, ..keys }
            } else if let Some(l) = &w.link {
                // sem notícia há um instante: solta as teclas dele
                if now.saturating_sub(l.heard_at) < 500 { l.order.input } else { war::Input::default() }
            } else {
                w.bot.input(&w.game)
            };
            w.keys.weapon = None;
            w.game.step(input);
        }
        if let Some(l) = w.link.as_mut().filter(|l| l.host && !l.gone && now >= l.sent_at + 30) {
            l.sent_at = now;
            l.sent += 1;
            if let Some(lan) = &self.lan {
                lan.send_war_state(l.peer, l.sent, crate::warnet::state_json(&w.game, l.order.holes));
            }
        }
        for n in w.game.noises.drain(..) {
            self.sfx = Some(match n {
                war::Noise::Shot => crate::sound::Sound::Shot,
                war::Noise::Boom => crate::sound::Sound::Boom,
                war::Noise::Splash => crate::sound::Sound::Splash,
                war::Noise::Pick => crate::sound::Sound::Basket,
                war::Noise::Over => crate::sound::Sound::Record,
            });
        }
        // 30 quadros por segundo bastam (em pausa, menos ainda)
        if now >= w.drawn_at + if waits { 200 } else { 30 } {
            w.drawn_at = now;
            let waiting = w.link.as_ref().is_some_and(|l| l.got == 0 && !l.gone);
            let info = field::Info {
                sides: &w.sides,
                me,
                online: w.link.is_some(),
                notice: waiting.then_some("conectando…"),
                focused: w.focused,
                target: w.keys.target,
            };
            w.cam.follow(&w.game);
            w.field.repaint(&w.game);
            w.game.dirty.clear();
            if w.folded {
                field::pill(&mut w.canvas, &w.game, &info, w.cam.s, &mut w.text);
            } else {
                w.field.draw(&mut w.canvas, &w.game, &info, &w.cam, &mut w.text);
            }
            // em outra janela ela fica mais apagada (na sua vez, contra um colega, não)
            let calls = w.link.is_some() && w.game.acting().team == me;
            let alpha = if w.focused || calls { 255 } else { 190 };
            w.win.show(&w.canvas, w.corner.0 - w.canvas.w as i32, w.corner.1, alpha);
        }
        let done = w.game.finished();
        let foe = w.sides[1 - me].name.clone();
        let online = w.link.is_some();
        if let Some(winner) = done {
            let result = match winner {
                Some(t) if t == me => skins::Result::Win,
                Some(_) => skins::Result::Loss,
                None => skins::Result::Draw,
            };
            let line = match winner {
                Some(t) if t == me && online => format!("vencemos a guerra contra {foe}! 🏆"),
                Some(t) if t == me => "vencemos a guerra! 🏆".to_string(),
                Some(_) if online => format!("{foe} ganhou a guerra… revanche!"),
                Some(_) => "o robô ganhou a guerra… revanche!".to_string(),
                None => "não sobrou ninguém! 💥".to_string(),
            };
            self.end_war(Some(&line), now);
            self.count_war(!online, result, now);
        }
    }

    /// Conta a guerra no placar e avisa se liberou skin.
    fn count_war(&mut self, practice: bool, result: skins::Result, now: u64) {
        let got = self.cfg.record.war(practice, result);
        self.cfg.save();
        self.sync_board();
        if let Some(skin) = got.last() {
            self.home.sim.say(&format!("liberei a skin {}! 🏆 (painel → Aparência)", skin.name()), now);
        }
    }

    /// Botão do mouse na janelinha: arrasta ela ou o mapa, escolhe arma, atira, recolhe, fecha.
    fn war_mouse(&mut self, x: i32, y: i32, right: bool) {
        let (now, c) = (self.now(), self.desk.cursor());
        let Some(w) = self.war.as_mut() else { return };
        let was = w.focused;
        w.win.focus();
        w.mouse = Some((x, y));
        let left = w.corner.0 - w.canvas.w as i32;
        let grab = WarDrag::Window(c.0 as i32 - left, c.1 as i32 - w.corner.1);
        let mine = w.game.acting().team == w.me && matches!(w.game.phase, war::Phase::Turn { .. });
        if w.folded {
            w.folded = false;
            w.drawn_at = 0;
            return;
        }
        w.drag = match w.cam.hit(x, y) {
            field::Spot::Close => {
                self.quit_war(Some("saí da guerra"), now);
                return;
            }
            field::Spot::Fold => {
                self.fold_war();
                return;
            }
            field::Spot::Bar => grab,
            field::Spot::Weapon(k) => {
                w.keys.weapon = Some(k);
                WarDrag::None
            }
            field::Spot::Mini(mx, my) => {
                w.cam.pan(0.0, 0.0);
                w.cam.look(mx, my);
                WarDrag::Mini
            }
            // o clique que devolve o foco não atira
            field::Spot::Field(..) if !right && was && mine && w.game.weapon.targets() => {
                w.fire_until = now + 120;
                WarDrag::Fire
            }
            field::Spot::Field(..) => WarDrag::Map(x, y),
        };
        unsafe { SetCapture(w.win.hwnd) };
    }

    fn war_mouse_move(&mut self, x: i32, y: i32) {
        let c = self.desk.cursor();
        let Some(w) = self.war.as_mut() else { return };
        w.mouse = Some((x, y));
        match w.drag {
            WarDrag::Window(dx, dy) => {
                w.corner = (c.0 as i32 - dx + w.canvas.w as i32, c.1 as i32 - dy);
                self.war_at = Some(w.corner);
                w.drawn_at = 0;
            }
            WarDrag::Map(px, py) => {
                let s = w.cam.s as f32;
                w.cam.pan((px - x) as f32 / s, (py - y) as f32 / s);
                w.drag = WarDrag::Map(x, y);
            }
            WarDrag::Mini => {
                if let field::Spot::Mini(mx, my) = w.cam.hit(x, y) {
                    w.cam.look(mx, my);
                }
            }
            WarDrag::Fire | WarDrag::None => {}
        }
    }

    /// Recolhe na tirinha (H ou o botão). O teclado volta para a janela de antes.
    fn fold_war(&mut self) {
        let Some(w) = self.war.as_mut() else { return };
        w.folded = true;
        w.drag = WarDrag::None;
        w.keys = war::Input::default();
        w.drawn_at = 0;
        self.desk.refresh();
        if let Some(front) = self.desk.windows().first() {
            unsafe { SetForegroundWindow(front.id as HWND) };
        }
    }

    /// Acabou (ou desistiu): fecha o campo e o seu Clawd volta para a tela.
    fn end_war(&mut self, line: Option<&str>, now: u64) {
        if self.war.take().is_none() {
            return;
        }
        self.sync_own();
        if let Some(line) = line {
            self.home.sim.say(line, now);
        }
    }

    fn war_key(&mut self, vk: u16, down: bool) -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        let now = self.now();
        let Some(w) = self.war.as_mut() else { return false };
        if down {
            // mexeu no jogo: a câmera volta para ele
            w.cam.free &= matches!(vk, VK_SPACE | VK_1..=VK_9 | VK_0 | VK_OEM_MINUS);
        }
        let k = &mut w.keys;
        match vk {
            VK_H => {
                if down {
                    self.fold_war();
                }
            }
            VK_ESCAPE => {
                if down {
                    self.quit_war(Some("saí da guerra"), now);
                }
            }
            VK_LEFT | VK_A => k.left = down,
            VK_RIGHT | VK_D => k.right = down,
            VK_UP | VK_W => k.up = down,
            VK_DOWN | VK_S => k.down = down,
            VK_RETURN => k.jump = down,
            VK_SPACE => k.fire = down,
            VK_P => k.skip = down,
            VK_1..=VK_9 if down => k.weapon = Some(war::WEAPONS[(vk - VK_1) as usize]),
            VK_NUMPAD1..=VK_NUMPAD9 if down => k.weapon = Some(war::WEAPONS[(vk - VK_NUMPAD1) as usize]),
            VK_0 | VK_NUMPAD0 if down => k.weapon = Some(war::Weapon::Jet),
            VK_OEM_MINUS | VK_SUBTRACT if down => k.weapon = Some(war::Weapon::Statue),
            _ => return false,
        }
        true
    }

    /// Tecla no ringue. Devolve se era do jogo.
    fn duel_key(&mut self, hwnd: HWND, vk: u16, down: bool) -> bool {
        let now = self.now();
        if self.war.as_ref().is_some_and(|w| w.win.hwnd == hwnd) {
            return self.war_key(vk, down);
        }
        if self.watch.as_ref().is_some_and(|w| w.ring.hwnd == hwnd) {
            if down && vk == windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE {
                self.end_watch(Some("parei de assistir".into()), now);
            }
            return true;
        }
        let Some(d) = self.duel.as_mut().filter(|d| d.ring.hwnd == hwnd) else { return false };
        match d.pad.key(vk, down, now) {
            Some(Key::Quit) if down => {
                self.quit_duel(false, now);
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    fn duel_focus(&mut self, hwnd: HWND, on: bool) {
        if let Some(d) = self.duel.as_mut().filter(|d| d.ring.hwnd == hwnd) {
            d.ring.focused = on;
            if !on {
                d.pad.release_all();
            }
        }
    }

    /// Sair do duelo (Esc, menu). `now_out`: sai na hora (pausou, desligou a rede); senão, quem
    /// convidou e quem treina perdem por desistência e ainda veem o fim.
    fn quit_duel(&mut self, now_out: bool, now: u64) {
        let Some(d) = self.duel.as_mut() else { return };
        match d.role {
            Role::Host(_) if !now_out => {
                if let Some(g) = d.game.as_mut() {
                    g.forfeit(0, now);
                }
            }
            role => {
                if let (Some(to), Some(lan)) = (role.peer(), self.lan.as_mut()) {
                    lan.send_duel_quit(to, now);
                }
                // desistiu com a luta rolando: conta como derrota (no treino, não conta nada)
                if matches!(role, Role::Guest(_)) && d.got > 0 && d.view.outcome.is_none() {
                    d.view.outcome = Some(Outcome::Winner(1 - d.me));
                }
                self.end_duel(Some("saí do duelo".into()), now);
            }
        }
    }

    /// Fim: desmonta a arena, o seu Clawd volta ao normal e conta como foi.
    fn end_duel(&mut self, line: Option<String>, now: u64) {
        let Some(d) = self.duel.take() else { return };
        self.home.sim.set_puppet(false, now);
        self.home.sim.tag = None;
        self.last_slow = 0;
        let foe = &d.names[1 - d.me];
        let practice = d.role == Role::Practice;
        let fought = d.role.peer().unwrap_or(0);
        let line = line.or_else(|| {
            Some(match d.view.outcome? {
                Outcome::Winner(w) if w == d.me && practice => "venci o computador!".to_string(),
                Outcome::Winner(_) if practice => "o computador ganhou… bora de novo?".to_string(),
                Outcome::Winner(w) if w == d.me => format!("venci o duelo contra {foe}!"),
                Outcome::Winner(_) => format!("perdi o duelo pra {foe}… revanche!"),
                Outcome::Draw => format!("empatei com {foe}!"),
            })
        });
        let result = d.view.outcome.map(|o| match o {
            Outcome::Winner(w) if w == d.me => skins::Result::Win,
            Outcome::Winner(_) => skins::Result::Loss,
            Outcome::Draw => skins::Result::Draw,
        });
        drop(d);
        self.sync_own();
        let unlocked = result.map(|r| self.cfg.record.record(practice, r)).unwrap_or_default();
        if result.is_some() {
            self.cfg.save();
            self.sync_look();
        }
        let line = match unlocked.last() {
            Some(skin) => Some(format!("liberei a skin {}! 🏆 (menu Skins)", skin.name())),
            None => line,
        };
        if let Some(line) = line {
            self.home.sim.say(&line, now);
        }
        self.watchers.clear();
        // luta do torneio: conta o resultado na chave (empate: joga de novo)
        if self.tourney_match == Some(fought) {
            match result {
                Some(skins::Result::Draw) => {
                    self.tourney_match = None;
                    self.tourney_at = now + 5000;
                }
                r => self.tourney_result(r == Some(skins::Result::Win), None, now),
            }
        }
    }

    /// Menu: escolhe uma skin (só as liberadas).
    fn set_skin(&mut self, skin: sprite::Skin) {
        let now = self.now();
        if !self.cfg.record.unlocked(skin) {
            return;
        }
        self.cfg.skin = skin;
        self.cfg.save();
        self.home.sim.skin = skin;
        self.sync_look();
        if skin != sprite::Skin::None {
            self.home.sim.say("ficou bom?", now);
        }
    }

    fn roll_auto(&mut self, now: u64) {
        self.next_auto = now + AUTO_VISIT_MIN_MS + (self.rng.next() * (AUTO_VISIT_MAX_MS - AUTO_VISIT_MIN_MS) as f32) as u64;
    }

    /// "Visitar colegas sozinho": de vez em quando, se estiver tranquilo, vai ver alguém.
    fn auto_visit(&mut self, now: u64) {
        if !self.cfg.auto_visit || !self.home.sim.online || self.trip.is_some() {
            return;
        }
        if self.next_auto == 0 {
            self.roll_auto(now);
            return;
        }
        if now < self.next_auto {
            return;
        }
        let calm = matches!(self.home.sim.mood(), Mood::Idle) && !self.home.sim.dragging() && !behavior::airborne(self.home.sim.action());
        if !calm {
            self.next_auto = now + 60_000;
            return;
        }
        self.roll_auto(now);
        let ids: Vec<u64> = self.lan.as_ref().map(|l| l.peers().iter().map(|p| p.id).collect()).unwrap_or_default();
        if ids.is_empty() {
            return;
        }
        let to = ids[((self.rng.next() * ids.len() as f32) as usize).min(ids.len() - 1)];
        self.start_trip(to, None, false, now);
    }

    /// Manda o seu Clawd até `to` agora (com um recado, ou para desafiar).
    fn start_trip(&mut self, to: u64, note: Option<String>, battle: bool, now: u64) {
        let name = self.peer_name(to);
        let line = match (&note, battle) {
            (Some(_), _) => format!("levando o recado para {name}!"),
            (None, true) => format!("vou desafiar {name}!"),
            (None, false) => format!("vou visitar {name}!"),
        };
        self.home.sim.say(&line, now);
        self.home.sim.leave(now);
        if note.is_none() && !battle {
            self.cfg.counts[count::VISITS] += 1;
        }
        self.trip = Some(Trip { to, note, battle });
    }

    /// Menu: "Desafiar para batalha" — vai até lá brigar e volta contando.
    fn challenge(&mut self, to: u64) {
        let now = self.now();
        if self.away.is_none() && self.trip.is_none() && self.fight.is_none() && self.duel.is_none() && self.home.sim.online {
            self.start_trip(to, None, true, now);
        }
    }

    /// Recado do menu: o Clawd leva se estiver em casa; senão vai direto.
    fn send_message(&mut self, to: u64, text: &str) {
        let now = self.now();
        let text = net::clean(text, net::MAX_NOTE);
        if text.is_empty() {
            return;
        }
        self.cfg.counts[count::NOTES] += 1;
        let home_free = self.away.is_none() && self.trip.is_none() && self.duel.is_none() && !self.cfg.paused && !self.fullscreen && self.home.sim.online;
        if home_free {
            self.start_trip(to, Some(text), false, now);
        } else if let Some(lan) = self.lan.as_mut() {
            if lan.send_note(to, &text, now) {
                self.home.sim.say("recado enviado!", now);
            }
        }
    }

    fn visit_now(&mut self, to: u64) {
        let now = self.now();
        if self.away.is_none() && self.trip.is_none() && self.fight.is_none() && self.duel.is_none() && self.home.sim.online {
            self.start_trip(to, None, false, now);
        }
    }

    fn send_back_guest(&mut self, from: u64) {
        let now = self.now();
        if let Some(g) = self.guest_mut(from) {
            g.sim.leave(now);
        }
    }

    fn forget_ip(&mut self, ip: IpAddr) {
        if let Some(lan) = self.lan.as_mut() {
            lan.remove_manual(ip);
        }
        self.cfg.manual.retain(|m| m.parse::<IpAddr>().ok() != Some(ip));
        self.cfg.save();
    }

    /// Lista do submenu Colegas: quem está online e os IPs adicionados à mão.
    fn people(&self) -> Vec<Person> {
        let Some(lan) = &self.lan else { return Vec::new() };
        let manual = lan.manual();
        let mut peers: Vec<&net::Peer> = lan.peers().iter().collect();
        peers.sort_by_key(|p| p.name.to_lowercase());
        let mut out: Vec<Person> = peers
            .iter()
            .map(|p| {
                let ip = p.addr.ip();
                let by_ip = manual.contains(&ip);
                let guest_here = self.guests.iter().any(|g| g.guest.as_ref().is_some_and(|x| x.from == p.id));
                let link = p.link.label();
                let time = if link.is_empty() { String::new() } else { format!(", {link}") };
                let mut label = format!("● {} ({ip}{time}){}", p.name, if by_ip { " — por IP" } else { "" });
                if self.away.as_ref().is_some_and(|a| a.to == p.id) {
                    label.push_str(" — seu Clawd está lá");
                }
                if guest_here {
                    label.push_str(" — o Clawd dele(a) está aqui");
                }
                Person { id: Some(p.id), name: p.name.clone(), label, link, ip: Some(ip), by_ip, guest_here }
            })
            .collect();
        for ip in manual {
            if !peers.iter().any(|p| p.addr.ip() == ip) {
                out.push(Person { id: None, name: ip.to_string(), label: format!("○ {ip} — por IP, offline"), link: String::new(), ip: Some(ip), by_ip: true, guest_here: false });
            }
        }
        out
    }

    fn peer_name(&self, id: u64) -> String {
        self.lan.as_ref().and_then(|l| l.peer(id)).map(|p| p.name.clone()).unwrap_or_else(|| "seu colega".into())
    }

    /// Seu Clawd saiu pela borda: vai para um colega (direita = próximo, esquerda = anterior).
    fn throw_away(&mut self, flight: Flight, now: u64) {
        let mut sent = None;
        let trip = self.trip.take();
        let note = trip.as_ref().and_then(|t| t.note.clone());
        let battle = trip.as_ref().is_some_and(|t| t.battle);
        if let (Some(t), Some(lan)) = (&trip, self.lan.as_mut()) {
            if lan.peer(t.to).is_some() && lan.send_throw(t.to, flight, note.as_deref(), battle, now) {
                sent = Some(t.to);
            }
        }
        if let (None, Some(lan)) = (sent, self.lan.as_mut()) {
            let mut ids: Vec<u64> = lan.peers().iter().map(|p| p.id).collect();
            ids.sort_unstable();
            if !ids.is_empty() {
                let n = ids.len();
                self.next_peer = match flight.side {
                    Side::Right => self.next_peer + 1,
                    Side::Left => self.next_peer + n - 1,
                } % n;
                let to = ids[self.next_peer];
                if lan.send_throw(to, flight, note.as_deref(), battle, now) {
                    sent = Some(to);
                }
            }
        }
        match sent {
            Some(to) => self.away = Some(Away { to, side: flight.side, since: now, note: note.is_some(), missing_since: None, recalled_at: None }),
            None => {
                self.home.sim.come_back(&self.desk, flight.side, now);
                if note.is_some() {
                    self.home.sim.say("não consegui entregar o recado…", now);
                }
            }
        }
    }

    fn send_guest_home(&mut self, body: &Body, flight: Flight, now: u64) {
        let (Some(g), Some(lan)) = (&body.guest, self.lan.as_mut()) else { return };
        lan.send_back(g.from, flight, g.pets, g.whips, g.throws, g.won, now);
    }

    fn guest_mut(&mut self, from: u64) -> Option<&mut Body> {
        self.guests.iter_mut().find(|g| g.guest.as_ref().is_some_and(|x| x.from == from))
    }

    fn on_net(&mut self, ev: Event, now: u64) {
        match ev {
            Event::PeerUp(p) => {
                let line = format!("{} tá online!", p.name);
                self.home.sim.chat(&line, now);
            }
            Event::PeerDown(p) => {
                self.war_gone(p.id, now);
                if self.duel.as_ref().is_some_and(|d| d.role.peer() == Some(p.id)) {
                    self.end_duel(Some(format!("{} sumiu da rede… duelo cancelado", p.name)), now);
                }
                if self.duel_out.is_some_and(|(to, _)| to == p.id) {
                    self.duel_out = None;
                }
                if self.duel_in.as_ref().is_some_and(|(from, _, _, _)| *from == p.id) {
                    self.duel_in = None;
                }
                // o dono sumiu da rede (às vezes é só o Wi-Fi): o Clawd dele tenta voltar para casa
                for g in self.guests.iter_mut().filter(|g| g.guest.as_ref().map(|x| x.from) == Some(p.id)) {
                    g.sim.leave(now);
                }
                if let Some(away) = self.away.take_if(|a| a.to == p.id) {
                    self.home.sim.come_back(&self.desk, away.side, now);
                    let line = format!("{} sumiu… voltei!", p.name);
                    self.home.sim.chat(&line, now);
                }
            }
            Event::Arrive { from, name, flight, note, look, battle } => {
                if let Some(i) = self.guests.iter().position(|g| g.guest.as_ref().is_some_and(|x| x.from == from.id)) {
                    self.guests.remove(i);
                }
                if self.guests.len() >= MAX_GUESTS || self.cfg.paused || self.fullscreen {
                    // tela cheia de visitantes (ou pausado): devolve na hora
                    if let Some(lan) = self.lan.as_mut() {
                        lan.send_back(from.id, Flight { side: flight.side.opposite(), ..flight }, 0, 0, 0, None, now);
                    }
                    return;
                }
                let hwnd = clawd_window();
                if hwnd.is_null() {
                    return;
                }
                let seed = from.id ^ now.wrapping_mul(0x2545_f491_4f6c_dd1d);
                // a cor e o tamanho que o dono escolheu (versões antigas: cor sorteada, tamanho daqui)
                let size = look.map_or(self.cfg.size, |l| l.size);
                let (hw, hh) = self.home.sim.size();
                let scale = scale_for(size, self.home.sim.x + hw / 2.0, self.home.sim.feet - hh / 2.0);
                let mut sim = Sim::new(&self.desk, scale, seed, now);
                sim.react_to_agents = false;
                sim.multi_monitor = self.cfg.monitors;
                sim.silent = self.cfg.silent;
                sim.whip_mode = self.cfg.whip;
                sim.online = true;
                let l = foe_look(from.id, look);
                (sim.body, sim.kind, sim.skin) = (l.color, l.kind, l.skin);
                sim.enter(&self.desk, flight, now);
                sim.visit(now);
                if let Some(text) = note {
                    sim.note(&format!("{name} diz: {text}"), now);
                }
                sim.tag = Some(name);
                let mut body = Body::new(hwnd, sim, Some(Guest { from: from.id, pets: 0, whips: 0, throws: 0, challenge: battle, won: None }));
                body.size = Some(size);
                self.guests.push(body);
                if battle {
                    // veio desafiar: briga assim que os dois pousarem
                    self.fight_wait = Some((from.id, now + 15_000));
                } else {
                    // chegou visita: dá um oi logo que ela pousar
                    self.next_meet = now + 3000;
                    self.first_meet = true;
                }
                self.sync_own();
            }
            Event::Returned { from, flight, pets, whips, throws, won } => {
                let away = self.away.take();
                if away.is_some() || self.home.sim.is_away() {
                    self.home.sim.enter(&self.desk, flight, now);
                    let remark = self.memory.trip(&from.name, pets, throws, whips);
                    self.cfg.memory = self.memory.to_json();
                    let line = remark.unwrap_or_else(|| net::trip_line(&from.name, pets, whips));
                    if let Some(won) = won {
                        let line = if won { format!("venci a batalha contra {}!", from.name) } else { format!("perdi a batalha pra {}… revanche!", from.name) };
                        self.home.sim.say(&line, now);
                    } else if away.is_some_and(|a| a.note) {
                        let line = if pets + whips == 0 { "entreguei o recado!".to_string() } else { format!("entreguei o recado! {line}") };
                        self.home.sim.say(&line, now);
                    } else {
                        self.home.sim.chat(&line, now);
                    }
                    self.roll_auto(now);
                }
            }
            Event::Say { from, text } => {
                if let Some(g) = self.guest_mut(from.id) {
                    g.sim.chat(&text, now);
                }
            }
            Event::Note { from, text } => {
                let line = format!("{} diz: {text}", from.name);
                match self.guest_mut(from.id) {
                    Some(g) => g.sim.note(&line, now),
                    None => self.home.sim.note(&line, now),
                }
            }
            Event::Recall { from } => match self.guest_mut(from.id) {
                Some(g) => g.sim.leave(now),
                // não está aqui (sumiu, ou nunca chegou): avisa para ele voltar lá
                None => {
                    if let Some(lan) = self.lan.as_mut() {
                        lan.send_back(from.id, PLAIN_EXIT, 0, 0, 0, None, now);
                    }
                }
            },
            Event::Undelivered { kind: Kind::Throw, to } => {
                if let Some(away) = self.away.take_if(|a| a.to == to) {
                    self.home.sim.come_back(&self.desk, away.side, now);
                    if away.note {
                        self.home.sim.say("não consegui entregar o recado…", now);
                    } else {
                        self.home.sim.chat("ninguém me pegou…", now);
                    }
                }
            }
            Event::Undelivered { kind: Kind::Note, to } => {
                let line = format!("{} não recebeu o recado…", self.peer_name(to));
                self.home.sim.say(&line, now);
            }
            Event::Undelivered { kind: Kind::Back, .. } => {}
            Event::Undelivered { kind: Kind::Duel, to } => {
                let name = self.peer_name(to);
                if self.duel_out.take_if(|(id, _)| *id == to).is_some() {
                    if self.tourney_match == Some(to) {
                        self.tourney_result(true, Some(format!("{name} não respondeu: W.O.!")), now);
                    } else {
                        let line = format!("{name} não respondeu… (o Clawd de lá precisa ser a versão nova)");
                        self.home.sim.say(&line, now);
                    }
                } else if self.duel.as_ref().is_some_and(|d| d.role.peer() == Some(to)) {
                    self.end_duel(Some(format!("perdi a conexão com {name}…")), now);
                }
            }
            Event::Undelivered { kind: Kind::War, to } => {
                if self.war_out.take_if(|(id, ..)| *id == to).is_some() {
                    let line = format!("{} não respondeu… (o Clawd de lá precisa ser a versão nova)", self.peer_name(to));
                    self.home.sim.say(&line, now);
                } else {
                    self.war_gone(to, now);
                }
            }
            Event::WarAsk { from, look, v, offer } => self.war_asked(from.id, &from.name, look, v, offer, now),
            Event::WarReply { from, accept, look, v } => self.war_replied(from.id, &from.name, accept, look, v, now),
            Event::WarQuit { from } => self.war_gone(from.id, now),
            Event::WarOrder { from, n, order } => {
                if let Some(l) = self.war.as_mut().and_then(|w| w.link.as_mut()).filter(|l| l.host && l.peer == from.id && n > l.got) {
                    l.got = n;
                    l.heard_at = now;
                    l.order = order;
                }
            }
            Event::WarState { from, n, state } => {
                let Some(w) = self.war.as_mut() else { return };
                if let Some(l) = w.link.as_mut().filter(|l| !l.host && !l.gone && l.peer == from.id && n > l.got) {
                    if crate::warnet::apply(&mut w.game, &state).is_some() {
                        l.got = n;
                        l.heard_at = now;
                    }
                }
            }
            Event::DuelAsk { from, look, rounds, v } => self.duel_asked(from.id, &from.name, look, rounds, v, now),
            Event::DuelReply { from, accept, look, v } => self.duel_replied(from.id, &from.name, accept, look, v, now),
            Event::DuelQuit { from } => {
                if self.duel_in.as_ref().is_some_and(|(id, _, _, _)| *id == from.id) {
                    self.duel_in = None;
                }
                if self.duel_out.is_some_and(|(id, _)| id == from.id) {
                    self.duel_out = None;
                }
                match self.duel.as_mut().map(|d| (d.role, d)) {
                    Some((Role::Host(id), d)) if id == from.id => {
                        if let Some(g) = d.game.as_mut() {
                            g.forfeit(1, now);
                        }
                    }
                    Some((Role::Guest(id), d)) if id == from.id => {
                        // quem convidou saiu: se a luta já tinha começado, você ganha
                        let line = if d.got == 0 { format!("{} cancelou o duelo", from.name) } else { format!("{} saiu do duelo… venci!", from.name) };
                        if d.got > 0 && d.view.outcome.is_none() {
                            d.view.outcome = Some(Outcome::Winner(d.me));
                        }
                        self.end_duel(Some(line), now);
                    }
                    _ => {}
                }
            }
            Event::DuelInput { from, n, input } => {
                if let Some(d) = self.duel.as_mut().filter(|d| d.role == Role::Host(from.id)) {
                    if n > d.got {
                        d.got = n;
                        d.remote = input;
                        d.heard_at = now;
                    }
                }
            }
            Event::DuelState { from, n, view } => {
                if let Some(d) = self.duel.as_mut().filter(|d| d.role == Role::Guest(from.id)) {
                    if n > d.got {
                        d.got = n;
                        d.view = view;
                        d.heard_at = now;
                        d.notice = None;
                    }
                } else if let Some(w) = self.watch.as_mut().filter(|w| w.host == from.id) {
                    if n > w.got {
                        w.got = n;
                        w.view = view;
                        w.heard_at = now;
                        w.notice = None;
                    }
                }
            }
            Event::Watch { from } => self.watch_asked(from.id, now),
            Event::DuelInfo { from, names, looks } => self.watch_info(from.id, names, looks),
        }
    }

    /// Enquanto seu Clawd está fora: se um agente precisar de você, ele volta correndo;
    /// se terminou, ele conta lá no PC do colega.
    fn forward_agent(&mut self, ev: &AgentEvent) {
        let (Some(away), Some(lan)) = (&self.away, &self.lan) else { return };
        if !self.cfg.react {
            return;
        }
        match ev.signal {
            Signal::NeedsYou => lan.recall(away.to),
            Signal::Done => lan.say(away.to, &format!("{} terminou!", ev.agent.name())),
            _ => {}
        }
    }

    fn status_line(&self) -> String {
        if let Some(d) = &self.duel {
            return format!("Duelo contra {}", d.names[1 - d.me]);
        }
        if let Some(away) = &self.away {
            return format!("Clawd está na casa de {}", self.peer_name(away.to));
        }
        match self.home.sim.mood() {
            Mood::Idle => "Clawd está passeando".into(),
            Mood::Working { agent, work } => format!("{}: {}", agent.name(), work_line(work)),
            Mood::NeedsYou { agent } => format!("{} precisa de você!", agent.name()),
        }
    }

    fn online_line(&self) -> String {
        let Some(lan) = &self.lan else { return String::new() };
        let names: Vec<&str> = lan.peers().iter().map(|p| p.name.as_str()).collect();
        if names.is_empty() && self.now().saturating_sub(self.lan_since) > LONELY_MS {
            "Ninguém apareceu ainda. Clique em Testar conexão.".into()
        } else if names.is_empty() {
            "Procurando colegas na rede…".into()
        } else {
            format!("Online: {}", names.join(", "))
        }
    }

    fn start_update_check(&mut self, manual: bool) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_manual = manual;
        let slot = self.update.clone();
        let tray = self.tray as isize;
        std::thread::spawn(move || {
            let result = updater::check();
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(UpdateMsg::Checked(result));
            unsafe { PostMessageW(tray as HWND, WM_UPDATE, 0, 0) };
        });
    }

    fn start_install(&mut self) {
        let Some(release) = self.newer.clone() else { return };
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        let now = self.now();
        self.home.sim.say("atualizando…", now);
        let slot = self.update.clone();
        let tray = self.tray as isize;
        std::thread::spawn(move || {
            let result = updater::install(&release);
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(UpdateMsg::Installed(result));
            unsafe { PostMessageW(tray as HWND, WM_UPDATE, 0, 0) };
        });
    }

    /* ---------- Reuniões do Teams ---------- */

    /// A cada segundo: lê as reuniões do app do Teams de tempos em tempos e avisa.
    fn calendar(&mut self, now: u64) {
        if !self.cfg.meetings {
            return;
        }
        let got = self.cal_slot.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(result) = got {
            self.cal_busy = false;
            let loud = std::mem::take(&mut self.cal_loud);
            match result {
                Ok(list) => {
                    self.cal_error = None;
                    self.agenda.list = list;
                    if loud {
                        let soon = self.agenda.upcoming(unix_now() as i64, 50).filter(|m| (m.start as u64) < unix_now() + 86_400).count();
                        let text = match soon {
                            0 => "li seu Teams: nenhuma reunião nas próximas 24h".to_string(),
                            1 => "li seu Teams: 1 reunião nas próximas 24h, te aviso antes!".to_string(),
                            n => format!("li seu Teams: {n} reuniões nas próximas 24h, te aviso antes!"),
                        };
                        self.home.sim.say(&text, now);
                    }
                }
                Err(e) => {
                    if loud {
                        self.home.sim.note(&format!("não consegui ler as reuniões: {e}"), now);
                    }
                    self.cal_error = Some(e);
                }
            }
        }
        if !self.cal_busy && now >= self.cal_at {
            self.cal_busy = true;
            self.cal_at = now + 5 * 60_000;
            let slot = self.cal_slot.clone();
            std::thread::spawn(move || {
                let result = match std::env::var_os("LOCALAPPDATA") {
                    Some(dir) => crate::teams::read_meetings(std::path::Path::new(&dir), unix_now() as i64),
                    None => Err("não achei a pasta do usuário (LOCALAPPDATA)".into()),
                };
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
            });
        }
        if self.cfg.paused || self.fullscreen || self.duel.is_some() {
            return;
        }
        if let Some(say) = self.agenda.tick(unix_now() as i64) {
            self.home.sim.remind(&say.text, now);
            self.join = say.join.map(|url| (url, now + 8 * 60_000));
        }
    }

    fn toggle_meetings(&mut self) {
        let now = self.now();
        self.cfg.meetings = !self.cfg.meetings;
        self.cfg.save();
        self.agenda = Default::default();
        self.cal_error = None;
        self.join = None;
        if self.cfg.meetings {
            self.cal_at = 0;
            self.cal_loud = true;
            self.home.sim.say("vou dar uma olhada no seu Teams…", now);
        } else {
            self.home.sim.say("beleza, não aviso mais das reuniões", now);
        }
    }

    /// Linhas do menu: próximas reuniões ou o problema.
    fn calendar_lines(&self) -> Vec<String> {
        if !self.cfg.meetings {
            return Vec::new();
        }
        if let Some(e) = &self.cal_error {
            return vec![format!("Erro: {e}")];
        }
        let now = unix_now() as i64;
        let off = local_offset();
        let today = (now + off).div_euclid(86_400);
        let lines: Vec<String> = self
            .agenda
            .upcoming(now, 6)
            .map(|m| {
                let day = (m.start + off).div_euclid(86_400);
                let when = match day - today {
                    0 => String::new(),
                    1 => "amanhã ".into(),
                    _ => "depois ".into(),
                };
                format!("{when}{}  {}", crate::agenda::clock(m.start, off), m.title)
            })
            .collect();
        if lines.is_empty() {
            vec![if self.cal_busy && self.agenda.list.is_empty() { "lendo o Teams…".into() } else { "Nenhuma reunião nos próximos dias".into() }]
        } else {
            lines
        }
    }

    /// Ícone da bandeja com a cor e o bichinho de agora.
    fn refresh_icon(&mut self) {
        let icon = make_icon(self.cfg.body(), self.cfg.kind);
        if !icon.is_null() {
            let old = std::mem::replace(&mut self.icon, icon);
            add_tray(self.tray, self.icon, true);
            if let Some(p) = &self.panel {
                p.set_icon(icon);
            }
            unsafe { DestroyIcon(old) };
        }
    }

    /// Cor, tamanho e bichinho novos vão junto no próximo arremesso.
    fn sync_look(&mut self) {
        let look = self.cfg.look();
        if let Some(lan) = self.lan.as_mut() {
            lan.look = look;
        }
    }

    fn set_name(&mut self, name: &str) {
        let name = net::clean(name, 24);
        if name.is_empty() {
            return;
        }
        if let Some(lan) = self.lan.as_mut() {
            lan.set_name(&name);
        }
        self.cfg.name = name;
        self.cfg.save();
    }

    fn add_ip(&mut self, ip: IpAddr) {
        if let Some(lan) = self.lan.as_mut() {
            lan.add_manual(ip);
        }
        let text = ip.to_string();
        if !self.cfg.manual.contains(&text) {
            self.cfg.manual.push(text);
            self.cfg.save();
        }
    }

    fn command(&mut self, id: usize) -> bool {
        let now = self.now();
        match id {
            cmd::COOKIE => self.give_cookie(),
            cmd::HOOP => self.toggle_hoop(),
            cmd::PAUSE => {
                self.cfg.paused = !self.cfg.paused;
                self.cfg.save();
                if !self.cfg.paused {
                    self.home.sim.say("voltei!", now);
                    self.set_timer(33);
                }
            }
            cmd::STILL => {
                self.cfg.reduced = !self.cfg.reduced;
                self.home.sim.reduced_motion = self.cfg.reduced;
                self.cfg.save();
            }
            cmd::SILENT => {
                self.cfg.silent = !self.cfg.silent;
                let silent = self.cfg.silent;
                for b in self.bodies_mut() {
                    b.sim.silent = silent;
                    if silent {
                        b.sim.hush();
                    }
                }
                self.cfg.save();
            }
            cmd::SAUDE => {
                self.cfg.saude = !self.cfg.saude;
                self.cfg.save();
                self.home.sim.say(if self.cfg.saude { "vou te lembrar de beber água e alongar!" } else { "beleza, sem lembrete de água" }, now);
            }
            cmd::PONTO => {
                self.cfg.ponto = !self.cfg.ponto;
                self.cfg.save();
                if !self.cfg.ponto {
                    self.ponto.ack();
                }
                self.home.sim.say(if self.cfg.ponto { "deixa comigo: te aviso do ponto e do card!" } else { "beleza, sem lembrete do ponto" }, now);
            }
            cmd::WHIP => {
                self.cfg.whip = !self.cfg.whip;
                let whip = self.cfg.whip;
                for b in self.bodies_mut() {
                    b.sim.whip_mode = whip;
                }
                self.cfg.save();
                if whip {
                    self.home.sim.say("ih… o chicote não!", now);
                }
            }
            cmd::MONITORS => {
                self.cfg.monitors = !self.cfg.monitors;
                let on = self.cfg.monitors;
                for b in self.bodies_mut() {
                    b.sim.multi_monitor = on;
                }
                self.cfg.save();
            }
            cmd::REACT => {
                self.cfg.react = !self.cfg.react;
                self.home.sim.react_to_agents = self.cfg.react;
                self.cfg.save();
            }
            n if (cmd::SIZE + 2..=cmd::SIZE + 8).contains(&n) => {
                self.cfg.size = (n - cmd::SIZE) as u8;
                self.cfg.save();
                self.sync_look();
                self.last_slow = 0;
            }
            cmd::CONNECT | cmd::DISCONNECT if !self.setup_running => {
                self.setup_running = true;
                let connect = id == cmd::CONNECT;
                self.home.sim.say(if connect { "conectando os agentes…" } else { "desconectando…" }, now);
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
            n if (cmd::COLOR..cmd::COLOR + sprite::COLORS.len()).contains(&n) => {
                self.cfg.color = (n - cmd::COLOR) as u8;
                self.cfg.save();
                self.home.sim.body = self.cfg.body();
                self.sync_look();
                self.refresh_icon();
            }
            n if (cmd::KIND..cmd::KIND + sprite::KINDS.len()).contains(&n) => {
                let kind = sprite::KINDS[n - cmd::KIND].1;
                if kind != self.cfg.kind {
                    self.cfg.kind = kind;
                    self.cfg.save();
                    self.home.sim.kind = kind;
                    self.sync_look();
                    self.refresh_icon();
                    self.home.sim.say(if kind == sprite::Kind::Cat { "miau!" } else { "voltei a ser eu!" }, now);
                }
            }
            cmd::BATTLE_MODE => {
                self.cfg.battle = !self.cfg.battle;
                self.cfg.save();
                if self.cfg.battle {
                    self.home.sim.say("bora pro pau!", now);
                }
            }
            cmd::AUTO_VISIT => {
                self.cfg.auto_visit = !self.cfg.auto_visit;
                self.next_auto = 0;
                self.cfg.save();
            }
            cmd::RECALL => {
                if let (Some(away), Some(lan)) = (self.away.as_mut(), &self.lan) {
                    lan.recall(away.to);
                    away.recalled_at.get_or_insert(now);
                }
            }
            cmd::WAR_EASY => self.start_war(war::Level::Easy),
            cmd::WAR_NORMAL => self.start_war(war::Level::Normal),
            cmd::WAR_HARD => self.start_war(war::Level::Hard),
            cmd::WAR_QUIT => self.quit_war(Some("saí da guerra"), now),
            cmd::PRACTICE => self.practice(1),
            cmd::PRACTICE3 => self.practice(3),
            cmd::PRACTICE5 => self.practice(5),
            n if (cmd::SKIN..=cmd::SKIN + sprite::SKINS.len()).contains(&n) => {
                let skin = if n == cmd::SKIN { sprite::Skin::None } else { sprite::SKINS[n - cmd::SKIN - 1] };
                self.set_skin(skin);
            }
            cmd::DUEL_QUIT => self.quit_duel(false, now),
            cmd::UPDATE_CHECK => self.start_update_check(true),
            cmd::UPDATE_INSTALL => self.start_install(),
            cmd::AUTOSTART => system::set_autostart(!system::autostart_enabled()),
            cmd::QUIT => return true,
            _ => {}
        }
        false
    }

    /// Foto das configurações para o painel.
    fn panel_state(&self) -> panel::State {
        let people = self
            .people()
            .into_iter()
            .map(|p| {
                let mut detail = p.ip.map(|ip| ip.to_string()).unwrap_or_default();
                let mut add = |s: &str| {
                    if !detail.is_empty() {
                        detail.push_str(" · ");
                    }
                    detail.push_str(s);
                };
                if !p.link.is_empty() {
                    add(&p.link);
                }
                if p.id.is_none() {
                    add("offline");
                } else if p.by_ip {
                    add("por IP");
                }
                if p.id.is_some() && self.away.as_ref().is_some_and(|a| Some(a.to) == p.id) {
                    add("seu Clawd está lá");
                }
                if p.guest_here {
                    add("o Clawd dele(a) está aqui");
                }
                panel::Peer { name: p.name, detail, id: p.id }
            })
            .collect();
        panel::State {
            version: update::VERSION.to_string(),
            status: self.status_line(),
            paused: self.cfg.paused,
            still: self.cfg.reduced,
            monitors: self.cfg.monitors,
            silent: self.cfg.silent,
            whip: self.cfg.whip,
            react: self.cfg.react,
            ponto: self.cfg.ponto,
            saude: self.cfg.saude,
            meetings: self.cfg.meetings,
            cal_lines: if self.cfg.meetings { self.calendar_lines() } else { Vec::new() },
            size: self.cfg.size,
            color: self.cfg.color as usize,
            kind: self.cfg.kind,
            skin: self.cfg.skin,
            record: self.cfg.record,
            online: self.lan.is_some(),
            online_line: self.online_line(),
            name: self.cfg.name.clone(),
            auto_visit: self.cfg.auto_visit,
            battle: self.cfg.battle,
            people,
            my_ip: self.my_ip.clone(),
            net_error: self.net_error.clone(),
            net_test: self.net_test.clone(),
            can_duel: self.duel_busy().is_none() && self.duel_out.is_none() && self.war_out.is_none(),
            dueling: self.duel.is_some(),
            warring: self.war.is_some(),
            war_map: self.cfg.war_map,
            war_size: self.cfg.war_size,
            agents_busy: self.setup_running,
            autostart: self.panel.as_ref().is_some_and(|p| p.autostart),
            update_busy: self.update_busy,
            newer: self.newer.as_ref().map(|r| r.tag.clone()),
            juggle_best: self.cfg.record.juggle_best,
            seasons: self.cfg.seasons,
            season_now: if self.cfg.seasons { crate::season::of(local_now().day).name() } else { "" },
            personality: self.home.sim.life.personality.name(),
            needs: (self.home.sim.life.needs.food, self.home.sim.life.needs.rest, self.home.sim.life.needs.joy),
            cookies: self.home.sim.life.cookies,
            hoop: self.toys.iter().any(|t| t.toy.kind == crate::toys::Kind::Hoop),
            hoop_best: self.cfg.hoop_best,
            baskets: self.cfg.baskets,
            collection: self.cfg.collection,
            duo_best: self.cfg.duo_best,
            castle: self.cfg.castle,
            castle_level: self.cfg.castle_level,
            troll: self.cfg.troll,
            sounds: self.cfg.sounds,
            team: self.team_rows(),
            watching: self.watch.is_some(),
            tourney: self.tourney.as_ref().map(|t| t.summary()).unwrap_or_default(),
            tourney_on: self.tourney.as_ref().is_some_and(|t| !t.over()),
            achieved: self.cfg.achieved.clone(),
            focus: self.focus.map(|(work, until)| (work, until.saturating_sub(self.now()).div_ceil(1000))),
            agent_line: self.agent_line(),
            best_friend: self.memory.best_friend().map(|f| f.name.clone()).unwrap_or_default(),
        }
    }

    /* ---------- Vida e brinquedos ---------- */

    /// A cada segundo: a hora para todos os Clawds, a frase do dia da semana e, de minuto em
    /// minuto, salva a fome, o sono e a alegria.
    fn life_tick(&mut self, now: u64) {
        let l = local_now();
        let clock = crate::life::Clock { weekday: l.weekday, minute: l.minute };
        for b in self.bodies_mut() {
            b.sim.life.clock = clock;
        }
        // a frase do dia da semana, quando você está no PC de manhã (e não é dia de festa)
        if self.desk.idle_ms() < 60_000 && l.minute >= 7 * 60 && crate::season::greeting(l.day).is_none() {
            if let Some(line) = self.home.sim.life.weekday_line(l.day) {
                self.home.sim.chat(line, now);
            }
        }
        // colegas online: quem sumiu há dias e voltou ganha festa; quem sumiu dá saudade
        let names: Vec<String> = self.lan.as_ref().map(|l| l.peers().iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
        let stamp = unix_now();
        for name in &names {
            if let Some(line) = self.memory.seen(name, stamp) {
                self.home.sim.say(&line, now);
            }
        }
        if self.lan.is_some() && self.desk.idle_ms() < 60_000 {
            let online: Vec<&str> = names.iter().map(String::as_str).collect();
            if let Some(line) = self.memory.miss(&online, stamp) {
                self.home.sim.chat(&line, now);
            }
        }
        if now.saturating_sub(self.life_saved) >= 60_000 {
            self.life_saved = now;
            self.cfg.memory = self.memory.to_json();
            self.cfg.life = self.home.sim.life.save();
            self.cfg.life_at = unix_now();
            self.cfg.save();
        }
    }

    fn new_toy(&mut self, kind: crate::toys::Kind, x: f32, y: f32, now: u64) -> Option<&mut ToyWin> {
        let hwnd = clawd_window();
        if hwnd.is_null() {
            return None;
        }
        let toy = crate::toys::Toy::new(kind, x, y, self.home.sim.scale, now);
        self.toys.push(ToyWin::new(hwnd, toy));
        self.set_timer(16);
        self.toys.last_mut()
    }

    /// Um biscoito cai do alto, do lado dele.
    fn give_cookie(&mut self) {
        let now = self.now();
        if self.toys.iter().filter(|t| t.toy.kind == crate::toys::Kind::Cookie).count() >= 3 {
            self.home.sim.say("calma, ainda tem biscoito aí! 🍪", now);
            return;
        }
        let (w, h) = self.home.sim.size();
        let work = self.desk.work_area(self.home.sim.center(), self.home.sim.feet - h / 2.0);
        let side = if self.home.sim.center() > work.left + work.width() / 2.0 { -1.0 } else { 1.0 };
        let x = (self.home.sim.center() + side * w * 1.6).clamp(work.left + 8.0, work.right - 40.0);
        let y = work.top + 30.0;
        self.new_toy(crate::toys::Kind::Cookie, x, y, now);
        self.home.sim.chat("é pra mim?! 🍪", now);
    }

    /// Põe a cesta do lado direito da tela dele (ou tira, se já está lá).
    fn toggle_hoop(&mut self) {
        let now = self.now();
        if let Some(i) = self.toys.iter().position(|t| t.toy.kind == crate::toys::Kind::Hoop) {
            self.toys.remove(i);
            return;
        }
        let (_, h) = self.home.sim.size();
        let work = self.desk.work_area(self.home.sim.center(), self.home.sim.feet - h / 2.0);
        let (tw, th) = crate::toys::Kind::Hoop.size();
        let s = self.home.sim.scale;
        let x = work.right - tw * s - 60.0;
        let y = work.top + work.height() * 0.4 + th * s;
        let best = self.cfg.hoop_best;
        if let Some(t) = self.new_toy(crate::toys::Kind::Hoop, x, y, now) {
            t.toy.best = best;
        }
        self.home.sim.chat("me arremessa na cesta! 🏀", now);
    }

    /* ---------- Modo troll, castelinho e passarinho ---------- */

    /// Faz a travessura que ele pediu, conferindo as regras de novo: nunca a janela da frente,
    /// nunca as nossas, nunca fecha nada; clicar nele desfaz.
    fn do_troll(&mut self, t: sim::Troll) {
        if !self.cfg.troll || self.fullscreen || self.home.sim.senses.meeting {
            return;
        }
        unsafe {
            let fg = GetForegroundWindow();
            match t {
                sim::Troll::Minimize(id) | sim::Troll::Push(id, _) => {
                    let hwnd = id as usize as HWND;
                    if hwnd == fg || self.is_ours(hwnd) || IsWindow(hwnd) == 0 || IsIconic(hwnd) != 0 {
                        return;
                    }
                    if let sim::Troll::Push(_, dx) = t {
                        let mut r: RECT = zeroed();
                        if IsZoomed(hwnd) != 0 || GetWindowRect(hwnd, &mut r) == 0 {
                            return;
                        }
                        SetWindowPos(hwnd, null_mut(), r.left + dx.round() as i32, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                        if !self.trolled.iter().any(|(h, _)| *h == hwnd) {
                            self.trolled.push((hwnd, Some(r)));
                        }
                    } else {
                        ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
                        self.trolled.push((hwnd, None));
                    }
                }
                sim::Troll::Nudge(dx, dy) => {
                    // nunca com botão apertado (arrastando, selecionando texto)
                    let busy = [0x01, 0x02, 0x04].iter().any(|&vk| GetAsyncKeyState(vk) as u16 & 0x8000 != 0);
                    let mut p = POINT { x: 0, y: 0 };
                    if !busy && GetCursorPos(&mut p) != 0 {
                        SetCursorPos(p.x + dx.round() as i32, p.y + dy.round() as i32);
                    }
                }
            }
        }
    }

    /// Desfaz as travessuras: janelas minimizadas voltam, empurradas voltam para o lugar.
    fn undo_troll(&mut self, say: bool) {
        if self.trolled.is_empty() {
            return;
        }
        for (hwnd, orig) in std::mem::take(&mut self.trolled) {
            unsafe {
                if IsWindow(hwnd) == 0 {
                    continue;
                }
                match orig {
                    None => {
                        if IsIconic(hwnd) != 0 {
                            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                    }
                    Some(r) => {
                        SetWindowPos(hwnd, null_mut(), r.left, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                    }
                }
            }
        }
        if say {
            let now = self.now();
            self.home.sim.untroll(now);
        }
    }

    /// Castelinho: aparece no canto da tela dele e, ao longo do dia, ganha blocos. Recomeça
    /// todo dia.
    fn castle_tick(&mut self, now: u64) {
        let is_castle = |t: &ToyWin| t.toy.kind == crate::toys::Kind::Castle;
        if !self.cfg.castle {
            self.toys.retain(|t| !is_castle(t));
            return;
        }
        let day = local_now().day;
        if self.cfg.castle_day != day {
            self.cfg.castle_day = day;
            self.cfg.castle_level = 0;
            self.cfg.save();
            for t in self.toys.iter_mut().filter(|t| is_castle(t)) {
                t.toy.level = 0;
            }
        }
        if !self.toys.iter().any(is_castle) {
            let (_, h) = self.home.sim.size();
            let work = self.desk.work_area(self.home.sim.center(), self.home.sim.feet - h / 2.0);
            let level = self.cfg.castle_level;
            if let Some(t) = self.new_toy(crate::toys::Kind::Castle, work.left + 24.0, work.bottom, now) {
                t.toy.level = level;
            }
        }
        let Some(t) = self.toys.iter_mut().find(|t| is_castle(t)) else { return };
        let (cw, _) = t.toy.size();
        let (left, right) = (t.toy.x, t.toy.x + cw);
        let level = t.toy.level;
        // ele está pondo o bloco: conta um (uma vez por visita)
        let sim = &self.home.sim;
        let near = (sim.center() - (left + right) / 2.0).abs() < cw * 0.5 + sim.size().0;
        if sim.action() == Action::Build && near && now >= self.castle_built + 2 * behavior::BUILD_MS {
            self.castle_built = now;
            let level = t.toy.add_block();
            self.cfg.castle_level = level;
            self.cfg.save();
            if level >= crate::toys::CASTLE_BLOCKS {
                self.cfg.counts[count::CASTLES] += 1;
                self.home.sim.say("castelo pronto! 🏰", now);
            }
            self.redraw_panel(false);
            return;
        }
        let busy = self.playing.is_some() || self.tower.is_some() || self.fight.is_some() || self.duel.is_some();
        if now < self.castle_at || level >= crate::toys::CASTLE_BLOCKS || busy || self.home.sim.senses.meeting || self.desk.idle_ms() > 60_000 {
            return;
        }
        if self.home.sim.build(&self.desk, left, right, now) {
            self.castle_at = now + 12 * 60_000 + (self.rng.next() * 13.0 * 60_000.0) as u64;
        } else {
            self.castle_at = now + 30_000;
        }
    }

    /// De vez em quando (30 a 60 min) um passarinho vem pousar na cabeça dele.
    fn bird_tick(&mut self, now: u64) {
        if now < self.bird_at || self.toys.iter().any(|t| t.toy.kind == crate::toys::Kind::Bird) {
            return;
        }
        self.bird_at = now + 30 * 60_000 + (self.rng.next() * 30.0 * 60_000.0) as u64;
        if self.home.sim.is_away() || self.home.sim.senses.meeting || self.desk.idle_ms() > 5 * 60_000 {
            return;
        }
        let (_, h) = self.home.sim.size();
        let work = self.desk.work_area(self.home.sim.center(), self.home.sim.feet - h / 2.0);
        let x = if self.rng.chance(0.5) { work.left } else { work.right - 30.0 };
        self.new_toy(crate::toys::Kind::Bird, x, work.top + 80.0, now);
    }

    /// De vez em quando (25 a 45 min) cai uma coisinha pela tela, às vezes em cima de uma janela.
    fn drop_item(&mut self, now: u64) {
        if self.item_at == 0 {
            self.item_at = now + 10 * 60_000 + (self.rng.next() * 20.0 * 60_000.0) as u64;
            return;
        }
        if now < self.item_at {
            return;
        }
        self.item_at = now + 25 * 60_000 + (self.rng.next() * 20.0 * 60_000.0) as u64;
        let busy = self.duel.is_some() || self.fight.is_some() || self.home.sim.is_away() || self.home.sim.senses.meeting;
        let has_item = self.toys.iter().any(|t| matches!(t.toy.kind, crate::toys::Kind::Item(_)));
        if busy || has_item || self.desk.idle_ms() > 5 * 60_000 {
            return;
        }
        let (_, h) = self.home.sim.size();
        let work = self.desk.work_area(self.home.sim.center(), self.home.sim.feet - h / 2.0);
        let x = work.left + 40.0 + self.rng.next() * (work.width() - 120.0).max(1.0);
        let kind = crate::toys::Kind::Item(crate::toys::pick_item(self.rng.next()));
        self.new_toy(kind, x, work.top + 20.0, now);
    }

    /// Física dos brinquedos e o que ele faz com eles.
    fn run_toys(&mut self, now: u64) {
        if self.toys.is_empty() {
            return;
        }
        let mut save = false;
        for t in self.toys.iter_mut() {
            t.toy.scale = self.home.sim.scale;
            t.toy.step(&self.desk, now);
            if self.duel.is_some() || self.fight.is_some() {
                continue;
            }
            if t.toy.kind == crate::toys::Kind::Bird {
                match t.toy.bird_step(&self.home.sim, &self.desk, now) {
                    Some(crate::toys::Event::Landed) => self.home.sim.chat("um passarinho! 🐦", now),
                    Some(crate::toys::Event::Chirp) => self.home.sim.chat("piu piu 🐦", now),
                    Some(crate::toys::Event::Flew) => self.home.sim.chat("tchau, passarinho! 👋", now),
                    _ => {}
                }
                continue;
            }
            if let Some(crate::toys::Event::Crumbled) = t.toy.crash(&self.home.sim) {
                self.home.sim.say(if self.cfg.castle_level >= crate::toys::CASTLE_BLOCKS { "meu castelo!!! 😭" } else { "derrubou tudo! 😭" }, now);
                self.cfg.castle_level = 0;
                save = true;
            }
            if let Some(crate::toys::Event::Basket { streak, record }) = t.toy.check_basket(&self.home.sim) {
                self.cfg.baskets += 1;
                self.sfx = Some(if streak > self.cfg.hoop_best && streak > 1 { crate::sound::Sound::Record } else { crate::sound::Sound::Basket });
                self.home.sim.life.play(now);
                let line = if record && streak > self.cfg.hoop_best && streak > 1 {
                    format!("recorde: {streak} cestas seguidas! 🏆")
                } else {
                    match streak {
                        1 => "cesta! 🏀".to_string(),
                        2 => "duas seguidas! 🏀🏀".to_string(),
                        3 => "três seguidas! tá pegando fogo! 🔥".to_string(),
                        n => format!("{n} seguidas! 🔥"),
                    }
                };
                if streak > self.cfg.hoop_best {
                    self.cfg.hoop_best = streak;
                }
                self.home.sim.say(&line, now);
                save = true;
            }
            match t.toy.feed(&mut self.home.sim, &self.desk, now) {
                Some(crate::toys::Event::Found(i)) => {
                    let i = (i as usize).min(crate::toys::ITEMS.len() - 1);
                    let (name, emoji, _) = crate::toys::ITEMS[i];
                    let first = self.cfg.collection[i] == 0;
                    self.cfg.collection[i] += 1;
                    let a = if name.split(' ').next().is_some_and(|w| w.ends_with('a')) { "uma" } else { "um" };
                    let line = if first { format!("achei {a} {name}! {emoji} é nova na coleção!") } else { format!("achei {a} {name}! {emoji} guardei na coleção") };
                    self.home.sim.say(&line, now);
                    save = true;
                }
                Some(crate::toys::Event::Knocked) => self.home.sim.chat("ops… caiu 😼", now),
                _ => {}
            }
        }
        if save {
            self.cfg.save();
            self.redraw_panel(false);
        }
        self.toys.retain(|t| !t.toy.gone);
    }

    /// Enfeite da época do ano em todos os Clawds daqui; uma vez por dia, a frase da data.
    fn seasons(&mut self, now: u64, greet: bool) {
        let day = local_now().day;
        let season = if self.cfg.seasons { crate::season::of(day) } else { crate::season::Season::None };
        // todo segundo: visitante que acabou de chegar também entra no clima
        for b in self.bodies_mut() {
            b.sim.season = season;
        }
        if day == self.season_day {
            return;
        }
        self.season_day = day;
        if greet && self.cfg.seasons {
            if let Some(line) = crate::season::greeting(day) {
                self.home.sim.chat(line, now);
            }
        }
        self.redraw_panel(false);
    }

    /// Abre o painel (ou traz para a frente, se já estiver aberto).
    fn open_panel(&mut self) {
        if self.panel.is_none() {
            let Some(p) = PanelWin::new(CLASS, self.panel_tab, self.icon) else { return };
            PANEL_HWND.store(p.hwnd as isize, Ordering::Relaxed);
            self.panel = Some(p);
            self.redraw_panel(true);
        }
        if let Some(p) = &self.panel {
            p.show();
        }
    }

    fn close_panel(&mut self) {
        if let Some(p) = self.panel.take() {
            self.panel_tab = p.ui.tab;
            PANEL_HWND.store(0, Ordering::Relaxed);
        }
    }

    /// Redesenha o painel se algo mudou (`force`: sempre).
    fn redraw_panel(&mut self, force: bool) {
        if self.panel.is_none() {
            return;
        }
        let st = self.panel_state();
        if let Some(p) = self.panel.as_mut() {
            p.draw(&st, force);
        }
    }

    /// Liga ou desliga o modo online. Devolve o erro para mostrar, se não der.
    fn toggle_online(&mut self) -> Option<String> {
        self.cfg.online = !self.cfg.online;
        let err = if self.cfg.online {
            let err = self.go_online();
            if err.is_none() {
                let now = self.now();
                self.home.sim.say("procurando colegas…", now);
            }
            err
        } else {
            self.go_offline();
            None
        };
        self.cfg.save();
        err
    }
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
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

/// Cor e bichinho de um colega (versões antigas: cor sorteada, Clawd).
fn foe_look(from: u64, look: Option<net::Look>) -> net::Look {
    look.unwrap_or(net::Look {
        color: sprite::PALETTE[(from % sprite::PALETTE.len() as u64) as usize],
        size: 3,
        kind: sprite::Kind::Clawd,
        skin: sprite::Skin::None,
        wins: 0,
    })
}

/// Ícone da bandeja: o próprio Clawd (ou o gatinho), desenhado na hora.
fn make_icon(body: u32, kind: sprite::Kind) -> HICON {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let mut canvas = Canvas::new(size as usize, size as usize);
    let s = size as f32 / 16.0;
    // o rosto: do Clawd, a faixa y 6..16 do sprite; do gatinho, a cabeça com as orelhas (y 0..10)
    let top = if kind == sprite::Kind::Cat { 0.0 } else { 6.0 };
    {
        let mut p = Painter::new(&mut canvas, -2.0 * s, (size as f32 - 10.0 * s) / 2.0 - top * s, s, false);
        p.body = body;
        p.kind = kind;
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

/// Menu rápido (clique direito no ícone ou no Clawd): só o que se usa toda hora. O resto fica
/// no painel.
fn show_menu() {
    struct State {
        tray: HWND,
        status: String,
        paused: bool,
        newer: Option<String>,
        update_busy: bool,
        online: bool,
        away: bool,
        fighting: bool,
        dueling: bool,
        warring: bool,
        duel_blocked: bool,
        people: Vec<Person>,
    }
    let Some(st) = with_app(|a| State {
        tray: a.tray,
        status: a.status_line(),
        paused: a.cfg.paused,
        newer: a.newer.as_ref().map(|r| r.tag.clone()),
        update_busy: a.update_busy,
        online: a.lan.is_some(),
        away: a.away.is_some(),
        fighting: a.fight.is_some(),
        dueling: a.duel.is_some(),
        warring: a.war.is_some(),
        duel_blocked: a.duel_busy().is_some() || a.duel_out.is_some() || a.war_out.is_some(),
        people: a.people(),
    }) else {
        return;
    };
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        let item = |m: HMENU, flags: u32, id: usize, text: &str| {
            let t = wide(text);
            AppendMenuW(m, flags, id, t.as_ptr());
        };
        let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        item(menu, MF_STRING | MF_GRAYED, 0, &st.status);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        item(menu, MF_STRING, cmd::PANEL, "Abrir o Clawd…");
        SetMenuDefaultItem(menu, cmd::PANEL as u32, 0);
        item(menu, MF_STRING | check(st.paused), cmd::PAUSE, "Pausar");
        item(menu, MF_STRING, cmd::COOKIE, "Dar biscoito 🍪");
        if st.dueling {
            item(menu, MF_STRING, cmd::DUEL_QUIT, "Sair do duelo (Esc)");
        } else {
            let practice = CreatePopupMenu();
            item(practice, MF_STRING, cmd::PRACTICE, "Luta única");
            item(practice, MF_STRING, cmd::PRACTICE3, "Melhor de 3");
            item(practice, MF_STRING, cmd::PRACTICE5, "Melhor de 5");
            let blocked = if st.duel_blocked { MF_GRAYED } else { 0 };
            item(menu, MF_POPUP | blocked, practice as usize, "Treinar luta");
        }
        if st.warring {
            item(menu, MF_STRING, cmd::WAR_QUIT, "Sair da guerra (Esc)");
        } else {
            let levels = CreatePopupMenu();
            item(levels, MF_STRING, cmd::WAR_EASY, "Fácil");
            item(levels, MF_STRING, cmd::WAR_NORMAL, "Normal");
            item(levels, MF_STRING, cmd::WAR_HARD, "Difícil");
            let blocked = if st.duel_blocked { MF_GRAYED } else { 0 };
            item(menu, MF_POPUP | blocked, levels as usize, "Guerra de Clawds 💣");
        }
        if st.online {
            let colleagues = CreatePopupMenu();
            if st.people.is_empty() {
                item(colleagues, MF_STRING | MF_GRAYED, 0, "Ninguém online ainda");
            }
            for (i, person) in st.people.iter().enumerate() {
                let base = cmd::PEER + cmd::SLOTS * i;
                let sub = CreatePopupMenu();
                if person.id.is_some() {
                    item(sub, MF_STRING, base + cmd::NOTE, "Mandar mensagem…");
                    let busy = if st.away || st.fighting { MF_GRAYED } else { 0 };
                    item(sub, MF_STRING | busy, base + cmd::VISIT, "Mandar meu Clawd visitar");
                    item(sub, MF_STRING | busy, base + cmd::CHALLENGE, "Desafiar para batalha");
                    let duel_busy = if st.duel_blocked { MF_GRAYED } else { 0 };
                    let duel = CreatePopupMenu();
                    item(duel, MF_STRING, base + cmd::DUEL, "Luta única");
                    item(duel, MF_STRING, base + cmd::DUEL3, "Melhor de 3");
                    item(duel, MF_STRING, base + cmd::DUEL5, "Melhor de 5");
                    item(sub, MF_POPUP | duel_busy, duel as usize, "Chamar para um duelo");
                    item(sub, MF_STRING | duel_busy, base + cmd::WAR, "Chamar para a Guerra de Clawds 💣");
                    if person.guest_here {
                        item(sub, MF_STRING | busy, base + cmd::FIGHT, &format!("Batalhar com o Clawd de {} agora", person.name));
                        item(sub, MF_STRING, base + cmd::SEND_BACK, &format!("Devolver o Clawd de {}", person.name));
                    }
                }
                if person.by_ip {
                    item(sub, MF_STRING, base + cmd::FORGET, "Remover este IP");
                }
                item(colleagues, MF_POPUP, sub as usize, &person.label);
            }
            AppendMenuW(colleagues, MF_SEPARATOR, 0, null());
            item(colleagues, MF_STRING, cmd::ADD_IP, "Conectar por IP…");
            item(colleagues, MF_STRING, cmd::NET_TEST, "Testar conexão…");
            item(menu, MF_POPUP, colleagues as usize, "Colegas");
            if st.away {
                item(menu, MF_STRING, cmd::RECALL, "Chamar meu Clawd de volta");
            }
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        if let Some(tag) = &st.newer {
            let updating = if st.update_busy { MF_GRAYED } else { 0 };
            item(menu, MF_STRING | updating, cmd::UPDATE_INSTALL, &format!("Atualizar para a versão {tag}"));
        }
        item(menu, MF_STRING, cmd::QUIT, "Sair");

        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(st.tray);
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, st.tray, null());
        PostMessageW(st.tray, WM_NULL, 0, 0);
        DestroyMenu(menu);
        id as usize
    };
    match chosen {
        0 => {}
        cmd::PANEL => {
            with_app(|a| a.open_panel());
        }
        cmd::ADD_IP => ask_ip(),
        cmd::NET_TEST => show_net_test(),
        n if n >= cmd::PEER && (n - cmd::PEER) / cmd::SLOTS < st.people.len() => {
            let person = &st.people[(n - cmd::PEER) / cmd::SLOTS];
            match ((n - cmd::PEER) % cmd::SLOTS, person.id, person.ip) {
                (cmd::NOTE, Some(id), _) => {
                    let title = format!("Mensagem para {}", person.name);
                    let label = format!("Seu Clawd leva o recado (até {} letras):", net::MAX_NOTE);
                    if let Some(text) = prompt::ask(&title, &label, "") {
                        with_app(|a| a.send_message(id, &text));
                    }
                }
                (cmd::VISIT, Some(id), _) => {
                    with_app(|a| a.visit_now(id));
                }
                (cmd::SEND_BACK, Some(id), _) => {
                    with_app(|a| a.send_back_guest(id));
                }
                (cmd::CHALLENGE, Some(id), _) => {
                    with_app(|a| a.challenge(id));
                }
                (cmd::FIGHT, Some(id), _) => {
                    with_app(|a| a.fight_now(id));
                }
                (cmd::DUEL, Some(id), _) => {
                    with_app(|a| a.invite_duel(id, 1));
                }
                (cmd::DUEL3, Some(id), _) => {
                    with_app(|a| a.invite_duel(id, 3));
                }
                (cmd::DUEL5, Some(id), _) => {
                    with_app(|a| a.invite_duel(id, 5));
                }
                (cmd::WAR, Some(id), _) => {
                    with_app(|a| a.invite_war(id));
                }
                (cmd::FORGET, _, Some(ip)) => {
                    with_app(|a| a.forget_ip(ip));
                }
                _ => {}
            }
        }
        _ => run_command(chosen),
    }
}

/// Faz um comando do menu ou do painel; `Sair` fecha o app.
fn run_command(id: usize) {
    if with_app(|a| a.command(id)) == Some(true) {
        unsafe { PostQuitMessage(0) };
    }
}

fn ask_name() {
    let Some(name) = with_app(|a| a.cfg.name.clone()) else { return };
    if let Some(name) = prompt::ask("Clawd — modo online", "Seu nome (os colegas veem em cima do seu Clawd):", &name) {
        with_app(|a| a.set_name(&name));
    }
}

fn ask_ip() {
    if let Some(text) = prompt::ask("Clawd — conectar por IP", "IP do PC do colega (ex.: 192.168.0.20):", "") {
        if text.is_empty() {
        } else if let Some(ip) = netcheck::parse_ip(&text) {
            with_app(|a| a.add_ip(ip));
            // já conta se deu certo, e se não deu, por quê
            show_net_test();
        } else {
            message("Esse IP não parece certo. Use algo como 192.168.0.20 (no PC do colega: ipconfig).");
        }
    }
}

/// Abre a aba Online e testa a conexão.
fn show_net_test() {
    with_app(|a| {
        a.panel_tab = Tab::Online;
        a.open_panel();
        if let Some(p) = a.panel.as_mut() {
            p.ui.tab = Tab::Online;
            p.ui.hover = None;
        }
        a.start_net_test(false);
        a.redraw_panel(true);
    });
}

/// Botão "Duelo" do painel: pergunta quantos rounds num menu ali mesmo.
fn ask_rounds(owner: HWND) -> Option<u8> {
    unsafe {
        let menu = CreatePopupMenu();
        for (id, text) in [(1usize, "Luta única"), (3, "Melhor de 3"), (5, "Melhor de 5")] {
            let t = wide(text);
            AppendMenuW(menu, MF_STRING, id, t.as_ptr());
        }
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, owner, null());
        DestroyMenu(menu);
        (id > 0).then_some(id as u8)
    }
}

/// Faz o que foi clicado no painel (fora do app emprestado: algumas coisas abrem caixas).
fn panel_act(act: Act) {
    let owner = PANEL_HWND.load(Ordering::Relaxed) as HWND;
    match act {
        Act::Tab(tab) => {
            with_app(|a| {
                if let Some(p) = a.panel.as_mut() {
                    p.ui.tab = tab;
                    p.ui.hover = None;
                }
                a.panel_tab = tab;
            });
        }
        Act::Close => {
            with_app(|a| a.close_panel());
            return;
        }
        Act::Kind(i) => run_command(cmd::KIND + i),
        Act::Color(i) => run_command(cmd::COLOR + i),
        Act::Size(n) => run_command(cmd::SIZE + n as usize),
        Act::Skin(i) => run_command(cmd::SKIN + i),
        Act::Toggle(sw) => match sw {
            Switch::Online => {
                if let Some(Some(err)) = with_app(|a| a.toggle_online()) {
                    message(&err);
                }
            }
            Switch::Meetings => {
                with_app(|a| a.toggle_meetings());
            }
            Switch::Autostart => {
                let on = !system::autostart_enabled();
                system::set_autostart(on);
                with_app(|a| {
                    if let Some(p) = a.panel.as_mut() {
                        p.autostart = system::autostart_enabled();
                    }
                });
            }
            Switch::Paused => run_command(cmd::PAUSE),
            Switch::Still => run_command(cmd::STILL),
            Switch::Monitors => run_command(cmd::MONITORS),
            Switch::Silent => run_command(cmd::SILENT),
            Switch::Whip => run_command(cmd::WHIP),
            Switch::React => run_command(cmd::REACT),
            Switch::Ponto => run_command(cmd::PONTO),
            Switch::Saude => run_command(cmd::SAUDE),
            Switch::AutoVisit => run_command(cmd::AUTO_VISIT),
            Switch::Battle => run_command(cmd::BATTLE_MODE),
            Switch::Seasons => {
                with_app(|a| {
                    a.cfg.seasons = !a.cfg.seasons;
                    a.cfg.save();
                    a.season_day = 0;
                    a.seasons(a.now(), false);
                });
            }
            Switch::Castle => {
                with_app(|a| {
                    a.cfg.castle = !a.cfg.castle;
                    a.cfg.save();
                    a.castle_tick(a.now());
                });
            }
            Switch::Sounds => {
                with_app(|a| {
                    a.cfg.sounds = !a.cfg.sounds;
                    a.cfg.save();
                    if a.cfg.sounds {
                        a.play(crate::sound::Sound::Basket);
                    }
                });
            }
            Switch::Troll => {
                with_app(|a| {
                    a.cfg.troll = !a.cfg.troll;
                    a.cfg.save();
                    let now = a.now();
                    if a.cfg.troll {
                        a.home.sim.say("hehehe 😈", now);
                    } else {
                        a.undo_troll(false);
                    }
                });
            }
        },
        Act::Practice(n) => run_command(match n {
            3 => cmd::PRACTICE3,
            5 => cmd::PRACTICE5,
            _ => cmd::PRACTICE,
        }),
        Act::QuitDuel => run_command(cmd::DUEL_QUIT),
        Act::War(n) => run_command(cmd::WAR_EASY + n.min(2) as usize),
        Act::QuitWar => run_command(cmd::WAR_QUIT),
        Act::WarMap(n) => {
            with_app(|a| {
                a.cfg.war_map = n;
                a.cfg.save();
            });
        }
        Act::WarSize(n) => {
            with_app(|a| a.set_war_size(n));
        }
        Act::WarAsk(id) => {
            with_app(|a| a.invite_war(id));
        }
        Act::Cookie => run_command(cmd::COOKIE),
        Act::Hoop => run_command(cmd::HOOP),
        Act::Name => ask_name(),
        Act::AddIp => ask_ip(),
        Act::NetTest => {
            with_app(|a| a.start_net_test(false));
        }
        Act::NetBack => {
            with_app(|a| a.net_test = None);
        }
        Act::NetCopy => {
            if let Some(text) = with_app(|a| a.net_report.clone()) {
                let ok = lan_win::copy_text(&text);
                with_app(|a| {
                    let now = a.now();
                    a.home.sim.say(if ok { "copiei o relatório!" } else { "não consegui copiar…" }, now);
                });
            }
        }
        Act::NetFix => {
            let text = "Liberar o Clawd no firewall do Windows?\n\n\
                        Só o Clawd passa a receber mensagens, só na porta UDP 47474 e só da rede local. \
                        As regras de entrada que já existem para este clawd.exe são trocadas por essa.\n\n\
                        O Windows vai pedir permissão de administrador.";
            if ask_yes_no(text) {
                with_app(|a| a.start_net_test(true));
            }
        }
        Act::Visit(id) => {
            with_app(|a| a.visit_now(id));
        }
        Act::Duel(id) => {
            if let Some(rounds) = ask_rounds(owner) {
                with_app(|a| a.invite_duel(id, rounds));
            }
        }
        Act::Connect => run_command(cmd::CONNECT),
        Act::Disconnect => run_command(cmd::DISCONNECT),
        Act::Update => {
            let install = with_app(|a| a.newer.is_some()) == Some(true);
            run_command(if install { cmd::UPDATE_INSTALL } else { cmd::UPDATE_CHECK });
        }
        Act::Quit => run_command(cmd::QUIT),
        Act::Tourney(n) => {
            with_app(|a| a.start_tourney(n));
        }
        Act::Watch(0) => {
            with_app(|a| {
                let now = a.now();
                a.end_watch(Some("parei de assistir".into()), now);
            });
        }
        Act::Watch(host) => {
            with_app(|a| a.start_watch(host));
        }
        Act::Focus => {
            with_app(|a| a.toggle_focus());
        }
    }
    with_app(|a| a.redraw_panel(true));
}

/// Mensagens da janela do painel (o resto vai para o Windows). `None`: não é do painel.
unsafe fn panel_msg(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let panel = PANEL_HWND.load(Ordering::Relaxed) as HWND;
    if panel.is_null() || hwnd != panel {
        return None;
    }
    match msg {
        WM_TIMER if wp == panel_win::TIMER => {
            with_app(|a| a.redraw_panel(false));
            Some(0)
        }
        WM_MOUSEACTIVATE => Some(MA_ACTIVATE as LRESULT),
        WM_NCHITTEST => {
            let (x, y) = (loword(lp), hiword(lp));
            let grab = with_app(|a| a.panel.as_ref().is_some_and(|p| p.grab_at_screen(x, y))) == Some(true);
            Some(if grab { HTCAPTION as LRESULT } else { HTCLIENT as LRESULT })
        }
        WM_SETCURSOR => {
            if (lp as u32 & 0xffff) == HTCLIENT && with_app(|a| a.panel.as_ref().is_some_and(|p| p.over_button())) == Some(true) {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                return Some(1);
            }
            SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            Some(1)
        }
        WM_MOUSEMOVE => {
            let (x, y) = (loword(lp), hiword(lp));
            with_app(|a| {
                if a.panel.as_mut().is_some_and(|p| p.mouse_move(x, y)) {
                    a.redraw_panel(false);
                }
            });
            Some(0)
        }
        WM_MOUSELEAVE => {
            with_app(|a| {
                if let Some(p) = a.panel.as_mut() {
                    p.mouse_leave();
                }
                a.redraw_panel(false);
            });
            Some(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = (loword(lp), hiword(lp));
            with_app(|a| {
                if let Some(p) = a.panel.as_mut() {
                    p.mouse_down(x, y);
                }
            });
            Some(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = (loword(lp), hiword(lp));
            if let Some(Some(act)) = with_app(|a| a.panel.as_mut().and_then(|p| p.mouse_up(x, y))) {
                panel_act(act);
            }
            Some(0)
        }
        WM_KEYDOWN if wp as u32 == 0x1B => {
            with_app(|a| a.close_panel());
            Some(0)
        }
        WM_CLOSE => {
            with_app(|a| a.close_panel());
            Some(0)
        }
        WM_DPICHANGED => {
            let rc = &*(lp as *const RECT);
            let dpi = ((wp >> 16) & 0xffff) as u32;
            with_app(|a| {
                let st = a.panel_state();
                if let Some(p) = a.panel.as_mut() {
                    p.rescale(dpi, rc, &st);
                }
            });
            Some(0)
        }
        WM_RBUTTONUP | WM_SETFOCUS | WM_KILLFOCUS => Some(0),
        _ => Some(DefWindowProcW(hwnd, msg, wp, lp)),
    }
}

/// Chegou convite para duelo: pergunta se aceita.
fn duel_invite_dialog() {
    let Some((from, name, rounds)) = with_app(|a| a.duel_in.as_ref().map(|(id, _, _, r)| (*id, a.peer_name(*id), *r))).flatten() else {
        return;
    };
    let text = format!(
        "{name} chamou você para um duelo de Clawds ({})! 🎮\n\n\
         Cada um controla o seu Clawd pelo teclado, e a luta aparece na tela dos dois, num ringue em cima da barra de tarefas.\n\n\
         {}\n{}\n\nAceitar?",
        Rules::new(rounds).label(),
        ring::KEYS_HINT,
        ring::MOVES_HINT
    );
    let yes = ask_yes_no(&text);
    with_app(|a| a.answer_duel(from, yes));
}

fn war_invite_dialog() {
    let Some((from, name, map)) = with_app(|a| a.war_in.as_ref().map(|(id, _, _, o)| (*id, a.peer_name(*id), o.map))).flatten() else {
        return;
    };
    let text = format!(
        "{name} chamou você para a Guerra de Clawds! 💣\n\n\
         São 3 contra 3, por turnos, numa janelinha (H recolhe). Mapa: {}.\n\n{}\n\nAceitar?",
        map.name(),
        field::KEYS_HINT
    );
    let yes = ask_yes_no(&text);
    with_app(|a| a.answer_war(from, yes));
}

fn ask_yes_no(text: &str) -> bool {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Clawd").as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND | MB_TOPMOST) == IDYES }
}

/// Terminou de procurar ou de instalar uma atualização.
fn update_done() {
    let Some((msg, manual)) = with_app(|a| {
        a.update_busy = false;
        let msg = a.update.lock().unwrap_or_else(|e| e.into_inner()).take();
        msg.map(|m| (m, a.update_manual))
    })
    .flatten() else {
        return;
    };
    match msg {
        UpdateMsg::Checked(Ok(Some(release))) => {
            let tag = release.tag.clone();
            with_app(|a| {
                a.newer = Some(release);
                a.cfg.update_checked = unix_now();
                a.cfg.save();
                if !manual {
                    let now = a.now();
                    a.home.sim.say(&format!("tem versão nova ({tag})! menu → Atualizar"), now);
                }
            });
            if manual {
                let text = format!("Tem versão nova do Clawd: {tag} (você está na {}).\n\nAtualizar agora? Leva só uns segundos.", update::VERSION);
                if ask_yes_no(&text) {
                    with_app(|a| a.start_install());
                }
            }
        }
        UpdateMsg::Checked(Ok(None)) => {
            with_app(|a| {
                a.newer = None;
                a.cfg.update_checked = unix_now();
                a.cfg.save();
                if manual {
                    let now = a.now();
                    a.home.sim.say("já tô na versão mais nova!", now);
                }
            });
        }
        UpdateMsg::Checked(Err(err)) => {
            // sozinho: tenta de novo daqui a uma hora, sem incomodar
            with_app(|a| {
                a.cfg.update_checked = unix_now().saturating_sub(UPDATE_EVERY_S - 3600);
                a.cfg.save();
            });
            if manual {
                message(&format!("Não consegui procurar atualização: {err}"));
            }
        }
        UpdateMsg::Installed(Ok(())) => {
            if updater::relaunch() {
                unsafe { PostQuitMessage(0) };
            } else {
                message("Atualizei, mas não consegui abrir a versão nova. Abra o Clawd de novo.");
            }
        }
        UpdateMsg::Installed(Err(err)) => {
            message(&format!("Não consegui atualizar: {err}\n\nO Clawd continua na versão {}.", update::VERSION));
        }
    }
}

fn setup_done() {
    let report = with_app(|a| {
        a.setup_running = false;
        let report = a.setup.lock().unwrap_or_else(|e| e.into_inner()).take();
        let now = a.now();
        a.home.sim.say("pronto!", now);
        report
    })
    .flatten();
    if let Some(report) = report {
        message(&report);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(r) = panel_msg(hwnd, msg, wp, lp) {
        return r;
    }
    match msg {
        WM_TIMER => {
            with_app(|a| a.tick());
            return 0;
        }
        WM_MOUSEACTIVATE => {
            // o ringue do duelo pega o foco (é por ele que chegam as teclas); os Clawds, não
            if with_app(|a| a.duel.as_ref().is_some_and(|d| d.ring.hwnd == hwnd) || a.watch.as_ref().is_some_and(|w| w.ring.hwnd == hwnd) || a.war.as_ref().is_some_and(|w| w.win.hwnd == hwnd)) == Some(true) {
                return MA_ACTIVATE as LRESULT;
            }
            return MA_NOACTIVATE as LRESULT;
        }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            if with_app(|a| a.duel_key(hwnd, wp as u16, down)) == Some(true) {
                return 0;
            }
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            with_app(|a| a.duel_focus(hwnd, msg == WM_SETFOCUS));
            return 0;
        }
        WM_WAR_ASK => {
            war_invite_dialog();
            return 0;
        }
        WM_DUEL_ASK => {
            duel_invite_dialog();
            return 0;
        }
        WM_SETCURSOR => {
            if let Some(Some(cursor)) = with_app(|a| (a.cfg.whip && a.is_ours(hwnd)).then_some(a.whip_cursor)) {
                SetCursor(cursor);
                return 1;
            }
        }
        WM_LBUTTONDOWN => {
            with_app(|a| a.mouse_down(hwnd, loword(lp), hiword(lp)));
            return 0;
        }
        WM_LBUTTONUP => {
            with_app(|a| a.mouse_up(hwnd));
            if GetCapture() == hwnd {
                ReleaseCapture();
            }
            return 0;
        }
        WM_CAPTURECHANGED => {
            with_app(|a| {
                if let Some(w) = a.war.as_mut().filter(|w| w.win.hwnd == hwnd) {
                    w.drag = WarDrag::None;
                }
                let toy = a.toys.iter().any(|t| t.hwnd == hwnd && t.toy.dragging());
                if toy || a.body_mut(hwnd).is_some_and(|b| b.sim.dragging()) {
                    a.mouse_up(hwnd);
                }
            });
            return 0;
        }
        WM_RBUTTONDOWN | WM_MOUSEMOVE if with_app(|a| a.war.as_ref().is_some_and(|w| w.win.hwnd == hwnd)) == Some(true) => {
            let (x, y) = (loword(lp), hiword(lp));
            with_app(|a| if msg == WM_MOUSEMOVE { a.war_mouse_move(x, y) } else { a.war_mouse(x, y, true) });
            return 0;
        }
        WM_RBUTTONUP if with_app(|a| a.war.as_ref().is_some_and(|w| w.win.hwnd == hwnd)) == Some(true) => {
            with_app(|a| a.mouse_up(hwnd));
            ReleaseCapture();
            return 0;
        }
        WM_RBUTTONUP => {
            show_menu();
            return 0;
        }
        WM_DROPFILES => {
            // arrastou um arquivo até ele: só o nome, ele não abre nada
            let drop = wp as HDROP;
            let mut buf = [0u16; 520];
            let n = DragQueryFileW(drop, 0, buf.as_mut_ptr(), buf.len() as u32) as usize;
            DragFinish(drop);
            let path = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
            let name = path.rsplit(['\\', '/']).next().unwrap_or("").to_string();
            if !name.is_empty() {
                with_app(|a| {
                    let now = a.now();
                    if let Some(b) = a.body_mut(hwnd) {
                        b.sim.look_at_file(&name, now);
                    }
                });
            }
            return 0;
        }
        WM_TRAY => {
            let event = (lp as u32) & 0xffff;
            if event == WM_LBUTTONUP {
                with_app(|a| a.open_panel());
            } else if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                show_menu();
            }
            return 0;
        }
        WM_UPDATE => {
            update_done();
            return 0;
        }
        WM_NET_TEST => {
            if let Some(Some(err)) = with_app(|a| a.finish_net_test()) {
                message(&err);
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
