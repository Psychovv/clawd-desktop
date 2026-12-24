//! Pedacinhos do sistema: configuração, iniciar com o Windows, tela cheia, animações, DPI.

use std::ffi::c_void;
use std::ptr::null_mut;

use serde_json::{json, Value};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};

use super::wide;

pub struct Config {
    /// Pixels de tela por pixel do sprite, a 100% de escala do Windows.
    pub size: u8,
    pub react: bool,
    pub paused: bool,
    /// Parado no lugar (sem andar nem pular). Independe das animações do Windows.
    pub reduced: bool,
    /// Pode pular para os outros monitores.
    pub monitors: bool,
    pub silent: bool,
    /// Clique no Clawd dá chicotada.
    pub whip: bool,
    /// Lembrar de bater o ponto e dar play/pause no card.
    pub ponto: bool,
    /// Lembrar de beber água e alongar.
    pub saude: bool,
    /// Avisar das reuniões (lidas do app do Teams).
    pub meetings: bool,
    /// Modo online (rede local).
    pub online: bool,
    /// Nome que os colegas veem.
    pub name: String,
    /// IPs adicionados em "Conectar por IP".
    pub manual: Vec<String>,
    /// Vai visitar os colegas sozinho de vez em quando.
    pub auto_visit: bool,
    /// Cor escolhida (posição em `sprite::COLORS`).
    pub color: u8,
    /// Bichinho escolhido (Clawd ou gatinho).
    pub kind: crate::sprite::Kind,
    /// Última vez (segundos Unix) que procurou atualização sozinho.
    pub update_checked: u64,
    /// Modo batalha: quando se encontram, às vezes brigam em vez de brincar.
    pub battle: bool,
    /// Skin escolhida (das liberadas nos duelos).
    pub skin: crate::sprite::Skin,
    /// Vitórias e derrotas nos duelos.
    pub record: crate::skins::Record,
    /// Enfeites de datas comemorativas (gorro no Natal…).
    pub seasons: bool,
    /// Fome, sono, alegria e jeito dele (`life::Life::save`) e quando foi salvo (segundos Unix).
    pub life: String,
    pub life_at: u64,
    /// Cesta de basquete: recorde de cestas seguidas e total.
    pub hoop_best: u32,
    pub baskets: u32,
    /// Memória dos colegas (`memory::Memory`).
    pub memory: Value,
    /// Quantas de cada coisinha achada (`toys::ITEMS`).
    pub collection: [u32; 10],
    /// Recorde da embaixadinha em dupla (com um colega).
    pub duo_best: u32,
    /// Castelinho: ligado, quantos blocos e de que dia (AAAAMMDD).
    pub castle: bool,
    pub castle_level: u8,
    pub castle_day: u32,
    /// Modo troll (desligado por padrão).
    pub troll: bool,
    /// Sons das brincadeiras (desligado por padrão).
    pub sounds: bool,
    /// Invasões de surpresa (desligadas por padrão) e o recorde de ondas.
    pub invasions: bool,
    pub invasion_best: u32,
    /// Contadores para as conquistas (ver `count`).
    pub counts: [u32; 7],
    /// Conquistas já ganhas (ids de `achievements::ALL`).
    pub achieved: Vec<String>,
    /// Duelo: com quem você luta e o cenário (0 = sorteado, depois a posição em `scenes::SCENES` + 1).
    pub fighter: crate::duel::Who,
    pub duel_scene: u8,
    /// Guerra: mapa (0 = sorteado) e tamanho da janela (0 a 2, ou `WAR_CUSTOM`).
    pub war_map: u8,
    pub war_size: u8,
    /// Volume da guerra, de 0 a 3. `None`: segue a chave de sons do painel.
    pub war_volume: Option<u8>,
    /// O tamanho que você deu puxando as bordas: largura, altura e zoom.
    pub war_view: [i32; 3],
    /// Tamanho da janela do painel, como ficaria num monitor a 100%. `None`: o de sempre.
    pub panel_size: Option<(i32, i32)>,
    /// Canto de cima, à direita, da janela da guerra.
    pub war_at: Option<(i32, i32)>,
    /// Regras da partida, nomes do time e o melhor placar no mapa do dia (e de que dia, AAAAMMDD).
    pub war_rules: crate::war::Rules,
    pub war_names: [String; crate::war::MAX_TEAM],
    /// Chefão em Dupla: qual (posição em `war::BOSSES`) e a dificuldade (0 a 2).
    pub boss: u8,
    pub boss_level: u8,
    pub daily: u32,
    pub daily_day: u32,
    /// Resumo do dia dos agentes (`summary::Day::save`).
    pub agent_day: String,
    /// A última queda que ele já contou (`crash::Log::id`).
    pub crash_seen: String,
}

/// `Config::war_size` quando o tamanho é o de `Config::war_view`.
pub const WAR_CUSTOM: u8 = 3;

/// Posições em `Config::counts`.
pub mod count {
    pub const PETS: usize = 0;
    pub const THROWS: usize = 1;
    pub const NOTES: usize = 2;
    pub const VISITS: usize = 3;
    pub const COOKIES: usize = 4;
    pub const CASTLES: usize = 5;
    pub const FOCUS: usize = 6;
}

impl Config {
    pub fn body(&self) -> u32 {
        crate::sprite::COLORS[(self.color as usize).min(crate::sprite::COLORS.len() - 1)].1
    }

    pub fn look(&self) -> crate::net::Look {
        crate::net::Look { color: self.body(), size: self.size, kind: self.kind, skin: self.skin, wins: self.record.wins, fighter: self.fighter }
    }

    fn path() -> std::path::PathBuf {
        crate::app_dir().join("config.json")
    }

    pub fn load() -> Config {
        let v: Value = crate::store::load_json(&Self::path());
        Config {
            size: v["size"].as_u64().map(|n| n.clamp(2, 8) as u8).unwrap_or(3),
            react: v["react"].as_bool().unwrap_or(true),
            paused: v["paused"].as_bool().unwrap_or(false),
            reduced: v["reduced"].as_bool().unwrap_or(false),
            monitors: v["monitors"].as_bool().unwrap_or(true),
            silent: v["silent"].as_bool().unwrap_or(false),
            whip: v["whip"].as_bool().unwrap_or(false),
            ponto: v["ponto"].as_bool().unwrap_or(true),
            saude: v["saude"].as_bool().unwrap_or(true),
            meetings: v["meetings"].as_bool().unwrap_or(true),
            online: v["online"].as_bool().unwrap_or(false),
            name: v["name"].as_str().map(str::to_string).filter(|s| !s.trim().is_empty()).unwrap_or_else(default_name),
            color: v["color"].as_u64().filter(|&c| (c as usize) < crate::sprite::COLORS.len()).unwrap_or(0) as u8,
            kind: crate::sprite::Kind::from_id(v["pet"].as_str().unwrap_or("")),
            battle: v["battle"].as_bool().unwrap_or(false),
            seasons: v["seasons"].as_bool().unwrap_or(true),
            life: v["life"].as_str().unwrap_or("").to_string(),
            life_at: v["life_at"].as_u64().unwrap_or(0),
            hoop_best: v["hoop_best"].as_u64().unwrap_or(0).min(1_000_000) as u32,
            baskets: v["baskets"].as_u64().unwrap_or(0).min(100_000_000) as u32,
            memory: v["memory"].clone(),
            duo_best: v["duo_best"].as_u64().unwrap_or(0).min(1_000_000) as u32,
            castle: v["castle"].as_bool().unwrap_or(true),
            castle_level: v["castle_level"].as_u64().unwrap_or(0).min(crate::toys::CASTLE_BLOCKS as u64) as u8,
            castle_day: v["castle_day"].as_u64().unwrap_or(0) as u32,
            troll: v["troll"].as_bool().unwrap_or(false),
            sounds: v["sounds"].as_bool().unwrap_or(false),
            invasions: v["invasions"].as_bool().unwrap_or(false),
            invasion_best: v["invasion_best"].as_u64().unwrap_or(0).min(1_000_000) as u32,
            counts: {
                let mut c = [0u32; 7];
                for (i, n) in c.iter_mut().enumerate() {
                    *n = v["counts"][i].as_u64().unwrap_or(0).min(100_000_000) as u32;
                }
                c
            },
            achieved: v["achieved"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            // (quem nunca escolheu luta com o bichinho que usa; os ids do Clawd e do gatinho são os mesmos)
            fighter: crate::duel::Who::from_id(v["fighter"].as_str().or(v["pet"].as_str()).unwrap_or("")),
            duel_scene: v["duel_scene"].as_u64().filter(|n| *n <= crate::ring::scenes::SCENES.len() as u64).unwrap_or(0) as u8,
            war_map: crate::panel::war_map_saved(v["war_map"].as_u64().unwrap_or(0), v["war_maps"].as_u64()),
            war_volume: v["war_volume"].as_u64().map(|n| n.min(3) as u8),
            war_size: v["war_size"].as_u64().unwrap_or(1).min(WAR_CUSTOM as u64) as u8,
            war_view: [(0, 620, 100_000), (1, 414, 100_000), (2, 2, 8)].map(|(i, or, max)| v["war"]["view"][i].as_i64().unwrap_or(or).clamp(1, max) as i32),
            panel_size: {
                let n = |i: usize| v["panel"][i].as_i64().map(|n| n.clamp(1, 100_000) as i32);
                n(0).zip(n(1))
            },
            war_at: {
                let n = |i: usize| v["war"]["at"][i].as_i64().map(|n| n.clamp(-100_000, 100_000) as i32);
                n(0).zip(n(1))
            },
            war_rules: crate::war::Rules::from_picks(v["war"]["rules"].as_array().into_iter().flatten().map(|n| n.as_u64().unwrap_or(u64::MAX))),
            war_names: std::array::from_fn(|i| crate::net::clean(v["war"]["names"][i].as_str().unwrap_or(""), crate::war::MAX_NAME)),
            boss: v["war"]["boss"][0].as_u64().unwrap_or(0).min(crate::war::BOSSES.len() as u64 - 1) as u8,
            boss_level: v["war"]["boss"][1].as_u64().unwrap_or(1).min(2) as u8,
            // recorde feito com outras regras não conta
            daily: v["war"]["daily"].as_u64().filter(|_| v["war"]["v"] == crate::net::WAR_VERSION).unwrap_or(0).min(1_000_000) as u32,
            daily_day: v["war"]["daily_day"].as_u64().unwrap_or(0).min(99_999_999) as u32,
            agent_day: v["agent_day"].as_str().unwrap_or("").to_string(),
            crash_seen: v["crash_seen"].as_str().unwrap_or("").to_string(),
            collection: {
                let mut c = [0u32; 10];
                for (i, n) in c.iter_mut().enumerate() {
                    *n = v["collection"][i].as_u64().unwrap_or(0).min(1_000_000) as u32;
                }
                c
            },
            record: {
                let n = |k: &str| v["duels"][k].as_u64().unwrap_or(0).min(1_000_000) as u32;
                let juggle_best = v["juggle_best"].as_u64().unwrap_or(0).min(1_000_000) as u32;
                let felled = |i: usize, k: usize| v["war"]["bosses"][i][k].as_u64().unwrap_or(0).min(1_000_000) as u32;
                crate::skins::Record { wins: n("wins"), losses: n("losses"), practice_wins: n("practice"), streak: n("streak"), best_streak: n("best_streak"), juggle_best, titles: n("titles"), war_wins: n("war_wins"), war_losses: n("war_losses"), war_practice: n("war_practice"), bosses: std::array::from_fn(|i| felled(i, 0)), boss_best: std::array::from_fn(|i| felled(i, 1)) }
            },
            skin: crate::sprite::Skin::from_id(v["skin"].as_str().unwrap_or("")),
            update_checked: v["update_checked"].as_u64().unwrap_or(0),
            auto_visit: v["auto_visit"].as_bool().unwrap_or(false),
            manual: v["manual"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(crate::app_dir());
        let r = &self.record;
        let duels = json!({ "wins": r.wins, "losses": r.losses, "practice": r.practice_wins, "streak": r.streak, "best_streak": r.best_streak, "titles": r.titles, "war_wins": r.war_wins, "war_losses": r.war_losses, "war_practice": r.war_practice });
        let war = json!({ "rules": self.war_rules.picks(), "names": self.war_names, "daily": self.daily, "daily_day": self.daily_day, "v": crate::net::WAR_VERSION, "view": self.war_view, "at": self.war_at.map(|(x, y)| [x, y]), "boss": [self.boss, self.boss_level], "bosses": r.bosses.iter().zip(r.boss_best).collect::<Vec<_>>() });
        let mut v = json!({ "size": self.size, "react": self.react, "paused": self.paused, "reduced": self.reduced, "monitors": self.monitors, "silent": self.silent, "whip": self.whip, "ponto": self.ponto, "saude": self.saude, "meetings": self.meetings, "online": self.online, "name": self.name, "manual": self.manual, "auto_visit": self.auto_visit, "color": self.color, "pet": self.kind.id(), "update_checked": self.update_checked, "battle": self.battle, "skin": self.skin.id(), "duels": duels, "juggle_best": r.juggle_best, "seasons": self.seasons, "life": self.life, "life_at": self.life_at, "hoop_best": self.hoop_best, "baskets": self.baskets, "memory": self.memory, "collection": self.collection, "duo_best": self.duo_best, "castle": self.castle, "castle_level": self.castle_level, "castle_day": self.castle_day, "troll": self.troll, "sounds": self.sounds, "counts": self.counts, "achieved": self.achieved, "agent_day": self.agent_day, "war_map": self.war_map, "war_size": self.war_size, "war_volume": self.war_volume, "war": war });
        v["fighter"] = json!(self.fighter.id());
        v["duel_scene"] = json!(self.duel_scene);
        v["war_maps"] = json!(crate::warmap::MAPS.len());
        v["panel"] = json!(self.panel_size.map(|(w, h)| [w, h]));
        v["crash_seen"] = json!(self.crash_seen);
        v["invasions"] = json!(self.invasions);
        v["invasion_best"] = json!(self.invasion_best);
        let _ = crate::store::replace(&Self::path(), serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes());
    }
}

fn default_name() -> String {
    std::env::var("USERNAME").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "Clawd".into())
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "Clawd";

pub fn autostart_enabled() -> bool {
    let (key, name) = (wide(RUN_KEY), wide(RUN_VALUE));
    let mut size = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size) == 0 }
}

/// Número do build do Windows (ex.: 19045), ou 0 se não der para ler.
pub fn windows_build() -> u32 {
    let key = super::wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let name = super::wide("CurrentBuildNumber");
    let mut buf = [0u16; 16];
    let mut size = (buf.len() * 2) as u32;
    let ok = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr() as *mut c_void, &mut size) == 0 };
    if !ok {
        return 0;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().parse().unwrap_or(0)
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

/// Escala do monitor onde está o ponto (1.0 = 100%).
pub fn dpi_scale(x: f32, y: f32) -> f32 {
    let mut dx = 96u32;
    let mut dy = 96u32;
    unsafe {
        GetDpiForMonitor(super::desktop::monitor_at(x, y), MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    }
    dx as f32 / 96.0
}
