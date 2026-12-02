//! `#![no_std]`, zero-`alloc`, zero-division fixed-point 2D circle physics engine.
//!
//! Optimized for the 16.78 MHz GBA ARM7TDMI CPU (no FPU, no hardware divider):
//! - Packed dense body storage (`0..fruit_count`) avoids scanning empty slots.
//! - 2 physics substeps per frame with Q4/Q8 precomputed reciprocal & mass-ratio LUTs
//!   eliminate every division from the inner collision loop.
//! - Calm upright settling (no distracting continuous spin) and first-landing-only
//!   sound events prevent overlapping collision audio spam.

use crate::fruits::{
    fruit_def, isqrt_u32, DOUBLE_CROWN_BONUS, FP_ONE, FP_SHIFT, INV_DIST_Q4, MASS_RATIO_LUT,
    MAX_DIST_Q4, MAX_SPAWN_TIER, MAX_TIER, NUM_TIERS,
};
use crate::rng::XorShift32;
use crate::save::{SavedFruit, SavedRun};

/// Interior jar dimensions in whole pixels (`120 x 120` px inside wooden walls).
pub const JAR_WIDTH_PX: i32 = 120;
pub const JAR_HEIGHT_PX: i32 = 120;

pub const JAR_WIDTH_FP: i32 = JAR_WIDTH_PX << FP_SHIFT;
pub const JAR_HEIGHT_FP: i32 = JAR_HEIGHT_PX << FP_SHIFT;

/// Dropper spawn height above the cauldron rim (local Y = -10 px -> screen Y = 22 px).
pub const DROP_SPAWN_Y_FP: i32 = -10 << FP_SHIFT;

/// Overflow danger threshold (local jar Y = 6 px; top edge above this counts as overflowing).
pub const DANGER_LINE_Y_FP: i32 = 6 << FP_SHIFT;

/// Maximum simultaneous treats inside the jar (packed dense array).
pub const MAX_FRUITS: usize = 40;

/// Maximum merge events emitted in a single frame.
pub const MAX_MERGE_EVENTS: usize = 6;

/// Physics tuning constants (2 fast substeps per 60 FPS frame, zero divisions in pair solver).
const SUBSTEPS: usize = 2;
const GRAVITY_SUB: i32 = 34; // 68/256 = ~0.266 px/frame^2
const MAX_SPEED_FP: i32 = 1024; // 4.0 px/frame cap (2.0 px/substep << 10 px min diameter)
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
    /// Retained for save-schema compatibility (pieces stay upright without distracting spin).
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

/// Emitted whenever two same-tier treats merge (or two Crown Cakes double-pop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeEvent {
    pub x_px: i32,
    pub y_px: i32,
    /// Resulting tier (`1..=10`), or `11` (`NUM_TIERS as u8`) for Double Crown Pop!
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

#[derive(Debug, Clone)]
pub struct GameState {
    /// Packed dense storage of active treats (`fruits[..fruit_count]`).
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
    fn swap_remove_fruit(&mut self, idx: usize) {
        if idx < self.fruit_count {
            self.fruit_count -= 1;
            self.fruits[idx] = self.fruits[self.fruit_count];
        }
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

    /// Computes local jar Y pixel where a treat dropped at `dropper_x` will first contact
    /// either the floor or an existing treat (pure 32-bit integer math).
    pub fn aim_landing_y_px(&self) -> i32 {
        let r_px = fruit_def(self.current_tier).radius_px;
        let x0_px = self.dropper_x_px();
        let mut best_y = JAR_HEIGHT_PX - r_px;

        for f in &self.fruits[..self.fruit_count] {
            let dx = x0_px - f.x_px();
            let r_sum = r_px + fruit_def(f.tier).radius_px;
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

    /// Advances the entire physics simulation by 1 frame (1/60 s).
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

        // Per-frame timers & calm damping.
        for f in &mut self.fruits[..self.fruit_count] {
            f.grace = f.grace.saturating_sub(1);
            f.pop_timer = f.pop_timer.saturating_sub(1);
            f.merged_this_step = false;

            f.vx = (f.vx * 246) >> 8;
            f.vy = (f.vy * 252) >> 8;

            if f.vx.abs() < 6 {
                f.vx = 0;
            }
        }

        let prev_high = self.high_score;

        // 2 fast substeps per frame (zero divisions in inner collision solver!).
        for _ in 0..SUBSTEPS {
            // 1. Gravity + integration + wall/floor constraints.
            for f in &mut self.fruits[..self.fruit_count] {
                f.vy = (f.vy + GRAVITY_SUB).clamp(-MAX_SPEED_FP, MAX_SPEED_FP);
                f.vx = f.vx.clamp(-MAX_SPEED_FP, MAX_SPEED_FP);

                f.x += f.vx >> 1;
                f.y += f.vy >> 1;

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
                    // Cozy floor friction so piles settle swiftly and quietly.
                    f.vx = (f.vx * 236) >> 8;
                }
            }

            // 2. Pairwise circle-circle collisions & same-tier merges.
            self.solve_pairs(&mut out);
        }

        // 3. Overflow danger line check.
        let mut overflowing = false;
        for f in &self.fruits[..self.fruit_count] {
            if f.grace == 0 && (f.y - f.radius_fp()) < DANGER_LINE_Y_FP {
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

    fn solve_pairs(&mut self, out: &mut StepOutcome) {
        let mut i = 0usize;
        while i < self.fruit_count {
            let mut a = self.fruits[i];
            let r_a = a.radius_fp();
            let mut removed_a = false;

            let mut j = i + 1;
            while j < self.fruit_count {
                let mut b = self.fruits[j];
                let r_b = b.radius_fp();
                let r_sum = r_a + r_b;

                let dx = b.x - a.x;
                let dy = b.y - a.y;

                // Fast AABB rejection.
                let same_tier = a.tier == b.tier;
                let check_lim = if same_tier {
                    r_sum + MERGE_TOUCH_PAD_FP
                } else {
                    r_sum
                };
                if dx.abs() >= check_lim || dy.abs() >= check_lim {
                    j += 1;
                    continue;
                }

                // Shift to Q4 (1/16 px) so distance fits in 0..=968 for ZERO-division LUT lookup!
                let dx4 = dx >> 4;
                let dy4 = dy >> 4;
                let dist_sq4 = (dx4 * dx4 + dy4 * dy4) as u32;
                let lim4 = check_lim >> 4;
                if dist_sq4 >= (lim4 * lim4) as u32 {
                    j += 1;
                    continue;
                }

                // Same-tier merge!
                if same_tier && !a.merged_this_step && !b.merged_this_step {
                    let a_survived = self.perform_merge(i, j, a, b, out);
                    if a_survived {
                        a = self.fruits[i];
                        // `j` now holds the swapped-in last element; re-check `j` without incrementing.
                        continue;
                    } else {
                        removed_a = true;
                        break;
                    }
                }

                // Non-merging circle collision (strictly inside `r_sum`).
                let r_sum4 = r_sum >> 4;
                if dist_sq4 >= (r_sum4 * r_sum4) as u32 {
                    j += 1;
                    continue;
                }

                let dist4 = (isqrt_u32(dist_sq4) as usize).min(MAX_DIST_Q4);
                let (nx, ny, overlap_fp) = if dist4 >= 2 {
                    let inv = INV_DIST_Q4[dist4] as i32; // 65536 / dist4
                    let nx = (dx4 * inv) >> 8; // exact Q8 unit normal!
                    let ny = (dy4 * inv) >> 8;
                    (nx, ny, (r_sum4 - dist4 as i32) << 4)
                } else {
                    (FP_ONE, 0, r_sum)
                };

                // Zero-division mass-ratio lookup!
                let ratio_a = MASS_RATIO_LUT[a.tier as usize][b.tier as usize] as i32;
                let corr = (overlap_fp * 218) >> 8; // ~85% resolution per substep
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
                    // Play a single soft landing tap only the FIRST time a freshly dropped treat lands.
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

                    // Gentle tangential friction so piles settle without buzzing.
                    let tx = -ny;
                    let ty = nx;
                    let vel_t = (rvx * tx + rvy * ty) >> FP_SHIFT;
                    let jt = (-vel_t * 48) >> 8;
                    let jt_a = (jt * ratio_a) >> 8;
                    let jt_b = jt - jt_a;

                    a.vx -= (tx * jt_a) >> FP_SHIFT;
                    a.vy -= (ty * jt_a) >> FP_SHIFT;
                    b.vx += (tx * jt_b) >> FP_SHIFT;
                    b.vy += (ty * jt_b) >> FP_SHIFT;
                }

                self.fruits[j] = b;
                j += 1;
            }

            if !removed_a {
                self.fruits[i] = a;
                i += 1;
            }
            // If `a` was removed (double crown pop), `i` now holds a swapped-in element; re-check `i`.
        }
    }

    /// Merges indices `idx_a < idx_b`. Returns `true` if `idx_a` survived as the upgraded treat,
    /// or `false` if both were removed (Double Crown Cake Pop).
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

        // Remove `idx_b` first (since `idx_b > idx_a`, `idx_a` stays valid).
        self.swap_remove_fruit(idx_b);

        let (new_tier, base_pts, is_double_crown, survived) = if a.tier >= MAX_TIER {
            // Double Crown Cake Grand Pop! Remove `idx_a` too.
            self.swap_remove_fruit(idx_a);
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

            // Gentle outward pop nudge to immediate neighbors (zero-division Q4 LUT!).
            let push_rad = r_new + (16 << FP_SHIFT);
            let push_rad4 = push_rad >> 4;
            let pr2 = (push_rad4 * push_rad4) as u32;
            for k in 0..self.fruit_count {
                if k == idx_a {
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
