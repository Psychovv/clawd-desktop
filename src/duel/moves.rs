//! Os golpes que só um lutador tem: o bote e as garras do gatinho, o arpéu e o barril do pirata, a
//! investida, o terremoto e a machadada do viking, e o jato, o tiro de cima e o meteoro do
//! astronauta. O resto (soco, chute, gancho, agarrão, super…) é igual para todos e fica no `duel`.

use super::{Duel, Fighter, Move, Shot, ShotKind, Strike, Zone, FRICTION, HALF_BODY};
use crate::behavior::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// Gatinho: pula para cima do outro, por cima de tiro baixo. Defende em pé.
    Lunge,
    /// Gatinho: três arranhões seguidos, andando.
    Claws,
    /// Pirata: o arpéu vai longe e puxa quem pega. Pular escapa.
    Hook,
    /// Pirata: barril rolando pelo chão, devagar. Golpe baixo, derruba.
    Barrel,
    /// Viking: corre de cabeça; no caminho, golpe e tiro não param ele.
    Charge,
    /// Viking: soca o chão e a onda vai para os dois lados. Golpe baixo; pular escapa.
    Quake,
    /// Viking: a machadada, com uma barra. Lenta, mas nada interrompe a subida do machado.
    Axe,
    /// Astronauta, no ar: tiro na diagonal, para baixo.
    Star,
    /// Astronauta, no ar: desce com tudo; acertou, quica de volta para o alto.
    Meteor,
}

/// Todos, para as prévias e os testes.
#[cfg(test)]
pub const OWN: [Own; 9] = [Own::Lunge, Own::Claws, Own::Hook, Own::Barrel, Own::Charge, Own::Quake, Own::Axe, Own::Star, Own::Meteor];

pub(super) struct Spec {
    pub action: Action,
    pub total: u64,
    /// Quando começa a acertar.
    pub impact: u64,
    pub damage: f32,
    /// Diferença de altura que ainda acerta.
    pub height: f32,
    pub stun: u64,
    pub down: bool,
    pub zone: Zone,
}

/// Quanto cada arranhão espera o outro, e quantos são.
const CLAW_GAP_MS: u64 = 110;
const CLAWS: u8 = 3;
/// O arpéu: quanto tempo vai, e a ponta (do meio do pirata) no começo e por ms.
const HOOK_OUT_MS: u64 = 220;
const HOOK_FROM: f32 = 10.0;
const HOOK_SPEED: f32 = 0.24;
/// A que distância o arpéu larga quem puxou (de meio a meio).
const HOOK_GAP: f32 = 14.0;
/// Quanto o viking corre na investida.
const CHARGE_MS: u64 = 300;
const CHARGE_SPEED: f32 = 0.165;
/// A onda do terremoto: quanto dura, de onde sai e quanto anda por ms.
const QUAKE_MS: u64 = 240;
const QUAKE_FROM: f32 = 12.0;
const QUAKE_SPEED: f32 = 0.14;
/// Pousou do bote ou do meteoro: fica vendido esse tempinho.
const LANDING_MS: u64 = 190;

impl Own {
    pub(super) fn spec(self) -> Spec {
        let base = Spec { action: Action::Lunge, total: 600, impact: 100, damage: 8.0, height: 12.0, stun: 420, down: false, zone: Zone::Mid };
        match self {
            Own::Lunge => Spec { total: 760, impact: 110, damage: 9.0, height: 15.0, zone: Zone::Overhead, ..base },
            Own::Claws => Spec { action: Action::Claws, total: 600, impact: 120, damage: 5.0, stun: 330, ..base },
            Own::Hook => Spec { action: Action::Hook, total: 850, impact: 230, damage: 5.0, height: 9.0, stun: 540, ..base },
            Own::Barrel => Spec { action: Action::Barrel, total: 720, impact: 320, damage: 6.0, down: true, zone: Zone::Low, ..base },
            Own::Charge => Spec { action: Action::Charge, total: 820, impact: 190, damage: 9.0, down: true, ..base },
            Own::Quake => Spec { action: Action::Quake, total: 900, impact: 360, damage: 7.0, height: 3.0, down: true, zone: Zone::Low, ..base },
            Own::Axe => Spec { action: Action::Axe, total: 940, impact: 400, damage: 18.0, height: 18.0, down: true, zone: Zone::Overhead, ..base },
            Own::Star => Spec { action: Action::Star, total: 360, impact: 110, damage: 8.0, stun: 380, ..base },
            Own::Meteor => Spec { action: Action::Meteor, total: 900, impact: 70, damage: 11.0, height: 15.0, zone: Zone::Overhead, ..base },
        }
    }

    pub(super) fn shout(self) -> &'static str {
        match self {
            Own::Lunge => "bote!",
            Own::Claws => "garras!",
            Own::Hook => "vem cá!",
            Own::Barrel => "barril!",
            Own::Charge => "RAAAH!",
            Own::Quake => "terremoto!",
            Own::Axe => "MACHADO!",
            Own::Star => "pew!",
            Own::Meteor => "meteoro!",
        }
    }

    /// A bola que esse golpe solta, se solta.
    pub(super) fn shot(self) -> Option<ShotKind> {
        match self {
            Own::Barrel => Some(ShotKind::Barrel),
            Own::Star => Some(ShotKind::Star),
            _ => None,
        }
    }

    /// Alcança o outro de longe (o robô já se defende antes de chegar perto).
    pub(super) fn far(self) -> bool {
        matches!(self, Own::Lunge | Own::Hook | Own::Charge | Own::Quake)
    }

    /// Voa no meio do golpe: ao pousar, ele acaba.
    pub(super) fn flies(self) -> bool {
        matches!(self, Own::Lunge | Own::Meteor)
    }

    /// Apanha sem parar, `t` ms depois de começar.
    fn armored(self, t: u64) -> bool {
        match self {
            Own::Charge => t < self.spec().impact + CHARGE_MS,
            Own::Axe => t < self.spec().impact,
            _ => false,
        }
    }

    /// Até onde acerta agora, a partir do meio de quem bate (`None`: agora não acerta), e se pega
    /// também atrás.
    fn reach(self, t: u64) -> Option<(f32, bool)> {
        let t = t.checked_sub(self.spec().impact)?;
        match self {
            Own::Lunge => Some((11.0, false)),
            Own::Claws => Some((16.0, false)),
            Own::Hook => (t <= HOOK_OUT_MS).then_some((HOOK_FROM + t as f32 * HOOK_SPEED, false)),
            Own::Charge => (t <= CHARGE_MS).then_some((11.0, false)),
            Own::Quake => (t <= QUAKE_MS).then_some((QUAKE_FROM + t as f32 * QUAKE_SPEED, true)),
            Own::Axe => (t <= 90).then_some((23.0, false)),
            Own::Meteor => Some((8.0, true)),
            Own::Barrel | Own::Star => None,
        }
    }
}

/// Onde está a ponta do arpéu (a partir do meio do pirata), `t` ms depois de começar.
pub fn hook_len(t: u64) -> Option<f32> {
    let t = t.checked_sub(Own::Hook.spec().impact).filter(|t| *t < 2 * HOOK_OUT_MS)?;
    Some(HOOK_FROM + t.min(2 * HOOK_OUT_MS - t) as f32 * HOOK_SPEED)
}

/// Onde está a onda do terremoto (a partir do meio do viking) e quanto ela já gastou (0 a 1).
pub fn quake_len(t: u64) -> Option<(f32, f32)> {
    let t = t.checked_sub(Own::Quake.spec().impact).filter(|t| *t < QUAKE_MS + 120)?;
    Some((QUAKE_FROM + t.min(QUAKE_MS) as f32 * QUAKE_SPEED, t as f32 / (QUAKE_MS + 120) as f32))
}

impl Fighter {
    /// Astronauta: mais um empurrão para cima, uma vez por pulo.
    pub(super) fn jet(&mut self, now: u64) -> bool {
        if !self.fuel || self.strike.is_some() {
            return false;
        }
        self.fuel = false;
        self.queued = None;
        self.vy = -0.17;
        self.set(Action::Jet, now);
        true
    }

    /// Pousou: enche o jato, e o golpe que voava acaba num instante.
    pub(super) fn touchdown(&mut self, now: u64) {
        self.fuel = true;
        let Some(s) = self.strike.as_mut() else { return };
        if let Move::Own(o) = s.mv {
            if o.flies() {
                s.landed = true;
                s.started = now.saturating_sub(o.spec().total - LANDING_MS);
                self.since = s.started;
                self.vx = 0.0;
            }
        }
    }

    /// Está no meio de um golpe que apanha sem parar.
    pub(super) fn armored(&self, now: u64) -> bool {
        self.strike.is_some_and(|s| matches!(s.mv, Move::Own(o) if o.armored(now.saturating_sub(s.started))))
    }
}

impl Duel {
    /// Um passo do golpe próprio de `a`: o movimento dele e, se for a hora, o acerto.
    pub(super) fn own_strike(&mut self, a: usize, s: Strike, o: Own, now: u64) {
        let spec = o.spec();
        let t = now.saturating_sub(s.started);
        let att = &mut self.fighters[a];
        let dir = att.facing as f32;
        if o == Own::Charge {
            let run = !s.landed && (spec.impact..spec.impact + CHARGE_MS).contains(&t);
            att.vx = if run { CHARGE_SPEED * dir } else { 0.0 };
        }
        let Some(st) = att.strike.as_mut().filter(|_| !s.landed && t >= spec.impact) else { return };
        // o que acontece uma vez só, quando o golpe sai
        let due = match o {
            Own::Claws => t >= spec.impact + s.step as u64 * CLAW_GAP_MS,
            _ => s.step == 0,
        };
        if due {
            st.step += 1;
            st.landed = o.shot().is_some() || o == Own::Claws && st.step >= CLAWS;
            match o {
                Own::Lunge => (att.vx, att.vy, att.y) = (0.2 * dir, -0.17, 0.01),
                Own::Meteor => (att.vx, att.vy) = (0.05 * dir, 0.4),
                Own::Claws => att.vx = 0.035 * dir,
                // o coice do tiro segura ele no ar
                Own::Star => (att.vx, att.vy) = (-0.03 * dir, att.vy.min(-0.05)),
                _ => {}
            }
            if let Some(kind) = o.shot() {
                let y = if kind == ShotKind::Star { att.y + 6.0 } else { kind.height() };
                att.shot = Some(Shot { x: att.center() + dir * 10.0, y, dir: att.facing, kind });
                return;
            }
        }
        if o == Own::Claws && !due {
            return;
        }
        let Some((reach, behind)) = o.reach(t) else {
            // passou da hora de acertar: errou
            st.landed = true;
            return;
        };
        let (att, def) = (&self.fighters[a], &self.fighters[1 - a]);
        let ahead = (def.center() - att.center()) * dir;
        let max = reach + HALF_BODY;
        let near = if behind { ahead.abs() <= max } else { ahead > -4.0 && ahead <= max };
        // a onda do chão só pega quem está no chão
        let grounded = o != Own::Quake || def.grounded();
        if !near || !grounded || (att.y - def.y).abs() > spec.height || def.untouchable(now) {
            return;
        }
        let at = match o {
            Own::Hook => (att.center() + dir * reach, 9.0),
            Own::Quake => (def.center(), 2.0),
            Own::Meteor => (def.center(), def.y + 14.0),
            Own::Axe => (att.center() + dir * 20.0, 8.0),
            _ => (att.center() + dir * 13.0, att.y + 8.0),
        };
        if let Some(st) = self.fighters[a].strike.as_mut() {
            st.landed |= o != Own::Claws;
        }
        self.hit(a, s, at, now);
    }

    /// O que o golpe próprio faz depois de pegar (ou de ser defendido).
    pub(super) fn own_hit(&mut self, a: usize, o: Own, blocked: bool, now: u64) {
        let dir = self.fighters[a].facing as f32;
        let gap = (self.fighters[1 - a].center() - self.fighters[a].center()).abs();
        let (att, def) = {
            let [x, y] = &mut self.fighters;
            if a == 0 { (x, y) } else { (y, x) }
        };
        match o {
            Own::Hook => {
                if !blocked {
                    // vem voando até parar na frente do pirata (o atrito gasta exatamente isso)
                    def.vx = -dir * (gap - HOOK_GAP).max(0.0) * FRICTION;
                }
                // a corda recolhe do ponto em que pegou
                if let Some(s) = att.strike.as_mut() {
                    let out = now.saturating_sub(s.started + o.spec().impact).min(HOOK_OUT_MS);
                    s.started = s.started.saturating_sub(2 * (HOOK_OUT_MS - out));
                    att.since = s.started;
                }
            }
            Own::Lunge => att.vx = if blocked { -0.09 * dir } else { 0.0 },
            Own::Claws if !blocked => def.vx *= 0.7,
            Own::Meteor => {
                // quica na cabeça do outro e já pode golpear de novo
                att.strike = None;
                att.vx = -0.05 * dir;
                att.vy = -0.22;
                att.y = att.y.max(0.01);
                att.action = Action::Fall;
                att.since = now;
            }
            _ => {}
        }
    }
}
