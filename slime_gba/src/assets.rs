//! Compile-time GBA asset imports (backgrounds, sprites, and 18157 Hz audio).

use agb::sound::mixer::SoundData;

agb::include_background_gfx!(
    pub mod backgrounds,
    "231b32",
    BG_TILES => "assets/bg_tiles.png",
    TITLE_BG => deduplicate "assets/title_bg.png",
);

agb::include_aseprite!(
    pub mod sprites,
    16x16 "assets/spr_fruits_16.png",
    32x32 "assets/spr_fruits_32.png",
    64x64 "assets/spr_fruits_64.png",
    16x16 "$OUT_DIR/roll_16.png",
    32x32 "$OUT_DIR/roll_32.png",
    32x16 "assets/spr_cloud.png",
    8x8 "assets/spr_fx.png",
    32x16 "assets/spr_badges.png",
);

pub static BGM_ORCHARD: SoundData = agb::include_wav!("assets/bgm_orchard.wav");
pub static BGM_PEACH: SoundData = agb::include_wav!("assets/bgm_peach.wav");
pub static BGM_MELON: SoundData = agb::include_wav!("assets/bgm_melon.wav");
pub static BGM_TWILIGHT: SoundData = agb::include_wav!("assets/bgm_twilight.wav");

pub static SFX_MOVE: SoundData = agb::include_wav!("assets/sfx_move.wav");
pub static SFX_SWITCH: SoundData = agb::include_wav!("assets/sfx_switch.wav");
pub static SFX_DROP: SoundData = agb::include_wav!("assets/sfx_drop.wav");
pub static SFX_BOUNCE: SoundData = agb::include_wav!("assets/sfx_bounce.wav");
pub static SFX_MERGE_LOW: SoundData = agb::include_wav!("assets/sfx_merge_low.wav");
pub static SFX_MERGE_MID: SoundData = agb::include_wav!("assets/sfx_merge_mid.wav");
pub static SFX_MERGE_HIGH: SoundData = agb::include_wav!("assets/sfx_merge_high.wav");
pub static SFX_KING: SoundData = agb::include_wav!("assets/sfx_king.wav");
pub static SFX_GAMEOVER: SoundData = agb::include_wav!("assets/sfx_gameover.wav");
