//! Persistent save data structures serialized via OmniBuf (`proto/slime/v1/save.proto`).

use crate::physics::GameState;
use crate::{MAX_FRUITS, SAVE_VERSION};

/// Compact snapshot of a single fruit in the jar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedFruit {
    pub tier: u8,
    pub x_fp: i32,
    pub y_fp: i32,
    pub vx_fp: i32,
    pub vy_fp: i32,
    pub angle: u16,
    pub omega: i16,
}

impl SavedFruit {
    pub const EMPTY: Self = Self {
        tier: 0,
        x_fp: 0,
        y_fp: 0,
        vx_fp: 0,
        vy_fp: 0,
        angle: 0,
        omega: 0,
    };
}

/// Snapshot of an in-progress Slime Lab run for mid-game SRAM resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRun {
    pub fruits: [SavedFruit; MAX_FRUITS],
    pub fruit_count: u8,
    pub current_tier: u8,
    pub next_tier: u8,
    pub dropper_x_fp: i32,
    pub score: u32,
    pub merges: u32,
    pub watermelons: u32,
    pub max_tier: u8,
    pub drops: u32,
    pub best_combo: u16,
    pub rng_state: u32,
}

/// Top-level persistent save data stored as an OmniBuf packet inside GBA SRAM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveData {
    pub version: u8,
    pub high_score: u32,
    pub total_games: u32,
    pub total_merges: u32,
    pub total_watermelons: u32,
    pub best_combo: u16,
    pub bgm_track: u8,
    pub bgm_muted: bool,
    pub sfx_muted: bool,
    pub active_run: Option<SavedRun>,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            high_score: 0,
            total_games: 0,
            total_merges: 0,
            total_watermelons: 0,
            best_combo: 0,
            bgm_track: 0,
            bgm_muted: false,
            sfx_muted: false,
            active_run: None,
        }
    }
}

impl SaveData {
    /// Records lifetime statistics after a game ends and clears any active saved run.
    pub fn record_game_over(&mut self, game: &GameState) {
        self.high_score = self.high_score.max(game.high_score).max(game.score);
        self.total_games = self.total_games.saturating_add(1);
        self.total_merges = self.total_merges.saturating_add(game.merges);
        self.total_watermelons = self.total_watermelons.saturating_add(game.crowns);
        self.best_combo = self.best_combo.max(game.best_combo);
        self.active_run = None;
    }

    /// Snapshots an active run (or clears `active_run` if `game.game_over` is already true).
    pub fn snapshot_run(&mut self, game: &GameState) {
        self.high_score = self.high_score.max(game.high_score).max(game.score);
        self.best_combo = self.best_combo.max(game.best_combo);
        if game.game_over {
            self.active_run = None;
        } else {
            self.active_run = Some(game.to_saved_run());
        }
    }
}
