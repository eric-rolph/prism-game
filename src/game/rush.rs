//! Rift Rush routes are fixed on the same globe as the player. The HUD reads
//! their projections; movement, timing, rewards and scoring stay in the sim.

use super::*;

#[cfg(test)]
#[path = "rush_tests.rs"]
mod tests;

const GOLD_WINDOW: f32 = 2.5;
const HELIOS_DURATION: f32 = 6.0;
const HELIOS_RADIUS: f32 = 21.0;
const REPAIR: f32 = 8.0;

#[derive(Default)]
pub(super) struct RiftRush {
    nodes: [Vec2; 3],
    opened_wave: Option<u32>,
    target: Option<usize>,
    links: u32,
    star: Option<Vec2>,
    gold_until: f32,
    charged: bool,
    gold_links: u32,
    chain: u32,
    peak_chain: u32,
    bonus: u32,
    helios_until: f32,
}

impl RiftRush {
    fn next_bonus(&self) -> u32 {
        250 + 50 * self.chain.min(5)
    }

    // Place the optional detour outside the 2 → 3 leg. Use no extra random
    // draws, so ignoring it preserves the original seed's courses and drafts.
    fn place_star(&self, frame: GlobeFrame, radius: f32, crystals: &[Crystal]) -> Option<Vec2> {
        let a = frame.delta_to(self.nodes[1]);
        let b = frame.delta_to(self.nodes[2]);
        let mid = (a + b) * 0.5;
        let mut normal = (b - a).normalize().perp();
        if normal.dot(mid) < 0.0 {
            normal = -normal;
        }
        let lift = (a.distance(b) * 0.54).max(radius * 2.25);
        for (height, slide) in [(1.0, 0.0), (0.83, 0.18), (0.83, -0.18), (1.24, 0.0)] {
            let star = frame.endpoint(mid + normal * lift * height + (b - a) * slide);
            if crystals
                .iter()
                .all(|c| globe_distance(star, c.pos) > c.radius + radius)
            {
                return Some(star);
            }
        }
        None
    }
}

impl Game {
    pub fn enable_rush(&mut self) {
        if self.time != 0.0 || self.is_rush() || self.is_blitz() {
            return;
        }
        self.rush = Some(RiftRush::default());
        self.spawn_timer = 0.0;
        // Let the player start a second route before sniper duels. A missed
        // opening shouldn't put an incoming shot on top of the second gate.
        self.aim_drill_cooldown = RUSH_WAVE + RIFT_DELAY + 3.0;
    }

    pub fn is_rush(&self) -> bool {
        self.rush.is_some()
    }

    pub fn rush_links(&self) -> u32 {
        self.rush.as_ref().map_or(0, |r| r.links)
    }

    pub fn rush_gold_links(&self) -> u32 {
        self.rush.as_ref().map_or(0, |r| r.gold_links)
    }

    pub fn rush_peak_chain(&self) -> u32 {
        self.rush.as_ref().map_or(0, |r| r.peak_chain)
    }

    pub fn rush_bonus(&self) -> u32 {
        self.rush.as_ref().map_or(0, |r| r.bonus)
    }

    pub fn rift_gold_bonus(&self) -> u32 {
        self.rush
            .as_ref()
            .filter(|r| r.star.is_some())
            .map_or(0, |r| r.next_bonus())
    }

    pub fn rift_gold_left(&self) -> f32 {
        match &self.rush {
            Some(r) if r.star.is_some() && r.target == Some(2) => {
                (r.gold_until - self.time).clamp(0.0, self.rift_time_left())
            }
            _ => 0.0,
        }
    }

    pub fn rift_charged(&self) -> bool {
        self.rift_gold_left() > 0.0 && self.rush.as_ref().is_some_and(|r| r.charged)
    }

    pub fn helios_left(&self) -> f32 {
        self.rush
            .as_ref()
            .map_or(0.0, |r| (r.helios_until - self.time).max(0.0))
    }

    pub fn rift_step(&self) -> i32 {
        self.rush
            .as_ref()
            .and_then(|r| r.target)
            .map_or(-1, |i| i as i32)
    }

    pub fn rift_time_left(&self) -> f32 {
        if self.rift_step() < 0 {
            return 0.0;
        }
        (RIFT_DELAY + RIFT_WINDOW - self.wave_timer).max(0.0)
    }

    pub fn rift_radius(&self) -> f32 {
        (self.screen_size.min_element() * 0.048).clamp(29.0, 40.0)
    }

    pub fn rift_screen_pos(&self, index: u8) -> Vec2 {
        let center = self.screen_size * 0.5;
        let Some(node) = self.rush.as_ref().and_then(|r| match index {
            3 => r.star.as_ref(),
            _ => r.nodes.get(index as usize),
        }) else {
            return center;
        };
        let delta = self.player_frame.delta_to(*node);
        let theta = delta.length() / GLOBE_RADIUS;
        // Same orthographic projection as the arena. Beyond the horizon keep
        // pointing offscreen instead of folding a marker back onto the player.
        let scale = if (0.0001..std::f32::consts::FRAC_PI_2).contains(&theta) {
            theta.sin() / theta
        } else {
            1.0
        };
        center + delta * scale
    }

    pub(super) fn update_rifts(&mut self, previous_pos: Vec2) {
        let radius = self.rift_radius();
        let Some(rush) = &mut self.rush else { return };
        if rush.opened_wave != Some(self.wave) {
            rush.target = None;
            if (RIFT_DELAY..RIFT_DELAY + RIFT_WINDOW).contains(&self.wave_timer) {
                // Start close and spread out toward the edges over the run.
                let spread = 0.85 + 0.20 * (self.time / RUSH_LENGTH);
                let range = (self.screen_size.min_element() * 0.24).clamp(70.0, 205.0);
                let angle = self.rng.angle();
                let turn = if self.rng.next_u32() & 1 == 0 {
                    1.0
                } else {
                    -1.0
                };
                // Rotate the course if a crystal blocks one of the nodes.
                for attempt in 0..8 {
                    rush.nodes = std::array::from_fn(|i| {
                        let a = angle
                            + attempt as f32 * 0.5
                            + turn * i as f32 * std::f32::consts::TAU / 3.0;
                        let distance = range * spread * self.rng.range(0.9, 1.1);
                        self.player_frame.endpoint(Vec2::from_angle(a) * distance)
                    });
                    if rush.nodes.iter().all(|&node| {
                        self.crystals
                            .iter()
                            .all(|c| globe_distance(node, c.pos) > c.radius + radius)
                    }) {
                        break;
                    }
                }
                rush.star = rush.place_star(self.player_frame, radius, &self.crystals);
                rush.charged = false;
                rush.opened_wave = Some(self.wave);
                rush.target = Some(0);
                self.audio_event_bits |= AUDIO_RIFT_OPEN;
            }
            return;
        }

        let Some(i) = rush.target else { return };
        if self.wave_timer >= RIFT_DELAY + RIFT_WINDOW {
            rush.target = None;
            rush.chain = 0;
            self.audio_event_bits |= AUDIO_RIFT_EXPIRE;
            return;
        }
        // Swept collision lets a fast Phase Blade dash cut straight through
        // a node, even across the longitude seam or on a low frame rate.
        let hit =
            |node| capsule_circle_intersect_globe(previous_pos, self.player.pos, 0.0, node, radius);
        let gold_open = i == 2 && self.time < rush.gold_until;
        let (node, touched_star) = if hit(rush.nodes[i]) {
            (rush.nodes[i], false)
        } else if let Some(s) = rush.star.filter(|&s| gold_open && !rush.charged && hit(s)) {
            rush.charged = true;
            (s, true)
        } else {
            return;
        };
        self.player.dash_cooldown = 0.0;
        self.player.iframe_timer = self.player.iframe_timer.max(0.25);
        self.pulses.push(InterferencePulse {
            pos: node,
            life: 0.0,
            max_life: 0.32,
            max_radius: radius * 2.4,
            kind: PulseKind::DashBlast,
            damage_multiplier: 0.0,
        });
        if touched_star {
            self.audio_event_bits |= AUDIO_RIFT_STAR;
        } else if i + 1 < rush.nodes.len() {
            rush.target = Some(i + 1);
            if i == 1 {
                rush.gold_until = self.time + GOLD_WINDOW;
            }
            self.audio_event_bits |= AUDIO_RIFT_TOUCH;
        } else {
            rush.target = None;
            rush.links += 1;
            let nodes = rush.nodes;
            if gold_open && rush.charged {
                rush.bonus += rush.next_bonus();
                rush.gold_links += 1;
                rush.chain += 1;
                rush.peak_chain = rush.peak_chain.max(rush.chain);
                rush.helios_until = self.time + HELIOS_DURATION;
                self.audio_event_bits |= AUDIO_RIFT_GOLD;
            } else {
                rush.chain = 0;
                if self.player.hp > 0.0 && self.player.hp < self.player.max_hp {
                    let healed = REPAIR.min(self.player.max_hp - self.player.hp);
                    self.player.hp += healed;
                    self.push_popup(self.player.pos, healed, POPUP_HEAL);
                }
            }
            self.rift_burst(nodes);
        }
    }

    fn helios_arm(left: f32) -> Vec2 {
        let angle = (HELIOS_DURATION - left) * std::f32::consts::TAU / 3.0;
        Vec2::from_angle(angle) * 295.0
    }

    // One diameter, not two overlapping hits at the pilot. Both fighter
    // populations and the boss use the same capsule as ascended weapons.
    pub(super) fn update_helios(&mut self, dt: f32) {
        let left = self.helios_left();
        if left <= 0.0 || dt <= 0.0 {
            return;
        }
        let arm = Self::helios_arm(left);
        let start = self.player_frame.endpoint(-arm);
        let end = self.player_frame.endpoint(arm);
        let damage = (920.0 + 22.0 * self.rank as f32) * self.global_damage_mult() * dt.min(left);
        self.piercing_link(start, end, HELIOS_RADIUS, damage, 0.0);
    }

    // Split only the visual at the pilot so the Solar Lance shader fades
    // out under the hull. No lingering rays when moving or dashing.
    pub(super) fn draw_helios(&mut self) {
        let left = self.helios_left();
        if left <= 0.0 {
            return;
        }
        let arm = Self::helios_arm(left);
        for tip in [self.camera + arm, self.camera - arm] {
            self.beam_buf.push(BeamInstance {
                x0: self.camera.x,
                y0: self.camera.y,
                x1: tip.x,
                y1: tip.y,
                thickness: HELIOS_RADIUS * 2.0,
                r: 1.0,
                g: 0.62,
                b: 0.13,
                a: 1.0,
                glow: -1.0,
            });
            self.circle_buf.push(CircleInstance {
                x: tip.x,
                y: tip.y,
                radius: HELIOS_RADIUS,
                r: 1.0,
                g: 0.72,
                b: 0.18,
                a: 1.0,
                glow: 1.8,
                shape: SHAPE_STAR,
            });
        }
    }

    fn rift_burst(&mut self, nodes: [Vec2; 3]) {
        self.audio_event_bits |= AUDIO_RIFT_BURST;
        self.screen_flash = self.screen_flash.max(0.38);
        self.hit_stop_pulse = self.hit_stop_pulse.max(0.55);
        self.player.iframe_timer = self.player.iframe_timer.max(0.8);
        self.add_surge_energy(1.25, SURGE_HOLD_COMPLETE);
        self.projectiles.clear();
        self.void_shells.clear();
        self.void_shockwaves.clear();

        // Close the triangle, then discharge from its vertices. Cap the
        // decorative forks separately so a big wave doesn't obscure the pilot.
        let bolt = |start, end| Beam {
            start,
            end,
            life: 0.0,
            max_life: 0.36,
            thickness: 3.6,
            color: [0.42, 1.0, 0.84],
            is_echo: false,
        };
        for i in 0..3 {
            self.beams.push(bolt(nodes[i], nodes[(i + 1) % 3]));
        }
        // The third gate clears the same 1,000 px radius in both populations.
        self.gpu_swarm
            .cut(self.player.pos, self.player.pos, 1000.0, f32::MAX);
        let mut forks = 0;
        for enemy in &mut self.enemies {
            if enemy.hp <= 0.0 || globe_distance(self.player.pos, enemy.pos) > 1000.0 {
                continue;
            }
            if forks < 12 {
                self.beams.push(bolt(nodes[forks % 3], enemy.pos));
                forks += 1;
            }
            self.total_damage_dealt += enemy.hp;
            enemy.hp = 0.0; // let the regular death pass handle XP and cascades
        }
        let locked = self.boss_core_locked();
        if let Some(boss) = self.boss.as_mut().filter(|b| b.state == BossState::Active) {
            self.beams.push(bolt(nodes[2], boss.pos));
            // Completing the route still buys breathing room during a seal.
            boss.stun_timer = boss.stun_timer.max(1.0);
            if !locked {
                let before = boss.hp;
                let hit = boss.max_hp * 0.25;
                if boss.kind == BossKind::Hydra {
                    for lobe in &mut boss.lobe_hp {
                        *lobe = (*lobe - hit / 3.0).max(0.0);
                    }
                    boss.hp = boss.lobe_hp.iter().sum();
                } else {
                    boss.hp = (boss.hp - hit).max(0.0);
                }
                let applied = (before - boss.hp).max(0.0);
                self.credit_boss_damage(applied);
            }
        }
        self.pulses.push(InterferencePulse {
            pos: self.player.pos,
            life: 0.0,
            max_life: 0.65,
            max_radius: 740.0,
            kind: PulseKind::DashBlast,
            damage_multiplier: 0.0,
        });
        // Let the discharge read before the magnet draws the reward home.
        self.drop_xp_burst(self.player.pos, 6, 2 + self.rank / 4, 165.0);
    }
}
