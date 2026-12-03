//! Mochi Pop — Cozy Pastel Patisserie merge game for Game Boy Advance.

#![no_std]
#![no_main]

mod assets;
mod audio;
mod fx;
mod render;
mod storage;
mod tile_ids;

use agb::input::{Button, ButtonController, Tri};
use agb::Gba;
use suika_core::{GameState, SaveData, MAX_TIER};

use crate::assets::backgrounds;
use crate::audio::{AudioPlayer, Sfx};
use crate::fx::FxState;
use crate::render::{Renderer, ScreenMode, HELD_FRUIT_SCREEN_Y, JAR_PX_X, JAR_PX_Y};
use crate::storage::Storage;

const TRACK_TOAST_FRAMES: u8 = 90;
/// Input lockout frames (~1.5s) on Game Over so rapid A presses don't dismiss the screen.
const GAMEOVER_INPUT_LOCKOUT_FRAMES: u8 = 90;
/// Debounce frames (~0.33s) before auto-saving after a drop, landing, or merge settles.
const AUTOSAVE_DEBOUNCE_FRAMES: u8 = 20;
/// Maximum frames (~1.0s) a dirty board waits before forcing an SRAM auto-save.
const AUTOSAVE_MAX_WAIT_FRAMES: u8 = 60;

#[inline]
fn tri_to_i8(t: Tri) -> i8 {
    match t {
        Tri::Negative => -1,
        Tri::Zero => 0,
        Tri::Positive => 1,
    }
}

#[agb::entry]
fn main(mut gba: Gba) -> ! {
    // 1. Initialize 32KiB SRAM persistence and load saved stats / mid-run state.
    let mut storage = Storage::init(&mut gba.save);
    let mut save_data: SaveData = storage.load();

    // 2. Initialize graphics and load combined 4bpp background palettes.
    let mut gfx = gba.graphics.get();
    gfx.set_background_palettes(backgrounds::PALETTES);
    let mut renderer = Renderer::new();

    // 3. Initialize 18157 Hz cozy 4-track lo-fi audio mixer.
    let mut audio = AudioPlayer::new(
        &mut gba.mixer,
        save_data.bgm_track,
        save_data.bgm_muted,
        save_data.sfx_muted,
    );

    // 4. Input controller and state machine.
    let mut input = ButtonController::new();
    let mut frame_counter: u32 = 1;
    let mut mode = ScreenMode::Title;
    let mut menu_idx: usize = 0;
    let mut controls_open = false;
    let mut is_new_best = false;
    let mut run_start_best: u32 = save_data.high_score;
    let mut celebrated_new_best = false;
    let mut track_toast_timer: u8 = 0;
    let mut gameover_lockout: u8 = 0;
    let mut save_dirty = false;
    let mut save_debounce: u8 = 0;
    let mut save_max_wait: u8 = 0;

    let mut game = GameState::new(0x1357_9BDF, save_data.high_score);
    let mut fx = FxState::new(0x2468_ACE1, 0);

    renderer.draw_title_static();
    renderer.draw_title_menu(&save_data, menu_idx, 0);

    loop {
        frame_counter = frame_counter.wrapping_add(1);
        input.update();

        match mode {
            ScreenMode::Title => {
                fx.update_title_ambient();
                if controls_open {
                    if input.is_just_pressed(Button::A)
                        || input.is_just_pressed(Button::B)
                        || input.is_just_pressed(Button::Start)
                    {
                        controls_open = false;
                        renderer.clear_overlay();
                        audio.play_sfx(Sfx::Switch);
                    } else {
                        renderer.draw_controls_overlay(fx.tick);
                    }
                } else {
                    let has_resume = save_data.active_run.is_some();
                    let item_count = if has_resume { 4 } else { 3 };
                    let bgm_row = item_count - 2;
                    let controls_row = item_count - 1;

                    if input.is_just_pressed(Button::Up) {
                        menu_idx = (menu_idx + item_count - 1) % item_count;
                        audio.play_sfx(Sfx::Move);
                    } else if input.is_just_pressed(Button::Down) {
                        menu_idx = (menu_idx + 1) % item_count;
                        audio.play_sfx(Sfx::Move);
                    }

                    if menu_idx == bgm_row && input.is_just_pressed(Button::Left) {
                        let (t, muted) = audio.step_menu_bgm(-1);
                        save_data.bgm_track = t;
                        save_data.bgm_muted = muted;
                        storage.save(&save_data);
                        audio.play_sfx(Sfx::Switch);
                    } else if (menu_idx == bgm_row && input.is_just_pressed(Button::Right))
                        || input.is_just_pressed(Button::Select)
                    {
                        let (t, muted) = audio.step_menu_bgm(1);
                        save_data.bgm_track = t;
                        save_data.bgm_muted = muted;
                        storage.save(&save_data);
                        audio.play_sfx(Sfx::Switch);
                    } else if input.is_just_pressed(Button::A)
                        || input.is_just_pressed(Button::Start)
                    {
                        let seed = frame_counter.wrapping_mul(0x9E37_79B9) ^ save_data.total_games;

                        if has_resume && menu_idx == 0 {
                            if let Some(ref run) = save_data.active_run {
                                game = GameState::from_saved_run(run, save_data.high_score);
                            } else {
                                game = GameState::new(seed, save_data.high_score);
                            }
                            fx.reset(game.score);
                            is_new_best = false;
                            run_start_best = save_data.high_score;
                            celebrated_new_best = false;
                            track_toast_timer = 0;
                            save_dirty = false;
                            save_debounce = 0;
                            save_max_wait = 0;
                            mode = ScreenMode::Playing;
                            audio.resume_bgm();
                            audio.play_sfx(Sfx::Switch);
                            renderer.draw_play_static();
                            renderer.draw_play_dynamic(&game, &save_data, &fx, track_toast_timer);
                        } else if (!has_resume && menu_idx == 0) || (has_resume && menu_idx == 1) {
                            game = GameState::new(seed, save_data.high_score);
                            save_data.snapshot_run(&game);
                            storage.save(&save_data);
                            fx.reset(0);
                            is_new_best = false;
                            run_start_best = save_data.high_score;
                            celebrated_new_best = false;
                            track_toast_timer = 0;
                            save_dirty = false;
                            save_debounce = 0;
                            save_max_wait = 0;
                            mode = ScreenMode::Playing;
                            audio.resume_bgm();
                            audio.play_sfx(Sfx::Switch);
                            renderer.draw_play_static();
                            renderer.draw_play_dynamic(&game, &save_data, &fx, track_toast_timer);
                        } else if menu_idx == controls_row {
                            controls_open = true;
                            audio.play_sfx(Sfx::Switch);
                            renderer.draw_controls_overlay(fx.tick);
                        } else {
                            let (t, muted) = audio.step_menu_bgm(1);
                            save_data.bgm_track = t;
                            save_data.bgm_muted = muted;
                            storage.save(&save_data);
                            audio.play_sfx(Sfx::Switch);
                        }
                    }

                    if mode == ScreenMode::Title {
                        renderer.draw_title_menu(&save_data, menu_idx, fx.tick);
                    }
                }
            }

            ScreenMode::Playing => {
                track_toast_timer = track_toast_timer.saturating_sub(1);

                // Pause with START (and snapshot active run to SRAM cleanly outside active physics).
                if input.is_just_pressed(Button::Start) {
                    save_data.snapshot_run(&game);
                    storage.save(&save_data);
                    save_dirty = false;
                    save_debounce = 0;
                    save_max_wait = 0;
                    menu_idx = 0;
                    mode = ScreenMode::Paused;
                    audio.play_sfx(Sfx::Switch);
                    renderer.draw_pause_overlay(&save_data, menu_idx, fx.tick);
                } else {
                    // Live track switcher with SELECT (also snapshots current board so SRAM stays fresh).
                    if input.is_just_pressed(Button::Select) {
                        let (t, muted) = audio.next_live_track();
                        save_data.bgm_track = t;
                        save_data.bgm_muted = muted;
                        save_data.snapshot_run(&game);
                        storage.save(&save_data);
                        save_dirty = false;
                        save_debounce = 0;
                        save_max_wait = 0;
                        track_toast_timer = TRACK_TOAST_FRAMES;
                        audio.play_sfx(Sfx::Switch);
                    }

                    // Aim dropper smoothly with D-Pad Left/Right (hold B for slow precision).
                    let slow = input.is_pressed(Button::B);
                    let dir = tri_to_i8(input.x_tri());
                    if dir != 0 {
                        game.move_dropper(dir, slow);
                    } else if input.is_just_pressed(Button::L) {
                        game.move_dropper(-1, true);
                    } else if input.is_just_pressed(Button::R) {
                        game.move_dropper(1, true);
                    }

                    // Drop current treat with A.
                    let mut dropped_now = false;
                    if input.is_just_pressed(Button::A) && game.drop_current().is_some() {
                        dropped_now = true;
                        fx.trigger_drop(JAR_PX_X + game.dropper_x_px(), HELD_FRUIT_SCREEN_Y);
                        audio.play_sfx(Sfx::Drop);
                    }

                    // Advance zero-division fixed-point 2D physics simulation by 1 frame.
                    let step = game.step_frame();
                    fx.update(game.score);

                    // Soft landing tap ONLY on a freshly dropped treat's first solid touch.
                    if step.first_landed && step.merge_count == 0 {
                        audio.play_sfx(Sfx::Land);
                    }

                    // Process merge events (SFX, particles, popup badges, shake).
                    let mut highest_merged_tier: Option<u8> = None;
                    let mut any_double_crown = false;
                    for ev in step.merge_slice() {
                        let celebrate_best = !celebrated_new_best
                            && run_start_best > 0
                            && game.score > run_start_best;
                        if celebrate_best {
                            celebrated_new_best = true;
                        }
                        fx.trigger_merge(JAR_PX_X, JAR_PX_Y, ev, celebrate_best);
                        if ev.is_double_crown {
                            any_double_crown = true;
                        }
                        highest_merged_tier = Some(
                            highest_merged_tier
                                .map(|prev| prev.max(ev.new_tier))
                                .unwrap_or(ev.new_tier),
                        );
                    }

                    if any_double_crown {
                        audio.play_sfx(Sfx::GrandPop);
                    } else if let Some(tier) = highest_merged_tier {
                        if tier >= MAX_TIER {
                            audio.play_sfx(Sfx::GrandPop);
                        } else if tier >= 7 {
                            audio.play_sfx(Sfx::MergeHigh);
                        } else if tier >= 4 {
                            audio.play_sfx(Sfx::MergeMid);
                        } else {
                            audio.play_sfx(Sfx::MergeLow);
                        }
                    }

                    if step.became_game_over {
                        is_new_best = game.score > run_start_best && game.score > 0;
                        save_data.record_game_over(&game);
                        storage.save(&save_data);
                        save_dirty = false;
                        save_debounce = 0;
                        save_max_wait = 0;
                        audio.pause_bgm();
                        audio.play_sfx(Sfx::GameOver);
                        menu_idx = 0;
                        gameover_lockout = GAMEOVER_INPUT_LOCKOUT_FRAMES;
                        mode = ScreenMode::GameOver;
                        renderer.draw_play_dynamic(&game, &save_data, &fx, 0);
                        renderer.draw_gameover_overlay(
                            &game,
                            is_new_best,
                            menu_idx,
                            fx.tick,
                            false,
                        );
                    } else {
                        // Auto-save mid-run cauldron, score, and high score after drops, landings, or merges
                        // so resetting or closing the emulator without pausing preserves progress!
                        if dropped_now
                            || step.first_landed
                            || step.merge_count > 0
                            || step.new_high_score
                        {
                            if !save_dirty {
                                save_max_wait = AUTOSAVE_MAX_WAIT_FRAMES;
                            }
                            save_dirty = true;
                            save_debounce = AUTOSAVE_DEBOUNCE_FRAMES;
                        }
                        if save_dirty {
                            save_debounce = save_debounce.saturating_sub(1);
                            save_max_wait = save_max_wait.saturating_sub(1);
                            if save_debounce == 0 || save_max_wait == 0 || step.new_high_score {
                                save_data.snapshot_run(&game);
                                storage.save(&save_data);
                                save_dirty = false;
                                save_debounce = 0;
                                save_max_wait = 0;
                            }
                        }
                        renderer.draw_play_dynamic(&game, &save_data, &fx, track_toast_timer);
                    }
                }
            }

            ScreenMode::Paused => {
                fx.tick = fx.tick.wrapping_add(1);
                let item_count = 5;

                if input.is_just_pressed(Button::Up) {
                    menu_idx = (menu_idx + item_count - 1) % item_count;
                    audio.play_sfx(Sfx::Move);
                } else if input.is_just_pressed(Button::Down) {
                    menu_idx = (menu_idx + 1) % item_count;
                    audio.play_sfx(Sfx::Move);
                } else if input.is_just_pressed(Button::B) || input.is_just_pressed(Button::Start) {
                    mode = ScreenMode::Playing;
                    renderer.clear_overlay();
                    audio.play_sfx(Sfx::Switch);
                } else if menu_idx == 1 && input.is_just_pressed(Button::Left) {
                    let (t, muted) = audio.step_menu_bgm(-1);
                    save_data.bgm_track = t;
                    save_data.bgm_muted = muted;
                    storage.save(&save_data);
                    audio.play_sfx(Sfx::Switch);
                } else if (menu_idx == 1 && input.is_just_pressed(Button::Right))
                    || input.is_just_pressed(Button::Select)
                {
                    let (t, muted) = audio.step_menu_bgm(1);
                    save_data.bgm_track = t;
                    save_data.bgm_muted = muted;
                    storage.save(&save_data);
                    audio.play_sfx(Sfx::Switch);
                } else if menu_idx == 2
                    && (input.is_just_pressed(Button::Left) || input.is_just_pressed(Button::Right))
                {
                    let muted = !audio.sfx_muted;
                    audio.set_sfx_muted(muted);
                    save_data.sfx_muted = muted;
                    storage.save(&save_data);
                    if !muted {
                        audio.play_sfx(Sfx::Switch);
                    }
                } else if input.is_just_pressed(Button::A) {
                    match menu_idx {
                        0 => {
                            mode = ScreenMode::Playing;
                            renderer.clear_overlay();
                            audio.play_sfx(Sfx::Switch);
                        }
                        1 => {
                            let (t, muted) = audio.step_menu_bgm(1);
                            save_data.bgm_track = t;
                            save_data.bgm_muted = muted;
                            storage.save(&save_data);
                            audio.play_sfx(Sfx::Switch);
                        }
                        2 => {
                            let muted = !audio.sfx_muted;
                            audio.set_sfx_muted(muted);
                            save_data.sfx_muted = muted;
                            storage.save(&save_data);
                            if !muted {
                                audio.play_sfx(Sfx::Switch);
                            }
                        }
                        3 => {
                            let seed =
                                frame_counter.wrapping_mul(0x9E37_79B9) ^ save_data.total_games;
                            game = GameState::new(seed, save_data.high_score);
                            save_data.snapshot_run(&game);
                            storage.save(&save_data);
                            fx.reset(0);
                            is_new_best = false;
                            run_start_best = save_data.high_score;
                            celebrated_new_best = false;
                            track_toast_timer = 0;
                            mode = ScreenMode::Playing;
                            renderer.clear_overlay();
                            renderer.draw_play_static();
                            renderer.draw_play_dynamic(&game, &save_data, &fx, track_toast_timer);
                            audio.play_sfx(Sfx::Switch);
                        }
                        _ => {
                            menu_idx = 0;
                            mode = ScreenMode::Title;
                            fx.reset(0);
                            renderer.draw_title_static();
                            renderer.draw_title_menu(&save_data, menu_idx, fx.tick);
                            audio.play_sfx(Sfx::Switch);
                        }
                    }
                }

                if mode == ScreenMode::Paused {
                    renderer.draw_pause_overlay(&save_data, menu_idx, fx.tick);
                }
            }

            ScreenMode::GameOver => {
                fx.tick = fx.tick.wrapping_add(1);
                if gameover_lockout > 0 {
                    gameover_lockout -= 1;
                } else if input.is_just_pressed(Button::Up) || input.is_just_pressed(Button::Down) {
                    menu_idx = 1 - menu_idx;
                    audio.play_sfx(Sfx::Move);
                } else if input.is_just_pressed(Button::A) || input.is_just_pressed(Button::Start) {
                    if menu_idx == 0 {
                        let seed = frame_counter.wrapping_mul(0x9E37_79B9) ^ save_data.total_games;
                        game = GameState::new(seed, save_data.high_score);
                        save_data.snapshot_run(&game);
                        storage.save(&save_data);
                        fx.reset(0);
                        is_new_best = false;
                        run_start_best = save_data.high_score;
                        celebrated_new_best = false;
                        track_toast_timer = 0;
                        mode = ScreenMode::Playing;
                        audio.resume_bgm();
                        audio.play_sfx(Sfx::Switch);
                        renderer.clear_overlay();
                        renderer.draw_play_static();
                        renderer.draw_play_dynamic(&game, &save_data, &fx, track_toast_timer);
                    } else {
                        menu_idx = 0;
                        mode = ScreenMode::Title;
                        fx.reset(0);
                        audio.resume_bgm();
                        audio.play_sfx(Sfx::Switch);
                        renderer.draw_title_static();
                        renderer.draw_title_menu(&save_data, menu_idx, fx.tick);
                    }
                }

                if mode == ScreenMode::GameOver {
                    renderer.draw_gameover_overlay(
                        &game,
                        is_new_best,
                        menu_idx,
                        fx.tick,
                        gameover_lockout == 0,
                    );
                }
            }
        }

        // Mix audio and commit frame on VBlank!
        audio.frame();
        let mut frame = gfx.frame();
        renderer.show(&mut frame, mode, controls_open, &game, &fx);
        frame.commit();
    }
}
