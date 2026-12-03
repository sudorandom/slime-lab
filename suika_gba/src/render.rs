//! Tilemap and fast upright hardware sprite rendering for Mochi Pop GBA (240x160).
//!
//! Uses per-background tile caches so idle frames perform zero VRAM mutations, and crisp
//! non-affine `Object` sprites for every bakery treat (half the GBA scanline OAM pixel cost
//! compared to affine sprites, with zero distracting spin!).

use agb::display::{
    object::{Object, SpriteVram},
    tile_data::TileData,
    tiled::{RegularBackground, RegularBackgroundSize, TileFormat, TileSetting},
    GraphicsFrame, Priority,
};
use suika_core::{
    fruit_def, GameState, SaveData, BGM_TRACK_COUNT, JAR_HEIGHT_PX, JAR_WIDTH_PX, NUM_TIERS,
};

use crate::assets::{backgrounds, sprites};
use crate::fx::FxState;
use crate::tile_ids::{self, NineSlice};

pub const SCREEN_TILES_W: i32 = 30;
pub const SCREEN_TILES_H: i32 = 20;

const CACHE_LEN: usize = (SCREEN_TILES_W * SCREEN_TILES_H) as usize;
const TILE_BLANK: u16 = 0xFFFE;
const TILE_UNKNOWN: u16 = 0xFFFF;

/// Jar interior top-left coordinates (`120x120` px = `15x15` tiles inside wooden walls).
pub const JAR_TILE_X: i32 = 2;
pub const JAR_TILE_Y: i32 = 4;
pub const JAR_PX_X: i32 = JAR_TILE_X * 8; // 16
pub const JAR_PX_Y: i32 = JAR_TILE_Y * 8; // 32

/// Screen Y center of the held slime waiting beneath the wizard hat above the cauldron.
pub const HELD_FRUIT_SCREEN_Y: i32 = JAR_PX_Y - 10; // 22

/// Right sidebar origin (`10` tiles = `80` px wide, `x = 19..=28`).
const SIDEBAR_X: i32 = 19;
const SIDEBAR_W: i32 = 10;

/// Center of the recessed NEXT treat preview well in screen pixels.
const NEXT_WELL_CENTER_X: i32 = (SIDEBAR_X + 5) * 8; // 192
const NEXT_WELL_CENTER_Y: i32 = 10 * 8; // 80

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenMode {
    Title,
    Playing,
    Paused,
    GameOver,
}

/// Thin wrapper around `RegularBackground` caching current tile indices to avoid redundant VRAM writes.
pub struct CachedBg {
    bg: RegularBackground,
    cache: [u16; CACHE_LEN],
}

impl CachedBg {
    fn new(priority: Priority) -> Self {
        Self {
            bg: RegularBackground::new(
                priority,
                RegularBackgroundSize::Background32x32,
                TileFormat::FourBpp,
            ),
            cache: [TILE_BLANK; CACHE_LEN],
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

pub struct Renderer {
    pub bg_back: CachedBg,
    pub bg_jar: CachedBg,
    pub bg_ui: CachedBg,
    pub bg_overlay: CachedBg,
    /// Pre-loaded OBJ VRAM handles so per-frame sprite submission skips all HashMap lookups.
    slime_vram: [SpriteVram; NUM_TIERS],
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
        let has_resume = save.active_run.is_some();
        let bgm_val = bgm_value_label(save);

        let px = 4;
        let pw = 22;
        let py = 10;
        let ph = if has_resume { 8 } else { 7 };

        for y in (py + ph)..SCREEN_TILES_H {
            for x in px..(px + pw) {
                self.bg_ui.clear_tile(x, y);
            }
        }

        draw_frame_border(&mut self.bg_ui, px, py, pw, ph, &tile_ids::MODAL_FRAME);

        if has_resume {
            let saved_score = save.active_run.as_ref().map(|r| r.score).unwrap_or(0);
            draw_pill_row_score(
                &mut self.bg_ui,
                px,
                pw,
                11,
                "CONTINUE",
                saved_score,
                selected == 0,
                blink,
            );
            draw_pill_row(
                &mut self.bg_ui,
                px,
                pw,
                12,
                "NEW GAME",
                None,
                selected == 1,
                blink,
            );
            draw_pill_row(
                &mut self.bg_ui,
                px,
                pw,
                13,
                "BGM",
                Some(bgm_val),
                selected == 2,
                blink,
            );
            draw_pill_row(
                &mut self.bg_ui,
                px,
                pw,
                14,
                "CONTROLS",
                None,
                selected == 3,
                blink,
            );
            draw_divider(&mut self.bg_ui, px, pw, 15);
            draw_modal_stat_row(
                &mut self.bg_ui,
                px,
                pw,
                16,
                Some(tile_ids::ICON_CROWN_CARD),
                "BEST",
                save.high_score,
            );
        } else {
            draw_pill_row(
                &mut self.bg_ui,
                px,
                pw,
                11,
                "PLAY GAME",
                None,
                selected == 0,
                blink,
            );
            draw_pill_row(
                &mut self.bg_ui,
                px,
                pw,
                12,
                "BGM",
                Some(bgm_val),
                selected == 1,
                blink,
            );
            draw_pill_row(
                &mut self.bg_ui,
                px,
                pw,
                13,
                "CONTROLS",
                None,
                selected == 2,
                blink,
            );
            draw_divider(&mut self.bg_ui, px, pw, 14);
            draw_modal_stat_row(
                &mut self.bg_ui,
                px,
                pw,
                15,
                Some(tile_ids::ICON_CROWN_CARD),
                "BEST",
                save.high_score,
            );
        }

        let hint_y = 19;
        for x in 0..SCREEN_TILES_W {
            self.bg_ui.clear_tile(x, hint_y);
        }
        draw_text_dark(&mut self.bg_ui, 6, hint_y, "A:SELECT  SEL:BGM");
    }

    // =========================================================================
    // Active Gameplay Background, Bakery Jar & Sidebar HUD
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

        for x in JAR_TILE_X..(JAR_TILE_X + 15) {
            self.bg_back.set_tile(x, 1, tile_ids::DROPPER_RAIL);
        }

        let left_wall = JAR_TILE_X - 1;
        let right_wall = JAR_TILE_X + 15;
        let bot_wall = JAR_TILE_Y + 15;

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

        // Right Sidebar Cards
        draw_nine_slice(
            &mut self.bg_ui,
            SIDEBAR_X,
            1,
            SIDEBAR_W,
            3,
            &tile_ids::CARD_FRAME,
        );
        draw_text_soft(&mut self.bg_ui, SIDEBAR_X + 1, 1, "SCORE");

        draw_nine_slice(
            &mut self.bg_ui,
            SIDEBAR_X,
            4,
            SIDEBAR_W,
            3,
            &tile_ids::CARD_FRAME,
        );
        self.bg_ui
            .set_tile(SIDEBAR_X + 1, 4, tile_ids::ICON_CROWN_CARD);
        draw_text_soft(&mut self.bg_ui, SIDEBAR_X + 2, 4, "BEST");

        draw_nine_slice(
            &mut self.bg_ui,
            SIDEBAR_X,
            7,
            SIDEBAR_W,
            6,
            &tile_ids::CARD_FRAME,
        );
        draw_text_soft(&mut self.bg_ui, SIDEBAR_X + 3, 7, "NEXT");
        draw_nine_slice(
            &mut self.bg_ui,
            SIDEBAR_X + 3,
            8,
            4,
            4,
            &tile_ids::WELL_FRAME,
        );

        draw_nine_slice(
            &mut self.bg_ui,
            SIDEBAR_X,
            13,
            SIDEBAR_W,
            7,
            &tile_ids::CARD_FRAME,
        );
        draw_text_soft(&mut self.bg_ui, SIDEBAR_X + 2, 13, "SLIMES");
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

        // Single-pass top bar write (zero VRAM tilemap churn on unchanged frames!).
        let mut top_row = [TILE_BLANK; 19];
        if track_toast_timer > 0 {
            top_row[1] = tile_ids::ICON_MUSIC_BG as u16;
            for (i, &b) in bgm_toast_label(save).as_bytes().iter().enumerate() {
                if 2 + i < top_row.len() {
                    top_row[2 + i] = tile_ids::font_dark(b) as u16;
                }
            }
        } else if game.danger_timer > 0 {
            if (fx.tick / 10).is_multiple_of(2) {
                for (i, &b) in b"! BOIL OVER !".iter().enumerate() {
                    top_row[3 + i] = tile_ids::font_dark(b) as u16;
                }
            }
        } else {
            for (i, &b) in b"SLIME LAB".iter().enumerate() {
                top_row[2 + i] = tile_ids::font_dark(b) as u16;
            }
        }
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
        for x in JAR_TILE_X..(JAR_TILE_X + 15) {
            self.bg_jar.set_tile(x, JAR_TILE_Y, danger_tile);
        }

        draw_u32_card_right(
            &mut self.bg_ui,
            SIDEBAR_X + 1,
            SIDEBAR_X + 8,
            2,
            fx.displayed_score,
        );
        draw_u32_card_right(
            &mut self.bg_ui,
            SIDEBAR_X + 1,
            SIDEBAR_X + 8,
            5,
            game.high_score.max(save.high_score),
        );

        // Evolution Chain mini-icons
        for tier in 0..6u8 {
            let hi = tier == game.max_tier;
            self.bg_ui.set_tile(
                SIDEBAR_X + 2 + tier as i32,
                15,
                tile_ids::mini_fruit_tile(tier, hi),
            );
        }
        for tier in 6..11u8 {
            let hi = tier == game.max_tier;
            self.bg_ui.set_tile(
                SIDEBAR_X + 2 + (tier - 6) as i32,
                16,
                tile_ids::mini_fruit_tile(tier, hi),
            );
        }
        self.bg_ui
            .set_tile(SIDEBAR_X + 7, 16, tile_ids::ICON_SUIKA_CARD);

        // Single-pass row 18 write (zero VRAM churn when combo/kings unchanged!).
        let mut bot_row = [tile_ids::SOLID_CREAM_CARD as u16; 8];
        if game.combo >= 2 && game.combo_timer > 0 {
            for (i, &b) in b"CHAIN".iter().enumerate() {
                bot_row[i] = tile_ids::font_card(b) as u16;
            }
            bot_row[6] = tile_ids::font_card(b'X') as u16;
            bot_row[7] = tile_ids::font_card(b'0' + (game.combo.min(9) as u8)) as u16;
        } else {
            bot_row[0] = tile_ids::ICON_SUIKA_CARD as u16;
            bot_row[1] = tile_ids::font_soft(b'X') as u16;
            let (digits, len) = format_u32_digits(game.crowns);
            for (i, &ch) in digits.iter().enumerate().take(len) {
                if 7 >= i {
                    bot_row[7 - i] = tile_ids::font_card(ch) as u16;
                }
            }
        }
        for (i, &cell) in bot_row.iter().enumerate() {
            self.bg_ui
                .set_tile(SIDEBAR_X + 1 + i as i32, 18, cell as usize);
        }
    }

    // =========================================================================
    // Modal Overlays (Controls, Pause, Game Over)
    // =========================================================================

    pub fn clear_overlay(&mut self) {
        self.bg_overlay.clear_all();
    }

    pub fn draw_controls_overlay(&mut self, tick: u32) {
        let mx = 3;
        let my = 2;
        let mw = 24;
        let mh = 16;

        draw_scrim_outside(&mut self.bg_overlay, mx, my, mw, mh);
        draw_ribbon_modal_frame(&mut self.bg_overlay, mx, my, mw, mh, "CONTROLS", false);

        let lines = [
            ("D-PAD", "AIM WIZARD HAT"),
            ("A", "DROP SLIME"),
            ("HOLD B", "SLOW PRECISION"),
            ("L / R", "FINE NUDGE"),
            ("SELECT", "NEXT BGM TRACK"),
            ("START", "PAUSE / SAVE"),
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
            "BACK",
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
        draw_ribbon_modal_frame(&mut self.bg_overlay, mx, my, mw, mh, "PAUSED", false);

        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 3);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 4,
            "RESUME",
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
            Some(if save.sfx_muted { "<OFF>" } else { "<ON>" }),
            selected == 2,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 7,
            "RESTART",
            None,
            selected == 3,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 8,
            "TITLE",
            None,
            selected == 4,
            blink,
        );
        draw_divider(&mut self.bg_overlay, mx, mw, my + 9);
        draw_modal_center_soft(&mut self.bg_overlay, mx, mw, my + 10, "RUN SAVED");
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
            "NEW BEST!"
        } else {
            "BOIL OVER"
        };
        draw_ribbon_modal_frame(&mut self.bg_overlay, mx, my, mw, mh, title, is_new_best);

        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 3);
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 4,
            Some(tile_ids::ICON_STAR_CARD),
            "SCORE",
            game.score,
        );
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 5,
            Some(tile_ids::ICON_CROWN_CARD),
            "BEST",
            game.high_score,
        );
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 6,
            Some(tile_ids::ICON_SUIKA_CARD),
            "KINGS",
            game.crowns,
        );
        draw_modal_kv_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 7,
            "TOP SLIME",
            fruit_def(game.max_tier).name,
        );
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 8,
            None,
            "MERGES",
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
                "PLAY AGAIN",
                None,
                selected == 0,
                blink,
            );
            draw_pill_row(
                &mut self.bg_overlay,
                mx,
                mw,
                my + 12,
                "TITLE SCREEN",
                None,
                selected == 1,
                blink,
            );
        } else {
            draw_modal_disabled_row(&mut self.bg_overlay, mx, mw, my + 11, "PLAY AGAIN");
            draw_modal_disabled_row(&mut self.bg_overlay, mx, mw, my + 12, "TITLE SCREEN");
        }
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 13);
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 14);
    }

    // =========================================================================
    // Frame Commit & Fast Non-Affine Hardware OAM Sprite Submission
    // =========================================================================

    pub fn show(
        &self,
        frame: &mut GraphicsFrame<'_>,
        mode: ScreenMode,
        show_overlay: bool,
        game: &GameState,
        fx: &FxState,
    ) {
        self.bg_back.show(frame);
        if mode != ScreenMode::Title {
            self.bg_jar.show(frame);
        }
        self.bg_ui.show(frame);
        if show_overlay || mode == ScreenMode::Paused || mode == ScreenMode::GameOver {
            self.bg_overlay.show(frame);
        }

        if mode == ScreenMode::Title {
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

        // 1. Celebratory Popup Badge
        if fx.badge.active && mode == ScreenMode::Playing {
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
            obj.set_pos((p.x >> 8, p.y >> 8)).set_priority(Priority::P1);
            obj.show(frame);
        }

        // 3. Sidebar NEXT slime preview inside recessed crystal well
        if mode == ScreenMode::Playing || mode == ScreenMode::Paused {
            let next_idx = (game.next_tier as usize).min(NUM_TIERS - 1);
            let half = tile_ids::fruit_sprite(game.next_tier).1;
            let mut next_obj = Object::new(self.slime_vram[next_idx].clone());
            next_obj
                .set_pos((NEXT_WELL_CENTER_X - half, NEXT_WELL_CENTER_Y - half))
                .set_priority(Priority::P1);
            next_obj.show(frame);
        }

        // 4. Enchanted Wizard Hat + Held Slime + Vertical Dotted Aim Guide
        if mode == ScreenMode::Playing && !game.game_over {
            let drop_screen_x = JAR_PX_X + game.dropper_x_px();
            let cloud_frame = if fx.cloud_blink > 0 {
                tile_ids::SPR_CLOUD_DROP
            } else {
                tile_ids::SPR_CLOUD_IDLE
            };
            let hat_y = if game.drop_cooldown == 0 {
                (HELD_FRUIT_SCREEN_Y - fruit_def(game.current_tier).radius_px - 10).clamp(2, 8)
            } else {
                6
            };
            let mut cloud = Object::new(self.hat_vram[cloud_frame].clone());
            cloud
                .set_pos((drop_screen_x - 16, hat_y))
                .set_priority(Priority::P1);
            cloud.show(frame);

            if game.drop_cooldown == 0 {
                let cur_idx = (game.current_tier as usize).min(NUM_TIERS - 1);
                let half = tile_ids::fruit_sprite(game.current_tier).1;
                let mut held = Object::new(self.slime_vram[cur_idx].clone());
                held.set_pos((drop_screen_x - half, HELD_FRUIT_SCREEN_Y - half))
                    .set_priority(Priority::P1);
                held.show(frame);

                let land_y = JAR_PX_Y + game.aim_landing_y_px();
                let start_y = HELD_FRUIT_SCREEN_Y + fruit_def(game.current_tier).radius_px + 2;
                let mut y = start_y;
                let mut segs = 0usize;
                while y + 4 < land_y && segs < 10 {
                    let mut dot = Object::new(self.fx_vram[tile_ids::SPR_FX_AIM_DOT].clone());
                    dot.set_pos((drop_screen_x - 4, y))
                        .set_priority(Priority::P2);
                    dot.show(frame);
                    y += 10;
                    segs += 1;
                }
            }
        }

        // 5. All Active Upright Slimes (Pre-cached VRAM handles, zero HashMap lookups!)
        for f in game.active_fruits() {
            let idx = (f.tier as usize).min(NUM_TIERS - 1);
            let half = tile_ids::fruit_sprite(f.tier).1;
            let pop_hop = if f.pop_timer > 5 {
                2
            } else if f.pop_timer > 0 {
                1
            } else {
                0
            };
            let px = JAR_PX_X + f.x_px() - half - sx;
            let py = JAR_PX_Y + f.y_px() - half - sy - pop_hop;

            if !(-64..=240).contains(&px) || !(-64..=160).contains(&py) {
                continue;
            }

            let mut obj = Object::new(self.slime_vram[idx].clone());
            obj.set_pos((px, py)).set_priority(Priority::P1);
            obj.show(frame);
        }

        let _ = (JAR_WIDTH_PX, JAR_HEIGHT_PX, NUM_TIERS);
    }
}

// =============================================================================
// Low-level Single-Pass Tile Helpers
// =============================================================================

fn draw_nine_slice(bg: &mut CachedBg, x: i32, y: i32, w: i32, h: i32, slice: &NineSlice) {
    for dy in 0..h {
        for dx in 0..w {
            let tile = match (dx == 0, dx == w - 1, dy == 0, dy == h - 1) {
                (true, _, true, _) => slice.tl,
                (_, true, true, _) => slice.tr,
                (true, _, _, true) => slice.bl,
                (_, true, _, true) => slice.br,
                (_, _, true, _) => slice.t,
                (_, _, _, true) => slice.b,
                (true, _, _, _) => slice.l,
                (_, true, _, _) => slice.r,
                _ => slice.c,
            };
            bg.set_tile(x + dx, y + dy, tile);
        }
    }
}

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

fn draw_text_soft(bg: &mut CachedBg, x: i32, y: i32, text: &str) {
    for (i, &b) in text.as_bytes().iter().enumerate() {
        bg.set_tile(x + i as i32, y, tile_ids::font_soft(b));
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

fn draw_u32_card_right(bg: &mut CachedBg, left_x: i32, right_x: i32, y: i32, val: u32) {
    let (buf, len) = format_u32_digits(val);
    let first_digit_x = right_x - (len as i32) + 1;
    for x in left_x..first_digit_x {
        bg.set_tile(x, y, tile_ids::SOLID_CREAM_CARD);
    }
    for (i, &ch) in buf.iter().enumerate().take(len) {
        let x = right_x - i as i32;
        if x >= left_x {
            bg.set_tile(x, y, tile_ids::font_card(ch));
        }
    }
}

fn bgm_value_label(save: &SaveData) -> &'static str {
    if save.bgm_muted {
        return "<OFF>";
    }
    match save.bgm_track % BGM_TRACK_COUNT {
        0 => "<POTION>",
        1 => "<TAVERN>",
        2 => "<ARCANE>",
        _ => "<DUNGEON>",
    }
}

fn bgm_toast_label(save: &SaveData) -> &'static str {
    if save.bgm_muted {
        return "BGM: OFF       ";
    }
    match save.bgm_track % BGM_TRACK_COUNT {
        0 => "BGM: POTION    ",
        1 => "BGM: TAVERN    ",
        2 => "BGM: ARCANE    ",
        _ => "BGM: DUNGEON   ",
    }
}
