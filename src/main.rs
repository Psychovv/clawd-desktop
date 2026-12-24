//! Clawd: o mascote em pixel art que passeia pelo desktop e reage aos agentes de IA.
//!
//! `clawd` abre o app. `clawd hook <agente> [json]` é o modo gancho, chamado pelos agentes:
//! grava o evento na caixa de entrada e sai na hora, sem abrir janela.

#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod achievements;
mod agents;
mod battle;
mod agenda;
mod behavior;
mod canvas;
mod crash;
#[cfg(test)]
mod demo;
mod duel;
mod field;
mod geom;
mod inbox;
mod invasion;
mod life;
mod memory;
mod net;
mod netcheck;
mod panel;
mod play;
mod ponto;
mod render;
mod ring;
mod rng;
mod saude;
mod season;
mod senses;
mod setup;
mod sim;
mod skins;
mod sound;
mod sprite;
mod store;
mod summary;
mod toys;
mod tourney;
mod teams;
mod update;
mod war;
mod warmap;
mod warnet;
mod warpath;
mod warsound;
#[cfg(windows)]
mod win;

use std::path::PathBuf;

/// Pasta do Clawd: `%LOCALAPPDATA%\Clawd` no Windows (`~/.clawd` fora dele).
pub fn app_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CLAWD_DIR") {
        return PathBuf::from(dir);
    }
    if cfg!(windows) {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("AppData").join("Local")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Clawd")
    } else {
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join(".clawd")
    }
}

pub fn inbox_dir() -> PathBuf {
    app_dir().join("inbox")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("hook") {
        let agent = args.get(2).cloned().unwrap_or_default();
        inbox::run_hook(&inbox_dir(), &agent, args.get(3).cloned());
        return;
    }
    #[cfg(windows)]
    {
        win::watch_crashes();
        win::run();
    }
    #[cfg(not(windows))]
    eprintln!("O Clawd roda no Windows. Aqui só existe o modo gancho: clawd hook <agente> [json]");
}
