//! Tudo que fala com o Windows.

mod desktop;
mod setup_win;
mod system;
mod text;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
