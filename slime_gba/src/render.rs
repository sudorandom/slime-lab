//! Cached tilemaps and hardware sprite rendering for Slime Lab GBA (240x160).

extern crate alloc;

use agb::display::{
    object::{AffineMatrixObject, AffineMode, Object, ObjectAffine, SpriteVram},
    tile_data::TileData,
    tiled::{RegularBackground, RegularBackgroundSize, TileFormat, TileSetting},
    AffineMatrix, GraphicsFrame, Priority,
};
use agb::fixnum::Num;
use alloc::boxed::Box;
use slime_core::{
    fruit_def, FruitBody, GameState, SaveData, BGM_TRACK_COUNT, INV_DIST_Q4, JAR_HEIGHT_PX,
    JAR_WIDTH_PX, MAX_FRUITS, NUM_TIERS,
};

use crate::assets::{backgrounds, sprites};
use crate::fx::FxState;
use crate::tile_ids::{self, NineSlice};

pub const SCREEN_TILES_W: i32 = 30;
pub const SCREEN_TILES_H: i32 = 20;

const CACHE_LEN: usize = (SCREEN_TILES_W * SCREEN_TILES_H) as usize;
const TILE_BLANK: u16 = 0xFFFE;
const TILE_UNKNOWN: u16 = 0xFFFF;

/// Cauldron interior dimensions in tiles (`26x15` tiles = `208x120` px inside iron walls).
pub const JAR_TILES_W: i32 = JAR_WIDTH_PX / 8; // 26
pub const JAR_TILES_H: i32 = JAR_HEIGHT_PX / 8; // 15

/// Cauldron interior top-left coordinates (`208x120` px centered across the 240x160 GBA screen).
pub const JAR_TILE_X: i32 = 2;
pub const JAR_TILE_Y: i32 = 4;
pub const JAR_PX_X: i32 = JAR_TILE_X * 8; // 16
pub const JAR_PX_Y: i32 = JAR_TILE_Y * 8; // 32

/// Screen Y center of the held slime waiting beneath the wizard hat above the cauldron.
pub const HELD_FRUIT_SCREEN_Y: i32 = JAR_PX_Y - 7; // 25

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenMode {
    Title,
    Controls,
    SlimeGuide(u8),
    Playing,
    Paused,
    GameOver,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TitleItem {
    Continue,
    Play,
    SlimeGuide,
    Bgm,
    Controls,
}

impl TitleItem {
    pub fn menu(save: &SaveData) -> &'static [Self] {
        const ITEMS: [TitleItem; 5] = [
            TitleItem::Continue,
            TitleItem::Play,
            TitleItem::SlimeGuide,
            TitleItem::Bgm,
            TitleItem::Controls,
        ];
        &ITEMS[usize::from(save.active_run.is_none())..]
    }
}

/// Thin wrapper around `RegularBackground` caching current tile indices to avoid redundant VRAM writes.
pub struct CachedBg {
    bg: RegularBackground,
    // Keep the four tile caches out of the small IWRAM stack.
    cache: Box<[u16; CACHE_LEN]>,
}

impl CachedBg {
    fn new(priority: Priority) -> Self {
        Self {
            bg: RegularBackground::new(
                priority,
                RegularBackgroundSize::Background32x32,
                TileFormat::FourBpp,
            ),
            cache: Box::new([TILE_BLANK; CACHE_LEN]),
        }
    }

    #[inline]
    fn set_scroll_pos(&mut self, pos: (i32, i32)) {
        self.bg.set_scroll_pos(pos);
    }

    #[inline]
    fn show(&self, frame: &mut GraphicsFrame<'_>) {
        self.bg.show(frame);
    }

    fn fill_with(&mut self, data: &TileData) {
        self.bg.fill_with(data);
        self.cache.fill(TILE_UNKNOWN);
    }

    #[inline]
    fn set_tile(&mut self, x: i32, y: i32, tile_index: usize) {
        if !(0..SCREEN_TILES_W).contains(&x) || !(0..SCREEN_TILES_H).contains(&y) {
            return;
        }
        let idx = (y * SCREEN_TILES_W + x) as usize;
        let want = tile_index as u16;
        if self.cache[idx] == want {
            return;
        }
        self.cache[idx] = want;
        self.bg.set_tile(
            (x, y),
            &backgrounds::BG_TILES.tiles,
            backgrounds::BG_TILES.tile_settings[tile_index],
        );
    }

    #[inline]
    fn clear_tile(&mut self, x: i32, y: i32) {
        if !(0..SCREEN_TILES_W).contains(&x) || !(0..SCREEN_TILES_H).contains(&y) {
            return;
        }
        let idx = (y * SCREEN_TILES_W + x) as usize;
        if self.cache[idx] == TILE_BLANK {
            return;
        }
        self.cache[idx] = TILE_BLANK;
        self.bg
            .set_tile((x, y), &backgrounds::BG_TILES.tiles, TileSetting::BLANK);
    }

    #[inline]
    fn write_cell(&mut self, x: i32, y: i32, encoded: u16) {
        if encoded == TILE_BLANK {
            self.clear_tile(x, y);
        } else {
            self.set_tile(x, y, encoded as usize);
        }
    }

    fn clear_all(&mut self) {
        for y in 0..SCREEN_TILES_H {
            for x in 0..SCREEN_TILES_W {
                self.clear_tile(x, y);
            }
        }
    }
}

/// The GBA can display 32 different affine matrices per frame. Keep the
/// previous frame's matrices so a compressed pile costs no new allocations.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Pose {
    rotation: u8,
    squish: i8,
    widen: i8,
}

impl Pose {
    fn matrix(self) -> AffineMatrixObject {
        let s = self.squish as i32;
        // The inverse scale acts in screen space, independent of face rotation.
        let scale = AffineMatrix::from_scale(
            (
                Num::from_raw(256 - self.widen as i32),
                Num::from_raw(256 + s + ((s * s) >> 8)),
            )
                .into(),
        );
        (slime_rotation(self.rotation as usize) * scale).into()
    }
}

// OBJ rendering has 1210 cycles per scanline with HBlank interval free off.
// Charge the entire bounding box to each eight-line band it touches, including
// transparent pixels. A regular sprite costs its width, an affine one 10 + 2w.
#[derive(Default)]
struct SpriteBudget([u16; SCREEN_TILES_H as usize]);

impl SpriteBudget {
    #[inline(always)]
    fn rows(&mut self, y: i32, height: i32) -> &mut [u16] {
        let start = (y.max(0) as usize / 8).min(self.0.len());
        let end = ((y + height).max(0) as usize).div_ceil(8).min(self.0.len());
        &mut self.0[start..end]
    }

    #[inline(always)]
    fn reserve(&mut self, y: i32, height: i32, width: u16) {
        for cost in self.rows(y, height) {
            *cost += width;
        }
    }

    #[inline(always)]
    fn try_add(&mut self, y: i32, height: i32, extra: u16) -> bool {
        let rows = self.rows(y, height);
        for &cost in &*rows {
            if cost + extra > 1200 {
                return false;
            }
        }
        for cost in rows {
            *cost += extra;
        }
        true
    }
}

pub struct Renderer {
    pub bg_back: CachedBg,
    pub bg_jar: CachedBg,
    pub bg_ui: CachedBg,
    pub bg_overlay: CachedBg,
    /// Pre-loaded OBJ VRAM handles so per-frame sprite submission skips all HashMap lookups.
    slime_vram: [SpriteVram; NUM_TIERS],
    rolls: [[SpriteVram; 7]; 6],
    rotations: [AffineMatrixObject; 128],
    poses: [(Pose, AffineMatrixObject); MAX_FRUITS],
    hat_vram: [SpriteVram; 2],
    fx_vram: [SpriteVram; 8],
    badge_vram: [SpriteVram; 6],
}

impl Renderer {
    pub fn new() -> Self {
        let slime_vram =
            core::array::from_fn(|t| SpriteVram::from(tile_ids::fruit_sprite(t as u8).0));
        let hat_vram = core::array::from_fn(|i| SpriteVram::from(sprites::SPR_CLOUD.sprite(i)));
        let fx_vram = core::array::from_fn(|i| SpriteVram::from(sprites::SPR_FX.sprite(i)));
        let badge_vram = core::array::from_fn(|i| SpriteVram::from(sprites::SPR_BADGES.sprite(i)));

        Self {
            bg_back: CachedBg::new(Priority::P3),
            bg_jar: CachedBg::new(Priority::P2),
            bg_ui: CachedBg::new(Priority::P1),
            bg_overlay: CachedBg::new(Priority::P0),
            slime_vram,
            rolls: core::array::from_fn(|tier| {
                core::array::from_fn(|i| {
                    SpriteVram::from(if tier < 2 {
                        sprites::ROLL_16.sprite(tier * 7 + i)
                    } else {
                        sprites::ROLL_32.sprite((tier - 2) * 7 + i)
                    })
                })
            }),
            rotations: core::array::from_fn(|i| slime_rotation(i).into()),
            poses: core::array::from_fn(|_| Default::default()),
            hat_vram,
            fx_vram,
            badge_vram,
        }
    }

    // =========================================================================
    // Title Screen
    // =========================================================================

    pub fn draw_title_static(&mut self) {
        self.bg_back.set_scroll_pos((0, 0));
        self.bg_jar.set_scroll_pos((0, 0));
        self.bg_ui.set_scroll_pos((0, 0));
        self.bg_overlay.set_scroll_pos((0, 0));

        self.bg_back.fill_with(&backgrounds::TITLE_BG);
        self.bg_jar.clear_all();
        self.bg_ui.clear_all();
        self.bg_overlay.clear_all();
    }

    pub fn draw_title_menu(&mut self, save: &SaveData, selected: usize, tick: u32) {
        let blink = (tick / 16).is_multiple_of(2);
        let items = TitleItem::menu(save);
        let px = 4;
        let pw = 22;
        let py = 10;
        let ph = items.len() as i32 + 4;

        draw_frame_border(&mut self.bg_ui, px, py, pw, ph, &tile_ids::MODAL_FRAME);
        for (i, &item) in items.iter().enumerate() {
            let y = py + 1 + i as i32;
            let (label, value) = match item {
                TitleItem::Continue => {
                    let score = save.active_run.as_ref().map_or(0, |run| run.score);
                    draw_pill_row_score(
                        &mut self.bg_ui,
                        px,
                        pw,
                        y,
                        "Continue",
                        score,
                        selected == i,
                        blink,
                    );
                    continue;
                }
                TitleItem::Play if save.active_run.is_some() => ("New Game", None),
                TitleItem::Play => ("Play Game", None),
                TitleItem::SlimeGuide => ("Slime Guide", None),
                TitleItem::Bgm => ("BGM", Some(bgm_value_label(save))),
                TitleItem::Controls => ("Controls", None),
            };
            draw_pill_row(
                &mut self.bg_ui,
                px,
                pw,
                y,
                label,
                value,
                selected == i,
                blink,
            );
        }
        draw_divider(&mut self.bg_ui, px, pw, py + ph - 3);
        draw_modal_stat_row(
            &mut self.bg_ui,
            px,
            pw,
            py + ph - 2,
            Some(tile_ids::ICON_CROWN_CARD),
            "Best",
            save.high_score,
        );

        let hint_y = 19;
        for x in 0..SCREEN_TILES_W {
            self.bg_ui.clear_tile(x, hint_y);
        }
        draw_text_dark(&mut self.bg_ui, 5, hint_y, "A: Select  Sel: BGM");
    }

    // =========================================================================
    // Active Gameplay Background, Full-Width Cauldron & Slim Top HUD
    // =========================================================================

    pub fn draw_play_static(&mut self) {
        self.bg_back.set_scroll_pos((0, 0));
        self.bg_jar.set_scroll_pos((0, 0));
        self.bg_ui.set_scroll_pos((0, 0));
        self.bg_overlay.set_scroll_pos((0, 0));

        self.bg_jar.clear_all();
        self.bg_ui.clear_all();
        self.bg_overlay.clear_all();

        for y in 0..SCREEN_TILES_H {
            for x in 0..SCREEN_TILES_W {
                let tile = if (x + y) % 5 == 0 {
                    tile_ids::WALLPAPER_B
                } else if (x + y) % 2 == 0 {
                    tile_ids::WALLPAPER_A
                } else {
                    tile_ids::SOLID_CREAM_BG
                };
                self.bg_back.set_tile(x, y, tile);
            }
        }

        let left_wall = JAR_TILE_X - 1;
        let right_wall = JAR_TILE_X + JAR_TILES_W;
        let bot_wall = JAR_TILE_Y + JAR_TILES_H;

        for x in JAR_TILE_X..right_wall {
            self.bg_back.set_tile(x, 1, tile_ids::DROPPER_RAIL);
        }

        for y in JAR_TILE_Y..bot_wall {
            for x in JAR_TILE_X..right_wall {
                let tile = if y == JAR_TILE_Y {
                    tile_ids::JAR_DANGER_NORMAL
                } else if x == JAR_TILE_X {
                    tile_ids::JAR_GLASS_LEFT
                } else if x == right_wall - 1 {
                    tile_ids::JAR_GLASS_RIGHT
                } else if y == bot_wall - 1 {
                    tile_ids::JAR_GLASS_BOTTOM
                } else {
                    tile_ids::JAR_GLASS_PLAIN
                };
                self.bg_jar.set_tile(x, y, tile);
            }
        }

        self.bg_jar
            .set_tile(left_wall, JAR_TILE_Y, tile_ids::JAR_RIM_L);
        self.bg_jar
            .set_tile(right_wall, JAR_TILE_Y, tile_ids::JAR_RIM_R);
        for y in (JAR_TILE_Y + 1)..bot_wall {
            self.bg_jar.set_tile(left_wall, y, tile_ids::JAR_WALL_L);
            self.bg_jar.set_tile(right_wall, y, tile_ids::JAR_WALL_R);
        }
        self.bg_jar
            .set_tile(left_wall, bot_wall, tile_ids::JAR_CORNER_BL);
        self.bg_jar
            .set_tile(right_wall, bot_wall, tile_ids::JAR_CORNER_BR);
        for x in JAR_TILE_X..right_wall {
            self.bg_jar.set_tile(x, bot_wall, tile_ids::JAR_FLOOR);
        }

        // Slim 1-row (8 px) top HUD bar backdrop
        for x in 0..SCREEN_TILES_W {
            self.bg_ui.set_tile(x, 0, tile_ids::SOLID_CREAM_CARD);
        }
    }

    pub fn draw_play_dynamic(
        &mut self,
        game: &GameState,
        save: &SaveData,
        fx: &FxState,
        track_toast_timer: u8,
    ) {
        let (sx, sy) = fx.shake_offset();
        self.bg_jar.set_scroll_pos((sx, sy));

        // Single-pass 1-row (8 px) top HUD bar write (zero VRAM churn on unchanged frames).
        // Layout across 30 tiles:
        //   [1..=5] SCORE  [7..=12] score   [14..=21] crown+best / CHAIN / BOIL OVER   [24..=27] NEXT [28] icon
        let mut top_row = [tile_ids::SOLID_CREAM_CARD as u16; SCREEN_TILES_W as usize];

        if track_toast_timer > 0 {
            for (i, &b) in bgm_toast_label(save).as_bytes().iter().enumerate() {
                if 1 + i < 23 {
                    top_row[1 + i] = tile_ids::font_card(b) as u16;
                }
            }
        } else {
            for (i, &b) in b"Score".iter().enumerate() {
                top_row[1 + i] = tile_ids::font_soft(b) as u16;
            }
            let (score_digits, score_len) = format_u32_digits(fx.displayed_score);
            for i in 0..score_len.min(6) {
                top_row[7 + i] = tile_ids::font_card(score_digits[score_len - 1 - i]) as u16;
            }

            if game.danger_timer > 0 {
                if (fx.tick / 10).is_multiple_of(2) {
                    for (i, &b) in b"Boil Over".iter().enumerate() {
                        top_row[13 + i] = tile_ids::font_pill(b) as u16;
                    }
                }
            } else if game.combo >= 2 && game.combo_timer > 0 {
                for (i, &b) in b"Chain x".iter().enumerate() {
                    top_row[14 + i] = tile_ids::font_card(b) as u16;
                }
                top_row[21] = tile_ids::font_card(b'0' + (game.combo.min(9) as u8)) as u16;
            } else {
                top_row[14] = tile_ids::ICON_CROWN_CARD as u16;
                let best = game.high_score.max(save.high_score);
                let (best_digits, best_len) = format_u32_digits(best);
                for i in 0..best_len.min(6) {
                    top_row[15 + i] = tile_ids::font_card(best_digits[best_len - 1 - i]) as u16;
                }
            }
        }

        // Right-aligned compact Next indicator + highlighted 8x8 slime icon
        for (i, &b) in b"Next".iter().enumerate() {
            top_row[24 + i] = tile_ids::font_soft(b) as u16;
        }
        top_row[28] = tile_ids::mini_fruit_tile(game.next_tier, true) as u16;

        for (x, &cell) in top_row.iter().enumerate() {
            self.bg_ui.write_cell(x as i32, 0, cell);
        }

        let danger_tile = if game.danger_timer > 0 {
            if (fx.tick / 8).is_multiple_of(2) {
                tile_ids::JAR_DANGER_ALERT_A
            } else {
                tile_ids::JAR_DANGER_ALERT_B
            }
        } else {
            tile_ids::JAR_DANGER_NORMAL
        };
        for x in JAR_TILE_X..(JAR_TILE_X + JAR_TILES_W) {
            self.bg_jar.set_tile(x, JAR_TILE_Y, danger_tile);
        }
    }

    // =========================================================================
    // Modal Overlays (Slime Guide, Controls, Pause, Game Over)
    // =========================================================================

    pub fn clear_overlay(&mut self) {
        self.bg_overlay.clear_all();
    }

    pub fn draw_slime_guide(&mut self, selected: u8) {
        const VISIBLE: u8 = 6;
        let bg = &mut self.bg_overlay;
        draw_scrim_outside(bg, 1, 1, 28, 18);
        draw_ribbon_modal_frame(bg, 1, 1, 28, 18, "Slime Guide", true);
        // Keep the cursor near the middle until either end of the list.
        let first = selected
            .saturating_sub(VISIBLE / 2)
            .min(NUM_TIERS as u8 - VISIBLE);
        for row in 0..VISIBLE {
            let tier = first + row;
            let y = 5 + i32::from(row) * 2;
            let active = tier == selected;
            draw_modal_blank_row(bg, 1, 17, y - 1);
            draw_pill_row(bg, 1, 17, y, fruit_def(tier).name, None, active, false);
            bg.set_tile(3, y, tile_ids::mini_fruit_tile(tier, active));
        }

        let well = &tile_ids::WELL_FRAME;
        draw_frame_border(bg, 17, 4, 11, 11, well);
        for y in 5..14 {
            for x in 18..27 {
                bg.set_tile(x, y, well.c);
            }
        }
        // Display the one-based position in merge order.
        let digits = |n: u8| [b'0' + n / 10, b'0' + n % 10];
        let mut counter = *b" Tier 00/00";
        counter[6..8].copy_from_slice(&digits(selected + 1));
        counter[9..11].copy_from_slice(&digits(NUM_TIERS as u8));
        for (i, ch) in counter.into_iter().enumerate() {
            bg.set_tile(17 + i as i32, 15, tile_ids::font_card(ch));
        }
        draw_divider(bg, 1, 28, 16);
        draw_modal_center_soft(bg, 1, 28, 17, "Up/Down: Scroll  B: Back");
    }

    fn show_guide_slime(&self, frame: &mut GraphicsFrame<'_>, tier: u8) {
        // Double the smaller sprites so their faces are visible in the preview.
        let sprite = self.slime_vram[tier as usize].clone();
        let size = i32::from(fruit_def(tier).sprite_size);
        let (cx, cy) = (180, 76);
        if size < 64 {
            let half = Num::from_raw(128);
            let zoom = AffineMatrix::from_scale((half, half).into());
            let mut obj = ObjectAffine::new(sprite, zoom.into(), AffineMode::AffineDouble);
            obj.set_pos((cx - size, cy - size))
                .set_priority(Priority::P0);
            obj.show(frame);
        } else {
            let mut obj = Object::new(sprite);
            obj.set_pos((cx - size / 2, cy - size / 2))
                .set_priority(Priority::P0);
            obj.show(frame);
        }
    }

    pub fn draw_controls_overlay(&mut self, tick: u32) {
        let mx = 3;
        let my = 2;
        let mw = 24;
        let mh = 16;

        draw_scrim_outside(&mut self.bg_overlay, mx, my, mw, mh);
        draw_ribbon_modal_frame(&mut self.bg_overlay, mx, my, mw, mh, "Controls", false);

        let lines = [
            ("D-Pad", "Aim Wizard Hat"),
            ("A", "Drop Slime"),
            ("Hold B", "Precision Aim"),
            ("L / R", "Fine Nudge"),
            ("Select", "Next BGM"),
            ("Start", "Pause / Save"),
        ];
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 3);
        for (i, &(key, desc)) in lines.iter().enumerate() {
            draw_modal_kv_row(&mut self.bg_overlay, mx, mw, my + 4 + i as i32, key, desc);
        }
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 10);
        draw_divider(&mut self.bg_overlay, mx, mw, my + 11);
        let blink = (tick / 18).is_multiple_of(2);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 12,
            "Back",
            None,
            true,
            blink,
        );
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 13);
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 14);
    }

    pub fn draw_pause_overlay(&mut self, save: &SaveData, selected: usize, tick: u32) {
        let mx = 4;
        let my = 3;
        let mw = 22;
        let mh = 13;
        let blink = (tick / 16).is_multiple_of(2);

        draw_scrim_outside(&mut self.bg_overlay, mx, my, mw, mh);
        draw_ribbon_modal_frame(&mut self.bg_overlay, mx, my, mw, mh, "Paused", false);

        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 3);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 4,
            "Resume",
            None,
            selected == 0,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 5,
            "BGM",
            Some(bgm_value_label(save)),
            selected == 1,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 6,
            "SFX",
            Some(if save.sfx_muted { "<Off>" } else { "<On>" }),
            selected == 2,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 7,
            "Restart",
            None,
            selected == 3,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 8,
            "Title",
            None,
            selected == 4,
            blink,
        );
        draw_divider(&mut self.bg_overlay, mx, mw, my + 9);
        draw_modal_center_soft(&mut self.bg_overlay, mx, mw, my + 10, "Run Saved");
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 11);
    }

    pub fn draw_gameover_overlay(
        &mut self,
        game: &GameState,
        is_new_best: bool,
        selected: usize,
        tick: u32,
        input_ready: bool,
    ) {
        let mx = 3;
        let my = 2;
        let mw = 24;
        let mh = 16;
        let blink = (tick / 16).is_multiple_of(2);

        draw_scrim_outside(&mut self.bg_overlay, mx, my, mw, mh);
        let title = if is_new_best {
            "New Best!"
        } else {
            "Boil Over"
        };
        draw_ribbon_modal_frame(&mut self.bg_overlay, mx, my, mw, mh, title, is_new_best);

        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 3);
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 4,
            Some(tile_ids::ICON_STAR_CARD),
            "Score",
            game.score,
        );
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 5,
            Some(tile_ids::ICON_CROWN_CARD),
            "Best",
            game.high_score,
        );
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 6,
            Some(tile_ids::ICON_KING_CARD),
            "Kings",
            game.crowns,
        );
        draw_modal_kv_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 7,
            "Top Slime",
            fruit_def(game.max_tier).name,
        );
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 8,
            None,
            "Merges",
            game.merges,
        );
        draw_divider(&mut self.bg_overlay, mx, mw, my + 9);
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 10);
        if input_ready {
            draw_pill_row(
                &mut self.bg_overlay,
                mx,
                mw,
                my + 11,
                "Play Again",
                None,
                selected == 0,
                blink,
            );
            draw_pill_row(
                &mut self.bg_overlay,
                mx,
                mw,
                my + 12,
                "Title Screen",
                None,
                selected == 1,
                blink,
            );
        } else {
            draw_modal_disabled_row(&mut self.bg_overlay, mx, mw, my + 11, "Play Again");
            draw_modal_disabled_row(&mut self.bg_overlay, mx, mw, my + 12, "Title Screen");
        }
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 13);
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 14);
    }

    // =========================================================================
    // Frame Commit & Hardware OAM Sprite Submission
    // =========================================================================

    pub fn show(
        &mut self,
        frame: &mut GraphicsFrame<'_>,
        mode: ScreenMode,
        game: &GameState,
        fx: &FxState,
    ) {
        self.bg_back.show(frame);
        let on_title = matches!(
            mode,
            ScreenMode::Title | ScreenMode::Controls | ScreenMode::SlimeGuide(_)
        );
        if !on_title {
            self.bg_jar.show(frame);
        }
        self.bg_ui.show(frame);
        if !matches!(mode, ScreenMode::Title | ScreenMode::Playing) {
            self.bg_overlay.show(frame);
        }

        if on_title {
            if let ScreenMode::SlimeGuide(tier) = mode {
                self.show_guide_slime(frame, tier);
            }
            for p in fx.particles.iter() {
                if !p.active {
                    continue;
                }
                let mut obj = Object::new(self.fx_vram[p.sprite_frame()].clone());
                obj.set_pos((p.x >> 8, p.y >> 8)).set_priority(Priority::P2);
                obj.show(frame);
            }
            return;
        }

        let (sx, sy) = fx.shake_offset();

        let mut budget = SpriteBudget::default();
        // 1. Celebratory Popup Badge
        if fx.badge.active && mode == ScreenMode::Playing {
            budget.reserve(fx.badge.y_fp >> 8, 16, 32);
            let mut obj = Object::new(self.badge_vram[fx.badge.frame_idx].clone());
            obj.set_pos((fx.badge.x, fx.badge.y_fp >> 8))
                .set_priority(Priority::P1);
            obj.show(frame);
        }

        // 2. Sparkle & Confetti Particles
        for p in fx.particles.iter() {
            if !p.active {
                continue;
            }
            let mut obj = Object::new(self.fx_vram[p.sprite_frame()].clone());
            budget.reserve(p.y >> 8, 8, 8);
            obj.set_pos((p.x >> 8, p.y >> 8)).set_priority(Priority::P1);
            obj.show(frame);
        }

        // 3. Enchanted Wizard Hat + Held Slime + Vertical Dotted Aim Guide
        if mode == ScreenMode::Playing && !game.game_over {
            let drop_screen_x = JAR_PX_X + game.dropper_x_px();
            let cloud_frame = if fx.cloud_blink > 0 {
                tile_ids::SPR_CLOUD_DROP
            } else {
                tile_ids::SPR_CLOUD_IDLE
            };
            let hat_y = if game.drop_cooldown == 0 {
                (HELD_FRUIT_SCREEN_Y - fruit_def(game.current_tier).radius_px - 9).clamp(7, 12)
            } else {
                8
            };
            budget.reserve(hat_y, 16, 32);
            let mut cloud = Object::new(self.hat_vram[cloud_frame].clone());
            cloud
                .set_pos((drop_screen_x - 16, hat_y))
                .set_priority(Priority::P1);
            cloud.show(frame);

            if game.drop_cooldown == 0 {
                let cur_idx = (game.current_tier as usize).min(NUM_TIERS - 1);
                let half = tile_ids::fruit_sprite(game.current_tier).1;
                budget.reserve(HELD_FRUIT_SCREEN_Y - half, 2 * half, (2 * half) as u16);
                let mut held = Object::new(self.slime_vram[cur_idx].clone());
                held.set_pos((drop_screen_x - half, HELD_FRUIT_SCREEN_Y - half))
                    .set_priority(Priority::P1);
                held.show(frame);

                let land_y = JAR_PX_Y + game.aim_landing_y_px();
                let start_y = HELD_FRUIT_SCREEN_Y + fruit_def(game.current_tier).radius_px + 2;
                let mut y = start_y;
                let mut segs = 0usize;
                while y + 4 < land_y && segs < 10 {
                    budget.reserve(y - 4, 8, 8);
                    let mut dot = Object::new(self.fx_vram[tile_ids::SPR_FX_AIM_DOT].clone());
                    dot.set_pos((drop_screen_x - 4, y))
                        .set_priority(Priority::P2);
                    dot.show(frame);
                    y += 10;
                    segs += 1;
                }
            }
        }

        self.show_slimes(frame, game, sx, sy, budget);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".iwram.slimes")]
    #[inline(never)]
    fn show_slimes(
        &mut self,
        frame: &mut GraphicsFrame<'_>,
        game: &GameState,
        sx: i32,
        sy: i32,
        mut budget: SpriteBudget,
    ) {
        // Draw small slimes in front. The physics sweep reorders left edges
        // constantly at a wall, which must never swap which face is visible.
        let bodies = game.active_fruits();
        let mut ends = [0usize; NUM_TIERS];
        let mut order = [0u8; MAX_FRUITS];
        for f in bodies {
            ends[f.tier as usize] += 1;
        }
        for i in 1..NUM_TIERS {
            ends[i] += ends[i - 1];
        }
        for (i, f) in bodies.iter().enumerate().rev() {
            let end = &mut ends[f.tier as usize];
            *end -= 1;
            order[*end] = i as u8;
        }
        let affine = plan_slimes(bodies, &order[..bodies.len()], sy, &mut budget);
        for (rank, &i) in order[..bodies.len()].iter().enumerate() {
            let f = &bodies[i as usize];
            let idx = (f.tier as usize).min(NUM_TIERS - 1);
            let half = fruit_def(f.tier).sprite_size as i32 / 2;
            let px = JAR_PX_X + f.x_px() - half - sx;
            let py = slime_y(f, sy) - half;
            if !affine[i as usize] {
                let step = if idx < self.rolls.len() {
                    f.angle.wrapping_add(2048) >> 12
                } else {
                    (f.angle.wrapping_add(16384) >> 15) * 8
                };
                let flip = step >= 8;
                let sprite = if step & 7 == 0 {
                    &self.slime_vram[idx]
                } else {
                    &self.rolls[idx][(step & 7) as usize - 1]
                };
                // A flipped sprite pivots about the half pixel to the left
                // and above the affine origin. Compensate on both axes.
                let mut obj = Object::new(sprite.clone());
                obj.set_hflip(flip)
                    .set_vflip(flip)
                    .set_pos((px + i32::from(flip), py + i32::from(flip)))
                    .set_priority(Priority::P1);
                obj.show(frame);
                continue;
            }

            let rotation = (f.angle.wrapping_add(256) >> 9) as u8;
            let squish = visual_squish(f);
            let radius = fruit_def(f.tier).radius_px;
            let wall = f.x_px().min(JAR_WIDTH_PX - f.x_px()).max(radius);
            let width_limit = 256 - ((radius * INV_DIST_Q4[wall as usize] as i32 + 255) >> 8);
            let pose = Pose {
                rotation,
                squish: squish as i8,
                widen: squish.min(width_limit) as i8,
            };
            // Index from the large end so adding a pip or changing its render
            // mode doesn't invalidate the matrices of the rest of the pile.
            let slot = &mut self.poses[bodies.len() - 1 - rank];
            if slot.0 != pose {
                let matrix = if squish == 0 {
                    self.rotations[rotation as usize].clone()
                } else {
                    pose.matrix()
                };
                *slot = (pose, matrix);
            }
            // Hold the lower edge against the supporting slime or floor.
            let offset = (radius * squish + 128) >> 8;
            let (mode, pad) = if squish != 0
                && radius * (256 + squish.abs()) >= (half - 1) * 256
                && budget.try_add(py + offset - half, 4 * half, (10 + 8 * half) as u16)
            {
                (AffineMode::AffineDouble, half)
            } else {
                (AffineMode::Affine, 0)
            };
            let mut obj = ObjectAffine::new(self.slime_vram[idx].clone(), slot.1.clone(), mode);
            obj.set_pos((px - pad, py - pad + offset))
                .set_priority(Priority::P1);
            obj.show(frame);
        }
    }
}

#[cfg_attr(target_arch = "arm", link_section = ".iwram.slimes")]
#[cfg_attr(target_arch = "arm", instruction_set(arm::a32))]
fn plan_slimes(
    bodies: &[FruitBody],
    order: &[u8],
    sy: i32,
    budget: &mut SpriteBudget,
) -> [bool; MAX_FRUITS] {
    // Reserve room for every slime first. Upgrade large sprites first since
    // fine rotation is most visible there. Keep drawing order independent.
    let mut spans = [(0i16, 0u8, 0u8); MAX_FRUITS];
    for (i, f) in bodies.iter().enumerate() {
        let def = fruit_def(f.tier);
        let size = def.sprite_size as i32;
        let s = visual_squish(f);
        let offset = (def.radius_px * s + 128) >> 8;
        // Cover both the regular sprite and the offset of a compressed affine sprite.
        let y = slime_y(f, sy) - size / 2 + offset.min(0);
        let height = size + offset.max(1) - offset.min(0);
        budget.reserve(y, height, size as u16);
        if f.angle.wrapping_add(256) >> 9 != 0 || s != 0 {
            spans[i] = (y as i16, height as u8, def.sprite_size + 10);
        }
    }
    let mut affine = [false; MAX_FRUITS];
    // Keep some CPU time for the contact solver when the jar fills. Each
    // additional slime past 30 trades one matrix update for a baked pose.
    let mut slots = 32 - bodies.len().saturating_sub(30);
    for &i in order.iter().rev() {
        let (y, height, extra) = spans[i as usize];
        if extra != 0 && budget.try_add(y as i32, height as i32, extra as u16) {
            affine[i as usize] = true;
            slots -= 1;
            if slots == 0 {
                break;
            }
        }
    }
    affine
}

#[inline(always)]
fn visual_squish(f: &FruitBody) -> i32 {
    let s = f.squish_fp();
    if s.abs() < 6 {
        0
    } else {
        s
    }
}

#[inline(always)]
fn slime_y(f: &FruitBody, sy: i32) -> i32 {
    let hop = i32::from(f.pop_timer > 0) + i32::from(f.pop_timer > 5);
    JAR_PX_Y + f.y_px() - sy - hop
}

fn slime_rotation(index: usize) -> AffineMatrix {
    // GBA matrices map screen pixels back to the sprite, so invert the roll.
    AffineMatrix::from_rotation(Num::from_raw(-2 * index as i32))
}

// =============================================================================
// Low-level Single-Pass Tile Helpers
// =============================================================================

fn draw_frame_border(bg: &mut CachedBg, x: i32, y: i32, w: i32, h: i32, slice: &NineSlice) {
    bg.set_tile(x, y, slice.tl);
    for dx in 1..(w - 1) {
        bg.set_tile(x + dx, y, slice.t);
    }
    bg.set_tile(x + w - 1, y, slice.tr);
    for dy in 1..(h - 1) {
        bg.set_tile(x, y + dy, slice.l);
        bg.set_tile(x + w - 1, y + dy, slice.r);
    }
    bg.set_tile(x, y + h - 1, slice.bl);
    for dx in 1..(w - 1) {
        bg.set_tile(x + dx, y + h - 1, slice.b);
    }
    bg.set_tile(x + w - 1, y + h - 1, slice.br);
}

fn draw_scrim_outside(bg: &mut CachedBg, mx: i32, my: i32, mw: i32, mh: i32) {
    for y in 0..SCREEN_TILES_H {
        let in_y = y >= my && y < my + mh;
        for x in 0..SCREEN_TILES_W {
            if in_y && x >= mx && x < mx + mw {
                continue;
            }
            bg.set_tile(x, y, tile_ids::MODAL_SCRIM);
        }
    }
}

fn draw_text_dark(bg: &mut CachedBg, x: i32, y: i32, text: &str) {
    for (i, &b) in text.as_bytes().iter().enumerate() {
        bg.set_tile(x + i as i32, y, tile_ids::font_dark(b));
    }
}

fn draw_ribbon_modal_frame(
    bg: &mut CachedBg,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
    use_crowns: bool,
) {
    bg.set_tile(x, y, tile_ids::RIBBON_TOP_L);
    for dx in 1..(w - 1) {
        bg.set_tile(x + dx, y, tile_ids::RIBBON_TOP_C);
    }
    bg.set_tile(x + w - 1, y, tile_ids::RIBBON_TOP_R);

    bg.set_tile(x, y + 1, tile_ids::RIBBON_L);
    let inner_w = (w - 2) as usize;
    let mut row = [tile_ids::font_ribbon(b' ') as u16; 28];
    let t_start = inner_w.saturating_sub(title.len()) / 2;
    for (i, &b) in title.as_bytes().iter().enumerate() {
        if t_start + i < inner_w {
            row[t_start + i] = tile_ids::font_ribbon(b) as u16;
        }
    }
    if use_crowns && t_start >= 2 && t_start + title.len() + 1 < inner_w {
        row[t_start - 2] = tile_ids::ICON_CROWN_RIBBON as u16;
        row[t_start + title.len() + 1] = tile_ids::ICON_CROWN_RIBBON as u16;
    }
    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(x + 1 + i as i32, y + 1, t as usize);
    }
    bg.set_tile(x + w - 1, y + 1, tile_ids::RIBBON_R);

    bg.set_tile(x, y + 2, tile_ids::MODAL_FRAME.l);
    for dx in 1..(w - 1) {
        bg.set_tile(x + dx, y + 2, tile_ids::RIBBON_SEP);
    }
    bg.set_tile(x + w - 1, y + 2, tile_ids::MODAL_FRAME.r);

    for dy in 3..(h - 1) {
        bg.set_tile(x, y + dy, tile_ids::MODAL_FRAME.l);
        bg.set_tile(x + w - 1, y + dy, tile_ids::MODAL_FRAME.r);
    }

    bg.set_tile(x, y + h - 1, tile_ids::MODAL_FRAME.bl);
    for dx in 1..(w - 1) {
        bg.set_tile(x + dx, y + h - 1, tile_ids::MODAL_FRAME.b);
    }
    bg.set_tile(x + w - 1, y + h - 1, tile_ids::MODAL_FRAME.br);
}

fn draw_modal_blank_row(bg: &mut CachedBg, mx: i32, mw: i32, y: i32) {
    for dx in 1..(mw - 1) {
        bg.set_tile(mx + dx, y, tile_ids::SOLID_CREAM_CARD);
    }
}

fn draw_modal_disabled_row(bg: &mut CachedBg, mx: i32, mw: i32, y: i32, label: &str) {
    let inner_w = (mw - 2) as usize;
    let mut row = [tile_ids::SOLID_CREAM_CARD as u16; 28];
    for (i, &b) in label.as_bytes().iter().enumerate() {
        if 3 + i < inner_w {
            row[3 + i] = tile_ids::font_soft(b) as u16;
        }
    }
    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(mx + 1 + i as i32, y, t as usize);
    }
}

fn draw_modal_center_soft(bg: &mut CachedBg, mx: i32, mw: i32, y: i32, text: &str) {
    let inner_w = (mw - 2) as usize;
    let mut row = [tile_ids::SOLID_CREAM_CARD as u16; 28];
    let start = inner_w.saturating_sub(text.len()) / 2;
    for (i, &b) in text.as_bytes().iter().enumerate() {
        if start + i < inner_w {
            row[start + i] = tile_ids::font_soft(b) as u16;
        }
    }
    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(mx + 1 + i as i32, y, t as usize);
    }
}

fn draw_modal_kv_row(bg: &mut CachedBg, mx: i32, mw: i32, y: i32, key: &str, val: &str) {
    let inner_w = (mw - 2) as usize;
    let mut row = [tile_ids::SOLID_CREAM_CARD as u16; 28];
    for (i, &b) in key.as_bytes().iter().enumerate() {
        if 1 + i < inner_w {
            row[1 + i] = tile_ids::font_soft(b) as u16;
        }
    }
    let start = inner_w.saturating_sub(1 + val.len());
    for (i, &b) in val.as_bytes().iter().enumerate() {
        if start + i < inner_w {
            row[start + i] = tile_ids::font_card(b) as u16;
        }
    }
    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(mx + 1 + i as i32, y, t as usize);
    }
}

fn draw_modal_stat_row(
    bg: &mut CachedBg,
    mx: i32,
    mw: i32,
    y: i32,
    icon: Option<usize>,
    label: &str,
    val: u32,
) {
    let inner_w = (mw - 2) as usize;
    let mut row = [tile_ids::SOLID_CREAM_CARD as u16; 28];
    let mut col = 1usize;
    if let Some(ic) = icon {
        row[col] = ic as u16;
        col += 2;
    }
    for &b in label.as_bytes() {
        if col < inner_w {
            row[col] = tile_ids::font_soft(b) as u16;
            col += 1;
        }
    }
    let (digits, len) = format_u32_digits(val);
    let right_idx = inner_w.saturating_sub(2);
    for (i, &ch) in digits.iter().enumerate().take(len) {
        if right_idx >= i {
            row[right_idx - i] = tile_ids::font_card(ch) as u16;
        }
    }
    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(mx + 1 + i as i32, y, t as usize);
    }
}

fn draw_divider(bg: &mut CachedBg, mx: i32, mw: i32, y: i32) {
    let inner_w = (mw - 2) as usize;
    for i in 0..inner_w {
        let tile = if i == 0 {
            tile_ids::DIVIDER_L
        } else if i + 1 == inner_w {
            tile_ids::DIVIDER_R
        } else {
            tile_ids::DIVIDER_C
        };
        bg.set_tile(mx + 1 + i as i32, y, tile);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pill_row(
    bg: &mut CachedBg,
    plaque_x: i32,
    plaque_w: i32,
    y: i32,
    label: &str,
    right_val: Option<&str>,
    selected: bool,
    blink_arrow: bool,
) {
    let inner_w = (plaque_w - 2) as usize;
    let mut row = [0u16; 28];

    if selected {
        row[0] = tile_ids::PILL_L as u16;
        for slot in row.iter_mut().take(inner_w - 1).skip(1) {
            *slot = tile_ids::SOLID_CORAL as u16;
        }
        row[inner_w - 1] = tile_ids::PILL_R as u16;
        if blink_arrow && 1 < inner_w {
            row[1] = tile_ids::PILL_ARROW as u16;
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            if 3 + i < inner_w {
                row[3 + i] = tile_ids::font_pill(b) as u16;
            }
        }
        if let Some(val) = right_val {
            let start = inner_w.saturating_sub(1 + val.len());
            for (i, &b) in val.as_bytes().iter().enumerate() {
                if start + i < inner_w {
                    row[start + i] = tile_ids::font_pill(b) as u16;
                }
            }
        }
    } else {
        for slot in row.iter_mut().take(inner_w) {
            *slot = tile_ids::SOLID_CREAM_CARD as u16;
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            if 3 + i < inner_w {
                row[3 + i] = tile_ids::font_card(b) as u16;
            }
        }
        if let Some(val) = right_val {
            let start = inner_w.saturating_sub(1 + val.len());
            for (i, &b) in val.as_bytes().iter().enumerate() {
                if start + i < inner_w {
                    row[start + i] = tile_ids::font_card(b) as u16;
                }
            }
        }
    }

    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(plaque_x + 1 + i as i32, y, t as usize);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pill_row_score(
    bg: &mut CachedBg,
    plaque_x: i32,
    plaque_w: i32,
    y: i32,
    label: &str,
    score: u32,
    selected: bool,
    blink_arrow: bool,
) {
    let inner_w = (plaque_w - 2) as usize;
    let mut row = [0u16; 28];

    if selected {
        row[0] = tile_ids::PILL_L as u16;
        for slot in row.iter_mut().take(inner_w - 1).skip(1) {
            *slot = tile_ids::SOLID_CORAL as u16;
        }
        row[inner_w - 1] = tile_ids::PILL_R as u16;
        if blink_arrow && 1 < inner_w {
            row[1] = tile_ids::PILL_ARROW as u16;
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            if 3 + i < inner_w {
                row[3 + i] = tile_ids::font_pill(b) as u16;
            }
        }
    } else {
        for slot in row.iter_mut().take(inner_w) {
            *slot = tile_ids::SOLID_CREAM_CARD as u16;
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            if 3 + i < inner_w {
                row[3 + i] = tile_ids::font_card(b) as u16;
            }
        }
    }

    let (digits, len) = format_u32_digits(score);
    let right_idx = inner_w.saturating_sub(2);
    for (i, &ch) in digits.iter().enumerate().take(len) {
        if right_idx >= i {
            row[right_idx - i] = if selected {
                tile_ids::font_pill(ch) as u16
            } else {
                tile_ids::font_card(ch) as u16
            };
        }
    }

    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(plaque_x + 1 + i as i32, y, t as usize);
    }
}

fn format_u32_digits(mut val: u32) -> ([u8; 10], usize) {
    let mut buf = [b'0'; 10];
    let mut len = 0usize;
    if val == 0 {
        len = 1;
    } else {
        while val > 0 && len < buf.len() {
            buf[len] = b'0' + (val % 10) as u8;
            val /= 10;
            len += 1;
        }
    }
    (buf, len)
}

fn bgm_value_label(save: &SaveData) -> &'static str {
    if save.bgm_muted {
        return "<Off>";
    }
    match save.bgm_track % BGM_TRACK_COUNT {
        0 => "<Potion>",
        1 => "<Tavern>",
        2 => "<Arcane>",
        _ => "<Dungeon>",
    }
}

fn bgm_toast_label(save: &SaveData) -> &'static str {
    if save.bgm_muted {
        return "BGM: Off       ";
    }
    match save.bgm_track % BGM_TRACK_COUNT {
        0 => "BGM: Potion    ",
        1 => "BGM: Tavern    ",
        2 => "BGM: Arcane    ",
        _ => "BGM: Dungeon   ",
    }
}
