mod entities;
mod game;
mod math;
mod shards;
mod spatial;

use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("{info}").into());
    }));
}

/// GPU instance data for colored, glowing SDF geometry. 9 × f32 = 36 bytes.
/// `shape` selects the GPU SDF silhouette:
/// - `0.0` = soft luminous sphere / aura / particle
/// - `1.0` = rotating faceted crystal diamond (XP radiance gems, shard crystals)
/// - `2.0` = beveled crystalline hexagon (crystal obstacles, shields, mines, brutes)
/// - `3.0` = razor geometric chevron / shard (drones, dashers, umbra)
/// - `4.0` = hollow optical wave ring with chromatic rim (pulses, barrier, shockwaves, telegraphs)
/// - `5.0` = faceted spinning prismatic hero core (player prism)
/// - `6.0` = radiant crystalline starburst / octagon (elites, orbiters, pulsars, bosses)
/// - `7.0` = pilot core, shaded according to the selected archetype
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct CircleInstance {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
    pub glow: f32,
    pub shape: f32,
}

/// Per-frame floating combat popup record. 4 × f32 = 16 bytes.
/// `kind`: 0 = normal hit, 1 = crit / heavy / boss hit, 2 = siphon heal, 3 = shield/boss break.
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct DamagePopup {
    pub x: f32,
    pub y: f32,
    pub value: f32,
    pub kind: f32,
}

/// Per-frame Ghost Sniper Phantom / Aim-Trainer Target record. 10 × f32 = 40 bytes.
/// `kind`: 0 = Flick Duelist, 1 = Track Hunter, 2 = Tri-Clone Sniper, 3 = Boss Weakpoint / Lunar Prism.
/// `ghost_id`: Roster ID into the live Ghost Network (-1.0 for non-ghost boss weakpoint).
/// `flags`: bit 0 = Golden Ace Phantom, bit 1 = Dead-Eye locked, bit 2 = sniper lock imminent (<30% time left).
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct AimTargetInstance {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub kind: f32,
    pub progress: f32,
    pub life_frac: f32,
    pub step: f32,
    pub total: f32,
    pub ghost_id: f32,
    pub flags: f32,
}

/// GPU instance data for a colored, glowing beam (capsule). 10 × f32 = 40 bytes.
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct BeamInstance {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub thickness: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
    pub glow: f32,
}

#[wasm_bindgen]
pub struct Game {
    inner: game::Game,
}

#[wasm_bindgen]
impl Game {
    #[wasm_bindgen(constructor)]
    pub fn new(width: f32, height: f32, seed: u32) -> Game {
        Game {
            inner: game::Game::new(width, height, seed),
        }
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.inner.resize(width, height);
    }

    pub fn set_input(&mut self, x: f32, y: f32) {
        self.inner.set_input(x, y);
    }

    pub fn set_burst_input(&mut self, pressed: bool) {
        self.inner.set_burst_input(pressed);
    }

    pub fn burst_cooldown(&self) -> f32 {
        self.inner.burst_cooldown()
    }

    pub fn burst_active(&self) -> f32 {
        self.inner.burst_active()
    }

    pub fn burst_casts(&self) -> u32 {
        self.inner.burst_casts()
    }

    pub fn cycle_wing(&mut self) {
        self.inner.cycle_wing();
    }

    pub fn wing_role(&self) -> u8 {
        self.inner.wing_role()
    }

    pub fn wing_charge(&self) -> u32 {
        self.inner.wing_charge()
    }

    pub fn wing_level(&self) -> u8 {
        self.inner.wing_level()
    }

    pub fn wing_marks(&self) -> u8 {
        self.inner.wing_marks()
    }

    pub fn wing_triad(&self) -> f32 {
        self.inner.wing_triad()
    }

    pub fn wing_triads(&self) -> u32 {
        self.inner.wing_triads()
    }

    pub fn wing_shield_cd(&self) -> f32 {
        self.inner.wing_shield_cd()
    }

    pub fn wing_vacuum(&self) -> f32 {
        self.inner.wing_vacuum()
    }

    pub fn wing_shots(&self) -> u32 {
        self.inner.wing_shots()
    }

    pub fn wing_blocked(&self) -> f32 {
        self.inner.wing_blocked()
    }

    pub fn wing_repaired(&self) -> f32 {
        self.inner.wing_repaired()
    }

    pub fn wing_gathered(&self) -> u32 {
        self.inner.wing_gathered()
    }

    pub fn wing_angle(&self) -> f32 {
        self.inner.wing_angle()
    }

    pub fn wing_radius(&self) -> f32 {
        self.inner.wing_radius()
    }

    pub fn parries(&self) -> u32 {
        self.inner.parries()
    }

    pub fn set_dash_input(&mut self, pressed: bool) {
        self.inner.set_dash_input(pressed);
    }

    pub fn set_overdrive_input(&mut self, pressed: bool) {
        self.inner.set_overdrive_input(pressed);
    }

    pub fn set_prism_core(&mut self, core_idx: u8) {
        self.inner.set_prism_core(core_idx);
    }

    pub fn prism_core(&self) -> u8 {
        self.inner.prism_core()
    }

    /// Opt into a three-minute Rift Rush before the first simulation tick.
    pub fn enable_blitz(&mut self) {
        self.inner.enable_blitz();
    }

    pub fn blitz_split(&self, index: u8) -> f32 {
        self.inner.blitz_split(index)
    }

    pub fn is_blitz(&self) -> bool {
        self.inner.is_blitz()
    }

    pub fn blitz_left(&self) -> f32 {
        self.inner.blitz_left()
    }

    pub fn blitz_elapsed(&self) -> f32 {
        self.inner.blitz_elapsed()
    }

    pub fn blitz_fighting(&self) -> bool {
        self.inner.blitz_fighting()
    }

    pub fn blitz_refunds(&self) -> u8 {
        self.inner.blitz_refunds()
    }

    pub fn blitz_default(core: u8) -> u8 {
        game::Game::blitz_default(core)
    }

    pub fn blitz_trades(&self) -> u8 {
        self.inner.blitz_trades()
    }

    pub fn blitz_opening(&self) -> i32 {
        self.inner.blitz_opening()
    }

    pub fn enable_rush(&mut self) {
        self.inner.enable_rush();
    }

    pub fn is_rush(&self) -> bool {
        self.inner.is_rush()
    }

    /// Number of completed three-rift routes.
    pub fn rush_links(&self) -> u32 {
        self.inner.rush_links()
    }

    pub fn rush_gold_links(&self) -> u32 {
        self.inner.rush_gold_links()
    }

    pub fn rush_peak_chain(&self) -> u32 {
        self.inner.rush_peak_chain()
    }

    pub fn rush_bonus(&self) -> u32 {
        self.inner.rush_bonus()
    }

    pub fn rift_gold_bonus(&self) -> u32 {
        self.inner.rift_gold_bonus()
    }

    pub fn rift_gold_left(&self) -> f32 {
        self.inner.rift_gold_left()
    }

    pub fn rift_charged(&self) -> bool {
        self.inner.rift_charged()
    }

    pub fn helios_left(&self) -> f32 {
        self.inner.helios_left()
    }

    /// Next target (0..2) or -1 between routes.
    pub fn rift_step(&self) -> i32 {
        self.inner.rift_step()
    }

    pub fn rift_time_left(&self) -> f32 {
        self.inner.rift_time_left()
    }

    /// Absolute CSS pixels before shake, measured from the left of the viewport.
    pub fn rift_x(&self, index: u8) -> f32 {
        self.inner.rift_screen_pos(index).x
    }

    /// Absolute CSS pixels before shake, measured from the top of the viewport.
    pub fn rift_y(&self, index: u8) -> f32 {
        self.inner.rift_screen_pos(index).y
    }

    pub fn rift_radius(&self) -> f32 {
        self.inner.rift_radius()
    }

    pub fn clear_ghost_profiles(&mut self) {
        self.inner.clear_ghost_profiles();
    }

    pub fn register_ghost_profile(
        &mut self,
        id: u32,
        core: u8,
        style: u8,
        peak_rank: u32,
        aim_tier: u32,
        hue: f32,
    ) {
        self.inner
            .register_ghost_profile(id, core, style, peak_rank, aim_tier, hue);
    }

    pub fn set_aim_input(
        &mut self,
        offset_x: f32,
        offset_y: f32,
        active: bool,
        clicked: bool,
        held: bool,
    ) {
        self.inner
            .set_aim_input(offset_x, offset_y, active, clicked, held);
    }

    pub fn player_altitude(&self) -> f32 {
        self.inner.player_altitude()
    }

    pub fn update(&mut self, dt: f32) {
        self.inner.update(dt);
    }

    pub fn camera_x(&self) -> f32 {
        self.inner.camera().x
    }
    pub fn camera_y(&self) -> f32 {
        self.inner.camera().y
    }
    pub fn cam_normal_x(&self) -> f32 {
        self.inner.cam_normal().x
    }
    pub fn cam_normal_y(&self) -> f32 {
        self.inner.cam_normal().y
    }
    pub fn cam_normal_z(&self) -> f32 {
        self.inner.cam_normal().z
    }
    pub fn cam_east_x(&self) -> f32 {
        self.inner.cam_east().x
    }
    pub fn cam_east_y(&self) -> f32 {
        self.inner.cam_east().y
    }
    pub fn cam_east_z(&self) -> f32 {
        self.inner.cam_east().z
    }
    pub fn cam_north_x(&self) -> f32 {
        self.inner.cam_north().x
    }
    pub fn cam_north_y(&self) -> f32 {
        self.inner.cam_north().y
    }
    pub fn cam_north_z(&self) -> f32 {
        self.inner.cam_north().z
    }

    // Zero-copy instance buffers.
    pub fn salvo_count(&self) -> usize {
        self.inner.salvo_count()
    }
    pub fn salvo_offset(&self, lane: usize) -> f32 {
        self.inner.salvo_lane(lane).0
    }
    pub fn salvo_angle(&self, lane: usize) -> f32 {
        self.inner.salvo_lane(lane).1
    }
    pub fn salvo_progress(&self) -> f32 {
        self.inner.salvo_progress()
    }
    pub fn salvo_width(&self) -> f32 {
        self.inner.salvo_width()
    }
    pub fn squads_ptr(&self) -> *const f32 {
        self.inner.squad_data().as_ptr().cast()
    }
    pub fn squads_len(&self) -> usize {
        self.inner.squad_data().len()
    }
    pub fn squad_width(&self) -> usize {
        self.inner.squad_width()
    }
    pub fn set_swarm_active(&mut self, enabled: bool) {
        self.inner.set_swarm_active(enabled);
    }
    pub fn swarm_attacks_ptr(&self) -> *const f32 {
        self.inner.swarm_attacks().as_ptr().cast()
    }
    pub fn swarm_attacks_len(&self) -> usize {
        self.inner.swarm_attacks().len()
    }
    pub fn swarm_shift_x(&self) -> f32 {
        self.inner.swarm_shift().x
    }
    pub fn swarm_shift_y(&self) -> f32 {
        self.inner.swarm_shift().y
    }
    pub fn swarm_feedback(&mut self, kills: u32, contacts: u32, active: u32) {
        self.inner.swarm_feedback(kills, contacts, active);
    }
    pub fn swarm_target(&mut self, x: f32, y: f32) {
        self.inner.swarm_target(x, y);
    }
    // Keep this a JavaScript Number for HUD arithmetic and JSON run records.
    // Exporting the native u64 directly would expose a BigInt.
    pub fn swarm_kills(&self) -> f64 {
        self.inner.swarm_kills() as f64
    }
    pub fn pressure(&self) -> f32 {
        self.inner.pressure()
    }

    pub fn finale_boss(&self) -> u8 {
        self.inner.finale_boss()
    }

    pub fn start_gauntlet_practice(&mut self, star_eater: bool) {
        self.inner.start_gauntlet_practice(star_eater);
    }

    pub fn finale_kills(&self) -> u8 {
        self.inner.finale_kills()
    }

    pub fn convergence_id(&self) -> i32 {
        self.inner.convergence_id()
    }

    pub fn convergence_charge(&self) -> f32 {
        self.inner.convergence_charge()
    }

    pub fn convergence_casts(&self) -> u32 {
        self.inner.convergence_casts()
    }
    pub fn circles_ptr(&self) -> *const CircleInstance {
        self.inner.circles().as_ptr()
    }
    pub fn circles_len(&self) -> usize {
        self.inner.circles().len()
    }
    pub fn beams_ptr(&self) -> *const BeamInstance {
        self.inner.beams().as_ptr()
    }
    pub fn beams_len(&self) -> usize {
        self.inner.beams().len()
    }
    pub fn popups_ptr(&self) -> *const DamagePopup {
        self.inner.popups().as_ptr()
    }
    pub fn popups_len(&self) -> usize {
        self.inner.popups().len()
    }
    pub fn aim_targets_ptr(&self) -> *const AimTargetInstance {
        self.inner.aim_targets().as_ptr()
    }
    pub fn aim_targets_len(&self) -> usize {
        self.inner.aim_targets().len()
    }

    // --- FPS Aim-Trainer telemetry ---

    pub fn aim_tier(&self) -> u32 {
        self.inner.aim_tier()
    }
    pub fn aim_combo(&self) -> u32 {
        self.inner.aim_combo()
    }
    pub fn peak_aim_combo(&self) -> u32 {
        self.inner.peak_aim_combo()
    }
    pub fn aim_hits(&self) -> u32 {
        self.inner.aim_hits()
    }
    pub fn aim_shots(&self) -> u32 {
        self.inner.aim_shots()
    }
    pub fn aim_drills_completed(&self) -> u32 {
        self.inner.aim_drills_completed()
    }
    pub fn aim_tracking_active(&self) -> bool {
        self.inner.aim_tracking_active()
    }
    pub fn aim_track_progress(&self) -> f32 {
        self.inner.aim_track_progress()
    }
    pub fn aim_last_hit_x(&self) -> f32 {
        self.inner.aim_last_hit_camera_pos().x
    }
    pub fn aim_last_hit_y(&self) -> f32 {
        self.inner.aim_last_hit_camera_pos().y
    }
    pub fn aim_has_prev_link(&self) -> bool {
        self.inner.aim_has_prev_link()
    }
    pub fn aim_hovering_target(&self) -> bool {
        self.inner.aim_hovering_target()
    }
    pub fn optical_stacks(&self) -> u32 {
        self.inner.optical_stacks()
    }
    pub fn optical_damage_bonus_pct(&self) -> u32 {
        self.inner.optical_damage_bonus_pct()
    }
    pub fn optical_crit_bonus_pct(&self) -> u32 {
        self.inner.optical_crit_bonus_pct()
    }
    pub fn optical_perk_bits(&self) -> u32 {
        self.inner.optical_perk_bits()
    }
    pub fn surge_tier(&self) -> u32 {
        self.inner.surge_tier()
    }
    pub fn surge_energy_pct(&self) -> f32 {
        self.inner.surge_energy_pct()
    }
    pub fn surge_hold_pct(&self) -> f32 {
        self.inner.surge_hold_pct()
    }
    pub fn surge_peak_tier(&self) -> u32 {
        self.inner.surge_peak_tier()
    }
    pub fn surge_damage_bonus_pct(&self) -> u32 {
        self.inner.surge_damage_bonus_pct()
    }
    pub fn surge_fire_rate_bonus_pct(&self) -> u32 {
        self.inner.surge_fire_rate_bonus_pct()
    }
    pub fn surge_magnet_mult(&self) -> f32 {
        self.inner.surge_magnet_mult()
    }
    pub fn focus_multiplier(&self) -> f32 {
        self.inner.focus_multiplier()
    }
    pub fn overdrive_charge(&self) -> f32 {
        self.inner.overdrive_charge()
    }
    pub fn deadeye_active(&self) -> bool {
        self.inner.deadeye_active()
    }
    pub fn deadeye_timer_pct(&self) -> f32 {
        self.inner.deadeye_timer_pct()
    }
    pub fn deadeye_locks_count(&self) -> u32 {
        self.inner.deadeye_locks_count()
    }
    pub fn ghost_duels_won(&self) -> u32 {
        self.inner.ghost_duels_won()
    }
    pub fn ghost_snipes_taken(&self) -> u32 {
        self.inner.ghost_snipes_taken()
    }
    pub fn active_ghost_id(&self) -> i32 {
        self.inner.active_ghost_id()
    }
    pub fn active_ghost_is_golden(&self) -> bool {
        self.inner.active_ghost_is_golden()
    }
    pub fn dash_distance_px(&self) -> f32 {
        self.inner.dash_distance_px()
    }
    pub fn banish_level_choice(&mut self, slot: u8) {
        self.inner.banish_level_choice(slot);
    }
    pub fn banish_charges(&self) -> u32 {
        self.inner.banish_charges()
    }
    pub fn relic_chest_active(&self) -> bool {
        self.inner.relic_chest_active()
    }
    pub fn overclock_count(&self) -> u32 {
        self.inner.overclock_count()
    }
    pub fn obelisk_active(&self) -> bool {
        self.inner.obelisk_active()
    }
    pub fn obelisk_world_x(&self) -> f32 {
        self.inner.obelisk_camera_pos().x
    }
    pub fn obelisk_world_y(&self) -> f32 {
        self.inner.obelisk_camera_pos().y
    }
    pub fn obelisk_progress(&self) -> f32 {
        self.inner.obelisk_progress()
    }
    pub fn obelisks_captured(&self) -> u32 {
        self.inner.obelisks_captured()
    }

    // --- Combat juice, telemetry & endless mode ---

    pub fn kill_streak(&self) -> u32 {
        self.inner.kill_streak()
    }
    pub fn peak_kill_streak(&self) -> u32 {
        self.inner.peak_kill_streak()
    }
    pub fn kill_streak_timer_pct(&self) -> f32 {
        self.inner.kill_streak_timer_pct()
    }
    pub fn screen_flash(&self) -> f32 {
        self.inner.screen_flash()
    }
    pub fn damage_flash(&self) -> f32 {
        self.inner.damage_flash()
    }
    pub fn hit_stop_pulse(&self) -> f32 {
        self.inner.hit_stop_pulse()
    }
    pub fn total_damage_dealt(&self) -> f32 {
        self.inner.total_damage_dealt()
    }
    pub fn boss_world_x(&self) -> f32 {
        self.inner.boss_camera_pos().x
    }
    pub fn boss_world_y(&self) -> f32 {
        self.inner.boss_camera_pos().y
    }
    pub fn enemy_count(&self) -> u32 {
        self.inner.enemy_count()
    }
    pub fn is_endless(&self) -> bool {
        self.inner.is_endless()
    }
    pub fn continue_endless(&mut self) {
        self.inner.continue_endless();
    }

    // --- Progression / shard queries ---

    pub fn xp(&self) -> u32 {
        self.inner.xp()
    }
    pub fn xp_needed(&self) -> u32 {
        self.inner.xp_needed()
    }
    pub fn rank(&self) -> u32 {
        self.inner.rank()
    }
    pub fn kills_total(&self) -> u32 {
        self.inner.kills_total()
    }
    pub fn seed(&self) -> u32 {
        self.inner.seed()
    }
    pub fn anomaly_id(&self) -> u8 {
        self.inner.anomaly_id()
    }
    pub fn anomaly_charge(&self) -> f32 {
        self.inner.anomaly_charge()
    }
    pub fn is_leveling_up(&self) -> bool {
        self.inner.is_leveling_up()
    }

    /// A fusion's permanent branch. Zero is the base weapon, 1 and 2 are its two paths.
    pub fn ascension(&self, id: u8) -> u8 { self.inner.ascension(id) }
    pub fn traded_weapons(&self) -> u8 { self.inner.traded_weapons() }
    pub fn artifact_bits(&self) -> u32 { self.inner.artifact_bits() }
    pub fn phoenix_spent(&self) -> bool { self.inner.phoenix_spent() }
    pub fn shard_gain(&self) -> u8 { self.inner.shard_gain() }

    /// -1 empty, 0 shard, 1 evolution, 2 overclock, 3 ascension, 4 artifact.
    pub fn level_choice_type(&self, slot: u8) -> i32 {
        self.inner.level_choice_type(slot)
    }

    /// Offer index for the given choice slot, or -1 if empty.
    pub fn level_choice(&self, slot: u8) -> i32 {
        self.inner.level_choice(slot)
    }

    /// The current level (0..6) of the given shard kind index (0..22).
    pub fn inventory_level(&self, kind: u8) -> u8 {
        self.inner.inventory_level(kind)
    }

    pub fn fusion_ingredient(&self, id: u8, slot: u8) -> i32 {
        self.inner.fusion_ingredient(id, slot)
    }

    pub fn fusion_tier(&self, id: u8) -> u8 {
        self.inner.fusion_tier(id)
    }

    pub fn fusion_preview(&self, id: u8, slot: u8) -> u8 {
        self.inner.fusion_preview(id, slot)
    }

    pub fn can_focus_fusion(&self, id: u8) -> bool {
        self.inner.focusable(id as usize)
    }

    pub fn fusion_focus(&self) -> i32 {
        self.inner.fusion_focus()
    }

    pub fn focus_fusion(&mut self, id: i32) {
        self.inner.focus_fusion(id);
    }
    /// Bitmask: bit i set if SYNERGIES[i] is fully active (both shards ≥ 3).
    pub fn active_synergy_bits(&self) -> u32 {
        self.inner.active_synergy_bits()
    }
    /// Bitmask: bit i set if SYNERGIES[i] is near-active (one shard ≥ 3, the other ≥ 1).
    pub fn near_synergy_bits(&self) -> u32 {
        self.inner.near_synergy_bits()
    }
    pub fn active_evolution_bits(&self) -> u32 {
        self.inner.active_evolution_bits()
    }

    /// Commit a level-up choice by slot (0..3). No-op outside of a pause.
    pub fn select_shard(&mut self, slot: u8) {
        self.inner.select_shard(slot);
    }

    // --- Health / death ---

    pub fn hp(&self) -> f32 {
        self.inner.hp()
    }
    pub fn max_hp(&self) -> f32 {
        self.inner.max_hp()
    }
    pub fn barrier_hp(&self) -> f32 {
        self.inner.barrier_hp()
    }
    pub fn barrier_max(&self) -> f32 {
        self.inner.barrier_max()
    }
    pub fn is_dead(&self) -> bool {
        self.inner.is_dead()
    }
    pub fn score(&self) -> u32 {
        self.inner.score()
    }
    pub fn restart(&mut self) {
        self.inner.restart();
    }

    // --- Screen shake ---

    pub fn shake_x(&self) -> f32 {
        self.inner.shake_x()
    }
    pub fn shake_y(&self) -> f32 {
        self.inner.shake_y()
    }

    // --- Timer / wave ---

    pub fn timer(&self) -> f32 {
        self.inner.timer()
    }
    pub fn wave(&self) -> u32 {
        self.inner.wave()
    }

    pub fn dash_cooldown_pct(&self) -> f32 {
        self.inner.dash_cooldown_pct()
    }

    pub fn wave_clear_timer(&self) -> f32 {
        self.inner.wave_clear_timer()
    }

    pub fn is_victory(&self) -> bool {
        self.inner.is_victory()
    }

    pub fn boss_active(&self) -> bool {
        self.inner.boss_active()
    }

    pub fn boss_trial_phase(&self) -> u8 {
        self.inner.boss_trial_phase()
    }

    pub fn boss_trial_round(&self) -> u8 {
        self.inner.boss_trial_round()
    }

    pub fn boss_trial_rounds(&self) -> u8 {
        self.inner.boss_trial_rounds()
    }

    pub fn boss_trial_left(&self) -> f32 {
        self.inner.boss_trial_left()
    }

    pub fn boss_trial_progress(&self) -> f32 {
        self.inner.boss_trial_progress()
    }

    pub fn boss_trial_safe(&self) -> bool {
        self.inner.boss_trial_safe()
    }

    pub fn boss_zone_x(&self, index: u8) -> f32 {
        self.inner.boss_sanctuary(index).center.x
    }

    pub fn boss_zone_y(&self, index: u8) -> f32 {
        self.inner.boss_sanctuary(index).center.y
    }

    pub fn boss_zone_radius(&self, index: u8) -> f32 {
        self.inner.boss_sanctuary(index).radius
    }

    pub fn boss_zone_inner(&self, index: u8) -> f32 {
        self.inner.boss_sanctuary(index).inner
    }

    pub fn boss_kind_index(&self) -> i32 {
        self.inner.boss_kind_index()
    }

    pub fn boss_hp_pct(&self) -> f32 {
        self.inner.boss_hp_pct()
    }

    pub fn arena_radius(&self) -> f32 {
        self.inner.arena_radius()
    }

    // --- Level-up skip ---

    pub fn skip_level_up(&mut self) {
        self.inner.skip_level_up();
    }
    pub fn reroll_level_up(&mut self) {
        self.inner.reroll_level_up();
    }
    pub fn reroll_charges(&self) -> u32 {
        self.inner.reroll_charges()
    }

    // --- Run telemetry ---

    pub fn damage_taken(&self) -> f32 {
        self.inner.damage_taken()
    }
    pub fn barrier_absorbed(&self) -> f32 {
        self.inner.barrier_absorbed()
    }
    pub fn gems_collected(&self) -> u32 {
        self.inner.gems_collected()
    }
    pub fn kills_by_kind(&self, kind_idx: u8) -> u32 {
        self.inner.kills_by_kind(kind_idx)
    }
    pub fn peak_rank(&self) -> u32 {
        self.inner.peak_rank()
    }
    pub fn boss_kills_count(&self) -> u32 {
        self.inner.boss_kills_count()
    }
    pub fn damage_by_source(&self, source_idx: u8) -> f32 {
        self.inner.damage_by_source(source_idx)
    }
    pub fn death_cause(&self) -> i32 {
        self.inner.death_cause()
    }
    pub fn rank_at_minute(&self, minute_idx: u8) -> u32 {
        self.inner.rank_at_minute(minute_idx)
    }
    pub fn upgrade_pick_count(&self) -> u32 {
        self.inner.upgrade_pick_count()
    }
    pub fn upgrade_pick_type(&self, pick_idx: u32) -> i32 {
        self.inner.upgrade_pick_type(pick_idx)
    }
    pub fn upgrade_pick_index(&self, pick_idx: u32) -> i32 {
        self.inner.upgrade_pick_index(pick_idx)
    }
    pub fn upgrade_pick_time(&self, pick_idx: u32) -> f32 {
        self.inner.upgrade_pick_time(pick_idx)
    }
    pub fn skip_count(&self) -> u32 {
        self.inner.skip_count()
    }
    pub fn reroll_count(&self) -> u32 {
        self.inner.reroll_count()
    }
    pub fn synergy_time(&self, synergy_idx: u8) -> f32 {
        self.inner.synergy_time(synergy_idx)
    }
    pub fn max_enemies_observed(&self) -> u32 {
        self.inner.max_enemies_observed()
    }
    pub fn max_circles_observed(&self) -> u32 {
        self.inner.max_circles_observed()
    }
    pub fn max_beams_observed(&self) -> u32 {
        self.inner.max_beams_observed()
    }

    // --- Per-frame audio events ---

    pub fn audio_beam_count(&self) -> u32 {
        self.inner.audio_beam_count()
    }
    pub fn audio_kill_count(&self) -> u32 {
        self.inner.audio_kill_count()
    }
    pub fn audio_gem_count(&self) -> u32 {
        self.inner.audio_gem_count()
    }
    pub fn audio_event_bits(&self) -> u32 {
        self.inner.audio_event_bits()
    }
}
