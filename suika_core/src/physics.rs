//! `#![no_std]`, zero-`alloc`, zero-division fixed-point 2D circle physics engine.
//!
//! Heavily optimized for the 16.78 MHz GBA ARM7TDMI CPU (no FPU, no hardware divider, no CLZ):
//! - Hot physics loops compile as 32-bit ARM inside zero-waitstate IWRAM (`.iwram.physics`).
//! - X-axis Sort-and-Sweep broadphase (insertion sort on `x - r`) cuts pair checks 4x-6x.
//! - 1-multiply Newton-Raphson distance + Q4 reciprocal & mass-ratio LUTs eliminate both
//!   divisions AND `isqrt` loops on 99% of contacts.
//! - Single impulse/merge pass + lightweight position-only relaxation pass keeps dense
//!   40-slime stacks rock-solid well inside a 60 FPS VBlank budget.

use crate::fruits::{
    fruit_def, isqrt_u32, DOUBLE_CROWN_BONUS, FP_ONE, FP_SHIFT, INV_DIST_Q4, INV_RSUM_Q4,
    MASS_RATIO_LUT, MAX_DIST_Q4, MAX_RSUM_PX, MAX_SPAWN_TIER, MAX_TIER, NUM_TIERS,
};
use crate::rng::XorShift32;
use crate::save::{SavedFruit, SavedRun};

/// Interior cauldron dimensions in whole pixels (`120 x 120` px inside iron walls).
pub const JAR_WIDTH_PX: i32 = 120;
pub const JAR_HEIGHT_PX: i32 = 120;

pub const JAR_WIDTH_FP: i32 = JAR_WIDTH_PX << FP_SHIFT;
pub const JAR_HEIGHT_FP: i32 = JAR_HEIGHT_PX << FP_SHIFT;

/// Dropper spawn height above the cauldron rim (local Y = -10 px -> screen Y = 22 px).
pub const DROP_SPAWN_Y_FP: i32 = -10 << FP_SHIFT;

/// Overflow danger threshold (local jar Y = 6 px; top edge above this counts as overflowing).
pub const DANGER_LINE_Y_FP: i32 = 6 << FP_SHIFT;

/// Maximum simultaneous slimes inside the cauldron (packed dense array).
pub const MAX_FRUITS: usize = 40;

/// Maximum merge events emitted in a single frame.
pub const MAX_MERGE_EVENTS: usize = 6;

/// Sentinel tier marking a body deleted during a merge before end-of-pass compaction.
const DEAD_TIER: u8 = 0xFF;

/// Physics tuning constants (1 fast impulse pass + 1 lightweight position relaxation pass).
const GRAVITY_FP: i32 = 64; // 0.25 px/frame^2
const MAX_SPEED_FP: i32 = 896; // 3.5 px/frame cap (<< 10 px min diameter, zero tunneling)
const RESTITUTION_NUM: i32 = 36; // gentle cozy bounce (~0.14)
const BOUNCE_VEL_THRESHOLD: i32 = 140; // completely calm resting stacks
const MERGE_TOUCH_PAD_FP: i32 = 88; // slight magnetic touch forgiveness (~0.34 px)

pub const DROP_COOLDOWN_FRAMES: u8 = 22;
pub const SPAWN_GRACE_FRAMES: u8 = 55;
pub const DANGER_LIMIT_FRAMES: u16 = 135;
pub const COMBO_WINDOW_FRAMES: u8 = 50;

/// Dropper horizontal speed in Q8.8 px/frame (normal vs precision slow-aim).
pub const DROPPER_SPEED_FAST_FP: i32 = 460; // ~1.80 px/frame
pub const DROPPER_SPEED_SLOW_FP: i32 = 180; // ~0.70 px/frame

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FruitBody {
    pub tier: u8,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    /// Retained for save-schema compatibility.
    pub angle: u16,
    pub omega: i16,
    /// Frames remaining before this piece can trigger the top overflow danger line.
    pub grace: u8,
    /// Brief post-merge visual pop timer (small vertical bounce highlight).
    pub pop_timer: u8,
    /// Tracks whether this dropped piece has already played its soft landing tap.
    pub has_landed: bool,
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
        angle: 0,
        omega: 0,
        grace: 0,
        pop_timer: 0,
        has_landed: true,
        merged_this_step: false,
    };

    #[inline]
    pub fn radius_fp(&self) -> i32 {
        fruit_def(self.tier).radius_fp()
    }

    #[inline]
    pub fn x_px(&self) -> i32 {
        (self.x + (FP_ONE >> 1)) >> FP_SHIFT
    }

    #[inline]
    pub fn y_px(&self) -> i32 {
        (self.y + (FP_ONE >> 1)) >> FP_SHIFT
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
            angle: 0,
            omega: 0,
            grace: SPAWN_GRACE_FRAMES,
            pop_timer: 0,
            has_landed: false,
            merged_this_step: false,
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
        let mut i = 1usize;
        while i < n {
            let key = self.fruits[i];
            let key_left = key.x - fruit_def(key.tier).radius_fp();
            let mut j = i;
            while j > 0 {
                let prev = self.fruits[j - 1];
                let prev_left = prev.x - fruit_def(prev.tier).radius_fp();
                if prev_left <= key_left {
                    break;
                }
                self.fruits[j] = prev;
                j -= 1;
            }
            self.fruits[j] = key;
            i += 1;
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

    /// Enforces cauldron wall and floor bounds on all active slimes.
    #[cfg_attr(target_arch = "arm", link_section = ".iwram.physics")]
    #[cfg_attr(target_arch = "arm", instruction_set(arm::a32))]
    fn clamp_walls_only(&mut self) {
        for f in &mut self.fruits[..self.fruit_count] {
            let r = fruit_def(f.tier).radius_fp();
            if f.x < r {
                f.x = r;
            } else if f.x > JAR_WIDTH_FP - r {
                f.x = JAR_WIDTH_FP - r;
            }
            let max_y = JAR_HEIGHT_FP - r;
            if f.y > max_y {
                f.y = max_y;
            }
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
            f.grace = f.grace.saturating_sub(1);
            f.pop_timer = f.pop_timer.saturating_sub(1);
            f.merged_this_step = false;

            f.vx = (f.vx * 244) >> 8;
            f.vy = (f.vy * 252) >> 8;
            if f.vx.abs() < 6 {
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
            if f.y > max_y {
                f.y = max_y;
                if f.vy > 0 {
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
                f.vx = (f.vx * 234) >> 8;
            }
        }

        // 2. Sort-and-Sweep Impulse + Merge pass (zero-division, zero-isqrt Newton solver!).
        self.sort_by_left_edge();
        let had_merges = self.solve_pairs_impulse(&mut out);
        if had_merges {
            self.compact_dead();
            self.sort_by_left_edge();
        }
        self.clamp_walls_only();

        // 3. Lightweight position-only relaxation pass (keeps tall 35+ slime stacks rock-solid).
        self.solve_pairs_position_only();
        self.clamp_walls_only();

        // 4. Overflow danger line check.
        let mut overflowing = false;
        for f in &self.fruits[..self.fruit_count] {
            if f.grace == 0 && (f.y - fruit_def(f.tier).radius_fp()) < DANGER_LINE_Y_FP {
                overflowing = true;
                break;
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
                let mut b = self.fruits[j];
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

                let r_sum_px = (r_a_px + r_b_px) as usize;
                let r_sum = r_a + r_b;
                let same_tier = a.tier == b.tier;
                let check_lim = if same_tier {
                    r_sum + MERGE_TOUCH_PAD_FP
                } else {
                    r_sum
                };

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
                    let a_survived = self.perform_merge(i, j, a, b, out);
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

                // Non-merging circle collision.
                let r_sum4 = r_sum >> 4;
                let r_sum4_sq = (r_sum4 * r_sum4) as u32;
                if dist_sq4 >= r_sum4_sq {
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

                let ratio_a = MASS_RATIO_LUT[a.tier as usize][b.tier as usize] as i32;
                let corr = (overlap_fp * 212) >> 8;
                let corr_a = (corr * ratio_a) >> 8;
                let corr_b = corr - corr_a;

                a.x -= (nx * corr_a) >> FP_SHIFT;
                a.y -= (ny * corr_a) >> FP_SHIFT;
                b.x += (nx * corr_b) >> FP_SHIFT;
                b.y += (ny * corr_b) >> FP_SHIFT;

                let rvx = b.vx - a.vx;
                let rvy = b.vy - a.vy;
                let vel_n = (rvx * nx + rvy * ny) >> FP_SHIFT;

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

                    a.vx -= (nx * imp_a) >> FP_SHIFT;
                    a.vy -= (ny * imp_a) >> FP_SHIFT;
                    b.vx += (nx * imp_b) >> FP_SHIFT;
                    b.vy += (ny * imp_b) >> FP_SHIFT;

                    // Tangential friction.
                    let vel_t = (-rvx * ny + rvy * nx) >> FP_SHIFT;
                    let jt = (-vel_t * 48) >> 8;
                    let jt_a = (jt * ratio_a) >> 8;
                    let jt_b = jt - jt_a;

                    a.vx += (ny * jt_a) >> FP_SHIFT;
                    a.vy -= (nx * jt_a) >> FP_SHIFT;
                    b.vx -= (ny * jt_b) >> FP_SHIFT;
                    b.vy += (nx * jt_b) >> FP_SHIFT;
                }

                self.fruits[j] = b;
            }

            if a.tier != DEAD_TIER {
                self.fruits[i] = a;
            }
        }

        any_dead
    }

    /// Ultra-lightweight position-only relaxation pass using X-axis Sort-and-Sweep.
    /// Keeps densely stacked slimes completely non-overlapping at ~1/3 the cost of a full substep.
    #[cfg_attr(target_arch = "arm", link_section = ".iwram.physics")]
    #[cfg_attr(target_arch = "arm", instruction_set(arm::a32))]
    fn solve_pairs_position_only(&mut self) {
        let n = self.fruit_count;
        for i in 0..n {
            let mut a = self.fruits[i];
            let r_a_px = fruit_def(a.tier).radius_px;
            let r_a = r_a_px << FP_SHIFT;
            let right_a = a.x + r_a;

            for j in (i + 1)..n {
                let mut b = self.fruits[j];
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
                let overlap_fp = (r_sum4 - dist4 as i32) << 4;
                if overlap_fp <= 16 {
                    continue;
                }

                let (nx, ny) = if dist4 >= 2 {
                    let inv = INV_DIST_Q4[dist4] as i32;
                    ((dx4 * inv) >> 8, (dy4 * inv) >> 8)
                } else {
                    (FP_ONE, 0)
                };

                let ratio_a = MASS_RATIO_LUT[a.tier as usize][b.tier as usize] as i32;
                let corr = (overlap_fp * 192) >> 8;
                let corr_a = (corr * ratio_a) >> 8;
                let corr_b = corr - corr_a;

                a.x -= (nx * corr_a) >> FP_SHIFT;
                a.y -= (ny * corr_a) >> FP_SHIFT;
                b.x += (nx * corr_b) >> FP_SHIFT;
                b.y += (ny * corr_b) >> FP_SHIFT;
                self.fruits[j] = b;
            }
            self.fruits[i] = a;
        }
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

            self.fruits[idx_a] = FruitBody {
                tier: next_tier,
                x: clamped_x,
                y: clamped_y,
                vx: ((a.vx + b.vx) >> 2).clamp(-280, 280),
                vy: -88,
                angle: 0,
                omega: 0,
                grace: 18,
                pop_timer: 10,
                has_landed: true,
                merged_this_step: true,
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
                angle: 0,
                omega: 0,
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
                angle: 0,
                omega: 0,
                grace: 24,
                pop_timer: 0,
                has_landed: true,
                merged_this_step: false,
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
