//! Geometria simples em pixels de tela (y cresce para baixo, como no Windows).

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Rect { left, top, right, bottom }
    }

    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    #[allow(dead_code)]
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    #[cfg(test)]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

pub fn clamp(value: f32, min: f32, max: f32) -> f32 {
    if max < min {
        return min;
    }
    value.max(min).min(max)
}

/// O mesmo que `v.round() as i32`, sem chamar a biblioteca: a guerra faz esta conta milhões de vezes.
pub fn round(v: f32) -> i32 {
    let whole = v as i32;
    let rest = v - whole as f32;
    whole.saturating_add(i32::from(rest >= 0.5) - i32::from(rest <= -0.5))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_like_the_library() {
        for v in (-4000..4000).map(|k| k as f32 / 8.0).chain([0.499_999_97, -0.499_999_97, 1.499_999_9, 2400.5, -40.500_004, 8_388_609.0, 1e9]) {
            assert_eq!(round(v), v.round() as i32, "{v}");
        }
    }
}
