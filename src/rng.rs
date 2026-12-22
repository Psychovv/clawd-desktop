//! Sorteio pequeno e previsível (xorshift), sem dependências.

#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// Número em [0, 1).
    pub fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
        v as f32 / (1u64 << 24) as f32
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.next() < p
    }
}

/// Sorteio fixo para testes: devolve os valores em sequência, repetindo o último.
#[cfg(test)]
pub struct Seq(pub Vec<f32>, pub usize);

#[cfg(test)]
impl Seq {
    pub fn next(&mut self) -> f32 {
        let v = self.0[self.1.min(self.0.len() - 1)];
        self.1 += 1;
        v
    }
}
