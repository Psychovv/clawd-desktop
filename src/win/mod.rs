//! Tudo que fala com o Windows.

mod app;
mod crash_win;
mod desktop;
mod feel;
mod lan_win;
mod mixer;
mod panel_win;
mod prompt;
mod ring_win;
mod setup_win;
mod system;
mod text;
mod toy_win;
mod updater;
mod war_win;

pub use app::run;
pub use crash_win::watch as watch_crashes;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
