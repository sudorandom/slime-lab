# Slime Lab (Game Boy Advance)

<p align="center">
  <img src="docs/cartridge.png" alt="Slime Lab Game Boy Advance Cartridge" width="560" />
</p>

A 16-bit RPG alchemy physics merge game built in Rust with `agb` for Game Boy Advance emulators and real GBA hardware.

## Download

- **[Download `slime-lab.gba` (Latest Release)](https://github.com/sudorandom/slime-lab/releases/latest/download/slime-lab.gba)** ([SHA-256](https://github.com/sudorandom/slime-lab/releases/latest/download/slime-lab.gba.sha256))
- [View release notes and all releases](https://github.com/sudorandom/slime-lab/releases/latest)

Load `slime-lab.gba` in any GBA emulator (mGBA, RetroArch, OpenEmu, Delta) or copy it to a flashcart or handheld like an R36S.

## Screenshots

| Title Screen | Active Gameplay |
| :---: | :---: |
| ![Slime Lab Title Screen](docs/screenshots/title.png) | ![Slime Lab Gameplay](docs/screenshots/gameplay.png) |

| Alchemy Chain & King Slime FX | Pause & BGM Switcher |
| :---: | :---: |
| ![Slime Lab Merge FX](docs/screenshots/merge_fx.png) | ![Slime Lab Pause Menu](docs/screenshots/pause.png) |

## Gameplay & Features

- **11 Glowing RPG Slimes**: Drop and fuse Mana Pips, Dew Slimes, Moss Slimes, Amber Slimes, Ruby Flame Slimes, Amethyst Crystal Slimes, Spectral Wisps, Elixir Potion Slimes, Runic Golem Slimes, and Horned Wyrm Slimes inside a riveted cast-iron cauldron to brew a crowned King Slime. Merging two King Slimes triggers a +1000 Royal Fusion.
- **Slime Guide** on the title screen shows all 11 slimes in merge order. Tap or hold the D-pad up or down to browse portraits, then press `B` to return.
- **Rolling, squishy slimes** turn as they roll across the cauldron or tumble off other slimes. Smaller slimes turn faster over the same distance. Slimes flatten under a pile, stretch taller when squeezed from the sides, and spring back when the pressure lifts.
- **60 FPS Zero-Division Fixed-Point Physics** uses Q24.8 integer circle physics on the ARM7TDMI CPU with packed dense storage and precomputed reciprocal, mass-ratio, and rolling tables.
- **Full-Width Cauldron & Slim Top HUD**: A wide 208x120 riveted cast-iron cauldron spans almost the entire 240x160 GBA screen beneath a compact 1-row (8 px) top bar showing score, best score (plus active chain, boil-over alerts, and BGM toasts), and the next slime icon. A floating enchanted wizard hat projects a dotted aim line into the cauldron.
- **4-Track 16-Bit RPG Apothecary Soundtrack**: Four original 18157 Hz seamlessly looping tracks (`POTION`, `TAVERN`, `ARCANE`, `DUNGEON`) plus 9 phase-clean alchemy SFX routed across dedicated non-overlapping mixer channels. Press `SELECT` during play to cycle tracks live, or toggle audio from the Title or Pause menu.
- **OmniBuf + Protobuf Saves in 32KiB SRAM**: Save state lives in `proto/slime/v1/save.proto` (linted and compiled via `buf`), encoded as a self-describing OmniBuf v1 packet (`Field #0` inline metadata) inside `agb::save::SaveSlotManager`. Saves high scores, lifetime stats, audio settings, and paused mid-run cauldron state.

## Controls

| Button | Action |
|---|---|
| `D-Pad Left/Right` | Move enchanted wizard hat horizontally |
| `A` | Drop slime / Confirm menu selection |
| `Hold B` | Slow precision aiming |
| `L` / `R` | Fine horizontal nudge |
| `SELECT` | Live-switch BGM track (`POTION`, `TAVERN`, `ARCANE`, `DUNGEON`) |
| `START` | Pause & save (Resume, BGM, SFX, Restart, Title) |

## Building & Running

Prerequisites: [`mise`](https://mise.jdx.dev/) (installs Rust `nightly-2026-07-25` with `rust-src`/`rustfmt`/`clippy`, `just`, `buf`, and `agb-gbafix` from `mise.toml`), Python 3, `omnibuf` (for save inspection), and `mGBA`.

```sh
# Install all pinned build tools via mise
mise install

# Lint proto/slime/v1/save.proto and rebuild proto/descriptor.pb with buf
just proto

# Run core physics engine + OmniBuf wire conformance unit tests on host
just test

# Regenerate Slime Lab graphics & 18157 Hz audio assets
just assets

# Build release GBA ROM (slime-lab.gba)
just rom

# Launch in mGBA
just run

# Inspect any GBA .sav file as JSON via the omnibuf CLI
just inspect-save slime-lab.sav
```

## Flashing to Real Hardware

`slime-lab.gba` includes a valid Nintendo logo header, computed header checksum (`agb-gbafix`), and an embedded `SRAM_Vnnn` marker so flashcarts (EverDrive GBA Mini, EZ-Flash Omega DE) and emulators (mGBA, RetroArch, OpenEmu, Delta) automatically configure 32KiB SRAM saving.

## Project Layout

- `slime_core/`: Zero-`alloc` `#![no_std]` game logic crate (11 slime/relic tiers, zero-division Q24.8 circle physics, merge/chain engine, OmniBuf v1 codec, save structs, and host unit tests).
- `slime_gba/`: GBA runtime built on `agb 0.25` (cached dungeon/cauldron tilemap renderer, affine hardware sprites, 18157 Hz non-clipping 4-track audio mixer, SRAM persistence, and arcane particle/badge FX).
- `tools/gen_assets.py`: Dependency-free Python 3 generator for all pixel art PNGs and phase-accumulated 18157 Hz BGM + SFX WAVs.
