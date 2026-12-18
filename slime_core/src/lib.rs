#![no_std]

#[cfg(test)]
extern crate std;

pub mod fruits;
pub mod omnibuf_codec;
pub mod physics;
pub mod rng;
pub mod save;

pub const SAVE_VERSION: u8 = 1;
pub const BGM_TRACK_COUNT: u8 = 4;

pub use fruits::{
    fruit_def, isqrt_u32, FruitDef, DOUBLE_CROWN_BONUS, FP_ONE, FP_SHIFT, FRUITS, INV_DIST_Q4,
    MASS_RATIO_LUT, MAX_DIST_Q4, MAX_SPAWN_TIER, MAX_TIER, NUM_TIERS,
};
pub use omnibuf_codec::{
    decode_save_data, encode_save_data, encode_save_data_opts, MAX_SAVE_PACKET_LEN,
};
pub use physics::{
    FruitBody, GameState, MergeEvent, StepOutcome, COMBO_WINDOW_FRAMES, DANGER_LIMIT_FRAMES,
    DANGER_LINE_Y_FP, DROPPER_SPEED_FAST_FP, DROPPER_SPEED_SLOW_FP, DROP_COOLDOWN_FRAMES,
    DROP_SPAWN_Y_FP, JAR_HEIGHT_FP, JAR_HEIGHT_PX, JAR_WIDTH_FP, JAR_WIDTH_PX, MAX_FRUITS,
    MAX_MERGE_EVENTS, SPAWN_GRACE_FRAMES,
};
pub use rng::XorShift32;
pub use save::{SaveData, SavedFruit, SavedRun};

#[cfg(test)]
mod tests {
    use super::*;

    fn test_body(tier: u8, x_px: i32, y_px: i32, vx: i32, vy: i32) -> FruitBody {
        let mut b = FruitBody::EMPTY;
        b.tier = tier;
        b.x = x_px << FP_SHIFT;
        b.y = y_px << FP_SHIFT;
        b.vx = vx;
        b.vy = vy;
        b.render_x_px = x_px as i16;
        b.render_y_px = y_px as i16;
        b
    }

    #[test]
    fn treat_catalog_and_luts_are_valid() {
        assert_eq!(FRUITS.len(), NUM_TIERS);
        let mut prev_r = 0;
        let mut prev_pts = 0;
        for (idx, def) in FRUITS.iter().enumerate() {
            assert_eq!(def.tier as usize, idx);
            assert!(!def.name.is_empty());
            assert!(def.radius_px > prev_r, "radius must grow strictly");
            assert!(def.merge_points > prev_pts, "points must grow strictly");
            assert_eq!(def.mass, def.radius_px * def.radius_px);
            assert!(def.radius_px * 2 <= def.sprite_size as i32);
            if idx <= MAX_SPAWN_TIER as usize {
                assert!(def.spawn_weight > 0);
            } else {
                assert_eq!(def.spawn_weight, 0);
            }
            prev_r = def.radius_px;
            prev_pts = def.merge_points;
        }
        assert_eq!(fruit_def(99).tier, MAX_TIER);

        // Verify mass ratio symmetry: ratio(a,b) + ratio(b,a) ~= 256
        for (a, row) in MASS_RATIO_LUT.iter().enumerate() {
            for (b, &ab) in row.iter().enumerate() {
                let sum = ab + MASS_RATIO_LUT[b][a];
                assert!((255..=256).contains(&sum));
            }
        }
        // Verify reciprocal LUT for Q4 distances
        for (d, &inv) in INV_DIST_Q4.iter().enumerate().skip(2) {
            assert_eq!(inv as usize, 65536 / d);
        }
    }

    #[test]
    fn integer_sqrt_accuracy() {
        for n in 0u32..5000 {
            let s = isqrt_u32(n);
            assert!(s * s <= n);
            assert!((s + 1) * (s + 1) > n);
        }
        for &n in &[100_000u32, 1_000_000, 500_000_000, u32::MAX - 100] {
            let s = isqrt_u32(n) as u64;
            assert!(s * s <= n as u64);
            assert!((s + 1) * (s + 1) > n as u64);
        }
    }

    #[test]
    fn dropper_movement_clamping_gravity_and_single_landing_sound() {
        let mut game = GameState::new(42, 0);
        game.current_tier = 4; // Purin r = 13
        game.clamp_dropper_x();

        for _ in 0..100 {
            game.move_dropper(-1, false);
        }
        assert_eq!(game.dropper_x, (13 + 1) << FP_SHIFT);

        for _ in 0..200 {
            game.move_dropper(1, false);
        }
        assert_eq!(game.dropper_x, (JAR_WIDTH_PX - 13 - 1) << FP_SHIFT);

        assert!(game.drop_current().is_some());
        assert_eq!(game.fruit_count(), 1);
        assert!(!game.can_drop());

        let mut landing_sounds = 0u32;
        let mut rebounded = false;
        for _ in 0..120 {
            let out = game.step_frame();
            let f = &game.active_fruits()[0];
            assert_eq!(f.angle, 0, "a straight drop should not spin");
            if out.first_landed {
                landing_sounds += 1;
                assert!(f.squish_fp() > 0);
            }
            rebounded |= f.squish_fp() < 0;
        }
        assert!(rebounded);
        assert_eq!(
            landing_sounds, 1,
            "dropped piece must trigger landing tap exactly once"
        );
        assert!(game.can_drop());
        let f = game.active_fruits()[0];
        assert_eq!(f.squish_fp(), 0);
        assert_eq!(f.y, JAR_HEIGHT_FP - fruit_def(4).radius_fp());
        assert!(f.vy.abs() <= 4);
        assert!(!game.game_over);
    }

    #[test]
    fn floor_roll_matches_distance_and_radius_then_stops_in_place() {
        for tier in [0, 4, MAX_TIER] {
            let r = fruit_def(tier).radius_px;
            for dir in [-1, 1] {
                let mut game = GameState::new(1, 0);
                game.push_fruit(test_body(tier, 100, JAR_HEIGHT_PX - r, dir * 512, 0));
                let mut turn = 0;
                for _ in 0..120 {
                    game.step_frame();
                    let f = &game.active_fruits()[0];
                    turn += i32::from(f.omega);
                    assert_eq!(f.angle, turn as u16);
                }
                let f = &game.active_fruits()[0];
                let travel = f.x - 100 * FP_ONE;
                assert!(travel * dir > 10 * FP_ONE);
                let expected = travel * 10430 / (r * FP_ONE);
                assert!(
                    (turn - expected).abs() < 65536 / 360,
                    "tier {tier} rolled {turn} units, expected {expected} within one degree"
                );
                assert!(f.is_sleeping());
                assert_eq!(f.omega, 0);
                let angle = f.angle;
                game.step_frame();
                assert_eq!(game.active_fruits()[0].angle, angle);
            }
        }
    }

    #[test]
    fn airborne_merge_blends_across_angle_wrap_and_carries_spin() {
        let mut game = GameState::new(1, 0);
        let mut left = test_body(0, 60, 30, 0, 0);
        left.angle = 62000;
        left.omega = 500;
        let mut right = test_body(0, 70, 30, 0, 0);
        right.angle = 1536;
        right.omega = 300;
        game.push_fruit(left);
        game.push_fruit(right);

        assert_eq!(game.step_frame().merge_count, 1);
        let merged = game.active_fruits()[0];
        assert!(merged.squish_fp() > 0);
        assert!((0..400).contains(&merged.omega));
        assert_eq!(merged.angle, 64536 + merged.omega as u16);
        game.step_frame();
        let airborne = game.active_fruits()[0];
        assert!(airborne.omega > 0 && airborne.omega < merged.omega);
        assert_eq!(
            airborne.angle,
            merged.angle.wrapping_add_signed(airborne.omega)
        );
    }

    #[test]
    fn same_tier_treats_merge_and_chain_combo() {
        let mut game = GameState::new(7, 0);
        game.push_fruit(test_body(0, 56, JAR_HEIGHT_PX - 5, 64, 0));
        game.push_fruit(test_body(0, 64, JAR_HEIGHT_PX - 5, -64, 0));
        game.push_fruit(test_body(1, 72, JAR_HEIGHT_PX - 7, -32, 0));

        let mut total_merges = 0u32;
        for _ in 0..30 {
            let out = game.step_frame();
            total_merges += out.merge_count as u32;
        }

        assert_eq!(total_merges, 2, "expected 2-step chain merge");
        assert_eq!(game.fruit_count(), 1);
        assert_eq!(game.active_fruits()[0].tier, 2);
        assert_eq!(game.best_combo, 2);
        assert_eq!(game.score, 12);
        assert_eq!(game.max_tier, 2);
    }

    #[test]
    fn double_crown_pop_awards_bonus_and_clears_both() {
        let mut game = GameState::new(99, 0);
        game.push_fruit(test_body(MAX_TIER, 34, JAR_HEIGHT_PX - 30, 64, 0));
        game.push_fruit(test_body(MAX_TIER, 86, JAR_HEIGHT_PX - 30, -64, 0));

        let mut popped = false;
        for _ in 0..10 {
            let out = game.step_frame();
            for ev in out.merge_slice() {
                if ev.is_double_crown {
                    popped = true;
                }
            }
        }

        assert!(popped);
        assert_eq!(game.fruit_count(), 0);
        assert_eq!(game.score, DOUBLE_CROWN_BONUS);
        assert_eq!(game.crowns, 1);
    }

    #[test]
    fn overflow_danger_triggers_game_over() {
        let mut game = GameState::new(55, 0);
        game.push_fruit(test_body(10, 60, JAR_HEIGHT_PX - 30, 0, 0));
        game.push_fruit(test_body(9, 60, JAR_HEIGHT_PX - 30 - 57, 0, 0));
        game.push_fruit(test_body(8, 60, 12, 0, 0));

        let mut ended = false;
        for _ in 0..(DANGER_LIMIT_FRAMES + 20) {
            let out = game.step_frame();
            if out.became_game_over {
                ended = true;
                break;
            }
        }
        assert!(ended);
        assert!(game.game_over);
    }

    #[test]
    fn pip_in_either_corner_compresses_without_being_swallowed() {
        for wall in [0, JAR_WIDTH_PX] {
            let mut game = GameState::new(1, 0);
            for (tier, y) in [(0, JAR_HEIGHT_PX - 5), (6, 35)] {
                let r = fruit_def(tier).radius_px;
                game.push_fruit(test_body(tier, (wall - r).abs(), y, 0, 0));
            }
            let mut peak = 0;
            for _ in 0..90 {
                game.step_frame();
                let [a, b] = game.active_fruits() else {
                    panic!("expected two slimes")
                };
                let dist_sq = (a.x - b.x).pow(2) + (a.y - b.y).pow(2);
                let depth = a.radius_fp() + b.radius_fp() - isqrt_u32(dist_sq as u32) as i32;
                peak = peak.max(depth);
            }
            assert!((FP_ONE / 2..=FP_ONE * 5 / 4).contains(&peak));
        }
    }

    #[test]
    fn pressure_holds_a_squash_until_the_weight_is_lifted() {
        let mut game = GameState::new(1, 0);
        game.push_fruit(test_body(2, 80, JAR_HEIGHT_PX - 9, 0, 0));
        game.push_fruit(test_body(6, 80, 0, 0, 0));
        for _ in 0..90 {
            game.step_frame();
        }
        let lower = *game.active_fruits().iter().find(|f| f.tier == 2).unwrap();
        assert!(lower.is_sleeping());
        assert!(
            lower.squish_fp() >= 16,
            "still flattened after the impact settles"
        );
        for _ in 0..60 {
            game.step_frame();
            let f = game.active_fruits().iter().find(|f| f.tier == 2).unwrap();
            assert_eq!(f.squish_fp(), lower.squish_fp());
            assert_eq!(
                (f.x_px(), f.y_px(), f.angle),
                (lower.x_px(), lower.y_px(), lower.angle)
            );
        }

        game.fruits[0] = lower;
        game.fruit_count = 1;
        game.step_frame();
        assert!((1..lower.squish_fp()).contains(&game.fruits[0].squish_fp()));
        for _ in 0..10 {
            game.step_frame();
        }
        assert_eq!(game.fruits[0].squish_fp(), 0);
    }

    #[test]
    fn side_pressure_makes_slimes_taller() {
        let mut game = GameState::new(1, 0);
        game.push_fruit(test_body(3, 11, JAR_HEIGHT_PX - 11, 0, 0));
        game.push_fruit(test_body(4, 32, JAR_HEIGHT_PX - 13, 0, 0));
        for _ in 0..4 {
            game.step_frame();
        }
        assert!(game.active_fruits().iter().all(|f| f.squish_fp() < 0));
    }

    #[test]
    fn repeated_corner_drops_keep_settled_compression_proportional_to_size() {
        for (seed, wall) in [(29, 0), (18, JAR_WIDTH_FP)] {
            let mut game = GameState::new(seed, 0);
            let mut settled_pairs = 0;
            for frame in 0..1600 {
                if frame < 1400 && frame % 45 == 0 {
                    game.dropper_x = wall;
                    game.clamp_dropper_x();
                    game.drop_current();
                }
                game.step_frame();
                let bodies = game.active_fruits();
                for (i, a) in bodies.iter().enumerate() {
                    for b in &bodies[i + 1..] {
                        if !a.is_sleeping() || !b.is_sleeping() {
                            continue;
                        }
                        let dx = (a.x - b.x) >> 4;
                        let dy = (a.y - b.y) >> 4;
                        let limit = a.radius_fp().min(b.radius_fp()) / 4 + FP_ONE / 2;
                        let min_dist = (a.radius_fp() + b.radius_fp() - limit) >> 4;
                        assert!(
                            dx * dx + dy * dy >= min_dist * min_dist,
                            "settled overlap at wall {wall} on frame {frame}"
                        );
                        settled_pairs += 1;
                    }
                }
            }
            assert!(settled_pairs > 0);
        }
    }

    #[test]
    fn dense_40_slime_stack_remains_stable_and_bounded() {
        let mut game = GameState::new(1337, 0);
        // Pack 35 alternating non-merging small/medium slimes densely into the cauldron.
        for i in 0..35usize {
            let tier = ((i * 2) % 5) as u8; // alternating tiers to stress dense contact counts
            let col = (i % 7) as i32;
            let row = (i / 7) as i32;
            let x = 14 + col * 15;
            let y = 24 + row * 18;
            let mut b = test_body(tier, x, y, 0, 0);
            b.grace = 255;
            game.push_fruit(b);
        }

        for _ in 0..360 {
            game.step_frame();
        }

        assert!(game.fruit_count() > 0);
        for f in game.active_fruits() {
            let r = fruit_def(f.tier).radius_fp();
            assert!(f.x >= r && f.x <= JAR_WIDTH_FP - r, "x out of bounds");
            assert!(f.y <= JAR_HEIGHT_FP - r, "y fell through floor");
        }

        // Verify settled pile enters calm sleep with zero rendered pixel jitter!
        let pose = |f: &FruitBody| (f.x_px(), f.y_px(), f.angle, f.squish_fp());
        let snap: std::vec::Vec<_> = game.active_fruits().iter().map(pose).collect();
        for _ in 0..30 {
            game.step_frame();
            assert!(
                game.active_fruits()
                    .iter()
                    .map(pose)
                    .eq(snap.iter().copied()),
                "settled pile must hold its positions, rotations and shapes"
            );
        }
    }

    #[test]
    fn slime_rolls_freely_off_curved_dome_without_sticking() {
        let mut game = GameState::new(12, 0);
        // Place a large Golem on the floor and drop a Moss Slime slightly right of its crest.
        game.push_fruit(test_body(8, 60, JAR_HEIGHT_PX - 24, 0, 0));
        game.push_fruit(test_body(2, 66, JAR_HEIGHT_PX - 24 - 24 - 12, 0, 0));

        let mut rolled = false;
        for _ in 0..90 {
            game.step_frame();
            rolled |= game
                .active_fruits()
                .iter()
                .any(|f| f.tier == 2 && f.y_px() < JAR_HEIGHT_PX - 12 && f.omega > 0);
        }
        assert!(rolled, "the face should turn while rolling down the dome");

        let moss = game
            .active_fruits()
            .iter()
            .find(|f| f.tier == 2)
            .expect("moss slime present");
        // Must roll all the way down off the Golem onto (or near) the cauldron floor!
        assert!(
            moss.y_px() >= JAR_HEIGHT_PX - 12,
            "slime stuck on dome instead of rolling down: y_px={}",
            moss.y_px()
        );
        assert!(
            moss.x_px() >= 84,
            "slime did not roll sideways off dome: x_px={}",
            moss.x_px()
        );
    }

    #[test]
    fn omnibuf_round_trip_and_official_runtime_cross_check() {
        let mut game = GameState::new(0x1234_5678, 900);
        game.score = 1480;
        game.high_score = 1480;
        game.merges = 34;
        game.crowns = 1;
        game.max_tier = 10;
        game.drops = 42;
        game.best_combo = 4;
        game.push_fruit(test_body(5, 42, 100, -18, 12));
        game.push_fruit(test_body(2, 80, 110, 24, 0));
        game.fruits[0].angle = 54321;
        game.fruits[0].omega = -387;

        let mut save = SaveData {
            version: SAVE_VERSION,
            high_score: 1480,
            total_games: 8,
            total_merges: 210,
            total_watermelons: 3,
            best_combo: 5,
            bgm_track: 2,
            bgm_muted: false,
            sfx_muted: true,
            active_run: Some(game.to_saved_run()),
        };

        let mut buf = [0u8; MAX_SAVE_PACKET_LEN];
        let len = encode_save_data(&save, &mut buf).expect("encode_save_data failed");
        let pkt = &buf[..len];
        assert!(len < MAX_SAVE_PACKET_LEN);

        let meta = omnibuf::field0::read_field0_schema_meta(pkt)
            .expect("official omnibuf rejected Field #0");
        assert_eq!(meta.type_name, "slime.v1.SaveData");
        let json = omnibuf::decode_blind_json(pkt).expect("official omnibuf blind decode failed");
        assert!(json.contains("\"high_score\":1480"), "json: {json}");
        assert!(json.contains("\"bgm_track\":2"), "json: {json}");
        assert!(json.contains("\"sfx_muted\":true"), "json: {json}");
        assert!(json.contains("\"active_run\":{"), "json: {json}");

        let decoded = decode_save_data(pkt).expect("decode_save_data failed");
        assert_eq!(decoded, save);

        let mut compact = [0u8; MAX_SAVE_PACKET_LEN];
        let clen = encode_save_data_opts(&save, &mut compact, false).unwrap();
        assert!(clen < len);
        assert_eq!(decode_save_data(&compact[..clen]).unwrap(), save);

        let restored = GameState::from_saved_run(decoded.active_run.as_ref().unwrap(), 500);
        assert_eq!(restored.fruit_count(), 2);
        assert_eq!(restored.score, 1480);
        assert_eq!(restored.fruits[0].angle, 54321);
        assert_eq!(restored.fruits[0].omega, -387);

        save.record_game_over(&restored);
        assert!(save.active_run.is_none());
        assert_eq!(save.total_games, 9);
        assert_eq!(save.total_watermelons, 4);
    }

    #[test]
    fn max_capacity_48_slimes_omnibuf_round_trip() {
        let mut game = GameState::new(0xDEAD_BEEF, 99_999);
        game.score = 123_456;
        game.high_score = 123_456;
        game.merges = 512;
        game.crowns = 3;
        game.max_tier = MAX_TIER;
        game.drops = 600;
        game.best_combo = 12;

        for i in 0..MAX_FRUITS {
            let tier = (i % NUM_TIERS) as u8;
            let x = 15 + ((i * 19) % 90) as i32;
            let y = 15 + ((i * 23) % 95) as i32;
            let vx = if i % 2 == 0 { 420 } else { -420 };
            let vy = if i % 3 == 0 { 580 } else { -310 };
            assert!(game.push_fruit(test_body(tier, x, y, vx, vy)));
        }
        assert_eq!(game.fruit_count(), MAX_FRUITS);

        let mut save = SaveData::default();
        save.snapshot_run(&game);

        let mut buf = [0u8; MAX_SAVE_PACKET_LEN];
        let len = encode_save_data(&save, &mut buf)
            .expect("48-slime SaveData must fit in MAX_SAVE_PACKET_LEN");
        assert!(len < MAX_SAVE_PACKET_LEN);

        let decoded = decode_save_data(&buf[..len]).expect("decode 48-slime save failed");
        assert_eq!(decoded, save);
        let restored = GameState::from_saved_run(decoded.active_run.as_ref().unwrap(), 0);
        assert_eq!(restored.fruit_count(), MAX_FRUITS);
        assert_eq!(restored.score, 123_456);
        assert_eq!(restored.high_score, 123_456);
    }
}
