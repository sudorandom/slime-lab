//! Cozy visual polish: fixed-pool sparkle/confetti particles, merge bursts,
//! popup badges, subtle screen shake, cloud blink, and rolling score counter.

use suika_core::{MergeEvent, XorShift32, MAX_TIER};

use crate::tile_ids;

pub const MAX_PARTICLES: usize = 24;

#[derive(Clone, Copy)]
pub struct Particle {
    pub active: bool,
    /// Fixed-point 8.8 screen pixel coordinates.
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub age: u8,
    pub max_age: u8,
    /// `0` = sparkle animation (0..=3), `1` = heart, `2` = diamond, `3` = star.
    pub kind: u8,
}

impl Particle {
    pub const EMPTY: Self = Self {
        active: false,
        x: 0,
        y: 0,
        vx: 0,
        vy: 0,
        age: 0,
        max_age: 1,
        kind: 0,
    };

    pub fn sprite_frame(&self) -> usize {
        match self.kind {
            0 => {
                let stage = (self.age as usize * 4) / (self.max_age.max(1) as usize);
                match stage {
                    0 => tile_ids::SPR_FX_SPARKLE_0,
                    1 => tile_ids::SPR_FX_SPARKLE_1,
                    2 => tile_ids::SPR_FX_SPARKLE_2,
                    _ => tile_ids::SPR_FX_SPARKLE_3,
                }
            }
            1 => tile_ids::SPR_FX_CONFETTI_HEART,
            2 => tile_ids::SPR_FX_CONFETTI_DIAMOND,
            _ => tile_ids::SPR_FX_CONFETTI_STAR,
        }
    }
}

#[derive(Clone, Copy)]
pub struct PopupBadge {
    pub active: bool,
    pub frame_idx: usize,
    pub x: i32,
    pub y_fp: i32,
    pub timer: u8,
}

impl PopupBadge {
    pub const EMPTY: Self = Self {
        active: false,
        frame_idx: 0,
        x: 0,
        y_fp: 0,
        timer: 0,
    };
}

pub struct FxState {
    pub particles: [Particle; MAX_PARTICLES],
    pub badge: PopupBadge,
    pub shake_timer: u8,
    pub shake_mag: i32,
    pub cloud_blink: u8,
    pub displayed_score: u32,
    pub rng: XorShift32,
    pub tick: u32,
}

impl FxState {
    pub fn new(seed: u32, initial_score: u32) -> Self {
        Self {
            particles: [Particle::EMPTY; MAX_PARTICLES],
            badge: PopupBadge::EMPTY,
            shake_timer: 0,
            shake_mag: 0,
            cloud_blink: 0,
            displayed_score: initial_score,
            rng: XorShift32::new(seed ^ 0xA5A5_1337),
            tick: 0,
        }
    }

    pub fn reset(&mut self, score: u32) {
        self.particles = [Particle::EMPTY; MAX_PARTICLES];
        self.badge = PopupBadge::EMPTY;
        self.shake_timer = 0;
        self.shake_mag = 0;
        self.cloud_blink = 0;
        self.displayed_score = score;
    }

    pub fn spawn_particle(&mut self, px: i32, py: i32, vx: i32, vy: i32, max_age: u8, kind: u8) {
        for slot in self.particles.iter_mut() {
            if !slot.active {
                *slot = Particle {
                    active: true,
                    x: px << 8,
                    y: py << 8,
                    vx,
                    vy,
                    age: 0,
                    max_age: max_age.max(4),
                    kind,
                };
                return;
            }
        }
    }

    pub fn trigger_drop(&mut self, screen_x: i32, screen_y: i32) {
        self.cloud_blink = 14;
        for _ in 0..3 {
            let vx = (self.rng.next_range(160) as i32) - 80;
            let vy = -((self.rng.next_range(90) as i32) + 40);
            self.spawn_particle(screen_x - 4, screen_y - 4, vx, vy, 16, 0);
        }
    }

    pub fn trigger_merge(
        &mut self,
        jar_px_x: i32,
        jar_px_y: i32,
        ev: &MergeEvent,
        celebrate_new_best: bool,
    ) {
        let sx = jar_px_x + ev.x_px - 4;
        let sy = jar_px_y + ev.y_px - 4;

        let count: usize = if ev.is_double_crown || ev.new_tier >= MAX_TIER {
            16
        } else if ev.new_tier >= 6 {
            8
        } else if ev.new_tier >= 3 {
            5
        } else {
            3
        };

        for idx in 0..count {
            let vx = (self.rng.next_range(360) as i32) - 180;
            let vy = -((self.rng.next_range(260) as i32) + 90);
            let kind = if ev.new_tier >= 6 || ev.combo >= 2 {
                if idx % 2 == 0 {
                    1 + (self.rng.next_range(3) as u8)
                } else {
                    0
                }
            } else {
                0
            };
            let life = 18 + (self.rng.next_range(14) as u8);
            self.spawn_particle(sx, sy, vx, vy, life, kind);
        }

        // Cozy damped shake on big merges or combos
        if ev.is_double_crown || ev.new_tier >= MAX_TIER {
            self.shake_timer = 14;
            self.shake_mag = 2;
        } else if ev.new_tier >= 7 || ev.combo >= 3 {
            self.shake_timer = 8;
            self.shake_mag = 1;
        }

        // Celebratory popup badge for notable merges, combos, crown cake, or new best
        let badge_frame = if ev.is_double_crown || ev.new_tier >= MAX_TIER {
            Some(tile_ids::SPR_BADGE_SUIKA)
        } else if celebrate_new_best {
            Some(tile_ids::SPR_BADGE_BEST)
        } else if ev.new_tier == 9 {
            Some(tile_ids::SPR_BADGE_MELON)
        } else if ev.combo >= 3 || ev.new_tier >= 7 {
            Some(tile_ids::SPR_BADGE_SUPER)
        } else if ev.combo >= 2 {
            Some(tile_ids::SPR_BADGE_COMBO)
        } else if ev.new_tier >= 5 {
            Some(tile_ids::SPR_BADGE_NICE)
        } else {
            None
        };

        if let Some(frame_idx) = badge_frame {
            self.badge = PopupBadge {
                active: true,
                frame_idx,
                x: (jar_px_x + ev.x_px - 16).clamp(jar_px_x + 4, jar_px_x + 84),
                y_fp: ((jar_px_y + ev.y_px - 14).clamp(jar_px_y + 4, jar_px_y + 92)) << 8,
                timer: 48,
            };
        }
    }

    pub fn update(&mut self, target_score: u32) {
        self.tick = self.tick.wrapping_add(1);

        if self.displayed_score < target_score {
            let diff = target_score - self.displayed_score;
            let step = (diff / 6).max(1);
            self.displayed_score = (self.displayed_score + step).min(target_score);
        } else if self.displayed_score > target_score {
            self.displayed_score = target_score;
        }

        self.shake_timer = self.shake_timer.saturating_sub(1);
        self.cloud_blink = self.cloud_blink.saturating_sub(1);

        if self.badge.active {
            if self.badge.timer > 0 {
                self.badge.timer -= 1;
                self.badge.y_fp -= 84;
            } else {
                self.badge.active = false;
            }
        }

        for p in self.particles.iter_mut() {
            if !p.active {
                continue;
            }
            p.age = p.age.saturating_add(1);
            if p.age >= p.max_age {
                p.active = false;
                continue;
            }
            p.x += p.vx;
            p.y += p.vy;
            p.vy += 12;
        }
    }

    pub fn update_title_ambient(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if self.tick.is_multiple_of(24) {
            let px = 16 + self.rng.next_range(208) as i32;
            let py = 128 + self.rng.next_range(16) as i32;
            let vx = (self.rng.next_range(80) as i32) - 40;
            let vy = -((self.rng.next_range(70) as i32) + 55);
            let kind = if self.rng.next_range(3) == 0 {
                1 + (self.rng.next_range(3) as u8)
            } else {
                0
            };
            self.spawn_particle(px, py, vx, vy, 58, kind);
        }

        for p in self.particles.iter_mut() {
            if !p.active {
                continue;
            }
            p.age = p.age.saturating_add(1);
            if p.age >= p.max_age {
                p.active = false;
                continue;
            }
            p.x += p.vx;
            p.y += p.vy;
        }
    }

    pub fn shake_offset(&self) -> (i32, i32) {
        if self.shake_timer == 0 {
            return (0, 0);
        }
        let m = self.shake_mag;
        match self.shake_timer % 4 {
            0 => (m, 0),
            1 => (-m, m),
            2 => (0, -m),
            _ => (m, -m),
        }
    }
}
