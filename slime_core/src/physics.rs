//! `#![no_std]`, zero-`alloc`, zero-division fixed-point 2D circle physics engine.
//!
//! Heavily optimized for the 16.78 MHz GBA ARM7TDMI CPU (no FPU, no hardware divider, no CLZ):
//! - Hot physics loops compile as 32-bit ARM inside zero-waitstate IWRAM (`.iwram.physics`).
//! - X-axis Sort-and-Sweep broadphase (insertion sort on `x - r`) cuts pair checks 4x-6x.
//! - 1-multiply Newton-Raphson distance + Q4 reciprocal & mass-ratio LUTs eliminate both
//!   divisions AND `isqrt` loops on 99% of contacts.
//! - Single impulse/merge pass with extra position sweeps only for compressed piles.

use crate::fruits::{
    fruit_def, isqrt_u32, DOUBLE_CROWN_BONUS, FP_ONE, FP_SHIFT, FRUITS, INV_DIST_Q4, INV_RSUM_Q4,
    MASS_RATIO_LUT, MAX_DIST_Q4, MAX_RSUM_PX, MAX_SPAWN_TIER, MAX_TIER, NUM_TIERS,
};
use crate::rng::XorShift32;
use crate::save::{SavedFruit, SavedRun};

/// Interior cauldron dimensions in whole pixels (`208 x 120` px inside iron walls).
pub const JAR_WIDTH_PX: i32 = 208;
pub const JAR_HEIGHT_PX: i32 = 120;

pub const JAR_WIDTH_FP: i32 = JAR_WIDTH_PX << FP_SHIFT;
pub const JAR_HEIGHT_FP: i32 = JAR_HEIGHT_PX << FP_SHIFT;

/// Dropper spawn height above the cauldron rim (local Y = -7 px -> screen Y = 25 px).
pub const DROP_SPAWN_Y_FP: i32 = -7 << FP_SHIFT;

/// Overflow danger threshold (local jar Y = 6 px; top edge above this counts as overflowing).
pub const DANGER_LINE_Y_FP: i32 = 6 << FP_SHIFT;

/// Maximum simultaneous slimes inside the cauldron (packed dense array).
pub const MAX_FRUITS: usize = 40;

/// Maximum merge events emitted in a single frame.
pub const MAX_MERGE_EVENTS: usize = 6;

/// Sentinel tier marking a body deleted during a merge before end-of-pass compaction.
const DEAD_TIER: u8 = 0xFF;

/// Physics tuning constants.
const GRAVITY_FP: i32 = 64; // 0.25 px/frame^2
const MAX_SPEED_FP: i32 = 896; // 3.5 px/frame cap (<< 10 px min diameter, zero tunneling)
const RESTITUTION_NUM: i32 = 48; // lively jelly bounce (~0.19)
const BOUNCE_VEL_THRESHOLD: i32 = 170; // bouncy drops, quiet resting contacts
const MERGE_TOUCH_PAD_FP: i32 = 88; // slight magnetic touch forgiveness (~0.34 px)
/// The outer fifth of the smaller slime can compress, up to three pixels.
/// The remainder is a firm core that keeps a trapped pip from disappearing.
#[inline(always)]
fn give_fp(r_a_px: i32, r_b_px: i32) -> i32 {
    (r_a_px.min(r_b_px) * 51).min(3 * FP_ONE)
}
/// Recheck the pile when a pair needs more than half a pixel of separation.
const DEEP_CONTACT_FP: i32 = FP_ONE / 2;
/// Consecutive truly-still frames before a supported slime enters zero-jitter sleep (~0.30s).
const SLEEP_THRESHOLD_FRAMES: u8 = 18;
/// Sub-pixel hysteresis deadband (~0.625 px) preventing +/-1px boundary flicker while settling.
const RENDER_HYSTERESIS_FP: i32 = 160;
/// Angular units per pixel of rolling travel, 65536 / (2πr), rounded at compile time.
const ROLL_PER_PX: [i32; NUM_TIERS] = {
    let mut rates = [0; NUM_TIERS];
    let mut i = 0;
    while i < NUM_TIERS {
        let r = FRUITS[i].radius_px;
        rates[i] = (10430 + r / 2) / r;
        i += 1;
    }
    rates
};
const SQUISH_IMPACT_FP: i32 = FP_ONE * 3 / 2;
/// Vertical compression in Q8, followed by a smaller stretch and settling wobble.
const SQUISH: [i32; 11] = [0, 5, 9, 4, -10, -20, -16, 0, 24, 40, 32];
const SQUISH_FRAMES: u8 = (SQUISH.len() - 1) as u8;

pub const DROP_COOLDOWN_FRAMES: u8 = 22;
pub const SPAWN_GRACE_FRAMES: u8 = 55;
pub const DANGER_LIMIT_FRAMES: u16 = 135;
pub const COMBO_WINDOW_FRAMES: u8 = 50;

/// Dropper horizontal speed in Q8.8 px/frame (normal vs precision slow-aim).
pub const DROPPER_SPEED_FAST_FP: i32 = 560; // ~2.19 px/frame across 208 px cauldron
pub const DROPPER_SPEED_SLOW_FP: i32 = 180; // ~0.70 px/frame

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FruitBody {
    pub tier: u8,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    /// Hysteresis-filtered screen pixel coords (prevents +/-1px sub-pixel flicker!).
    pub render_x_px: i16,
    pub render_y_px: i16,
    /// Pre-step coordinates for accurate sleep detection across sort-and-sweep reordering.
    prev_x: i32,
    prev_y: i32,
    /// Clockwise orientation in 1/65536 turns and angular velocity per frame.
    pub angle: u16,
    pub omega: i16,
    /// Frames remaining before this piece can trigger the top overflow danger line.
    pub grace: u8,
    /// Brief post-merge visual pop timer (small vertical bounce highlight).
    pub pop_timer: u8,
    squish_timer: u8,
    /// Strongest load along each axis this frame and the eased shape, all Q8.
    load_x: u8,
    load_y: u8,
    strain: i8,
    /// Tracks whether this dropped piece has already played its soft landing tap.
    pub has_landed: bool,
    /// Consecutive calm frames while supported; >= `SLEEP_THRESHOLD_FRAMES` sleeps cleanly.
    pub calm_frames: u8,
    /// True when resting on the cauldron floor or on top of another slime.
    pub supported: bool,
    /// Internal guard so a piece merges at most once per frame.
    pub(crate) merged_this_step: bool,
}

impl FruitBody {
    pub const EMPTY: Self = Self {
        tier: 0,
        x: 0,
        y: 0,
        vx: 0,
        vy: 0,
        render_x_px: 0,
        render_y_px: 0,
        prev_x: 0,
        prev_y: 0,
        angle: 0,
        omega: 0,
        grace: 0,
        pop_timer: 0,
        squish_timer: 0,
        load_x: 0,
        load_y: 0,
        strain: 0,
        has_landed: true,
        calm_frames: 0,
        supported: false,
        merged_this_step: false,
    };

    #[inline]
    pub fn is_sleeping(&self) -> bool {
        self.supported && self.calm_frames >= SLEEP_THRESHOLD_FRAMES
    }

    #[inline]
    pub fn wake(&mut self) {
        self.calm_frames = 0;
    }

    #[inline]
    pub fn radius_fp(&self) -> i32 {
        fruit_def(self.tier).radius_fp()
    }

    #[inline]
    pub fn squish_fp(&self) -> i32 {
        (SQUISH[self.squish_timer as usize] + self.strain as i32).clamp(-36, 52)
    }

    #[inline(always)]
    fn update_shape(&mut self) {
        // Ease into a sustained squeeze and slowly round out when unloaded.
        // Ignore small changes in the contact normals in a settling pile.
        let target = self.load_y as i32 - self.load_x as i32;
        let delta = target - self.strain as i32;
        if delta.abs() >= 4 || target == 0 {
            self.strain += delta.clamp(-4, 4) as i8;
        }
    }

    /// Measure travel after collision correction, including motion down other slimes.
    /// Keep some spin when leaving a slope, and freeze the final pose at rest.
    #[inline(always)]
    fn update_roll(&mut self) {
        if self.is_sleeping() {
            self.omega = 0;
            return;
        }
        self.omega = if self.supported {
            let dx = (self.x - self.prev_x).clamp(-MAX_SPEED_FP, MAX_SPEED_FP);
            if dx.abs() < 8 {
                0
            } else {
                ((dx * ROLL_PER_PX[self.tier as usize] + FP_ONE / 2) >> FP_SHIFT) as i16
            }
        } else {
            (self.omega as i32 * 63 / 64) as i16
        };
        self.angle = self.angle.wrapping_add_signed(self.omega);
    }

    #[inline(always)]
    pub fn sync_render_pos(&mut self) {
        let rx_fp = (self.render_x_px as i32) << FP_SHIFT;
        let ry_fp = (self.render_y_px as i32) << FP_SHIFT;
        if (self.x - rx_fp).abs() >= RENDER_HYSTERESIS_FP {
            self.render_x_px = ((self.x + (FP_ONE >> 1)) >> FP_SHIFT) as i16;
        }
        if (self.y - ry_fp).abs() >= RENDER_HYSTERESIS_FP {
            self.render_y_px = ((self.y + (FP_ONE >> 1)) >> FP_SHIFT) as i16;
        }
    }

    #[inline]
    pub fn x_px(&self) -> i32 {
        self.render_x_px as i32
    }

    #[inline]
    pub fn y_px(&self) -> i32 {
        self.render_y_px as i32
    }
}

/// Emitted whenever two same-tier slimes merge (or two King Slimes double-pop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeEvent {
    pub x_px: i32,
    pub y_px: i32,
    /// Resulting tier (`1..=10`), or `11` (`NUM_TIERS as u8`) for Double King Slime Pop!
    pub new_tier: u8,
    pub points_gained: u32,
    pub combo: u16,
    pub is_double_crown: bool,
}

impl MergeEvent {
    pub const EMPTY: Self = Self {
        x_px: 0,
        y_px: 0,
        new_tier: 0,
        points_gained: 0,
        combo: 0,
        is_double_crown: false,
    };
}

/// Summary of events produced by a single 60 FPS simulation step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepOutcome {
    pub merges: [MergeEvent; MAX_MERGE_EVENTS],
    pub merge_count: u8,
    pub points_gained: u32,
    /// True only when a freshly dropped piece makes its first solid landing contact.
    pub first_landed: bool,
    pub new_high_score: bool,
    pub became_game_over: bool,
    pub danger_active: bool,
}

impl StepOutcome {
    pub const EMPTY: Self = Self {
        merges: [MergeEvent::EMPTY; MAX_MERGE_EVENTS],
        merge_count: 0,
        points_gained: 0,
        first_landed: false,
        new_high_score: false,
        became_game_over: false,
        danger_active: false,
    };

    #[inline]
    pub fn merge_slice(&self) -> &[MergeEvent] {
        &self.merges[..self.merge_count as usize]
    }
}

/// Fast Q4 distance approximation for colliding circles with known `r_sum_px`:
/// Uses a single-multiply Newton-Raphson step (`dist ~= (R + d2/R) / 2`) for 99% of contacts,
/// falling back to `isqrt_u32` only on deep overlaps (`d^2 < R^2 / 2`).
#[inline(always)]
fn fast_dist_q4(dist_sq4: u32, r_sum_px: usize, r_sum4: i32, r_sum4_sq: u32) -> usize {
    if dist_sq4 >= (r_sum4_sq >> 1) {
        let inv_r = INV_RSUM_Q4[r_sum_px.min(MAX_RSUM_PX)] as u32;
        let q = (dist_sq4 * inv_r) >> 16;
        (((r_sum4 as u32) + q) >> 1).min(MAX_DIST_Q4 as u32) as usize
    } else {
        (isqrt_u32(dist_sq4) as usize).min(MAX_DIST_Q4)
    }
}

#[derive(Debug, Clone)]
pub struct GameState {
    /// Packed dense storage of active slimes (`fruits[..fruit_count]`), kept X-sorted.
    pub fruits: [FruitBody; MAX_FRUITS],
    pub fruit_count: usize,
    pub current_tier: u8,
    pub next_tier: u8,
    /// Dropper horizontal center in Q8.8 local jar coordinates.
    pub dropper_x: i32,
    pub drop_cooldown: u8,
    pub score: u32,
    pub high_score: u32,
    pub merges: u32,
    pub crowns: u32,
    pub max_tier: u8,
    pub drops: u32,
    pub combo: u16,
    pub combo_timer: u8,
    pub best_combo: u16,
    pub danger_timer: u16,
    pub game_over: bool,
    pub rng: XorShift32,
}

impl GameState {
    pub fn new(seed: u32, high_score: u32) -> Self {
        let mut rng = XorShift32::new(seed);
        let current_tier = (rng.next_range(3)) as u8;
        let next_tier = (rng.next_range(3)) as u8;
        let mut state = Self {
            fruits: [FruitBody::EMPTY; MAX_FRUITS],
            fruit_count: 0,
            current_tier,
            next_tier,
            dropper_x: JAR_WIDTH_FP / 2,
            drop_cooldown: 0,
            score: 0,
            high_score,
            merges: 0,
            crowns: 0,
            max_tier: current_tier.max(next_tier),
            drops: 0,
            combo: 0,
            combo_timer: 0,
            best_combo: 0,
            danger_timer: 0,
            game_over: false,
            rng,
        };
        state.clamp_dropper_x();
        state
    }

    #[inline]
    pub fn active_fruits(&self) -> &[FruitBody] {
        &self.fruits[..self.fruit_count]
    }

    #[inline]
    pub fn fruit_count(&self) -> usize {
        self.fruit_count
    }

    #[inline]
    pub fn push_fruit(&mut self, body: FruitBody) -> bool {
        if self.fruit_count >= MAX_FRUITS {
            return false;
        }
        self.fruits[self.fruit_count] = body;
        self.fruit_count += 1;
        true
    }

    #[inline]
    pub fn dropper_x_px(&self) -> i32 {
        (self.dropper_x + (FP_ONE >> 1)) >> FP_SHIFT
    }

    pub fn clamp_dropper_x(&mut self) {
        let r = fruit_def(self.current_tier).radius_fp();
        let min_x = r + FP_ONE;
        let max_x = JAR_WIDTH_FP - r - FP_ONE;
        self.dropper_x = self.dropper_x.clamp(min_x, max_x);
    }

    pub fn move_dropper(&mut self, dir: i8, slow: bool) {
        if self.game_over || dir == 0 {
            return;
        }
        let speed = if slow {
            DROPPER_SPEED_SLOW_FP
        } else {
            DROPPER_SPEED_FAST_FP
        };
        self.dropper_x += (dir as i32) * speed;
        self.clamp_dropper_x();
    }

    pub fn can_drop(&self) -> bool {
        !self.game_over && self.drop_cooldown == 0 && self.fruit_count < MAX_FRUITS
    }

    pub fn drop_current(&mut self) -> Option<u8> {
        if !self.can_drop() {
            return None;
        }
        let tier = self.current_tier;

        let jitter = (self.rng.next_range(33) as i32) - 16;
        let r = fruit_def(tier).radius_fp();
        let spawn_x = (self.dropper_x + jitter).clamp(r, JAR_WIDTH_FP - r);

        self.push_fruit(FruitBody {
            tier,
            x: spawn_x,
            y: DROP_SPAWN_Y_FP,
            vx: 0,
            vy: 64,
            render_x_px: ((spawn_x + (FP_ONE >> 1)) >> FP_SHIFT) as i16,
            render_y_px: ((DROP_SPAWN_Y_FP + (FP_ONE >> 1)) >> FP_SHIFT) as i16,
            prev_x: spawn_x,
            prev_y: DROP_SPAWN_Y_FP,
            grace: SPAWN_GRACE_FRAMES,
            has_landed: false,
            ..FruitBody::EMPTY
        });

        self.drops = self.drops.saturating_add(1);
        self.max_tier = self.max_tier.max(tier);
        self.drop_cooldown = DROP_COOLDOWN_FRAMES;

        self.current_tier = self.next_tier;
        self.next_tier = self.roll_spawn_tier();
        self.clamp_dropper_x();

        Some(tier)
    }

    fn roll_spawn_tier(&mut self) -> u8 {
        let max_allowed: usize = if self.drops < 3 {
            2
        } else if self.drops < 6 {
            3
        } else {
            MAX_SPAWN_TIER as usize
        };

        let mut total_w: u32 = 0;
        for t in 0..=max_allowed {
            total_w += fruit_def(t as u8).spawn_weight as u32;
        }
        let mut roll = self.rng.next_range(total_w);
        for t in 0..=max_allowed {
            let w = fruit_def(t as u8).spawn_weight as u32;
            if roll < w {
                return t as u8;
            }
            roll -= w;
        }
        0
    }

    /// Computes local cauldron Y pixel where a slime dropped at `dropper_x` will first touch
    /// either the floor or an existing slime (pure 32-bit integer math).
    pub fn aim_landing_y_px(&self) -> i32 {
        let r_px = fruit_def(self.current_tier).radius_px;
        let x0_px = self.dropper_x_px();
        let mut best_y = JAR_HEIGHT_PX - r_px;

        for f in &self.fruits[..self.fruit_count] {
            let fr = fruit_def(f.tier).radius_px;
            let fx = f.x_px();
            let dx = x0_px - fx;
            let r_sum = r_px + fr;
            if dx.abs() < r_sum {
                let rem = (r_sum * r_sum - dx * dx).max(0) as u32;
                let dy = isqrt_u32(rem) as i32;
                let hit_y = f.y_px() - dy;
                if hit_y > -12 && hit_y < best_y {
                    best_y = hit_y;
                }
            }
        }

        best_y.clamp(0, JAR_HEIGHT_PX)
    }

    /// Insertion-sorts active slimes by left edge (`x - r`) in O(N) on nearly sorted frames.
    #[cfg_attr(target_arch = "arm", link_section = ".iwram.physics")]
    #[cfg_attr(target_arch = "arm", instruction_set(arm::a32))]
    fn sort_by_left_edge(&mut self) {
        let n = self.fruit_count;
        if n <= 1 {
            return;
        }
        let mut last_left = self.fruits[0].x - self.fruits[0].radius_fp();
        for i in 1..n {
            let key_left = self.fruits[i].x - self.fruits[i].radius_fp();
            if key_left >= last_left {
                last_left = key_left;
                continue;
            }
            let key = self.fruits[i];
            let mut j = i;
            while j > 0 {
                let prev = &self.fruits[j - 1];
                let prev_left = prev.x - prev.radius_fp();
                if prev_left <= key_left {
                    break;
                }
                self.fruits[j] = *prev;
                j -= 1;
            }
            self.fruits[j] = key;
        }
    }

    /// Removes any bodies marked `DEAD_TIER` after a merge pass while preserving sort order.
    #[inline]
    fn compact_dead(&mut self) {
        let mut write = 0usize;
        for read in 0..self.fruit_count {
            if self.fruits[read].tier != DEAD_TIER {
                if write != read {
                    self.fruits[write] = self.fruits[read];
                }
                write += 1;
            }
        }
        self.fruit_count = write;
    }

    /// Enforces cauldron wall and floor bounds (zeroing downward floor velocity to kill stack bounce).
    #[cfg_attr(target_arch = "arm", link_section = ".iwram.physics")]
    #[cfg_attr(target_arch = "arm", instruction_set(arm::a32))]
    fn clamp_walls_only(&mut self) {
        for f in &mut self.fruits[..self.fruit_count] {
            let r = fruit_def(f.tier).radius_fp();
            if f.x < r {
                f.x = r;
                if f.vx < 0 {
                    f.vx = 0;
                }
            } else if f.x > JAR_WIDTH_FP - r {
                f.x = JAR_WIDTH_FP - r;
                if f.vx > 0 {
                    f.vx = 0;
                }
            }
            let max_y = JAR_HEIGHT_FP - r;
            if f.y >= max_y - 24 {
                f.supported = true;
            }
            if f.y > max_y {
                f.y = max_y;
                if f.vy > 0 {
                    f.vy = 0;
                }
            }
        }
    }

    /// Wakes all slimes (called on any merge so slimes above removed bodies fall naturally).
    #[inline]
    fn wake_all(&mut self) {
        for f in &mut self.fruits[..self.fruit_count] {
            f.calm_frames = 0;
        }
    }

    /// Advances the entire physics simulation by 1 frame (1/60 s), compiled as 32-bit ARM in IWRAM.
    #[cfg_attr(target_arch = "arm", link_section = ".iwram.physics")]
    #[cfg_attr(target_arch = "arm", instruction_set(arm::a32))]
    pub fn step_frame(&mut self) -> StepOutcome {
        let mut out = StepOutcome::EMPTY;
        if self.game_over {
            return out;
        }

        if self.drop_cooldown > 0 {
            self.drop_cooldown -= 1;
        }
        if self.combo_timer > 0 {
            self.combo_timer -= 1;
            if self.combo_timer == 0 {
                self.combo = 0;
            }
        }

        let prev_high = self.high_score;

        // 1. Timers, damping, gravity, velocity integration, and wall/floor collision.
        for f in &mut self.fruits[..self.fruit_count] {
            f.prev_x = f.x;
            f.prev_y = f.y;
            f.grace = f.grace.saturating_sub(1);
            f.pop_timer = f.pop_timer.saturating_sub(1);
            f.squish_timer = f.squish_timer.saturating_sub(1);
            f.load_x = 0;
            f.load_y = 0;
            f.merged_this_step = false;

            if f.is_sleeping() {
                f.vx = 0;
                f.vy = 0;
                continue;
            }

            f.supported = false;

            // Light air damping so slimes glide and roll freely into pockets.
            f.vx = (f.vx * 252) >> 8;
            f.vy = (f.vy * 254) >> 8;
            if f.vx.abs() < 4 {
                f.vx = 0;
            }

            f.vy = (f.vy + GRAVITY_FP).clamp(-MAX_SPEED_FP, MAX_SPEED_FP);
            f.vx = f.vx.clamp(-MAX_SPEED_FP, MAX_SPEED_FP);

            f.x += f.vx;
            f.y += f.vy;

            let r = fruit_def(f.tier).radius_fp();

            if f.x < r {
                f.x = r;
                if f.vx < 0 {
                    f.vx = if -f.vx > BOUNCE_VEL_THRESHOLD {
                        -(f.vx * RESTITUTION_NUM) >> 8
                    } else {
                        0
                    };
                }
            } else if f.x > JAR_WIDTH_FP - r {
                f.x = JAR_WIDTH_FP - r;
                if f.vx > 0 {
                    f.vx = if f.vx > BOUNCE_VEL_THRESHOLD {
                        -(f.vx * RESTITUTION_NUM) >> 8
                    } else {
                        0
                    };
                }
            }

            let max_y = JAR_HEIGHT_FP - r;
            if f.y >= max_y - 16 {
                f.supported = true;
            }
            if f.y > max_y {
                f.y = max_y;
                if f.vy > 0 {
                    if f.vy > SQUISH_IMPACT_FP {
                        f.squish_timer = SQUISH_FRAMES;
                    }
                    if !f.has_landed {
                        f.has_landed = true;
                        if f.vy > 220 {
                            out.first_landed = true;
                        }
                    }
                    f.vy = if f.vy > BOUNCE_VEL_THRESHOLD {
                        -(f.vy * RESTITUTION_NUM) >> 8
                    } else {
                        0
                    };
                }
                f.vx = (f.vx * 244) >> 8;
            }
        }

        // 2. Sort-and-Sweep Impulse + Merge pass (skips sleeping-sleeping pairs!).
        self.sort_by_left_edge();
        let had_merges = self.solve_pairs_impulse(&mut out);
        if had_merges {
            self.compact_dead();
            self.wake_all();
        }
        self.clamp_walls_only();

        // 3. A correction can squeeze the next pair in a packed row. Only
        // repeat the sweep while there are still substantial overlaps.
        // Budget two passes on a full board to keep aiming responsive. A
        // smaller pile can afford a third pass after a deep collision.
        let passes = if self.fruit_count >= 30 { 2 } else { 3 };
        for pass in 0..passes {
            self.sort_by_left_edge();
            if !self.solve_pairs_position_only(pass == 0) {
                break;
            }
        }
        self.clamp_walls_only();

        // 4. Update sleep timers (only when genuinely stopped, never killing slow rolls!).
        let mut overflowing = false;
        for f in &mut self.fruits[..self.fruit_count] {
            if !had_merges {
                let moved = (f.x - f.prev_x).abs() + (f.y - f.prev_y).abs();
                // A stack can absorb most of a downward step through position
                // correction. Don't carry that blocked speed into the next hit.
                if f.supported {
                    f.vy = f.vy.min((f.y - f.prev_y).max(0));
                }
                if f.supported && moved < 72 && f.vx.abs() < 96 {
                    f.calm_frames = f.calm_frames.saturating_add(1).min(SLEEP_THRESHOLD_FRAMES);
                    if f.calm_frames >= 8 {
                        // Gentle settle damping only after already virtually motionless for 8 frames.
                        f.vx = (f.vx * 168) >> 8;
                        f.vy = (f.vy * 168) >> 8;
                    }
                    if f.is_sleeping() {
                        f.vx = 0;
                        f.vy = 0;
                    }
                } else {
                    f.calm_frames = 0;
                }
            }
            f.update_roll();
            f.update_shape();
            f.sync_render_pos();

            if f.grace == 0 && (f.y - fruit_def(f.tier).radius_fp()) < DANGER_LINE_Y_FP {
                overflowing = true;
            }
        }

        if overflowing {
            self.danger_timer = self.danger_timer.saturating_add(1);
            out.danger_active = true;
            if self.danger_timer >= DANGER_LIMIT_FRAMES {
                self.game_over = true;
                out.became_game_over = true;
            }
        } else {
            self.danger_timer = self.danger_timer.saturating_sub(3);
            out.danger_active = self.danger_timer > 0;
        }

        if self.score > self.high_score {
            self.high_score = self.score;
        }
        out.new_high_score = self.high_score > prev_high;

        out
    }

    /// Full impulse + friction + same-tier merge pass using X-axis Sort-and-Sweep.
    /// Returns `true` if any body was marked `DEAD_TIER` and needs compaction.
    #[cfg_attr(target_arch = "arm", link_section = ".iwram.physics")]
    #[cfg_attr(target_arch = "arm", instruction_set(arm::a32))]
    fn solve_pairs_impulse(&mut self, out: &mut StepOutcome) -> bool {
        let n = self.fruit_count;
        let mut any_dead = false;

        for i in 0..n {
            let mut a = self.fruits[i];
            if a.tier == DEAD_TIER {
                continue;
            }
            let mut r_a_px = fruit_def(a.tier).radius_px;
            let mut r_a = r_a_px << FP_SHIFT;
            let mut right_a = a.x + r_a + MERGE_TOUCH_PAD_FP;

            for j in (i + 1)..n {
                let b = &self.fruits[j];
                if b.tier == DEAD_TIER {
                    continue;
                }
                let r_b_px = fruit_def(b.tier).radius_px;
                let r_b = r_b_px << FP_SHIFT;

                // Sort-and-sweep early exit: since `fruits` is sorted by `x - r`, once `b`'s
                // left edge passes `a`'s right edge, NO further `j` can overlap `a`!
                if b.x - r_b >= right_a {
                    break;
                }

                // Skip resting sleeping-sleeping pairs unless same-tier (never miss a merge!).
                let same_tier = a.tier == b.tier;
                if a.is_sleeping() && b.is_sleeping() && !same_tier {
                    continue;
                }

                let r_sum_px = (r_a_px + r_b_px) as usize;
                let r_sum = r_a + r_b;
                let check_lim = r_sum + MERGE_TOUCH_PAD_FP;

                let dy = b.y - a.y;
                if dy.abs() >= check_lim {
                    continue;
                }
                let dx = b.x - a.x;
                if dx.abs() >= check_lim {
                    continue;
                }

                let dx4 = dx >> 4;
                let dy4 = dy >> 4;
                let dist_sq4 = (dx4 * dx4 + dy4 * dy4) as u32;
                let lim4 = check_lim >> 4;
                if dist_sq4 >= (lim4 * lim4) as u32 {
                    continue;
                }

                // Same-tier merge!
                if same_tier && !a.merged_this_step && !b.merged_this_step {
                    any_dead = true;
                    let a_survived = self.perform_merge(i, j, a, *b, out);
                    if a_survived {
                        a = self.fruits[i];
                        r_a_px = fruit_def(a.tier).radius_px;
                        r_a = r_a_px << FP_SHIFT;
                        right_a = a.x + r_a + MERGE_TOUCH_PAD_FP;
                        continue;
                    } else {
                        a.tier = DEAD_TIER;
                        break;
                    }
                }

                // Non-merging circle collision (plus 1px vertical support detection so cleanly
                // touching slimes at exact `dist == r_sum` stay marked `supported`!).
                let r_sum4 = r_sum >> 4;
                let r_sum4_sq = (r_sum4 * r_sum4) as u32;
                if dist_sq4 >= r_sum4_sq {
                    let touch4 = r_sum4 + 16;
                    if dist_sq4 <= (touch4 * touch4) as u32 {
                        if dy > (r_sum >> 2) {
                            a.supported = true;
                        } else if dy < -(r_sum >> 2) {
                            self.fruits[j].supported = true;
                        }
                    }
                    continue;
                }

                let dist4 = fast_dist_q4(dist_sq4, r_sum_px, r_sum4, r_sum4_sq);
                let (nx, ny, overlap_fp) = if dist4 >= 2 {
                    let inv = INV_DIST_Q4[dist4] as i32;
                    (
                        (dx4 * inv) >> 8,
                        (dy4 * inv) >> 8,
                        (r_sum4 - dist4 as i32) << 4,
                    )
                } else {
                    (FP_ONE, 0, r_sum)
                };

                // Track vertical support (including slimes wedged in V-pockets) for zero-jitter sleep.
                let b = &mut self.fruits[j];
                if ny > 48 {
                    a.supported = true;
                } else if ny < -48 {
                    b.supported = true;
                }

                let excess = overlap_fp - give_fp(r_a_px, r_b_px);
                let rvx = b.vx - a.vx;
                let rvy = b.vy - a.vy;
                let vel_n = (rvx * nx + rvy * ny) >> FP_SHIFT;

                // Wake a sleeping slime on real collision impacts (safely above 1-frame gravity = 64).
                if vel_n < -145 {
                    a.wake();
                    b.wake();
                }

                // Treat a sleeping body as static support (infinite mass) so resting stacks
                // stop leaking downward impulse into already-settled rows!
                let a_sleep = a.is_sleeping();
                let b_sleep = b.is_sleeping();
                let ratio_a = if a_sleep && !b_sleep {
                    0
                } else if b_sleep && !a_sleep {
                    256
                } else {
                    MASS_RATIO_LUT[a.tier as usize][b.tier as usize] as i32
                };
                if excess > 0 {
                    let corr = (excess * 156) >> 8;
                    let corr_a = (corr * ratio_a) >> 8;
                    let corr_b = corr - corr_a;
                    a.x -= (nx * corr_a) >> FP_SHIFT;
                    a.y -= (ny * corr_a) >> FP_SHIFT;
                    b.x += (nx * corr_b) >> FP_SHIFT;
                    b.y += (ny * corr_b) >> FP_SHIFT;
                }

                if vel_n < 0 {
                    if (!a.has_landed || !b.has_landed) && vel_n < -220 {
                        out.first_landed = true;
                    }
                    a.has_landed = true;
                    b.has_landed = true;

                    let e = if -vel_n > BOUNCE_VEL_THRESHOLD {
                        RESTITUTION_NUM
                    } else {
                        0
                    };
                    let j_imp = -((FP_ONE + e) * vel_n) >> FP_SHIFT;
                    let imp_a = (j_imp * ratio_a) >> 8;
                    let imp_b = j_imp - imp_a;

                    // Compress along screen Y on firm landings, sparing glancing contacts.
                    if ny.abs() > FP_ONE / 2 {
                        if imp_a > SQUISH_IMPACT_FP {
                            a.squish_timer = SQUISH_FRAMES;
                        }
                        if imp_b > SQUISH_IMPACT_FP {
                            b.squish_timer = SQUISH_FRAMES;
                        }
                    }

                    a.vx -= (nx * imp_a) >> FP_SHIFT;
                    a.vy -= (ny * imp_a) >> FP_SHIFT;
                    b.vx += (nx * imp_b) >> FP_SHIFT;
                    b.vy += (ny * imp_b) >> FP_SHIFT;

                    // Slippery jelly tangential friction so slimes roll naturally off domes!
                    let vel_t = (-rvx * ny + rvy * nx) >> FP_SHIFT;
                    let jt = (-vel_t * 18) >> 8;
                    let jt_a = (jt * ratio_a) >> 8;
                    let jt_b = jt - jt_a;

                    a.vx += (ny * jt_a) >> FP_SHIFT;
                    a.vy -= (nx * jt_a) >> FP_SHIFT;
                    b.vx -= (ny * jt_b) >> FP_SHIFT;
                    b.vy += (nx * jt_b) >> FP_SHIFT;
                }
            }

            if a.tier != DEAD_TIER {
                self.fruits[i] = a;
            }
        }

        any_dead
    }

    /// Return whether a contact was deep enough to warrant another position pass.
    #[cfg_attr(target_arch = "arm", link_section = ".iwram.physics")]
    #[cfg_attr(target_arch = "arm", instruction_set(arm::a32))]
    fn solve_pairs_position_only(&mut self, measure_load: bool) -> bool {
        let n = self.fruit_count;
        let mut deep = false;
        for i in 0..n {
            let mut a = self.fruits[i];
            let r_a_px = fruit_def(a.tier).radius_px;
            let r_a = r_a_px << FP_SHIFT;
            let right_a = a.x + r_a;

            for b in &mut self.fruits[(i + 1)..n] {
                let r_b_px = fruit_def(b.tier).radius_px;
                let r_b = r_b_px << FP_SHIFT;

                if b.x - r_b >= right_a {
                    break;
                }
                let r_sum = r_a + r_b;
                let dy = b.y - a.y;
                if dy.abs() >= r_sum {
                    continue;
                }
                let dx = b.x - a.x;
                if dx.abs() >= r_sum {
                    continue;
                }

                let dx4 = dx >> 4;
                let dy4 = dy >> 4;
                let dist_sq4 = (dx4 * dx4 + dy4 * dy4) as u32;
                let r_sum4 = r_sum >> 4;
                let r_sum4_sq = (r_sum4 * r_sum4) as u32;
                if dist_sq4 >= r_sum4_sq {
                    continue;
                }

                let dist4 = fast_dist_q4(dist_sq4, (r_a_px + r_b_px) as usize, r_sum4, r_sum4_sq);
                let overlap = (r_sum4 - dist4 as i32) << 4;
                let give = give_fp(r_a_px, r_b_px);
                let excess = overlap - give;
                // Spring response happens once per frame. Follow-up sweeps
                // only protect the core, even if a distant pile is merging.
                if !measure_load && excess <= 0 {
                    continue;
                }

                let (nx, ny) = if dist4 >= 2 {
                    let inv = INV_DIST_Q4[dist4] as i32;
                    ((dx4 * inv) >> 8, (dy4 * inv) >> 8)
                } else {
                    (FP_ONE, 0)
                };

                if measure_load {
                    // Opposing contacts flatten the slime along the loaded axis.
                    // A small slime deforms more for the same indentation.
                    let axis = ny.abs() - nx.abs();
                    let load = (overlap.min(give) * axis.abs()) >> FP_SHIFT;
                    let load_a = ((load * INV_DIST_Q4[r_a_px as usize] as i32) >> 17) as u8;
                    let load_b = ((load * INV_DIST_Q4[r_b_px as usize] as i32) >> 17) as u8;
                    if axis > 0 {
                        a.load_y = a.load_y.max(load_a);
                        b.load_y = b.load_y.max(load_b);
                    } else {
                        a.load_x = a.load_x.max(load_a);
                        b.load_x = b.load_x.max(load_b);
                    }
                }

                // Give settled contacts a little hysteresis. Waking a support
                // for every small correction makes an entire stack oscillate.
                if excess > FP_ONE * 3 / 4 {
                    if a.is_sleeping() {
                        a.wake();
                    }
                    if b.is_sleeping() {
                        b.wake();
                    }
                } else if a.is_sleeping() && b.is_sleeping() {
                    continue;
                }
                deep |= excess > DEEP_CONTACT_FP;
                let ratio_a = if a.is_sleeping() {
                    0
                } else if b.is_sleeping() {
                    FP_ONE
                } else {
                    // Even a heavy slime must yield some space above a small
                    // one wedged between neighbors. Impulses still use full mass.
                    (MASS_RATIO_LUT[a.tier as usize][b.tier as usize] as i32).clamp(64, 192)
                };
                // Soft contacts spring back gradually. Resolve anything past
                // the yielding layer immediately, including at the walls.
                let correction = if measure_load {
                    excess.max(overlap >> 3)
                } else {
                    excess
                };
                let corr_a = (correction * ratio_a) >> FP_SHIFT;
                let corr_b = correction - corr_a;
                a.x -= (nx * corr_a) >> FP_SHIFT;
                a.y -= (ny * corr_a) >> FP_SHIFT;
                b.x += (nx * corr_b) >> FP_SHIFT;
                b.y += (ny * corr_b) >> FP_SHIFT;

                // Translate the pair together if a wall or the floor blocks
                // either share. Clamping independently loses that separation.
                let left = (a.x - r_a).min(b.x - r_b);
                let right = (a.x + r_a).max(b.x + r_b);
                let shift_x = (-left).max(0) - (right - JAR_WIDTH_FP).max(0);
                let shift_y = (JAR_HEIGHT_FP - (a.y + r_a).max(b.y + r_b)).min(0);
                a.x += shift_x;
                b.x += shift_x;
                a.y += shift_y;
                b.y += shift_y;
            }
            self.fruits[i] = a;
        }
        deep
    }

    /// Merges indices `idx_a` and `idx_b` in-place (marking removed slot(s) as `DEAD_TIER`).
    fn perform_merge(
        &mut self,
        idx_a: usize,
        idx_b: usize,
        a: FruitBody,
        b: FruitBody,
        out: &mut StepOutcome,
    ) -> bool {
        let mid_x = (a.x + b.x) >> 1;
        let mid_y = (a.y + b.y) >> 1;

        if self.combo_timer > 0 {
            self.combo = self.combo.saturating_add(1);
        } else {
            self.combo = 1;
        }
        self.combo_timer = COMBO_WINDOW_FRAMES;
        self.best_combo = self.best_combo.max(self.combo);
        self.merges = self.merges.saturating_add(1);

        // Mark `idx_b` dead so sort order stays intact for the rest of this sweep pass.
        self.fruits[idx_b].tier = DEAD_TIER;

        let (new_tier, base_pts, is_double_crown, survived) = if a.tier >= MAX_TIER {
            self.fruits[idx_a].tier = DEAD_TIER;
            self.crowns = self.crowns.saturating_add(1);
            (NUM_TIERS as u8, DOUBLE_CROWN_BONUS, true, false)
        } else {
            let next_tier = a.tier + 1;
            let def = fruit_def(next_tier);
            let r_new = def.radius_fp();
            let clamped_x = mid_x.clamp(r_new, JAR_WIDTH_FP - r_new);
            let clamped_y = mid_y.min(JAR_HEIGHT_FP - r_new);
            // Blend along the shorter arc so a merge across zero stays near zero.
            let angle_delta = b.angle.wrapping_sub(a.angle) as i16;

            self.fruits[idx_a] = FruitBody {
                tier: next_tier,
                x: clamped_x,
                y: clamped_y,
                vx: ((a.vx + b.vx) >> 2).clamp(-280, 280),
                vy: -88,
                render_x_px: ((clamped_x + (FP_ONE >> 1)) >> FP_SHIFT) as i16,
                render_y_px: ((clamped_y + (FP_ONE >> 1)) >> FP_SHIFT) as i16,
                prev_x: clamped_x,
                prev_y: clamped_y,
                angle: a.angle.wrapping_add_signed(angle_delta / 2),
                omega: ((a.omega as i32 + b.omega as i32) / 2) as i16,
                grace: 18,
                pop_timer: 10,
                squish_timer: SQUISH_FRAMES,
                merged_this_step: true,
                ..FruitBody::EMPTY
            };
            self.max_tier = self.max_tier.max(next_tier);
            if next_tier == MAX_TIER {
                self.crowns = self.crowns.saturating_add(1);
            }

            // Gentle outward pop nudge to immediate neighbors.
            let push_rad = r_new + (16 << FP_SHIFT);
            let push_rad4 = push_rad >> 4;
            let pr2 = (push_rad4 * push_rad4) as u32;
            for k in 0..self.fruit_count {
                if k == idx_a || self.fruits[k].tier == DEAD_TIER {
                    continue;
                }
                let n = &mut self.fruits[k];
                let dx = n.x - clamped_x;
                let dy = n.y - clamped_y;
                if dx.abs() < push_rad && dy.abs() < push_rad {
                    let dx4 = dx >> 4;
                    let dy4 = dy >> 4;
                    let d2 = (dx4 * dx4 + dy4 * dy4) as u32;
                    if d2 > 4 && d2 < pr2 {
                        let d4 = (isqrt_u32(d2) as usize).clamp(2, MAX_DIST_Q4);
                        let inv = INV_DIST_Q4[d4] as i32;
                        let nx = (dx4 * inv) >> 8;
                        let ny = (dy4 * inv) >> 8;
                        let mag = 96;
                        n.vx = (n.vx + ((nx * mag) >> FP_SHIFT)).clamp(-MAX_SPEED_FP, MAX_SPEED_FP);
                        n.vy = (n.vy + ((ny * mag) >> FP_SHIFT)).clamp(-MAX_SPEED_FP, MAX_SPEED_FP);
                    }
                }
            }

            (next_tier, def.merge_points, false, true)
        };

        let combo_extra = (base_pts * (self.combo.saturating_sub(1) as u32)) / 2;
        let pts = base_pts.saturating_add(combo_extra);
        self.score = self.score.saturating_add(pts);
        out.points_gained = out.points_gained.saturating_add(pts);

        if (out.merge_count as usize) < MAX_MERGE_EVENTS {
            out.merges[out.merge_count as usize] = MergeEvent {
                x_px: ((mid_x + (FP_ONE >> 1)) >> FP_SHIFT).clamp(0, JAR_WIDTH_PX),
                y_px: ((mid_y + (FP_ONE >> 1)) >> FP_SHIFT).clamp(0, JAR_HEIGHT_PX),
                new_tier,
                points_gained: pts,
                combo: self.combo,
                is_double_crown,
            };
            out.merge_count += 1;
        }

        survived
    }

    pub fn to_saved_run(&self) -> SavedRun {
        let mut fruits = [SavedFruit::EMPTY; MAX_FRUITS];
        for (dst, f) in fruits
            .iter_mut()
            .zip(self.fruits[..self.fruit_count].iter())
        {
            *dst = SavedFruit {
                tier: f.tier,
                x_fp: f.x,
                y_fp: f.y,
                vx_fp: f.vx,
                vy_fp: f.vy,
                angle: f.angle,
                omega: f.omega,
            };
        }
        SavedRun {
            fruits,
            fruit_count: self.fruit_count as u8,
            current_tier: self.current_tier,
            next_tier: self.next_tier,
            dropper_x_fp: self.dropper_x,
            score: self.score,
            merges: self.merges,
            watermelons: self.crowns,
            max_tier: self.max_tier,
            drops: self.drops,
            best_combo: self.best_combo,
            rng_state: self.rng.0,
        }
    }

    pub fn from_saved_run(saved: &SavedRun, high_score: u32) -> Self {
        let mut fruits = [FruitBody::EMPTY; MAX_FRUITS];
        let mut max_tier = saved.max_tier.min(MAX_TIER);
        let count = (saved.fruit_count as usize).min(MAX_FRUITS);

        for (i, sf) in saved.fruits.iter().take(count).enumerate() {
            let tier = sf.tier.min(MAX_TIER);
            let r = fruit_def(tier).radius_fp();
            let x = sf.x_fp.clamp(r, JAR_WIDTH_FP - r);
            let y = sf.y_fp.clamp(DROP_SPAWN_Y_FP, JAR_HEIGHT_FP - r);
            let vx = sf.vx_fp.clamp(-MAX_SPEED_FP, MAX_SPEED_FP);
            let vy = sf.vy_fp.clamp(-MAX_SPEED_FP, MAX_SPEED_FP);
            max_tier = max_tier.max(tier);

            fruits[i] = FruitBody {
                tier,
                x,
                y,
                vx,
                vy,
                render_x_px: ((x + (FP_ONE >> 1)) >> FP_SHIFT) as i16,
                render_y_px: ((y + (FP_ONE >> 1)) >> FP_SHIFT) as i16,
                prev_x: x,
                prev_y: y,
                angle: sf.angle,
                omega: sf.omega,
                grace: 24,
                ..FruitBody::EMPTY
            };
        }

        let current_tier = saved.current_tier.min(MAX_SPAWN_TIER);
        let next_tier = saved.next_tier.min(MAX_SPAWN_TIER);
        let mut state = Self {
            fruits,
            fruit_count: count,
            current_tier,
            next_tier,
            dropper_x: saved.dropper_x_fp,
            drop_cooldown: 10,
            score: saved.score,
            high_score: high_score.max(saved.score),
            merges: saved.merges,
            crowns: saved.watermelons,
            max_tier: max_tier.max(current_tier).max(next_tier),
            drops: saved.drops,
            combo: 0,
            combo_timer: 0,
            best_combo: saved.best_combo,
            danger_timer: 0,
            game_over: false,
            rng: XorShift32::new(saved.rng_state),
        };
        state.clamp_dropper_x();
        state
    }
}
