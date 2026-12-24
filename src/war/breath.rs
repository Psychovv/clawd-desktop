//! O fôlego do computador: quanto ele pensa em cada passo do jogo, para não travar a janela. Conta em
//! trabalho feito, e não em tempo, para a mesma semente dar a mesma partida em qualquer PC.

use std::cell::Cell;

/// Trabalho numa chamada só. A unidade é um pixel de tiro voando (`shell::fly`), uns 20 ns; o resto do que
/// ele calcula soma aqui também, com `toil`, na mesma proporção.
pub(super) const MAX: u32 = 80_000;

thread_local! {
    static DONE: Cell<u32> = const { Cell::new(0) };
}

/// Mais este tanto de trabalho feito.
pub(crate) fn toil(n: u32) {
    DONE.with(|d| d.set(d.get().wrapping_add(n)));
}

/// Conta desde que nasceu.
pub(super) struct Breath(u32);

impl Breath {
    pub(super) fn new() -> Breath {
        Breath(DONE.with(Cell::get))
    }

    pub(super) fn spent(&self) -> u32 {
        DONE.with(Cell::get).wrapping_sub(self.0)
    }

    /// Acabou: o resto fica para o próximo passo.
    pub(super) fn out(&self) -> bool {
        self.spent() >= MAX
    }
}
