//! Catalog of the 11 cozy bakery treat tiers ("Mochi Pop") and zero-division physics LUTs.

pub const NUM_TIERS: usize = 11;
pub const MAX_TIER: u8 = (NUM_TIERS - 1) as u8;
pub const MAX_SPAWN_TIER: u8 = 4;

/// Fixed-point shift (`1 px = 256 units`, Q24.8).
pub const FP_SHIFT: i32 = 8;
pub const FP_ONE: i32 = 1 << FP_SHIFT;

/// Bonus points for merging two Crown Cakes (tier 10 + tier 10 -> Grand Patisserie Pop!).
pub const DOUBLE_CROWN_BONUS: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FruitDef {
    pub tier: u8,
    pub name: &'static str,
    /// Collision radius in whole pixels.
    pub radius_px: i32,
    /// Relative mass (proportional to area `r^2`).
    pub mass: i32,
    /// Base score awarded when two treats of `tier - 1` merge into this tier.
    pub merge_points: u32,
    /// Dropper spawn weight (non-zero for tiers 0..=4).
    pub spawn_weight: u16,
    /// Hardware OAM sprite bounding box size in pixels (16, 32, or 64).
    pub sprite_size: u8,
}

impl FruitDef {
    #[inline]
    pub const fn radius_fp(self) -> i32 {
        self.radius_px << FP_SHIFT
    }
}

/// 11 Glowing RPG Slimes & Arcane Relics for Slime Lab.
pub const FRUITS: [FruitDef; NUM_TIERS] = [
    FruitDef {
        tier: 0,
        name: "MANA PIP",
        radius_px: 5,
        mass: 25,
        merge_points: 1,
        spawn_weight: 28,
        sprite_size: 16,
    },
    FruitDef {
        tier: 1,
        name: "DEW SLIME",
        radius_px: 7,
        mass: 49,
        merge_points: 3,
        spawn_weight: 25,
        sprite_size: 16,
    },
    FruitDef {
        tier: 2,
        name: "MOSS",
        radius_px: 9,
        mass: 81,
        merge_points: 6,
        spawn_weight: 22,
        sprite_size: 32,
    },
    FruitDef {
        tier: 3,
        name: "AMBER",
        radius_px: 11,
        mass: 121,
        merge_points: 10,
        spawn_weight: 15,
        sprite_size: 32,
    },
    FruitDef {
        tier: 4,
        name: "RUBY",
        radius_px: 13,
        mass: 169,
        merge_points: 15,
        spawn_weight: 10,
        sprite_size: 32,
    },
    FruitDef {
        tier: 5,
        name: "AMETHYST",
        radius_px: 15,
        mass: 225,
        merge_points: 21,
        spawn_weight: 0,
        sprite_size: 32,
    },
    FruitDef {
        tier: 6,
        name: "WISP",
        radius_px: 18,
        mass: 324,
        merge_points: 28,
        spawn_weight: 0,
        sprite_size: 64,
    },
    FruitDef {
        tier: 7,
        name: "ELIXIR",
        radius_px: 21,
        mass: 441,
        merge_points: 36,
        spawn_weight: 0,
        sprite_size: 64,
    },
    FruitDef {
        tier: 8,
        name: "GOLEM",
        radius_px: 24,
        mass: 576,
        merge_points: 45,
        spawn_weight: 0,
        sprite_size: 64,
    },
    FruitDef {
        tier: 9,
        name: "WYRM EGG",
        radius_px: 27,
        mass: 729,
        merge_points: 55,
        spawn_weight: 0,
        sprite_size: 64,
    },
    FruitDef {
        tier: 10,
        name: "KINGSLIME",
        radius_px: 30,
        mass: 900,
        merge_points: 66,
        spawn_weight: 0,
        sprite_size: 64,
    },
];

#[inline]
pub const fn fruit_def(tier: u8) -> FruitDef {
    let idx = if (tier as usize) < NUM_TIERS {
        tier as usize
    } else {
        NUM_TIERS - 1
    };
    FRUITS[idx]
}

/// Precomputed mass-split ratio table in Q0.8 (`ratio_a = 256 * m_b / (m_a + m_b)`).
/// Eliminates all mass divisions from the inner ARM7TDMI collision loop!
pub const MASS_RATIO_LUT: [[u16; NUM_TIERS]; NUM_TIERS] = {
    let mut table = [[128u16; NUM_TIERS]; NUM_TIERS];
    let mut a = 0usize;
    while a < NUM_TIERS {
        let mut b = 0usize;
        while b < NUM_TIERS {
            let ma = FRUITS[a].mass as u32;
            let mb = FRUITS[b].mass as u32;
            table[a][b] = ((mb * 256) / (ma + mb)) as u16;
            b += 1;
        }
        a += 1;
    }
    table
};

/// Max collision distance in Q4 (1/16 px): `(30 + 30) * 16 = 960`.
pub const MAX_DIST_Q4: usize = 968;

/// Precomputed reciprocal table `INV_DIST_Q4[d] = 65536 / d` for `d in 1..=MAX_DIST_Q4`.
/// Allows computing unit normals `(nx, ny)` in Q8 with ZERO divisions on ARM7TDMI!
pub const INV_DIST_Q4: [u16; MAX_DIST_Q4 + 1] = {
    let mut lut = [0u16; MAX_DIST_Q4 + 1];
    lut[0] = u16::MAX;
    lut[1] = u16::MAX;
    let mut d = 2usize;
    while d <= MAX_DIST_Q4 {
        lut[d] = (65536 / d) as u16;
        d += 1;
    }
    lut
};

/// Max sum of two radii in whole pixels (`30 + 30 = 60`).
pub const MAX_RSUM_PX: usize = 60;

/// Precomputed reciprocal of `r_sum_q4 = r_sum_px * 16` (`65536 / (r_sum_px * 16)`),
/// enabling 1-multiply Newton-Raphson distance approximation with ZERO `isqrt` loops!
pub const INV_RSUM_Q4: [u16; MAX_RSUM_PX + 1] = {
    let mut lut = [0u16; MAX_RSUM_PX + 1];
    let mut r = 1usize;
    while r <= MAX_RSUM_PX {
        lut[r] = (65536 / (r * 16)) as u16;
        r += 1;
    }
    lut
};

/// Fast integer square root for `u32` (floor(sqrt(n))), ARM7TDMI friendly (no FPU).
#[inline]
pub fn isqrt_u32(n: u32) -> u32 {
    if n <= 1 {
        return n;
    }
    let mut bit = 1u32 << ((31 - n.leading_zeros()) & !1);
    let mut rem = n;
    let mut res = 0u32;
    while bit != 0 {
        let trial = res + bit;
        if rem >= trial {
            rem -= trial;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res
}
