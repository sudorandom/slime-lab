//! Cozy 4-track lo-fi chiptune BGM switcher and clean non-overlapping SFX mixer (18157 Hz mono).
//!
//! Uses dedicated BGM, UI/drop, and merge channels with conservative headroom so BGM + SFX
//! never pile up or clip the GBA 8-bit Direct Sound FIFO mixer.

use agb::fixnum::num;
use agb::sound::mixer::{ChannelId, Frequency, Mixer, MixerController, SoundChannel, SoundData};
use suika_core::BGM_TRACK_COUNT;

use crate::assets;

fn track_data(track: u8) -> SoundData {
    match track % BGM_TRACK_COUNT {
        0 => assets::BGM_ORCHARD,
        1 => assets::BGM_PEACH,
        2 => assets::BGM_MELON,
        _ => assets::BGM_TWILIGHT,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Move,
    Switch,
    Drop,
    Land,
    MergeLow,
    MergeMid,
    MergeHigh,
    GrandPop,
    GameOver,
}

pub struct AudioPlayer<'gba> {
    mixer: Mixer<'gba>,
    bgm_channel: Option<ChannelId>,
    sfx_channel: Option<ChannelId>,
    merge_channel: Option<ChannelId>,
    pub current_track: u8,
    pub bgm_muted: bool,
    pub sfx_muted: bool,
    land_cooldown: u8,
    merge_cooldown: u8,
}

impl<'gba> AudioPlayer<'gba> {
    pub fn new(
        controller: &'gba mut MixerController,
        track: u8,
        bgm_muted: bool,
        sfx_muted: bool,
    ) -> Self {
        let mixer = controller.mixer(Frequency::Hz18157);
        let mut player = Self {
            mixer,
            bgm_channel: None,
            sfx_channel: None,
            merge_channel: None,
            current_track: track % BGM_TRACK_COUNT,
            bgm_muted,
            sfx_muted,
            land_cooldown: 0,
            merge_cooldown: 0,
        };
        if !bgm_muted {
            player.start_current_track();
        }
        player
    }

    fn stop_channel(&mut self, slot: &mut Option<ChannelId>) {
        if let Some(id) = slot.take() {
            if let Some(ch) = self.mixer.channel(&id) {
                ch.stop();
            }
        }
    }

    fn start_current_track(&mut self) {
        if self.bgm_muted {
            return;
        }
        let mut bgm = self.bgm_channel.take();
        self.stop_channel(&mut bgm);
        let mut ch = SoundChannel::new_high_priority(track_data(self.current_track));
        // Keep comfortable mixer headroom below 1.0 so BGM + SFX never digitally clip.
        ch.should_loop().volume(num!(0.30));
        self.bgm_channel = self.mixer.play_sound(ch);
    }

    pub fn pause_bgm(&mut self) {
        let mut bgm = self.bgm_channel.take();
        self.stop_channel(&mut bgm);
    }

    pub fn resume_bgm(&mut self) {
        if !self.bgm_muted && self.bgm_channel.is_none() {
            self.start_current_track();
        }
    }

    pub fn select_track(&mut self, track: u8) {
        let next = track % BGM_TRACK_COUNT;
        let changed = next != self.current_track || self.bgm_muted || self.bgm_channel.is_none();
        self.current_track = next;
        self.bgm_muted = false;
        if changed {
            self.start_current_track();
        }
    }

    pub fn set_bgm_muted(&mut self, muted: bool) {
        self.bgm_muted = muted;
        if muted {
            self.pause_bgm();
        } else {
            self.start_current_track();
        }
    }

    /// Steps through `[CAFE, MATCHA, CARAMEL, SAKURA, OFF]` in direction `dir` (+1 or -1).
    pub fn step_menu_bgm(&mut self, dir: i8) -> (u8, bool) {
        let total_states = (BGM_TRACK_COUNT as i8) + 1;
        let cur_state = if self.bgm_muted {
            BGM_TRACK_COUNT as i8
        } else {
            self.current_track as i8
        };
        let next_state = (cur_state + dir).rem_euclid(total_states);
        if next_state == BGM_TRACK_COUNT as i8 {
            self.set_bgm_muted(true);
        } else {
            self.select_track(next_state as u8);
        }
        (self.current_track, self.bgm_muted)
    }

    pub fn next_live_track(&mut self) -> (u8, bool) {
        if self.bgm_muted {
            self.select_track(self.current_track);
        } else {
            self.select_track((self.current_track + 1) % BGM_TRACK_COUNT);
        }
        (self.current_track, self.bgm_muted)
    }

    pub fn set_sfx_muted(&mut self, muted: bool) {
        self.sfx_muted = muted;
    }

    pub fn play_sfx(&mut self, sfx: Sfx) {
        if self.sfx_muted {
            return;
        }

        let is_merge = matches!(
            sfx,
            Sfx::MergeLow | Sfx::MergeMid | Sfx::MergeHigh | Sfx::GrandPop
        );

        if sfx == Sfx::Land {
            if self.land_cooldown > 0 || self.merge_cooldown > 0 {
                return;
            }
            self.land_cooldown = 18;
        } else if is_merge {
            if self.merge_cooldown > 0 && sfx != Sfx::GrandPop {
                return;
            }
            self.merge_cooldown = 6;
        }

        let (data, vol): (SoundData, agb::fixnum::Num<i16, 8>) = match sfx {
            Sfx::Move => (assets::SFX_MOVE, num!(0.34)),
            Sfx::Switch => (assets::SFX_SWITCH, num!(0.40)),
            Sfx::Drop => (assets::SFX_DROP, num!(0.42)),
            Sfx::Land => (assets::SFX_BOUNCE, num!(0.30)),
            Sfx::MergeLow => (assets::SFX_MERGE_LOW, num!(0.48)),
            Sfx::MergeMid => (assets::SFX_MERGE_MID, num!(0.50)),
            Sfx::MergeHigh => (assets::SFX_MERGE_HIGH, num!(0.54)),
            Sfx::GrandPop => (assets::SFX_SUIKA, num!(0.58)),
            Sfx::GameOver => (assets::SFX_GAMEOVER, num!(0.52)),
        };

        // Replace previous sound on the same channel so SFX never stack and distort.
        if is_merge {
            let mut prev = self.merge_channel.take();
            self.stop_channel(&mut prev);
            let mut ch = SoundChannel::new(data);
            ch.volume(vol);
            self.merge_channel = self.mixer.play_sound(ch);
        } else {
            let mut prev = self.sfx_channel.take();
            self.stop_channel(&mut prev);
            let mut ch = SoundChannel::new(data);
            ch.volume(vol);
            self.sfx_channel = self.mixer.play_sound(ch);
        }
    }

    pub fn frame(&mut self) {
        self.land_cooldown = self.land_cooldown.saturating_sub(1);
        self.merge_cooldown = self.merge_cooldown.saturating_sub(1);
        self.mixer.frame();
    }
}
