//! A seal tests positioning even if a single shot would otherwise kill the
//! boss. The same projected sanctuaries drive hit testing and the canvas HUD.
use super::*;
use std::f32::consts::TAU;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Charging,
    Broken,
    Reforming,
    Missed,
    Open,
}

pub(crate) struct Trial {
    finale: u8,
    phase: Phase,
    round: u8,
    rounds: u8,
    rng: Rng,
    anchor: Vec2,
    scale: f32,
    angle: f32,
    turn: f32,
    duration: f32,
    left: f32,
    // Damage can arrive from a large set of independent weapon systems.
    // Only commit the portion up to the next seal to the boss's health.
    hp: f32,
    lobes: [f32; 3],
    pending_credit: f32,
}

#[derive(Default)]
pub(crate) struct Sanctuary {
    pub center: Vec2,
    pub radius: f32,
    pub inner: f32,
}

impl Trial {
    fn charge(&mut self, pos: Vec2, viewport: Vec2) {
        let retry = self.phase == Phase::Missed;
        self.phase = Phase::Charging;
        self.anchor = pos;
        self.scale = (viewport.min_element() * 0.246).clamp(76.0, 158.0);
        self.angle = self.rng.angle();
        self.turn = self.rng.range(-1.0, 1.0);
        let compact = viewport.min_element() < 500.0;
        let base = if self.finale > 0 {
            1.90 - self.finale as f32 * 0.10
        } else {
            2.35 - (self.rounds - 1) as f32 * 0.35
        };
        self.duration = base + if compact { 0.28 } else { 0.0 } + if retry { 0.42 } else { 0.0 };
        self.left = self.duration;
    }

    fn locked(&self) -> bool {
        matches!(
            self.phase,
            Phase::Charging | Phase::Missed | Phase::Reforming
        )
    }

    fn commit(&mut self, boss: &Boss) {
        self.hp = boss.hp;
        self.lobes = boss.lobe_hp;
    }
}

impl Game {
    pub(crate) fn boss_core_locked(&self) -> bool {
        self.boss_trial.as_ref().is_some_and(Trial::locked)
    }

    // Only credit actual hull loss after all hits and seal floors resolve.
    pub(crate) fn credit_boss_damage(&mut self, amount: f32) {
        if let Some(trial) = &mut self.boss_trial {
            if !trial.locked() {
                trial.pending_credit += amount;
            }
        } else {
            self.total_damage_dealt += amount;
        }
    }

    pub(super) fn begin_boss_trial(&mut self) {
        let Some(boss) = &self.boss else { return };
        let tiers = (0..4).map(|id| self.fusion_tier(id)).sum::<u8>();
        let power = self.global_damage_mult();
        let finale = self.finale_boss();
        // Blitz has a predictable difficulty curve regardless of loadout.
        let rounds = if self.is_blitz() {
            1 + (self.boss_kills / 2) as u8
        } else if finale > 0 {
            [5, 6, 7, 8, 10][(finale - 1) as usize]
        } else if tiers >= 8 || power >= 4.0 {
            3
        } else if tiers >= 4 || power >= 2.0 {
            2
        } else {
            1
        };
        // Independent of the director, loot and particle RNG streams.
        let seed = self.seed
            ^ (self.boss_kind_index() as u32 + 1).wrapping_mul(0x9e37_79b9)
            ^ self.endless_boss_cycle.wrapping_mul(0x85eb_ca6b);
        let mut trial = Trial {
            finale,
            phase: Phase::Charging,
            round: 1,
            rounds,
            rng: Rng::new(seed),
            anchor: self.player.pos,
            scale: 0.0,
            angle: 0.0,
            turn: 0.0,
            duration: 0.0,
            left: 0.0,
            hp: boss.hp,
            lobes: boss.lobe_hp,
            pending_credit: 0.0,
        };
        trial.charge(self.player.pos, self.screen_size);
        self.player.dash_cooldown = 0.0;
        self.boss_trial = Some(trial);
    }

    pub(crate) fn reconcile_boss_trial(&mut self) {
        let Some(trial) = &mut self.boss_trial else {
            return;
        };
        let Some(boss) = &mut self.boss else {
            self.boss_trial = None;
            return;
        };
        if boss.state != BossState::Active {
            if boss.state == BossState::Telegraphing {
                self.boss_trial = None;
            }
            return;
        }
        if trial.locked() {
            boss.hp = trial.hp;
            boss.lobe_hp = trial.lobes;
            return;
        }
        let hydra = boss.kind == BossKind::Hydra;
        if hydra {
            // Aura/contact hits can make one lobe negative. Its overkill
            // must not count against its neighbors or cause a false death.
            boss.lobe_hp = boss.lobe_hp.map(|hp| hp.max(0.0));
            boss.hp = boss.lobe_hp.iter().sum();
        }
        // Catch glass cannons that have very few fusions but inflict lethal
        // bursts. Never insert a seal above the HP already committed.
        if self.blitz.is_none() && trial.round == 1
            && trial.hp >= boss.max_hp * 0.5
            && (trial.hp - boss.hp >= boss.max_hp * 0.48
                || (trial.phase == Phase::Broken && boss.hp <= boss.max_hp * 0.5))
        {
            trial.rounds = trial.rounds.max(3);
        }
        if trial.round < trial.rounds {
            let floor = boss.max_hp * (1.0 - trial.round as f32 / trial.rounds as f32);
            if boss.hp <= floor + 0.01 {
                if hydra && trial.hp > boss.hp {
                    let fraction = ((trial.hp - floor) / (trial.hp - boss.hp)).clamp(0.0, 1.0);
                    for (hp, before) in boss.lobe_hp.iter_mut().zip(trial.lobes) {
                        *hp = before + (*hp - before) * fraction;
                    }
                }
                boss.hp = floor.min(trial.hp);
                if trial.phase == Phase::Open {
                    trial.round += 1;
                    trial.charge(self.player.pos, self.screen_size);
                    if trial.finale > 0 || self.blitz.is_some() {
                        self.player.dash_cooldown = 0.0;
                    }
                    self.audio_event_bits |= AUDIO_BOSS_PHASE;
                } else {
                    // Let the shatter finish without letting subsequent hits
                    // repeatedly score damage against the same segment.
                    trial.phase = Phase::Reforming;
                }
            }
        }
        self.total_damage_dealt += trial
            .pending_credit
            .min((trial.hp - boss.hp.max(0.0)).max(0.0));
        trial.pending_credit = 0.0;
        trial.commit(boss);
    }

    /// 0 hidden, 1 move to safety, 2 core exposed, 3 failed, 4 next seal.
    pub fn boss_trial_phase(&self) -> u8 {
        match self.boss_trial.as_ref().map(|trial| trial.phase) {
            Some(Phase::Charging) => 1,
            Some(Phase::Broken) => 2,
            Some(Phase::Missed) => 3,
            Some(Phase::Reforming) => 4,
            _ => 0,
        }
    }

    pub fn boss_trial_round(&self) -> u8 {
        self.boss_trial.as_ref().map_or(0, |t| t.round)
    }

    pub fn boss_trial_rounds(&self) -> u8 {
        self.boss_trial.as_ref().map_or(0, |t| t.rounds)
    }

    pub fn boss_trial_left(&self) -> f32 {
        self.boss_trial.as_ref().map_or(0.0, |t| t.left.max(0.0))
    }

    pub fn boss_trial_progress(&self) -> f32 {
        self.boss_trial
            .as_ref()
            .map_or(0.0, |t| (1.0 - t.left / t.duration).clamp(0.0, 1.0))
    }

    pub(crate) fn boss_sanctuary(&self, index: u8) -> Sanctuary {
        let (Some(trial), Some(boss)) = (&self.boss_trial, &self.boss) else {
            return Sanctuary::default();
        };
        // The final 0.55s are always static for tap movement and touch.
        let travel = ((trial.left - 0.55) / (trial.duration - 0.55)).clamp(0.0, 1.0);
        let turn = trial.turn * (1.0 - travel * travel);
        let (count, reach, radius, spin, inner) = match finale::form(trial.finale, trial.round) {
            // A turning crown folds into its four corners.
            1 => (4, 0.85 + 0.35 * travel, 0.39, 1.45, 0.0),
            // One reflection swings in while the opposite swings out.
            2 => {
                let side = if index == 0 { 1.0 } else { -1.0 };
                (2, 1.0 + side * 0.55 * (travel - 0.5), 0.42, -2.1, 0.0)
            }
            // The three heads chase in alternating directions.
            3 => (
                3,
                1.05,
                0.40,
                if trial.round % 2 == 0 { 2.6 } else { -2.6 },
                0.0,
            ),
            // The moon falls towards the player then locks into orbit.
            4 => (1, 0.81 + travel * 0.55, 0.46, 2.5, 0.0),
            // A contracting annulus alternates with twin stars. Standing
            // still at the cast origin is unsafe even inside the cutout.
            5 if trial.round % 2 == 1 => (1, 0.32, 1.14 + 0.35 * travel, 2.4, 0.65 + 0.35 * travel),
            5 => (2, 1.0 - 0.45 * travel, 0.38, -2.8, 0.0),
            _ => match boss.kind {
                BossKind::Sentinel => (2, 1.0, 0.53, 0.0, 0.0),
                BossKind::Hydra => (3, 1.0, 0.45, 1.20, 0.0),
                BossKind::PrismLattice => (4, 0.97, 0.42, 0.0, 0.0),
                BossKind::MirrorSovereign => {
                    let offset = if index == 0 { 0.85 } else { 1.22 };
                    (2, offset, 0.47, 1.75, 0.0)
                }
                BossKind::ChronoEclipse => (1, 0.96, 0.56, 2.05, 0.0),
                BossKind::VoidPrism => (1, 0.30, 1.28, 2.3, 0.65),
            },
        };
        if index >= count {
            return Sanctuary::default();
        }
        let angle = trial.angle + TAU * index as f32 / count as f32 + spin * turn;
        let offset = self.player_frame.delta_to(trial.anchor);
        let theta = offset.length() / GLOBE_RADIUS;
        let projection = if (0.0001..std::f32::consts::FRAC_PI_2).contains(&theta) {
            theta.sin() / theta
        } else {
            1.0
        };
        Sanctuary {
            center: offset * projection + Vec2::from_angle(angle) * (reach * trial.scale),
            radius: (radius * trial.scale).max(37.0),
            inner: inner * trial.scale,
        }
    }

    pub fn boss_trial_safe(&self) -> bool {
        if self.player.altitude >= 0.14 || self.player.dash_timer > 0.0 {
            return true;
        }
        for i in 0..4 {
            let zone = self.boss_sanctuary(i);
            if zone.radius <= 0.0 {
                break;
            }
            let d = zone.center.length();
            if (zone.inner..=zone.radius).contains(&d) {
                return true;
            }
        }
        false
    }

    pub(crate) fn advance_boss_trial(&mut self, dt: f32) {
        let Some(trial) = &mut self.boss_trial else {
            return;
        };
        if trial.phase == Phase::Open {
            return;
        }
        trial.left -= dt;
        if trial.left > 0.0 {
            return;
        }
        match trial.phase {
            Phase::Missed => {
                trial.charge(self.player.pos, self.screen_size);
                self.player.dash_cooldown = 0.0;
                return;
            }
            Phase::Broken | Phase::Reforming => {
                trial.phase = Phase::Open;
                return;
            }
            _ => {}
        }
        let safe = self.boss_trial_safe();
        let (Some(trial), Some(boss)) = (&mut self.boss_trial, &mut self.boss) else {
            return;
        };
        if safe {
            trial.phase = Phase::Broken;
            // Each broken segment releases a counter-barrage. An overkill
            // build reaches the next floor fast, but still has to dodge it.
            if trial.finale > 0 {
                trial.left = 4.60;
                trial.duration = trial.left;
            } else {
                trial.left = 0.72;
            }
            // Break a chunk of the current segment and open a 1.75x damage
            // window via the boss's ordinary stun multiplier.
            let before = boss.hp;
            let damage = boss.max_hp * (0.22 / trial.rounds as f32);
            boss.hp = (boss.hp - damage).max(0.0);
            if boss.kind == BossKind::Hydra {
                for hp in &mut boss.lobe_hp {
                    *hp *= boss.hp / before;
                }
            }
            trial.commit(boss);
            self.total_damage_dealt += before - boss.hp;
            boss.stun_timer = boss.stun_timer.max(1.65);
            self.player.iframe_timer = self.player.iframe_timer.max(0.65);
            self.projectiles.clear();
            self.screen_flash = self.screen_flash.max(0.42);
            self.shake_amount += 5.0;
            self.audio_event_bits |= AUDIO_BOSS_PHASE;
            let position = boss.pos;
            self.hit_flash_positions.push(position);
            self.push_popup(position, damage, POPUP_BREAK);
            if self.is_blitz() && self.player.dash_timer > 0.0 {
                self.parry(false);
            }
        } else {
            trial.phase = Phase::Missed;
            trial.left = 0.80;
            // A failed positioning check strikes the core through shields
            // and ordinary contact i-frames. Only a real dash avoids it.
            // Above 250 hull, investing in extra hearts still buys the
            // player additional attempts even against piercing damage.
            let loss = self.player.max_hp.min(2.5 * PLAYER_MAX_HP)
                * (0.16 + 0.05 * trial.rounds.min(3) as f32);
            self.player.hp -= loss;
            self.damage_taken += loss;
            self.damage_by_source[DamageSource::BossContact.as_index()] += loss;
            if self.player.hp <= 0.0 && self.death_cause.is_none() {
                self.death_cause = Some(DamageSource::BossContact);
            }
            self.player.iframe_timer = self.player.iframe_timer.max(0.85);
            self.damage_flash = self.damage_flash.max(0.95);
            self.audio_event_bits |= AUDIO_PLAYER_HIT;
            self.shake_amount += 7.0;
        }
    }
}
