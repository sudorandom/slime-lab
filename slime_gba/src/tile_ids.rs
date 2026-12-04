//! Tile indices into `bg_tiles.png` (32x20 = 640 tiles) and sprite sheet frame IDs.
#![allow(dead_code)]

use agb::display::object::Sprite;

use crate::assets::sprites;

#[derive(Clone, Copy)]
pub struct NineSlice {
    pub tl: usize,
    pub t: usize,
    pub tr: usize,
    pub l: usize,
    pub c: usize,
    pub r: usize,
    pub bl: usize,
    pub b: usize,
    pub br: usize,
}

// Row 0: Base fills, jar interior, wooden walls, danger line, modal pieces, icons
pub const SOLID_CREAM_BG: usize = 0;
pub const SOLID_CREAM_CARD: usize = 1;
pub const WALLPAPER_A: usize = 2;
pub const WALLPAPER_B: usize = 3;
pub const JAR_GLASS_PLAIN: usize = 4;
pub const JAR_GLASS_LEFT: usize = 5;
pub const JAR_GLASS_RIGHT: usize = 6;
pub const JAR_GLASS_BOTTOM: usize = 7;
pub const JAR_DANGER_NORMAL: usize = 8;
pub const JAR_DANGER_ALERT_A: usize = 9;
pub const JAR_DANGER_ALERT_B: usize = 10;
pub const DROPPER_RAIL: usize = 11;
pub const JAR_RIM_L: usize = 12;
pub const JAR_RIM_R: usize = 13;
pub const JAR_WALL_L: usize = 14;
pub const JAR_WALL_R: usize = 15;
pub const JAR_CORNER_BL: usize = 16;
pub const JAR_FLOOR: usize = 17;
pub const JAR_CORNER_BR: usize = 18;
pub const MODAL_SCRIM: usize = 19;
pub const DIVIDER_L: usize = 20;
pub const DIVIDER_C: usize = 21;
pub const DIVIDER_R: usize = 22;
pub const PILL_L: usize = 23;
pub const PILL_R: usize = 24;
pub const PILL_ARROW: usize = 25;
pub const ICON_CROWN_BG: usize = 26;
pub const ICON_CROWN_CARD: usize = 27;
pub const ICON_CROWN_RIBBON: usize = 28;
pub const ICON_MUSIC_BG: usize = 29;
pub const ICON_STAR_CARD: usize = 30;
pub const ICON_KING_CARD: usize = 31;

// Row 1: 9-slice frames & ribbon header
pub const CARD_FRAME: NineSlice = NineSlice {
    tl: 32,
    t: 33,
    tr: 34,
    l: 35,
    c: 36,
    r: 37,
    bl: 38,
    b: 39,
    br: 40,
};

pub const MODAL_FRAME: NineSlice = NineSlice {
    tl: 41,
    t: 42,
    tr: 43,
    l: 44,
    c: 45,
    r: 46,
    bl: 47,
    b: 48,
    br: 49,
};

pub const RIBBON_TOP_L: usize = 50;
pub const RIBBON_TOP_C: usize = 51;
pub const RIBBON_TOP_R: usize = 52;
pub const RIBBON_L: usize = 53;
pub const RIBBON_R: usize = 54;
pub const RIBBON_SEP: usize = 55;

pub const WELL_FRAME: NineSlice = NineSlice {
    tl: 56,
    t: 57,
    tr: 58,
    l: 59,
    c: 64,
    r: 60,
    bl: 61,
    b: 62,
    br: 63,
};

pub const SOLID_LINEN: usize = 64;
pub const SOLID_CORAL: usize = 65;
pub const SOLID_CARAMEL: usize = 66;
pub const ICON_CHEVRON: usize = 67;

// Mini evolution fruit icons (tiers 0..=10)
pub const MINI_FRUIT_BASE: usize = 68;
pub const MINI_FRUIT_HI_BASE: usize = 79;

// Font banks (ASCII 32..=95 in rows 4..=13, ASCII 96..=126 in rows 14..=18)
const FONT_DARK_BASE: usize = 128;
const FONT_CARD_BASE: usize = 192;
const FONT_PILL_BASE: usize = 256;
const FONT_RIBBON_BASE: usize = 320;
const FONT_SOFT_BASE: usize = 384;

const FONT_DARK_LOWER_BASE: usize = 448;
const FONT_CARD_LOWER_BASE: usize = 480;
const FONT_PILL_LOWER_BASE: usize = 512;
const FONT_RIBBON_LOWER_BASE: usize = 544;
const FONT_SOFT_LOWER_BASE: usize = 576;

#[inline]
fn font_tile(upper_base: usize, lower_base: usize, ch: u8) -> usize {
    if (32..=95).contains(&ch) {
        upper_base + (ch - 32) as usize
    } else if (96..=126).contains(&ch) {
        lower_base + (ch - 96) as usize
    } else {
        upper_base
    }
}

#[inline]
pub fn font_dark(ch: u8) -> usize {
    font_tile(FONT_DARK_BASE, FONT_DARK_LOWER_BASE, ch)
}

#[inline]
pub fn font_card(ch: u8) -> usize {
    font_tile(FONT_CARD_BASE, FONT_CARD_LOWER_BASE, ch)
}

#[inline]
pub fn font_pill(ch: u8) -> usize {
    font_tile(FONT_PILL_BASE, FONT_PILL_LOWER_BASE, ch)
}

#[inline]
pub fn font_ribbon(ch: u8) -> usize {
    font_tile(FONT_RIBBON_BASE, FONT_RIBBON_LOWER_BASE, ch)
}

#[inline]
pub fn font_soft(ch: u8) -> usize {
    font_tile(FONT_SOFT_BASE, FONT_SOFT_LOWER_BASE, ch)
}

#[inline]
pub fn mini_fruit_tile(tier: u8, highlighted: bool) -> usize {
    let idx = (tier as usize).min(10);
    if highlighted {
        MINI_FRUIT_HI_BASE + idx
    } else {
        MINI_FRUIT_BASE + idx
    }
}

// Sprite frame indices
pub const SPR_CLOUD_IDLE: usize = 0;
pub const SPR_CLOUD_DROP: usize = 1;

pub const SPR_FX_SPARKLE_0: usize = 0;
pub const SPR_FX_SPARKLE_1: usize = 1;
pub const SPR_FX_SPARKLE_2: usize = 2;
pub const SPR_FX_SPARKLE_3: usize = 3;
pub const SPR_FX_CONFETTI_HEART: usize = 4;
pub const SPR_FX_CONFETTI_DIAMOND: usize = 5;
pub const SPR_FX_CONFETTI_STAR: usize = 6;
pub const SPR_FX_AIM_DOT: usize = 7;

pub const SPR_BADGE_NICE: usize = 0;
pub const SPR_BADGE_COMBO: usize = 1;
pub const SPR_BADGE_SUPER: usize = 2;
pub const SPR_BADGE_MELON: usize = 3;
pub const SPR_BADGE_KING: usize = 4;
pub const SPR_BADGE_BEST: usize = 5;

/// Returns the GBA sprite reference and half-size in pixels for any fruit tier `0..=10`.
#[inline]
pub fn fruit_sprite(tier: u8) -> (&'static Sprite, i32) {
    match tier {
        0 => (sprites::SPR_FRUITS_16.sprite(0), 8),
        1 => (sprites::SPR_FRUITS_16.sprite(1), 8),
        2 => (sprites::SPR_FRUITS_32.sprite(0), 16),
        3 => (sprites::SPR_FRUITS_32.sprite(1), 16),
        4 => (sprites::SPR_FRUITS_32.sprite(2), 16),
        5 => (sprites::SPR_FRUITS_32.sprite(3), 16),
        6 => (sprites::SPR_FRUITS_64.sprite(0), 32),
        7 => (sprites::SPR_FRUITS_64.sprite(1), 32),
        8 => (sprites::SPR_FRUITS_64.sprite(2), 32),
        9 => (sprites::SPR_FRUITS_64.sprite(3), 32),
        _ => (sprites::SPR_FRUITS_64.sprite(4), 32),
    }
}
