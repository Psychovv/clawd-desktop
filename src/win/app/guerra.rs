//! A Guerra de Clawds dentro do app: abrir a janelinha, convidar um colega, o quadro a quadro, o
//! mouse, as teclas e o fim. A regra do jogo fica em `war` e o desenho em `field`.

use super::*;

/// Um toque de tecla vale pelo menos isto, para não se perder entre dois quadros (ms).
const TAP_MS: u64 = 34;
/// A pergunta de sair ou passar a vez some sozinha depois disso.
const ASK_MS: u64 = 4000;
/// Dano que faz o jogo parar um instante, e quanto (ms).
const HARD_HIT: i32 = 25;
const HIT_PAUSE_MS: u64 = 60;
/// Sem notícia do outro PC por esse tempo, a guerra acaba.
const WAR_SILENCE_MS: u64 = 6000;
/// O cartão do fim fica aberto até isto; o replay passa nesta velocidade.
const CARD_MS: u64 = 120_000;
const REPLAY_SPEED: f32 = 0.5;

/// O replay passando na janelinha.
pub(super) struct Show {
    play: war::reel::Play,
    field: Field,
    cam: field::Cam,
    ear: crate::warsound::Ear,
    /// Que lance é.
    line: String,
    at: u64,
}

/// A guerra acabou e já contou: o resumo, desde quando.
pub(super) struct Ended {
    card: field::ending::Card,
    at: u64,
}

/// Guerra pela rede: com quem, quem roda o jogo e o que chegou.
pub(super) struct WarLink {
    pub(super) peer: u64,
    /// Este PC roda o jogo (foi ele que convidou).
    pub(super) host: bool,
    pub(super) sent: u32,
    pub(super) got: u32,
    pub(super) heard_at: u64,
    pub(super) sent_at: u64,
    /// Teclas de quem aceitou.
    pub(super) order: crate::warnet::Order,
    /// O outro saiu: o resto (só o resultado) roda aqui.
    pub(super) gone: bool,
    /// Turno em que você escolheu a arma (a escolha vai junto até ele acabar).
    pub(super) turn: u32,
}

/// O que o mouse está fazendo na janelinha.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum WarDrag {
    None,
    /// Arrastando a janela: distância do cursor até o canto.
    Window(i32, i32),
    /// Puxando uma borda: qual, onde o cursor começou e como a janela estava (esquerda, topo, direita, base).
    Size((i32, i32), (i32, i32), [i32; 4]),
    /// Arrastando o mapa: último ponto.
    Map(i32, i32),
    /// Olhando pelo minimapa.
    Mini,
    /// Atirando com uma arma de clicar.
    Fire,
}

/// O que espera uma confirmação.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum WarAsk {
    Quit,
    Skip,
}

/// Guerra de Clawds acontecendo: o jogo, o computador e a janelinha.
pub(super) struct WarRun {
    pub(super) game: War,
    pub(super) bot: war::Bot,
    /// Contra um colega.
    pub(super) link: Option<WarLink>,
    /// Seu time.
    pub(super) me: usize,
    pub(super) field: Field,
    pub(super) canvas: Canvas,
    pub(super) win: WarWin,
    pub(super) text: GdiText,
    pub(super) sides: [field::Side; 2],
    /// Teclas apertadas agora.
    pub(super) keys: war::Input,
    pub(super) cam: field::Cam,
    /// Canto de cima, à direita, da janela (recolher e abrir não tira ela do lugar).
    pub(super) corner: (i32, i32),
    /// O tamanho pedido, em pixels (o zoom muda o mapa, não a janela).
    pub(super) want: (i32, i32),
    /// Enchendo o monitor: tamanho, zoom e canto de antes.
    pub(super) before: Option<((i32, i32), i32, (i32, i32))>,
    /// Último clique na barra (para o clique duplo).
    pub(super) bar_at: Option<(u64, i32, i32)>,
    /// Esperando a confirmação, até quando.
    pub(super) ask: Option<(WarAsk, u64)>,
    /// Esc e P apertados agora (segurar repete a tecla: não vale como resposta).
    pub(super) held: [bool; 2],
    pub(super) drag: WarDrag,
    /// Último lugar do mouse na janela.
    pub(super) mouse: Option<(i32, i32)>,
    /// O clique segura o tiro até aqui, para um toque rápido não se perder na rede.
    pub(super) fire_until: u64,
    /// O mesmo para os toques de pulo e de pulo reto.
    pub(super) hop_until: [u64; 2],
    /// Menu de armas aberto.
    pub(super) menu: bool,
    /// Onde o botão direito desceu (se não arrastar, abre o menu).
    pub(super) press: Option<(i32, i32)>,
    /// A tecla M está apertada.
    pub(super) held_m: bool,
    /// Valendo o mapa do dia (AAAAMMDD).
    pub(super) daily: Option<u32>,
    /// Recolhida na tirinha.
    pub(super) folded: bool,
    /// Até quando o jogo já andou (o resto vai para o próximo quadro).
    pub(super) at: u64,
    /// Hora marcada do último quadro (0: desenha já), quando ele saiu de verdade e se algo se mexia.
    pub(super) drawn_at: u64,
    pub(super) painted_at: u64,
    pub(super) lively: bool,
    /// Mira e mouse no último quadro.
    pub(super) aimed: (f32, Option<(i32, i32)>),
    /// Hora do jogo do último instante guardado para o replay (de quem recebe a partida).
    pub(super) kept_at: u64,
    /// Quanto levou para desenhar o último quadro (ms).
    pub(super) cost: u64,
    pub(super) focused: bool,
    /// Descobre o que tocar; o misturador só abre no primeiro som.
    pub(super) ear: crate::warsound::Ear,
    pub(super) mixer: Option<super::super::mixer::Mixer>,
    /// Último Clawd visitado com o Tab.
    pub(super) tour: usize,
    /// O nível do robô, para a revanche.
    pub(super) level: war::Level,
    /// O que vai para o resumo e o replay.
    pub(super) reel: war::reel::Reel,
    pub(super) ended: Option<Ended>,
    pub(super) show: Option<Show>,
}

impl WarRun {
    /// Passa o melhor lance, em câmera lenta.
    fn replay(&mut self, now: u64) {
        let Some((play, best)) = self.reel.play().zip(self.reel.stats.best) else { return };
        let mut cam = self.cam;
        cam.free = false;
        let f = play.war.acting();
        cam.look(f.x, f.y - 10.0);
        let mut ear = crate::warsound::Ear::default();
        ear.listen(&play.war, self.me);
        let line = field::ending::feat(&play.war, &best, false);
        self.show = Some(Show { field: Field::new(&play.war, &cam), play, cam, ear, line, at: now });
        self.drawn_at = 0;
    }

    /// O outro está na janela do fim, ouvindo?
    fn rival(&self) -> Option<u64> {
        self.ended.as_ref()?;
        self.link.as_ref().filter(|l| !l.gone).map(|l| l.peer)
    }

    fn sound(&mut self, cue: crate::warsound::Cue, volume: u8) {
        if volume > 0 {
            let mixer = self.mixer.get_or_insert_with(super::super::mixer::Mixer::new);
            mixer.play(crate::warsound::render(cue, self.game.now), [0.0, 0.3, 0.6, 1.0][volume.min(3) as usize]);
        }
    }
}

impl App {
    /// O mapa escolhido no painel (ou um sorteado).
    pub(super) fn war_map(&self, seed: u64) -> warmap::Map {
        if self.cfg.war_map == panel::WAR_DAILY {
            return war::daily::pick(local_now().day).0;
        }
        if self.cfg.war_map == panel::WAR_DESK {
            return warmap::Map::Desktop;
        }
        let any = (seed ^ seed >> 17) as usize % warmap::MAPS.len();
        warmap::MAPS[usize::from(self.cfg.war_map).checked_sub(1).unwrap_or(any)]
    }

    /// As janelas abertas no monitor do Clawd, de cima para baixo: só o lugar e o tamanho.
    fn war_panes(&mut self, map: warmap::Map) -> Vec<warmap::Pane> {
        if map != warmap::Map::Desktop {
            return Vec::new();
        }
        self.desk.refresh();
        let side = |r: Rect| [r.left, r.top, r.right, r.bottom];
        let wins: Vec<[f32; 4]> = self.desk.windows().iter().map(|w| side(w.rect)).collect();
        warmap::desk::panes(side(self.war_work()), &wins)
    }

    /// Menu e painel: contra o computador, com as regras escolhidas.
    pub(super) fn start_war(&mut self, level: war::Level) {
        let seed = self.now() ^ self.lan_id.rotate_left(23) ^ unix_now();
        let map = self.war_map(seed);
        let panes = self.war_panes(map);
        self.play_robot(War::on_desk(map, &panes, seed, self.cfg.war_rules), level, seed);
    }

    /// O chefe escolhido no painel e a dificuldade.
    fn boss_pick(&self) -> (war::Kind, war::Level) {
        let level = [war::Level::Easy, war::Level::Normal, war::Level::Hard][usize::from(self.cfg.boss_level.min(2))];
        (war::BOSSES[usize::from(self.cfg.boss).min(war::BOSSES.len() - 1)], level)
    }

    /// Chefão em Dupla com o robô no outro time (sempre o Normal: a dificuldade é a do chefe).
    pub(super) fn start_boss(&mut self) {
        let (kind, level) = self.boss_pick();
        self.face_boss(kind, level);
    }

    fn face_boss(&mut self, kind: war::Kind, level: war::Level) {
        let seed = self.now() ^ self.lan_id.rotate_left(23) ^ unix_now();
        self.play_robot(War::with_boss(kind, level, seed, self.cfg.war_rules), war::Level::Normal, seed);
    }

    /// Chama um colega para enfrentar o chefe escolhido.
    pub(super) fn invite_boss(&mut self, to: u64) {
        let pick = self.boss_pick();
        self.ask_war(to, Some(pick));
    }

    /// O mapa do dia: tudo sai da data, para o placar ser justo.
    pub(super) fn start_daily(&mut self) {
        let day = local_now().day;
        if self.play_robot(war::daily::war(day), war::Level::Normal, day.into()) {
            if let Some(w) = self.war.as_mut() {
                w.daily = Some(day);
            }
        }
    }

    fn play_robot(&mut self, mut game: War, level: war::Level, seed: u64) -> bool {
        let now = self.now();
        if let Some(why) = self.duel_busy() {
            self.home.sim.say(why, now);
            return false;
        }
        let mine = self.war_side();
        let sides = [mine.clone(), mine.robot()];
        game.rename(0, &self.cfg.war_names);
        let open = self.open_war(game, war::Bot::new(level, seed), None, 0, sides, now);
        if let Some(w) = self.war.as_mut() {
            w.level = level;
        }
        open
    }

    /// O seu lado na guerra.
    pub(super) fn war_side(&self) -> field::Side {
        field::Side::new(self.cfg.name.clone(), self.cfg.body(), self.cfg.kind, self.cfg.skin)
    }

    /// O monitor onde o Clawd está, sem a barra de tarefas.
    pub(super) fn war_work(&self) -> Rect {
        let (w, h) = self.home.sim.size();
        self.desk.work_area(self.home.sim.x + w / 2.0, self.home.sim.feet - h / 2.0)
    }

    /// Escala da janelinha: 2 pixels de tela por pixel do sprite, mais em telas com zoom, sempre
    /// cabendo no monitor.
    pub(super) fn war_cam(&self, land: (i32, i32), size: u8) -> field::Cam {
        let work = self.war_work();
        if size == system::WAR_CUSTOM {
            // o tamanho que você deixou, se couber neste monitor
            let [w, h, s] = self.cfg.war_view;
            return field::Cam::fit(land, s, w.min(work.width() as i32), h.min(work.height() as i32));
        }
        let zoom = system::dpi_scale(work.left + 50.0, work.top + 50.0);
        let mut s = ((2.0 * zoom).round() as i32).clamp(2, 6);
        loop {
            let cam = field::Cam::new(land, size as usize, s);
            let (w, h) = cam.size();
            if s <= 1 || ((w as f32) < work.width() * 0.8 && (h as f32) < work.height() * 0.8) {
                return cam;
            }
            s -= 1;
        }
    }

    /// O canto da janelinha sem deixar ela sair do monitor.
    pub(super) fn war_corner(&self, (right, top): (i32, i32), cam: &field::Cam) -> (i32, i32) {
        let (w, h) = cam.size();
        let work = self.desk.work_area((right - w / 2) as f32, (top + h / 2) as f32);
        let (x0, x1) = (work.left as i32 + w, work.right as i32);
        let (y0, y1) = (work.top as i32, work.bottom as i32 - h - 16);
        (right.min(x1).max(x0), top.min(y1).max(y0))
    }

    pub(super) fn open_war(&mut self, game: War, bot: war::Bot, link: Option<WarLink>, me: usize, sides: [field::Side; 2], now: u64) -> bool {
        let Some(win) = WarWin::new(CLASS) else { return false };
        let cam = self.war_cam(game.map.size(), self.cfg.war_size);
        let work = self.war_work();
        // no canto de baixo, à direita, ou onde você deixou da última vez
        let corner = self.war_corner(self.cfg.war_at.unwrap_or((work.right as i32 - 16, work.bottom as i32)), &cam);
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
            want: cam.size(),
            before: None,
            bar_at: None,
            ask: None,
            held: [false; 2],
            drag: WarDrag::None,
            mouse: None,
            fire_until: 0,
            hop_until: [0; 2],
            menu: false,
            press: None,
            held_m: false,
            daily: None,
            folded: false,
            at: now,
            drawn_at: 0,
            painted_at: now,
            lively: true,
            aimed: (0.0, None),
            kept_at: 0,
            cost: 0,
            focused: true,
            ear: Default::default(),
            mixer: None,
            tour: 0,
            level: war::Level::Normal,
            reel: Default::default(),
            ended: None,
            show: None,
        });
        self.sync_own();
        self.run_war(now);
        if let Some(w) = &self.war {
            w.win.focus();
        }
        self.set_timer(field::FAST_MS as u32);
        true
    }

    /// Painel: troca o tamanho da janelinha (vale na hora).
    pub(super) fn set_war_size(&mut self, size: u8) {
        self.cfg.war_size = size.min(2);
        self.cfg.save();
        let Some(land) = self.war.as_ref().map(|w| w.game.map.size()) else { return };
        let cam = self.war_cam(land, self.cfg.war_size);
        let Some(corner) = self.war.as_ref().map(|w| self.war_corner(w.corner, &cam)) else { return };
        if let Some(w) = self.war.as_mut() {
            w.cam = cam;
            w.corner = corner;
            w.want = cam.size();
            w.before = None;
            w.field.rescale(&w.game, &cam);
        }
    }

    /// Anota o tamanho e o lugar da janelinha, para a próxima vez.
    fn note_war_view(&mut self) {
        let Some(w) = &self.war else { return };
        self.cfg.war_size = system::WAR_CUSTOM;
        self.cfg.war_view = [w.want.0, w.want.1, w.cam.s];
        self.cfg.war_at = Some(w.corner);
    }

    /// Soltou o botão do mouse: se mexeu na janela, guarda como ficou.
    pub(super) fn war_mouse_up(&mut self) {
        let Some(w) = self.war.as_mut() else { return };
        if matches!(std::mem::replace(&mut w.drag, WarDrag::None), WarDrag::Window(..) | WarDrag::Size(..)) {
            self.cfg.save();
        }
    }

    /// Puxando a borda `(ex, ey)`: o lado oposto fica parado.
    fn stretch_war(&mut self, (ex, ey): (i32, i32), from: (i32, i32), [left, top, right, bottom]: [i32; 4]) {
        let c = self.desk.cursor();
        let work = self.desk.work_area((left + right) as f32 / 2.0, (top + bottom) as f32 / 2.0);
        let Some(w) = self.war.as_mut() else { return };
        let wide = (right - left + ex * (c.0 as i32 - from.0)).min(work.width() as i32);
        let high = (bottom - top + ey * (c.1 as i32 - from.1)).min(work.height() as i32);
        let (vw, vh) = (w.cam.vw, w.cam.vh);
        w.cam.resize(wide, high);
        // o que já aparecia continua no mesmo lugar da tela
        w.cam.shift(if ex < 0 { vw - w.cam.vw } else { 0 }, if ey < 0 { vh - w.cam.vh } else { 0 });
        let (nw, nh) = w.cam.size();
        w.corner = (if ex < 0 { right } else { left + nw }, if ey < 0 { bottom - nh } else { top });
        w.want = (nw, nh);
        w.before = None;
        w.drawn_at = 0;
        self.note_war_view();
    }

    /// Clique duplo na barra: enche o monitor, ou volta ao tamanho de antes.
    fn fill_war(&mut self) {
        let Some(w) = &self.war else { return };
        let (cw, ch) = w.cam.size();
        let work = self.desk.work_area((w.corner.0 - cw / 2) as f32, (w.corner.1 + ch / 2) as f32);
        let Some(w) = self.war.as_mut() else { return };
        let mid = w.cam.world(cw / 2, ch / 2);
        if let Some((want, s, corner)) = w.before.take() {
            w.cam = field::Cam::fit(w.game.map.size(), s, want.0, want.1);
            (w.want, w.corner) = (want, corner);
        } else {
            w.before = Some((w.want, w.cam.s, w.corner));
            // um tiquinho menor, para o Windows não achar que é um jogo em tela cheia
            w.want = (work.width() as i32, work.height() as i32 - 2);
            w.cam = w.cam.fill(w.want.0, w.want.1);
            let (nw, nh) = w.cam.size();
            w.corner = (work.left as i32 + (work.width() as i32 + nw) / 2, work.top as i32 + (work.height() as i32 - nh) / 2);
        }
        w.cam.look(mid.0, mid.1);
        w.field.rescale(&w.game, &w.cam);
        w.drawn_at = 0;
        self.note_war_view();
        self.cfg.save();
    }

    /// Ctrl + roda do mouse: aproxima ou afasta o mapa, sem mudar a janela.
    /// A roda do mouse, com uma granada na mão: o pavio.
    pub(super) fn war_fuse(&mut self, more: bool) {
        let Some(w) = self.war.as_mut().filter(|w| !w.folded && w.game.acting().team == w.me && w.game.weapon.timed()) else { return };
        let fuse = if more { w.game.fuse + 1 } else { w.game.fuse.saturating_sub(1) };
        w.keys.fuse = fuse.clamp(*war::FUSES.start(), *war::FUSES.end());
    }

    pub(super) fn war_zoom(&mut self, closer: bool) {
        let Some(w) = self.war.as_mut().filter(|w| !w.folded) else { return };
        let (cw, ch) = w.cam.size();
        if w.cam.zoom(closer, w.want, w.mouse.unwrap_or((cw / 2, ch / 2))) {
            w.field.rescale(&w.game, &w.cam);
            w.drawn_at = 0;
            self.note_war_view();
        }
    }

    /// O cursor do mouse em cada parte da janelinha.
    pub(super) fn war_cursor(&self, hwnd: HWND) -> Option<HCURSOR> {
        let w = self.war.as_ref().filter(|w| w.win.hwnd == hwnd && !w.folded)?;
        let c = self.desk.cursor();
        let (x, y) = (c.0 as i32 - w.corner.0 + w.canvas.w as i32, c.1 as i32 - w.corner.1);
        let id = match w.cam.hit(x, y) {
            field::Spot::Edge(_, 0) => IDC_SIZEWE,
            field::Spot::Edge(0, _) => IDC_SIZENS,
            field::Spot::Edge(a, b) => if a == b { IDC_SIZENWSE } else { IDC_SIZENESW },
            field::Spot::Field(..) | field::Spot::Bar => IDC_ARROW,
            _ => IDC_HAND,
        };
        Some(unsafe { LoadCursorW(null_mut(), id) })
    }

    /// Sair ou passar a vez: a primeira vez só pergunta. `true`: confirmado.
    fn war_sure(&mut self, what: WarAsk) -> bool {
        let now = self.now();
        let Some(w) = self.war.as_mut() else { return false };
        if matches!(w.game.phase, war::Phase::Over { .. }) || w.ask.take().is_some_and(|(k, until)| k == what && now < until) {
            return true;
        }
        w.ask = Some((what, now + ASK_MS));
        w.menu = false;
        w.drawn_at = 0;
        false
    }

    /// Menu e painel: chama um colega para a guerra, no mapa escolhido.
    pub(super) fn invite_war(&mut self, to: u64) {
        self.ask_war(to, None);
    }

    fn ask_war(&mut self, to: u64, boss: Option<(war::Kind, war::Level)>) {
        let now = self.now();
        if let Some(why) = self.war_busy(to) {
            self.home.sim.say(why, now);
            return;
        }
        let seed = now ^ self.lan_id.rotate_left(23) ^ unix_now();
        let map = boss.map_or_else(|| self.war_map(seed), |(kind, _)| kind.map());
        let offer = net::WarOffer { map, seed, rules: self.cfg.war_rules, names: self.cfg.war_names.to_vec(), panes: self.war_panes(map), boss };
        let name = self.peer_name(to);
        let Some(lan) = self.lan.as_mut() else { return };
        if lan.send_war_ask(to, offer.clone(), now) {
            self.war_out = Some((to, now + DUEL_ASK_MS, offer));
            let what = boss.map_or("pra guerra! 💣".to_string(), |(kind, _)| format!("pra enfrentar o chefão: {}! 💣", kind.name()));
            self.home.sim.say(&format!("chamei {name} {what} esperando…"), now);
        }
    }

    /// Por que não dá para começar uma guerra com `peer`. Com quem acabou de jogar, na janela do fim, dá.
    fn war_busy(&self, peer: u64) -> Option<&'static str> {
        if self.war.as_ref().is_some_and(|w| w.rival() == Some(peer)) { None } else { self.duel_busy() }
    }

    /// Chegou um convite para a guerra.
    pub(super) fn war_asked(&mut self, from: u64, name: &str, look: Option<net::Look>, v: u8, offer: net::WarOffer, now: u64) {
        if v == net::WAR_VERSION && self.war.as_ref().is_some_and(|w| w.rival() == Some(from)) {
            // revanche: o botão do cartão responde
            let crossed = self.war_out.as_ref().is_some_and(|(to, ..)| *to == from);
            if crossed && self.lan_id < from {
                return; // os dois pediram juntos: vale o pedido do número menor
            }
            self.war_out.take_if(|(to, ..)| *to == from);
            self.war_in = Some((from, look, now + DUEL_ASK_MS, offer));
            if crossed {
                self.answer_war(from, true);
            }
            return;
        }
        let busy = self.duel_busy().is_some() || self.duel_in.is_some() || self.duel_out.is_some() || self.war_in.is_some() || self.war_out.is_some();
        if busy || v != net::WAR_VERSION {
            if let Some(lan) = self.lan.as_mut() {
                lan.send_war_reply(from, false, Vec::new(), now);
            }
            let why = if busy { "mas agora não dá" } else { "mas as nossas versões do Clawd são diferentes" };
            self.home.sim.say(&format!("{name} me chamou pra guerra, {why}"), now);
            return;
        }
        let what = if offer.boss.is_some() { "me chamou pra enfrentar um chefão! 💣" } else { "chamou pra guerra! 💣" };
        self.war_in = Some((from, look, now + DUEL_ASK_MS, offer));
        self.home.sim.say(&format!("{name} {what}"), now);
        unsafe { PostMessageW(self.tray, WM_WAR_ASK, 0, 0) };
    }

    /// Resposta da caixa de pergunta.
    pub(super) fn answer_war(&mut self, from: u64, accept: bool) {
        let now = self.now();
        let Some((_, look, _, offer)) = self.war_in.take_if(|(id, ..)| *id == from) else {
            if accept {
                self.home.sim.say("o convite já tinha acabado…", now);
            }
            return;
        };
        let busy = self.war_busy(from);
        let ok = accept && busy.is_none();
        let Some(lan) = self.lan.as_mut() else { return };
        lan.send_war_reply(from, ok, self.cfg.war_names.to_vec(), now);
        if ok {
            let names = [offer.names.clone(), self.cfg.war_names.to_vec()];
            self.start_net_war(from, false, look, offer, names, now);
        } else if let Some(why) = busy.filter(|_| accept) {
            self.home.sim.say(why, now);
        }
    }

    /// O colega respondeu.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn war_replied(&mut self, from: u64, name: &str, accept: bool, look: Option<net::Look>, v: u8, names: Vec<String>, now: u64) {
        let asked = self.war_out.take_if(|(id, ..)| *id == from);
        let waiting = asked.is_some();
        let ready = asked.filter(|_| accept && v == net::WAR_VERSION && self.war_busy(from).is_none());
        if let Some((_, _, offer)) = ready {
            let names = [offer.names.clone(), names];
            self.start_net_war(from, true, look, offer, names, now);
            return;
        }
        if accept {
            // aceitou tarde demais (ou aqui já não dá): avisa para não ficar esperando
            if let Some(lan) = self.lan.as_mut() {
                lan.send_war_quit(from, now);
            }
        } else if waiting {
            let line = if v == net::WAR_VERSION { format!("{name} não pode guerrear agora…") } else { format!("{name} precisa atualizar o Clawd pra guerra!") };
            self.home.sim.say(&line, now);
        }
    }

    /// Começa a guerra pela rede: os dois geram o mesmo mapa. `names`: os de quem chamou e os de quem
    /// aceitou.
    pub(super) fn start_net_war(&mut self, peer: u64, host: bool, look: Option<net::Look>, offer: net::WarOffer, names: [Vec<String>; 2], now: u64) {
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
        // (só joga se o colega sair no meio de um chefão)
        let bot = war::Bot::new(war::Level::Normal, offer.seed);
        let mut game = match offer.boss {
            Some((kind, level)) => War::with_boss(kind, level, offer.seed, offer.rules),
            None => War::on_desk(offer.map, &offer.panes, offer.seed, offer.rules),
        };
        for (team, names) in names.iter().enumerate() {
            game.rename(team, names);
        }
        if !self.open_war(game, bot, Some(link), me, sides, now) {
            if let Some(lan) = self.lan.as_mut() {
                lan.send_war_quit(peer, now);
            }
        }
    }

    /// O outro saiu, sumiu ou não respondeu.
    pub(super) fn war_gone(&mut self, from: u64, now: u64) {
        self.war_in.take_if(|(id, ..)| *id == from);
        self.war_out.take_if(|(id, ..)| *id == from);
        let Some(w) = self.war.as_mut() else { return };
        let me = w.me;
        w.drawn_at = 0;
        let Some(l) = w.link.as_mut().filter(|l| l.peer == from && !l.gone) else { return };
        l.gone = true;
        if !l.host && l.got == 0 {
            self.end_war(Some("a guerra foi cancelada…"), now);
            return;
        }
        if w.game.boss.is_none() {
            w.game.forfeit(1 - me);
            return;
        }
        // contra um chefe, ninguém perde por isso: o robô assume o time dele, aqui e lá
        if matches!(w.game.phase, war::Phase::Over { .. }) {
            return;
        }
        if !l.host {
            w.game.adopt();
        }
        w.at = now;
        let name = std::mem::replace(&mut w.sides[1 - me].name, "Robô".into());
        self.home.sim.say(&format!("{name} saiu… o robô assumiu o time! 🤖"), now);
    }

    /// Sair no meio: avisa o colega (ele ganha).
    pub(super) fn quit_war(&mut self, line: Option<&str>, now: u64) {
        // já tinha acabado: o resultado vale, mesmo sem esperar o resumo
        self.settle_war(now);
        // desistiu com o jogo rolando contra um colega: conta como derrota (com chefe, o robô fica no lugar)
        let gave_up = self.war.as_ref().is_some_and(|w| {
            let playing = !matches!(w.game.phase, war::Phase::Over { .. }) && w.game.boss.is_none();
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
    pub(super) fn run_war(&mut self, now: u64) {
        let volume = if self.cfg.paused || self.fullscreen { 0 } else { self.war_volume() };
        let Some(w) = self.war.as_mut() else { return };
        w.focused = !w.folded && unsafe { GetForegroundWindow() } == w.win.hwnd;
        if !w.focused {
            w.keys = war::Input::default();
            w.held = [false; 2];
        }
        w.ask = w.ask.filter(|(_, until)| w.focused && now < *until);
        // o alvo das armas de clicar anda com o mouse
        w.keys.target = w.mouse.filter(|_| w.focused).map(|(x, y)| w.cam.world(x, y));
        let mut keys = w.keys;
        keys.fire |= w.drag == WarDrag::Fire || now < w.fire_until;
        keys.jump |= now < w.hop_until[0];
        keys.hop |= now < w.hop_until[1];
        let me = w.me;
        if w.ended.as_ref().is_some_and(|e| now > e.at + CARD_MS) {
            self.quit_war(None, now);
            return;
        }
        let Some(w) = self.war.as_mut() else { return };
        if w.ended.is_some() {
            keys = war::Input::default();
        }
        // o jogo roda aqui? (não, para quem aceitou o convite: só mostra o que chega)
        let mut runs = true;
        // (perguntando se quer mesmo sair, o jogo contra o robô espera)
        let mut waits = !w.focused || w.ask.is_some_and(|a| a.0 == WarAsk::Quit);
        let mut lost = false;
        if let Some(l) = w.link.as_mut() {
            // (o colega saiu do chefão: agora é só você e o robô, e o jogo volta a esperar)
            waits &= l.gone && w.game.boss.is_some();
            let silent = now.saturating_sub(l.heard_at);
            let over = matches!(w.game.phase, war::Phase::Over { .. });
            runs = l.host || l.gone || (over && silent > 300);
            lost = !l.gone && !over && silent > WAR_SILENCE_MS;
            if l.turn != w.game.turn {
                l.turn = w.game.turn;
                if !l.host {
                    (w.keys.weapon, w.keys.fuse) = (None, 0);
                }
            }
            if l.host {
                // o estado vai depois do passo
            } else if let Some(lan) = self.lan.as_ref().filter(|_| !l.gone) {
                l.sent += 1;
                lan.send_war_order(l.peer, l.sent, crate::warnet::Order { input: keys, holes: w.game.holes.len(), game: w.game.id });
            }
        }
        if let Some(peer) = w.link.as_ref().filter(|_| lost && w.game.boss.is_some()).map(|l| l.peer) {
            // sumiu: avisa (se ainda ouvir, joga com o robô de lá) e segue com o daqui
            if let Some(lan) = self.lan.as_mut() {
                lan.send_war_quit(peer, now);
            }
            self.war_gone(peer, now);
            return;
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
            } else if let Some(l) = w.link.as_ref().filter(|l| !l.gone || w.game.boss.is_none()) {
                // sem notícia há um instante: solta as teclas dele
                if now.saturating_sub(l.heard_at) < 500 { l.order.input } else { war::Input::default() }
            } else {
                w.bot.input(&w.game)
            };
            w.keys.weapon = None;
            let turn = w.game.turn;
            w.reel.keys(&w.game, input);
            w.game.step(input);
            if w.game.turn != turn {
                w.keys.fuse = 0;
            }
            // golpe forte: tudo para por um instante
            let hard = |e: &war::Effect| e.at == w.game.now && matches!(e.fx, war::Fx::Damage(n) if n >= HARD_HIT);
            if !self.cfg.reduced && w.game.effects.iter().any(hard) {
                w.at = now + HIT_PAUSE_MS;
            }
        }
        if let Some(l) = w.link.as_mut().filter(|l| l.host && !l.gone && now >= l.sent_at + field::FAST_MS - 1) {
            l.sent_at = now;
            l.sent += 1;
            if let Some(lan) = &self.lan {
                lan.send_war_state(l.peer, l.sent, crate::warnet::state_json(&w.game, l.order.holes));
            }
        }
        let mut cues = w.ear.listen(&w.game, me);
        if let Some(mut show) = w.show.take() {
            let ms = now.saturating_sub(show.at).min(100);
            show.at = now;
            let more = show.play.run(ms as f32 * REPLAY_SPEED);
            cues = show.ear.listen(&show.play.war, me);
            if more {
                w.show = Some(show);
            } else {
                w.drawn_at = 0;
            }
        }
        for cue in cues {
            w.sound(cue, volume);
        }
        // o cartão do fim: a revanche muda conforme o que o outro diz
        if let (Some(e), Some(l)) = (w.ended.as_mut(), &w.link) {
            let foe = &w.sides[1 - me].name;
            let boss = w.game.boss.is_some();
            let asked = self.war_out.as_ref().is_some_and(|(to, ..)| *to == l.peer);
            let wants = self.war_in.as_ref().is_some_and(|(id, ..)| *id == l.peer);
            let (again, note) = match (l.gone, wants, asked) {
                (true, ..) if boss => ("", "Seu colega saiu.".to_string()),
                (true, ..) => ("", format!("{foe} saiu.")),
                (_, true, _) if boss => ("Aceitar!", format!("{foe} quer ir de novo!")),
                (_, true, _) => ("Aceitar!", format!("{foe} quer revanche!")),
                (_, _, true) if boss => ("Esperando…", format!("Chamei {foe} de novo…")),
                (_, _, true) => ("Esperando…", format!("Chamei {foe} para a revanche…")),
                _ if boss => ("De novo", String::new()),
                _ => ("Revanche", String::new()),
            };
            e.card.again = again.into();
            e.card.note = note;
        }
        // 60 quadros por segundo com algo se mexendo, 30 com tudo quieto (em pausa, menos ainda)
        let aimed = (w.game.acting().aim, w.mouse);
        let held = war::Input { target: None, ..keys } != war::Input::default();
        let step = if w.show.is_some() {
            field::FAST_MS
        } else if waits {
            200
        } else if !w.folded && (w.lively || held || aimed != w.aimed || w.field.lively(&w.game)) {
            field::FAST_MS
        } else {
            field::CALM_MS
        };
        if let Some(at) = field::frame_due(now, w.drawn_at, step, w.cost) {
            let passed = now.saturating_sub(std::mem::replace(&mut w.painted_at, now)).min(100) as f32;
            w.drawn_at = at;
            w.aimed = aimed;
            let start = std::time::Instant::now();
            let mut show = w.show.take();
            let line = show.as_ref().map(|s| s.line.clone());
            let waiting = w.link.as_ref().is_some_and(|l| l.got == 0 && !l.gone);
            let info = field::Info {
                sides: &w.sides,
                me,
                online: w.link.is_some(),
                notice: waiting.then_some("conectando…"),
                focused: w.focused || w.ended.is_some(),
                target: w.keys.target,
                calm: self.cfg.reduced,
                volume: self.cfg.war_volume.unwrap_or(if self.cfg.sounds { 2 } else { 0 }),
                menu: w.menu,
                mouse: w.mouse,
                ask: w.ask.map(|(what, _)| match what {
                    WarAsk::Quit if w.game.boss.is_some() && w.link.as_ref().is_some_and(|l| !l.gone) => ("Sair? O robô fica no seu lugar", "Esc de novo sai · outra tecla continua"),
                    WarAsk::Quit if w.link.as_ref().is_some_and(|l| !l.gone && l.got > 0) => ("Sair? Conta como derrota", "Esc de novo sai · outra tecla continua"),
                    WarAsk::Quit => ("Sair da guerra?", "Esc de novo sai · outra tecla continua"),
                    WarAsk::Skip => ("Passar a vez?", "P de novo passa · outra tecla continua"),
                }),
                replay: line.as_deref(),
                card: w.ended.as_ref().map(|e| &e.card),
            };
            w.lively = w.cam.follow(&w.game, passed);
            w.field.repaint(&w.game);
            w.game.dirty.clear();
            if w.folded {
                field::pill(&mut w.canvas, &w.game, &info, w.cam.s, &mut w.text);
            } else if let Some(show) = show.as_mut() {
                let (war, cam) = (&mut show.play.war, &mut show.cam);
                if (cam.s, cam.vw, cam.vh) != (w.cam.s, w.cam.vw, w.cam.vh) {
                    (cam.s, cam.vw, cam.vh) = (w.cam.s, w.cam.vw, w.cam.vh);
                    show.field.rescale(war, cam);
                }
                cam.follow(war, passed);
                show.field.repaint(war);
                war.dirty.clear();
                show.field.draw(&mut w.canvas, war, &info, cam, &mut w.text);
            } else {
                w.field.draw(&mut w.canvas, &w.game, &info, &w.cam, &mut w.text);
            }
            w.show = show;
            // em outra janela ela fica mais apagada (na sua vez, contra um colega, não)
            let calls = w.link.is_some() && w.game.acting().team == me;
            let alpha = if w.focused || calls || w.ended.is_some() { 255 } else { 190 };
            w.win.show(&w.canvas, w.corner.0 - w.canvas.w as i32, w.corner.1, alpha);
            w.cost = start.elapsed().as_millis() as u64;
        }
        if w.ended.is_none() && w.game.finished().is_some() {
            self.settle_war(now);
            if let Some(w) = self.war.as_mut() {
                w.replay(now);
            }
        }
    }

    /// Acabou: conta o resultado (uma vez só) e monta o resumo. A janela continua aberta.
    fn settle_war(&mut self, now: u64) {
        let Some(w) = self.war.as_mut().filter(|w| w.ended.is_none()) else { return };
        let war::Phase::Over { winner, .. } = w.game.phase else { return };
        let (me, online) = (w.me, w.link.is_some());
        w.reel.look(&w.game);
        let mut card = field::ending::Card::new(&w.game, &w.reel.stats, winner, &w.sides, me);
        card.replay = w.reel.play().is_some();
        w.menu = false;
        w.ask = None;
        w.drag = WarDrag::None;
        let daily = w.daily.map(|day| (day, w.game.score(me)));
        if let Some((_, score)) = daily {
            card.again = "De novo".into();
            card.lines.push(format!("Mapa do dia: {score} pontos"));
        }
        w.ended = Some(Ended { card, at: now });
        let foe = w.sides[1 - me].name.clone();
        if let Some((kind, turns)) = w.game.boss.as_ref().map(|b| (b.kind, w.game.turn)) {
            self.count_boss(kind, winner.is_some(), turns, now);
            return;
        }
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
        let line = match daily {
            Some((day, score)) => self.count_daily(day, score),
            None => line,
        };
        self.home.sim.say(&line, now);
        self.count_war(!online, result, now);
    }

    /// Contra um chefe não tem vitória sobre ninguém: conta quantos caíram, e o mais rápido.
    fn count_boss(&mut self, kind: war::Kind, won: bool, turns: u32, now: u64) {
        if !won {
            self.home.sim.say(&format!("{} levou a melhor… mais uma?", kind.name()), now);
            return;
        }
        let first = self.cfg.record.bosses[kind.code()] == 0;
        let faster = self.cfg.record.boss(kind.code(), turns);
        self.cfg.save();
        let line = match (first, faster) {
            (true, _) => format!("derrubamos! {} em {turns} vezes 🏆", kind.name()),
            (_, true) => format!("{} em {turns} vezes: nosso recorde! 🏆", kind.name()),
            _ => format!("{} caiu de novo! 🏆", kind.name()),
        };
        self.home.sim.say(&line, now);
    }

    /// Um botão do cartão do fim (ou a tecla dele).
    fn end_button(&mut self, button: field::ending::Button, now: u64) {
        use field::ending::Button;
        let Some(w) = self.war.as_mut() else { return };
        match button {
            Button::Replay => w.replay(now),
            Button::Leave => self.quit_war(None, now),
            Button::Again => {
                w.drawn_at = 0;
                let (level, daily, link) = (w.level, w.daily.is_some(), w.link.is_some());
                let boss = w.game.boss.as_ref().map(|b| (b.kind, b.level));
                match w.rival() {
                    Some(peer) if self.war_in.as_ref().is_some_and(|(id, ..)| *id == peer) => self.answer_war(peer, true),
                    Some(peer) if self.war_out.is_none() => self.ask_war(peer, boss),
                    // já chamou, ou o outro saiu
                    _ if link => {}
                    _ => {
                        self.end_war(None, now);
                        match boss {
                            Some((kind, level)) => self.face_boss(kind, level),
                            None if daily => self.start_daily(),
                            None => self.start_war(level),
                        }
                    }
                }
            }
        }
    }

    /// Guarda o melhor placar do mapa do dia e diz como foi.
    fn count_daily(&mut self, day: u32, score: u32) -> String {
        if day < self.cfg.daily_day {
            // virou a noite jogando: o de hoje já é outro
            return format!("fiz {score} pontos no mapa de ontem!");
        }
        let best = if self.cfg.daily_day == day { self.cfg.daily } else { 0 };
        if score <= best {
            return format!("fiz {score} pontos no mapa do dia. O recorde de hoje ainda é {best}");
        }
        (self.cfg.daily_day, self.cfg.daily) = (day, score);
        // quem grava e avisa os colegas é o `count_war`, logo depois
        format!("{score} pontos no mapa do dia! 📅 Meu melhor de hoje")
    }

    /// Anota o placar dos colegas online, para continuar na lista depois que eles saírem.
    pub(super) fn note_daily(&mut self) {
        let day = local_now().day;
        if self.war_scores.0 != day {
            self.war_scores = (day, Vec::new());
        }
        let Some(lan) = &self.lan else { return };
        for p in lan.peers() {
            let Some(b) = p.board.filter(|b| b.daily_day == day && b.daily > 0) else { continue };
            match self.war_scores.1.iter_mut().find(|s| s.0 == p.id) {
                Some(s) => (s.1, s.2) = (p.name.clone(), b.daily),
                None => self.war_scores.1.push((p.id, p.name.clone(), b.daily)),
            }
        }
    }

    /// Placar do mapa de hoje (você incluído), do maior para o menor.
    pub(super) fn daily_rows(&self) -> Vec<panel::DailyRow> {
        let day = local_now().day;
        let mut rows: Vec<panel::DailyRow> = Vec::new();
        if self.cfg.daily_day == day && self.cfg.daily > 0 {
            rows.push(panel::DailyRow { name: self.cfg.name.clone(), score: self.cfg.daily, me: true });
        }
        if self.war_scores.0 == day {
            rows.extend(self.war_scores.1.iter().map(|(_, name, score)| panel::DailyRow { name: name.clone(), score: *score, me: false }));
        }
        rows.sort_by(|a, b| b.score.cmp(&a.score).then(b.me.cmp(&a.me)));
        rows
    }

    /// Conta a guerra no placar e avisa se liberou skin.
    pub(super) fn count_war(&mut self, practice: bool, result: skins::Result, now: u64) {
        let got = self.cfg.record.war(practice, result);
        self.cfg.save();
        self.sync_board();
        if let Some(skin) = got.last() {
            self.home.sim.say(&format!("liberei a skin {}! 🏆 (painel → Aparência)", skin.name()), now);
        }
    }

    /// Botão do mouse na janelinha: arrasta ela ou o mapa, escolhe arma, atira, recolhe, fecha.
    pub(super) fn war_mouse(&mut self, x: i32, y: i32, right: bool) {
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
        let spot = w.cam.hit(x, y);
        // acabou: pula o replay, ou aperta um botão do cartão
        if w.ended.is_some() && matches!(spot, field::Spot::Field(..) | field::Spot::Weapon(_) | field::Spot::Mini(..)) {
            if w.show.take().is_some() {
                w.drawn_at = 0;
            } else if let Some(b) = w.ended.as_ref().and_then(|e| e.card.hit(&w.cam, x, y)).filter(|_| !right) {
                self.end_button(b, now);
            }
            return;
        }
        // com a pergunta aberta, só o X responde que sim
        if w.ask.is_some() && spot != field::Spot::Close {
            w.ask = None;
            w.drawn_at = 0;
            return;
        }
        if w.menu {
            // escolheu uma arma, ou clicou fora: fecha
            w.menu = false;
            w.drawn_at = 0;
            if let Some(k) = w.cam.menu_hit(x, y).filter(|_| !right) {
                w.keys.weapon = Some(k);
                return;
            }
            if !matches!(spot, field::Spot::Close | field::Spot::Fold | field::Spot::Volume | field::Spot::Bar | field::Spot::Edge(..)) {
                return;
            }
        } else if right && matches!(spot, field::Spot::Field(..) | field::Spot::Weapon(_)) {
            w.press = Some((x, y));
        }
        if spot == field::Spot::Bar && !right {
            let twice = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() } as u64;
            if w.bar_at.take().is_some_and(|(at, bx, by)| now < at + twice && (x - bx).abs().max((y - by).abs()) < 6) {
                self.fill_war();
                return;
            }
            w.bar_at = Some((now, x, y));
        }
        w.drag = match spot {
            field::Spot::Close => {
                if self.war_sure(WarAsk::Quit) {
                    self.quit_war(Some("saí da guerra"), now);
                }
                return;
            }
            field::Spot::Edge(ex, ey) => {
                WarDrag::Size((ex, ey), (c.0 as i32, c.1 as i32), [left, w.corner.1, w.corner.0, w.corner.1 + w.canvas.h as i32])
            }
            field::Spot::Fold => {
                self.fold_war();
                return;
            }
            field::Spot::Volume => {
                self.turn_volume();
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

    /// Soltou o botão direito: se não arrastou o mapa, abre o menu de armas.
    pub(super) fn war_right_up(&mut self) {
        let Some(w) = self.war.as_mut() else { return };
        if w.press.take().is_some() && !w.folded {
            w.menu = true;
            w.drawn_at = 0;
        }
    }

    pub(super) fn war_mouse_move(&mut self, x: i32, y: i32) {
        let c = self.desk.cursor();
        let Some(w) = self.war.as_mut() else { return };
        w.mouse = Some((x, y));
        if w.press.is_some_and(|(px, py)| (x - px).abs().max((y - py).abs()) > 3 * w.cam.s) {
            w.press = None;
        }
        match w.drag {
            WarDrag::Window(dx, dy) => {
                w.corner = (c.0 as i32 - dx + w.canvas.w as i32, c.1 as i32 - dy);
                self.cfg.war_at = Some(w.corner);
                w.drawn_at = 0;
            }
            WarDrag::Size(edge, from, rect) => self.stretch_war(edge, from, rect),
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

    /// Volume da guerra, de 0 a 3: o escolhido na janela, ou o que a chave de sons do painel diz.
    fn war_volume(&self) -> u8 {
        self.cfg.war_volume.unwrap_or(if self.cfg.sounds { 2 } else { 0 })
    }

    /// O alto-falante: mudo, baixo, médio, alto.
    fn turn_volume(&mut self) {
        let volume = (self.war_volume() + 1) % 4;
        self.cfg.war_volume = Some(volume);
        self.cfg.save();
        if let Some(w) = self.war.as_mut() {
            w.drawn_at = 0;
            w.sound(crate::warsound::Cue::Got, volume);
        }
    }

    /// Recolhe na tirinha (H ou o botão). O teclado volta para a janela de antes.
    pub(super) fn fold_war(&mut self) {
        let Some(w) = self.war.as_mut() else { return };
        w.folded = true;
        w.menu = false;
        w.press = None;
        w.drag = WarDrag::None;
        w.keys = war::Input::default();
        w.drawn_at = 0;
        self.desk.refresh();
        if let Some(front) = self.desk.windows().first() {
            unsafe { SetForegroundWindow(front.id as HWND) };
        }
    }

    /// Acabou (ou desistiu): fecha o campo e o seu Clawd volta para a tela.
    pub(super) fn end_war(&mut self, line: Option<&str>, now: u64) {
        if self.war.take().is_none() {
            return;
        }
        self.cfg.save();
        self.sync_own();
        if let Some(line) = line {
            self.home.sim.say(line, now);
        }
    }

    pub(super) fn war_key(&mut self, vk: u16, down: bool) -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        let now = self.now();
        let Some(w) = self.war.as_mut() else { return false };
        if w.ended.is_some() && vk != VK_H {
            // (segurar repete a tecla: só vale a primeira)
            let again = std::mem::replace(&mut w.held[0], down);
            // nem vale o que já vinha apertado do jogo
            let fresh = w.ended.as_ref().is_some_and(|e| now < e.at + 600);
            if !down || again || fresh || matches!(vk, VK_SHIFT | VK_CONTROL | VK_MENU) {
                return true;
            }
            if w.show.take().is_some() {
                w.drawn_at = 0;
                return true;
            }
            match vk {
                VK_RETURN | VK_R => self.end_button(field::ending::Button::Again, now),
                VK_V => self.end_button(field::ending::Button::Replay, now),
                VK_ESCAPE => self.end_button(field::ending::Button::Leave, now),
                _ => {}
            }
            return true;
        }
        if down {
            // mexeu no jogo: a câmera volta para ele
            w.cam.free &= matches!(vk, VK_SPACE | VK_M | VK_1..=VK_9 | VK_0 | VK_OEM_MINUS | VK_OEM_PLUS | VK_F | VK_V | VK_C | VK_E | VK_G | VK_Z | VK_Q | VK_T | VK_N | VK_B | VK_K | VK_X | VK_L | VK_SHIFT | VK_TAB);
            if w.menu && vk == VK_ESCAPE {
                w.menu = false;
                return true;
            }
            // qualquer outra tecla do jogo fecha o menu e a pergunta
            w.menu &= vk == VK_M;
            w.ask = w.ask.filter(|_| matches!(vk, VK_ESCAPE | VK_P));
        }
        if let Some(i) = [VK_ESCAPE, VK_P].iter().position(|k| *k == vk) {
            let again = std::mem::replace(&mut w.held[i], down);
            let mine = w.game.acting().team == w.me && matches!(w.game.phase, war::Phase::Turn { .. });
            if !down {
                w.keys.skip &= vk != VK_P;
            } else if again {
                // segurando: não responde sozinho
            } else if vk == VK_ESCAPE {
                if self.war_sure(WarAsk::Quit) {
                    self.quit_war(Some("saí da guerra"), now);
                }
            } else if mine && self.war_sure(WarAsk::Skip) {
                if let Some(w) = self.war.as_mut() {
                    w.keys.skip = true;
                }
            }
            return true;
        }
        if down {
            // (segurar repete a tecla, mas ela já está apertada)
            match vk {
                VK_RETURN if !w.keys.jump => w.hop_until[0] = now + TAP_MS,
                VK_BACK if !w.keys.hop => w.hop_until[1] = now + TAP_MS,
                VK_SPACE if !w.keys.fire => w.fire_until = now + TAP_MS,
                _ => {}
            }
        }
        let k = &mut w.keys;
        match vk {
            VK_H => {
                if down {
                    self.fold_war();
                }
            }
            // segurar M repete a tecla: só vale quando acabou de apertar
            VK_M => {
                if down && !w.held_m {
                    w.menu = !w.menu;
                }
                w.held_m = down;
            }
            // passeia pelos Clawds de pé
            VK_TAB => {
                let n = w.game.fighters.len();
                if let Some(i) = (1..=n).map(|d| (w.tour + d) % n).find(|&i| w.game.fighters[i].alive).filter(|_| down) {
                    w.tour = i;
                    w.cam.pan(0.0, 0.0);
                    w.cam.look(w.game.fighters[i].x, w.game.fighters[i].y - 10.0);
                }
            }
            VK_LEFT | VK_A => k.left = down,
            VK_RIGHT | VK_D => k.right = down,
            VK_UP | VK_W => k.up = down,
            VK_DOWN | VK_S => k.down = down,
            VK_RETURN => k.jump = down,
            VK_BACK => k.hop = down,
            VK_SPACE => k.fire = down,
            VK_SHIFT => k.fine = down,
            // com a granada na mão, 2 muda o pavio (e com a grudenta, Q)
            VK_2 | VK_NUMPAD2 if down && w.game.weapon == war::Weapon::Grenade => k.fuse = w.game.fuse % war::FUSES.end() + 1,
            VK_Q if down && w.game.weapon == war::Weapon::Sticky => k.fuse = w.game.fuse % war::FUSES.end() + 1,
            VK_1..=VK_9 if down => k.weapon = Some(war::WEAPONS[(vk - VK_1) as usize]),
            VK_NUMPAD1..=VK_NUMPAD9 if down => k.weapon = Some(war::WEAPONS[(vk - VK_NUMPAD1) as usize]),
            VK_0 | VK_NUMPAD0 if down => k.weapon = Some(war::Weapon::Jet),
            VK_OEM_MINUS | VK_SUBTRACT if down => k.weapon = Some(war::Weapon::Statue),
            VK_OEM_PLUS | VK_ADD if down => k.weapon = Some(war::Weapon::Wall),
            VK_F if down => k.weapon = Some(war::Weapon::Drill),
            VK_V if down => k.weapon = Some(war::Weapon::Fan),
            VK_C if down => k.weapon = Some(war::Weapon::Rope),
            VK_E if down => k.weapon = Some(war::Weapon::Shotgun),
            VK_G if down => k.weapon = Some(war::Weapon::Umbrella),
            VK_Z if down => k.weapon = Some(war::Weapon::Undo),
            VK_Q if down => k.weapon = Some(war::Weapon::Sticky),
            VK_T if down => k.weapon = Some(war::Weapon::Mole),
            VK_N if down => k.weapon = Some(war::Weapon::Mine),
            VK_B if down => k.weapon = Some(war::Weapon::Stink),
            VK_K if down => k.weapon = Some(war::Weapon::Pigeon),
            VK_X if down => k.weapon = Some(war::Weapon::Cooker),
            VK_L if down => k.weapon = Some(war::Weapon::Swap),
            _ => return false,
        }
        true
    }

    /// O que chegou da rede sobre a guerra.
    pub(super) fn on_war(&mut self, ev: Event, now: u64) {
        match ev {
            Event::Undelivered { to, .. } => {
                if self.war_out.take_if(|(id, ..)| *id == to).is_some() {
                    let line = format!("{} não respondeu… (o Clawd de lá precisa ser a versão nova)", self.peer_name(to));
                    self.home.sim.say(&line, now);
                } else {
                    self.war_gone(to, now);
                }
            }
            Event::WarAsk { from, look, v, offer } => self.war_asked(from.id, &from.name, look, v, offer, now),
            Event::WarReply { from, accept, look, v, names } => self.war_replied(from.id, &from.name, accept, look, v, names, now),
            Event::WarQuit { from } => self.war_gone(from.id, now),
            Event::WarOrder { from, n, order } => {
                let Some(w) = self.war.as_mut().filter(|w| w.game.id == order.game) else { return };
                if let Some(l) = w.link.as_mut().filter(|l| l.host && l.peer == from.id && n > l.got) {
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
                        // o replay conta com um instante a cada dois passos do jogo
                        if w.game.now >= w.kept_at + 2 * war::STEP_MS || w.game.now < w.kept_at {
                            w.kept_at = w.game.now;
                            w.reel.state(&w.game, state.to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Painel: os nomes dos Clawds do seu time.
pub(super) fn ask_names() {
    let Some(names) = with_app(|a| a.cfg.war_names.join(", ")) else { return };
    let names = names.trim_matches([',', ' ']).to_string();
    if let Some(text) = prompt::ask("Clawd — seu time", &format!("Nomes dos Clawds, separados por vírgula (até {}):", war::MAX_TEAM), &names) {
        with_app(|a| {
            let mut list = text.split(',').map(|n| net::clean(n.trim(), war::MAX_NAME));
            a.cfg.war_names = std::array::from_fn(|_| list.next().unwrap_or_default());
            a.cfg.save();
        });
    }
}

/// Chegou convite para a guerra: pergunta se aceita.
pub(super) fn war_invite_dialog() {
    let Some((from, name, map, rules, boss)) = with_app(|a| a.war_in.as_ref().map(|(id, _, _, o)| (*id, a.peer_name(*id), o.map, o.rules, o.boss))).flatten() else {
        return;
    };
    let rules = if boss.is_some() { rules.line_duo() } else { rules.line() };
    let what = match boss {
        // os dois do mesmo lado
        Some((kind, level)) => {
            let level = ["Fácil", "Normal", "Difícil"][level as usize];
            format!("{name} chamou você para enfrentar um chefão: {}, no {level}! 💣\n\nVocês dois jogam do mesmo lado; quando os dois jogaram, é a vez do chefe.", kind.name())
        }
        None => format!("{name} chamou você para a Guerra de Clawds! 💣"),
    };
    let text = format!(
        "{what}\n\n\
         É por turnos, numa janelinha (H recolhe). Mapa: {}. Regras: {rules}.\n\n{}\n\nAceitar?",
        if map == warmap::Map::Desktop { format!("a tela de {name}") } else { map.name().to_string() },
        field::KEYS_HINT
    );
    let yes = ask_yes_no(&text);
    with_app(|a| a.answer_war(from, yes));
}
