#!/usr/bin/env python3
"""
Asset generator for SLIME LAB (16-Bit RPG Apothecary & Alchemy Cauldron theme).
Zero external dependencies — runs with stock /usr/bin/python3 (stdlib only).

Generates:
  - suika_gba/assets/bg_tiles.png       (256x128, 32x16 tiles, 4bpp GBA palette safe)
  - suika_gba/assets/title_bg.png       (240x160, 30x20 tiles, 4bpp GBA palette safe)
  - suika_gba/assets/spr_fruits_16.png  (32x16,   2 frames of 16x16: Mana Pip, Dew Slime)
  - suika_gba/assets/spr_fruits_32.png  (128x32,  4 frames of 32x32: Moss..Amethyst)
  - suika_gba/assets/spr_fruits_64.png  (320x64,  5 frames of 64x64: Wisp..King Slime)
  - suika_gba/assets/spr_cloud.png      (64x16,   2 frames of 32x16: Enchanted Wizard Hat)
  - suika_gba/assets/spr_fx.png         (64x8,    8 frames of 8x8: Arcane sparkles, runes, aim dot)
  - suika_gba/assets/spr_badges.png     (192x16,  6 frames of 32x16: RPG popup badges)
  - suika_gba/assets/bgm_*.wav          (4 16-bit RPG apothecary tracks, 18157 Hz mono PCM)
  - suika_gba/assets/sfx_*.wav          (9 phase-clean alchemy SFX, 18157 Hz mono PCM)
"""

from __future__ import annotations

import math
import os
import struct
import wave
import zlib
from typing import Dict, List, Optional, Sequence, Set, Tuple

RGBA = Tuple[int, int, int, int]

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(SCRIPT_DIR)
ASSETS_DIR = os.path.join(REPO_ROOT, "suika_gba", "assets")

SAMPLE_RATE = 18157


def hex_rgba(hex_str: str, a: int = 255) -> RGBA:
    s = hex_str.lstrip("#")
    return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16), a)


# =============================================================================
# Master "Torchlit Apothecary & Arcane Alchemy" Palette
# =============================================================================

TRANSPARENT: RGBA = (0, 0, 0, 0)

# Background transparent key (deep plum-slate dungeon stone)
DUNGEON_BG    = hex_rgba("#231B32")

# Exact 15 opaque UI / Stone / Cauldron / Brass colors (fits in 1 GBA 4bpp palette!)
STONE_MID     = hex_rgba("#302545")  # 1. Apothecary card / brick mid
STONE_HI      = hex_rgba("#433561")  # 2. Stone highlight / spellbook bevel
CAULDRON_BG   = hex_rgba("#150F22")  # 3. Deep arcane cauldron brew interior
INK_DARK      = hex_rgba("#0D0916")  # 4. Crisp RPG ink outline & shadow
IRON_DARK     = hex_rgba("#252B3D")  # 5. Cast-iron cauldron dark
IRON_MID      = hex_rgba("#444E6B")  # 6. Cast-iron cauldron mid
IRON_HI       = hex_rgba("#6E7CA3")  # 7. Cast-iron steel rim highlight
BRASS_DARK    = hex_rgba("#8A5D30")  # 8. Aged bronze shadow
BRASS_MID     = hex_rgba("#C7904B")  # 9. Burnished brass frame / rivets
GOLD_HI       = hex_rgba("#F7D065")  # 10. Alchemy gold / crown / star
IVORY_TXT     = hex_rgba("#F8F0DC")  # 11. Crisp warm ivory text
LAVENDER_MUTE = hex_rgba("#A898C7")  # 12. Muted arcane lavender label
EMBER_RED     = hex_rgba("#E8525A")  # 13. Ruby pill / hearth ember / boil alert
SLIME_MINT    = hex_rgba("#52D97E")  # 14. Glowing alchemy slime emerald
WHITE         = hex_rgba("#FFFFFF")  # 15. Specular gloss white

# Glowing Jewel-Tone 4-Stop RPG Slime Palettes (hue-shifted highlights & deep rims!)
PIP_LIGHT     = hex_rgba("#CCFFFF")
PIP_MID       = hex_rgba("#52EAFF")
PIP_DARK      = hex_rgba("#1EA8D9")
PIP_DEEP      = hex_rgba("#116699")

DEW_LIGHT     = hex_rgba("#B5EBFF")
DEW_MID       = hex_rgba("#42ADFF")
DEW_DARK      = hex_rgba("#1E6EE0")
DEW_DEEP      = hex_rgba("#133E99")

MOSS_LIGHT    = hex_rgba("#C9FF94")
MOSS_MID      = hex_rgba("#56DB6E")
MOSS_DARK     = hex_rgba("#249C54")
MOSS_DEEP     = hex_rgba("#14613B")

AMBER_LIGHT   = hex_rgba("#FFF5AD")
AMBER_MID     = hex_rgba("#FFC23D")
AMBER_DARK    = hex_rgba("#E0801B")
AMBER_DEEP    = hex_rgba("#994610")

RUBY_LIGHT    = hex_rgba("#FFB39E")
RUBY_MID      = hex_rgba("#F54556")
RUBY_DARK     = hex_rgba("#BA1D3D")
RUBY_DEEP     = hex_rgba("#6E0F29")

VOID_LIGHT    = hex_rgba("#F0CCFF")
VOID_MID      = hex_rgba("#AA66F5")
VOID_DARK     = hex_rgba("#6E30BF")
VOID_DEEP     = hex_rgba("#3E1878")

WISP_LIGHT    = hex_rgba("#E0FFFA")
WISP_MID      = hex_rgba("#66F2DE")
WISP_DARK     = hex_rgba("#24B0AE")
WISP_DEEP     = hex_rgba("#136E78")

ELIXIR_LIGHT  = hex_rgba("#FFD4F2")
ELIXIR_MID    = hex_rgba("#F55EB4")
ELIXIR_DARK   = hex_rgba("#BD2A7E")
ELIXIR_DEEP   = hex_rgba("#70144F")

GOLEM_LIGHT   = hex_rgba("#A8B4D1")
GOLEM_MID     = hex_rgba("#6B799E")
GOLEM_DARK    = hex_rgba("#424D6E")
GOLEM_DEEP    = hex_rgba("#262D45")

WYRM_LIGHT    = hex_rgba("#94F5C0")
WYRM_MID      = hex_rgba("#2EB882")
WYRM_DARK     = hex_rgba("#187A5E")
WYRM_DEEP     = hex_rgba("#0D4A3F")

KING_LIGHT    = hex_rgba("#B5EBFF")
KING_MID      = hex_rgba("#3CA6FF")
KING_DARK     = hex_rgba("#1E66DB")
KING_DEEP     = hex_rgba("#133B94")

BLUSH_CORAL   = hex_rgba("#FF829E")


# =============================================================================
# Minimal Zero-Dependency RGBA PNG Canvas & Writer
# =============================================================================

class Canvas:
    def __init__(self, width: int, height: int, fill: RGBA = TRANSPARENT) -> None:
        self.w = width
        self.h = height
        self.px: List[RGBA] = [fill] * (width * height)

    def set(self, x: int, y: int, color: RGBA) -> None:
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[y * self.w + x] = color

    def get(self, x: int, y: int) -> RGBA:
        if 0 <= x < self.w and 0 <= y < self.h:
            return self.px[y * self.w + x]
        return TRANSPARENT

    def fill_rect(self, x: int, y: int, w: int, h: int, color: RGBA) -> None:
        for yy in range(max(0, y), min(self.h, y + h)):
            row_off = yy * self.w
            for xx in range(max(0, x), min(self.w, x + w)):
                self.px[row_off + xx] = color

    def hline(self, x: int, y: int, length: int, color: RGBA) -> None:
        self.fill_rect(x, y, length, 1, color)

    def vline(self, x: int, y: int, length: int, color: RGBA) -> None:
        self.fill_rect(x, y, 1, length, color)

    def draw_pattern(
        self,
        ox: int,
        oy: int,
        rows: Sequence[str],
        cmap: Dict[str, RGBA],
    ) -> None:
        for dy, row in enumerate(rows):
            for dx, ch in enumerate(row):
                if ch in cmap:
                    col = cmap[ch]
                    if col[3] > 0:
                        self.set(ox + dx, oy + dy, col)

    def write_png(self, path: str) -> None:
        raw = bytearray()
        for y in range(self.h):
            raw.append(0)
            row_start = y * self.w
            for x in range(self.w):
                r, g, b, a = self.px[row_start + x]
                raw.extend((r, g, b, a))

        def chunk(tag: bytes, data: bytes) -> bytes:
            crc = zlib.crc32(tag + data) & 0xFFFFFFFF
            return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

        ihdr = struct.pack(">IIBBBBB", self.w, self.h, 8, 6, 0, 0, 0)
        idat = zlib.compress(bytes(raw), level=9)
        png = (
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", idat)
            + chunk(b"IEND", b"")
        )
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as f:
            f.write(png)


def verify_4bpp_tiles(canvas: Canvas, name: str, bg_key: Optional[RGBA] = None) -> int:
    max_cols = 0
    for ty in range(0, canvas.h, 8):
        for tx in range(0, canvas.w, 8):
            cols: Set[RGBA] = set()
            for dy in range(8):
                for dx in range(8):
                    c = canvas.get(tx + dx, ty + dy)
                    if c[3] == 0:
                        continue
                    if bg_key is not None and c == bg_key:
                        continue
                    cols.add(c)
            if len(cols) > 15:
                raise RuntimeError(
                    f"{name}: tile ({tx//8},{ty//8}) has {len(cols)} opaque colors (max 15)"
                )
            max_cols = max(max_cols, len(cols))
    return max_cols


def verify_sprite_frames(canvas: Canvas, frame_w: int, frame_h: int, name: str) -> int:
    max_cols = 0
    for fx in range(0, canvas.w, frame_w):
        cols: Set[RGBA] = set()
        for dy in range(frame_h):
            for dx in range(frame_w):
                c = canvas.get(fx + dx, dy)
                if c[3] > 0:
                    cols.add(c)
        if len(cols) > 15:
            raise RuntimeError(
                f"{name}: frame {fx//frame_w} has {len(cols)} opaque colors (max 15)"
            )
        max_cols = max(max_cols, len(cols))
    return max_cols


# =============================================================================
# Custom Crisp 5x6 Pixel Bitmap Font (ASCII 32..=95)
# =============================================================================

FONT_5X6: Dict[str, List[str]] = {
    " ": [".....", ".....", ".....", ".....", ".....", "....."],
    "!": ["..#..", "..#..", "..#..", "..#..", ".....", "..#.."],
    '"': [".#.#.", ".#.#.", ".....", ".....", ".....", "....."],
    "#": [".#.#.", "#####", ".#.#.", ".#.#.", "#####", ".#.#."],
    "$": ["..#..", ".####", "#.#..", ".###.", "..#.#", "####."],
    "%": ["##..#", "##.#.", "..#..", ".#...", "#..##", "...##"],
    "&": [".##..", "#..#.", ".##..", "#.##.", "#..#.", ".##.#"],
    "'": ["..#..", "..#..", ".....", ".....", ".....", "....."],
    "(": ["..##.", ".#...", ".#...", ".#...", ".#...", "..##."],
    ")": [".##..", "...#.", "...#.", "...#.", "...#.", ".##.."],
    "*": [".....", "#.#.#", ".###.", "#####", ".###.", "#.#.#"],
    "+": [".....", "..#..", "..#..", "#####", "..#..", "..#.."],
    ",": [".....", ".....", ".....", ".....", "..#..", ".#..."],
    "-": [".....", ".....", "#####", ".....", ".....", "....."],
    ".": [".....", ".....", ".....", ".....", ".##..", ".##.."],
    "/": ["....#", "...#.", "..#..", ".#...", "#....", "....."],
    "0": [".###.", "#..##", "#.#.#", "##..#", "#...#", ".###."],
    "1": ["..#..", ".##..", "..#..", "..#..", "..#..", ".###."],
    "2": [".###.", "#...#", "...#.", "..#..", ".#...", "#####"],
    "3": ["####.", "....#", ".###.", "....#", "#...#", ".###."],
    "4": ["#..#.", "#..#.", "#..#.", "#####", "...#.", "...#."],
    "5": ["#####", "#....", "####.", "....#", "#...#", ".###."],
    "6": [".###.", "#....", "####.", "#...#", "#...#", ".###."],
    "7": ["#####", "....#", "...#.", "..#..", "..#..", "..#.."],
    "8": [".###.", "#...#", ".###.", "#...#", "#...#", ".###."],
    "9": [".###.", "#...#", ".####", "....#", "...#.", ".##.."],
    ":": [".....", "..#..", ".....", ".....", "..#..", "....."],
    ";": [".....", "..#..", ".....", ".....", "..#..", ".#..."],
    "<": ["...#.", "..#..", ".#...", "..#..", "...#.", "....."],
    "=": [".....", "#####", ".....", "#####", ".....", "....."],
    ">": [".#...", "..#..", "...#.", "..#..", ".#...", "....."],
    "?": [".###.", "#...#", "...#.", "..#..", ".....", "..#.."],
    "@": [".###.", "#...#", "#.###", "#.#.#", "#....", ".###."],
    "A": [".###.", "#...#", "#####", "#...#", "#...#", "#...#"],
    "B": ["####.", "#...#", "####.", "#...#", "#...#", "####."],
    "C": [".###.", "#...#", "#....", "#....", "#...#", ".###."],
    "D": ["####.", "#...#", "#...#", "#...#", "#...#", "####."],
    "E": ["#####", "#....", "####.", "#....", "#....", "#####"],
    "F": ["#####", "#....", "####.", "#....", "#....", "#...."],
    "G": [".###.", "#....", "#.###", "#...#", "#...#", ".###."],
    "H": ["#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "I": [".###.", "..#..", "..#..", "..#..", "..#..", ".###."],
    "J": ["..###", "...#.", "...#.", "#..#.", "#..#.", ".##.."],
    "K": ["#...#", "#..#.", "###..", "#..#.", "#...#", "#...#"],
    "L": ["#....", "#....", "#....", "#....", "#....", "#####"],
    "M": ["#...#", "##.##", "#.#.#", "#...#", "#...#", "#...#"],
    "N": ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"],
    "O": [".###.", "#...#", "#...#", "#...#", "#...#", ".###."],
    "P": ["####.", "#...#", "####.", "#....", "#....", "#...."],
    "Q": [".###.", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
    "R": ["####.", "#...#", "####.", "#..#.", "#...#", "#...#"],
    "S": [".####", "#....", ".###.", "....#", "....#", "####."],
    "T": ["#####", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "U": ["#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "V": ["#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
    "W": ["#...#", "#...#", "#...#", "#.#.#", "##.##", "#...#"],
    "X": ["#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
    "Y": ["#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
    "Z": ["#####", "...#.", "..#..", ".#...", "#....", "#####"],
    "[": [".###.", ".#...", ".#...", ".#...", ".#...", ".###."],
    "\\": ["#....", ".#...", "..#..", "...#.", "....#", "....."],
    "]": [".###.", "...#.", "...#.", "...#.", "...#.", ".###."],
    "^": ["..#..", ".#.#.", "#...#", ".....", ".....", "....."],
    "_": [".....", ".....", ".....", ".....", ".....", "#####"],
}


def draw_tile_glyph(
    c: Canvas,
    tile_idx: int,
    ch: str,
    fg: RGBA,
    bg: RGBA,
    shadow: Optional[RGBA] = None,
) -> None:
    tx = (tile_idx % 32) * 8
    ty = (tile_idx // 32) * 8
    c.fill_rect(tx, ty, 8, 8, bg)
    rows = FONT_5X6.get(ch, FONT_5X6[" "])
    if shadow is not None:
        for dy, row in enumerate(rows):
            for dx, bit in enumerate(row):
                if bit == "#":
                    c.set(tx + 2 + dx, ty + 2 + dy, shadow)
    for dy, row in enumerate(rows):
        for dx, bit in enumerate(row):
            if bit == "#":
                c.set(tx + 1 + dx, ty + 1 + dy, fg)


def tile_xy(idx: int) -> Tuple[int, int]:
    return (idx % 32) * 8, (idx // 32) * 8


# =============================================================================
# 1. Background Tileset (`bg_tiles.png`, 256x128 = 32x16 = 512 tiles)
# =============================================================================

def draw_mini_slime_tile(c: Canvas, idx: int, tier: int, highlight: bool) -> None:
    """Draws an adorable 8x8 glowing RPG slime/relic icon on STONE_MID (for the sidebar grimoire)."""
    ox, oy = tile_xy(idx)
    bg = BRASS_DARK if highlight else STONE_MID
    c.fill_rect(ox, oy, 8, 8, bg)
    if highlight:
        c.hline(ox + 1, oy, 6, GOLD_HI)
        c.hline(ox + 1, oy + 7, 6, GOLD_HI)
        c.vline(ox, oy + 1, 6, GOLD_HI)
        c.vline(ox + 7, oy + 1, 6, GOLD_HI)

    styles = [
        (PIP_MID, PIP_LIGHT, PIP_DARK, WHITE),          # 0 Mana Pip
        (DEW_MID, DEW_LIGHT, DEW_DARK, WHITE),          # 1 Dew Slime
        (MOSS_MID, MOSS_LIGHT, MOSS_DARK, MOSS_LIGHT),  # 2 Moss Slime
        (AMBER_MID, AMBER_LIGHT, AMBER_DARK, WHITE),    # 3 Amber Slime
        (RUBY_MID, RUBY_LIGHT, RUBY_DARK, GOLD_HI),     # 4 Ruby Slime
        (VOID_MID, VOID_LIGHT, VOID_DARK, WHITE),       # 5 Amethyst Slime
        (WISP_MID, WISP_LIGHT, WISP_DARK, WHITE),       # 6 Frost Wisp
        (ELIXIR_MID, ELIXIR_LIGHT, ELIXIR_DARK, BRASS_MID),  # 7 Elixir Slime
        (GOLEM_MID, GOLEM_LIGHT, GOLEM_DARK, PIP_MID),  # 8 Rune Golem
        (WYRM_MID, WYRM_LIGHT, WYRM_DARK, GOLD_HI),     # 9 Wyrm Egg
        (KING_MID, KING_LIGHT, KING_DARK, GOLD_HI),     # 10 King Slime
    ]
    mid, light, dark, accent = styles[tier]

    if tier == 0:
        # Mana Pip tiny glowing teardrop
        pat = [
            "........",
            "...oo...",
            "..olmo..",
            ".olmdmo.",
            "..omdo..",
            "...oo...",
            "........",
            "........",
        ]
    elif tier == 2:
        # Moss Slime with cute tiny sprout
        pat = [
            "..aooa..",
            "..oooo..",
            ".olmmmo.",
            ".ommmmo.",
            ".omdddo.",
            "..oooo..",
            "........",
            "........",
        ]
    elif tier == 4:
        # Ruby Flame Slime with glowing crest
        pat = [
            "...aa...",
            "..oooo..",
            ".olmmmo.",
            ".ommmmo.",
            ".omdddo.",
            "..oooo..",
            "........",
            "........",
        ]
    elif tier == 5:
        # Amethyst Crystal-Eared Slime
        pat = [
            ".ao..oa.",
            ".oooooo.",
            ".olmmmo.",
            ".ommmmo.",
            ".omdddo.",
            "..oooo..",
            "........",
            "........",
        ]
    elif tier == 7:
        # Elixir cork bottle slime
        pat = [
            "...aa...",
            "..oooo..",
            ".olmmmo.",
            ".ommmmo.",
            ".omdddo.",
            "..oooo..",
            "........",
            "........",
        ]
    elif tier == 8:
        # Runic Golem Slime with glowing cyan diamond rune
        pat = [
            "..oooo..",
            ".olamlo.",
            "ommmmmmo",
            "omaoaamo",
            "omddddmo",
            ".omddmo.",
            "..oooo..",
            "........",
        ]
    elif tier == 9:
        # Horned Emerald Wyrm Slime
        pat = [
            ".a....a.",
            ".aooooa.",
            "olmmmmmo",
            "ommmmmmo",
            "omdaadmo",
            ".oooooo.",
            "........",
            "........",
        ]
    elif tier == 10:
        # Crowned King Slime!
        pat = [
            ".a.aa.a.",
            ".aaaaaa.",
            ".oooooo.",
            "olmmmmmo",
            "ommmmmmo",
            "omdddddo",
            ".oooooo.",
            "........",
        ]
    else:
        # Classic plump RPG slime droplet
        pat = [
            "...oo...",
            "..olmo..",
            ".olmmmo.",
            ".ommmmo.",
            ".omdddo.",
            "..oooo..",
            "........",
            "........",
        ]

    cmap = {"o": INK_DARK, "m": mid, "l": light, "d": dark, "a": accent}
    c.draw_pattern(ox, oy, pat, cmap)


def build_bg_tiles() -> Canvas:
    c = Canvas(256, 128, DUNGEON_BG)

    # 1: Solid STONE_MID (spellbook card interior)
    ox, oy = tile_xy(1)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)

    # 2: Apothecary Dungeon Brick A
    ox, oy = tile_xy(2)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.hline(ox, oy, 8, INK_DARK)
    c.vline(ox + 3, oy, 4, INK_DARK)
    c.hline(ox, oy + 4, 8, INK_DARK)
    c.vline(ox + 7, oy + 4, 4, INK_DARK)
    c.hline(ox + 1, oy + 1, 2, STONE_MID)
    c.hline(ox + 4, oy + 1, 3, STONE_MID)
    c.hline(ox + 1, oy + 5, 5, STONE_MID)

    # 3: Apothecary Dungeon Brick B (subtle mossy/glint brick)
    ox, oy = tile_xy(3)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.hline(ox, oy, 8, INK_DARK)
    c.vline(ox + 3, oy, 4, INK_DARK)
    c.hline(ox, oy + 4, 8, INK_DARK)
    c.vline(ox + 7, oy + 4, 4, INK_DARK)
    c.hline(ox + 1, oy + 1, 2, STONE_HI)
    c.set(ox + 5, oy + 2, STONE_MID)
    c.hline(ox + 1, oy + 5, 4, STONE_MID)

    # 4..7: Deep Arcane Cauldron Interior
    ox, oy = tile_xy(4)
    c.fill_rect(ox, oy, 8, 8, CAULDRON_BG)

    ox, oy = tile_xy(5)
    c.fill_rect(ox, oy, 8, 8, CAULDRON_BG)
    c.vline(ox + 0, oy, 8, INK_DARK)
    c.vline(ox + 2, oy, 8, DUNGEON_BG)
    c.vline(ox + 3, oy, 8, STONE_MID)

    ox, oy = tile_xy(6)
    c.fill_rect(ox, oy, 8, 8, CAULDRON_BG)
    c.vline(ox + 6, oy, 8, INK_DARK)
    c.vline(ox + 7, oy, 8, INK_DARK)

    ox, oy = tile_xy(7)
    c.fill_rect(ox, oy, 8, 8, CAULDRON_BG)
    c.hline(ox, oy + 6, 8, DUNGEON_BG)
    c.hline(ox, oy + 7, 8, INK_DARK)

    # 8..10: Boil-Over Rune Line
    ox, oy = tile_xy(8)
    c.fill_rect(ox, oy, 8, 8, CAULDRON_BG)
    c.hline(ox + 1, oy + 6, 4, STONE_HI)

    ox, oy = tile_xy(9)
    c.fill_rect(ox, oy, 8, 8, CAULDRON_BG)
    c.hline(ox + 0, oy + 5, 6, EMBER_RED)
    c.hline(ox + 0, oy + 6, 6, EMBER_RED)

    ox, oy = tile_xy(10)
    c.fill_rect(ox, oy, 8, 8, CAULDRON_BG)
    c.hline(ox + 2, oy + 5, 6, GOLD_HI)
    c.hline(ox + 2, oy + 6, 6, EMBER_RED)

    # 11: Arcane Dropper Rod (subtle iron & brass track above cauldron)
    ox, oy = tile_xy(11)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.hline(ox, oy + 3, 8, IRON_MID)
    c.hline(ox, oy + 4, 8, INK_DARK)

    # 12..18: Riveted Cast-Iron Witch's Cauldron Frame + Glowing Hearth Embers!
    iron_map = {
        "o": INK_DARK,
        "h": IRON_HI,
        "m": IRON_MID,
        "d": IRON_DARK,
        "b": BRASS_MID,
        "g": GOLD_HI,
        "e": EMBER_RED,
    }

    ox, oy = tile_xy(12)  # Rim Top-Left flared iron lip
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.draw_pattern(
        ox, oy,
        [
            ".oooooo.",
            "ohhhhhho",
            "ohmmmmbo",
            "odmmmmmo",
            ".ommmmdo",
            ".ohmmmdo",
            ".ohmmmdo",
            ".ohmmmdo",
        ],
        iron_map,
    )

    ox, oy = tile_xy(13)  # Rim Top-Right flared iron lip
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.draw_pattern(
        ox, oy,
        [
            ".oooooo.",
            "ohhhhhho",
            "obmmmmho",
            "ommmmmdo",
            "odmmmmo.",
            "odmmmho.",
            "odmmmho.",
            "odmmmho.",
        ],
        iron_map,
    )

    ox, oy = tile_xy(14)  # Iron Wall Left (with brass rivet!)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    for dy in range(8):
        row = ".ohmbgdo" if dy == 3 else ".ohmmmdo"
        for dx, ch in enumerate(row):
            if ch != ".":
                c.set(ox + dx, oy + dy, iron_map[ch])

    ox, oy = tile_xy(15)  # Iron Wall Right (with brass rivet!)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    for dy in range(8):
        row = "odgbmho." if dy == 5 else "odmmmho."
        for dx, ch in enumerate(row):
            if ch != ".":
                c.set(ox + dx, oy + dy, iron_map[ch])

    ox, oy = tile_xy(16)  # Cauldron Bottom-Left corner
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.draw_pattern(
        ox, oy,
        [
            ".ohmmmdo",
            ".ohmmmmm",
            ".ommmmmm",
            "..ommmmm",
            "..oddddd",
            "...odddd",
            "....oooo",
            "........",
        ],
        iron_map,
    )

    ox, oy = tile_xy(17)  # Cauldron Floor Bottom with warm ember glow underneath!
    c.draw_pattern(
        ox, oy,
        [
            "oooooooo",
            "hhhhhhhh",
            "mmmmmmmm",
            "mmbmmbmm",
            "dddddddd",
            "oooooooo",
            "oeegeeeo",
            "ooeoeooo",
        ],
        iron_map,
    )

    ox, oy = tile_xy(18)  # Cauldron Bottom-Right corner
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.draw_pattern(
        ox, oy,
        [
            "odmmmho.",
            "mmmmmho.",
            "mmmmmmo.",
            "mmmmmo..",
            "dddddo..",
            "ddddo...",
            "oooo....",
            "........",
        ],
        iron_map,
    )

    # 19: Modal Scrim (50% dithered dark ink)
    ox, oy = tile_xy(19)
    for dy in range(8):
        for dx in range(8):
            c.set(ox + dx, oy + dy, INK_DARK if (dx + dy) % 2 == 0 else DUNGEON_BG)

    # 20..22: Brass Divider inside Spellbook Cards
    for idx in (20, 21, 22):
        ox, oy = tile_xy(idx)
        c.fill_rect(ox, oy, 8, 8, STONE_MID)
        x0 = 2 if idx == 20 else 0
        x1 = 6 if idx == 22 else 8
        c.hline(ox + x0, oy + 3, x1 - x0, BRASS_DARK)
        c.hline(ox + x0, oy + 4, x1 - x0, INK_DARK)

    # 23..25: Active Ruby-Crimson Menu Pill
    ox, oy = tile_xy(23)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.draw_pattern(
        ox, oy,
        ["........", "..pppppp", ".pgggggg", ".ppppppp", ".ppppppp", ".ppppppp", "..pppppp", "........"],
        {"p": EMBER_RED, "g": GOLD_HI},
    )

    ox, oy = tile_xy(24)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.draw_pattern(
        ox, oy,
        ["........", "pppppp..", "ggggggp.", "ppppppp.", "ppppppp.", "ppppppp.", "pppppp..", "........"],
        {"p": EMBER_RED, "g": GOLD_HI},
    )

    ox, oy = tile_xy(25)
    c.fill_rect(ox, oy, 8, 8, EMBER_RED)
    c.hline(ox, oy, 8, STONE_MID)
    c.hline(ox, oy + 7, 8, STONE_MID)
    c.draw_pattern(
        ox, oy,
        ["........", "..w.....", "..ww....", "..www...", "..ww....", "..w.....", "........", "........"],
        {"w": GOLD_HI},
    )

    # 26..28: Gold Crown icons
    for idx, bg in ((26, DUNGEON_BG), (27, STONE_MID), (28, BRASS_DARK)):
        ox, oy = tile_xy(idx)
        c.fill_rect(ox, oy, 8, 8, bg)
        c.draw_pattern(
            ox, oy,
            ["........", ".g..g..g", ".gg.g.gg", ".gwgwgwg", ".ggggggg", ".ooooooo", "........", "........"],
            {"g": GOLD_HI, "w": IVORY_TXT, "o": INK_DARK},
        )

    # 29: Music Note Icon (on DUNGEON_BG)
    ox, oy = tile_xy(29)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.draw_pattern(
        ox, oy,
        ["....ggg.", "...g..g.", "...g..g.", "...g..g.", ".ggg.gg.", ".ggg.gg.", "..g.....", "........"],
        {"g": GOLD_HI},
    )

    # 30: Arcane Star icon (on STONE_MID)
    ox, oy = tile_xy(30)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.draw_pattern(
        ox, oy,
        ["...g....", "...g....", ".ggwgg..", "..ggg...", "..g.g...", ".g...g..", "........", "........"],
        {"g": GOLD_HI, "w": WHITE},
    )

    # 31: Mini King Slime Trophy Icon (on STONE_MID)
    ox, oy = tile_xy(31)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.draw_pattern(
        ox, oy,
        [".g.gg.g.", ".gggggg.", ".oooooo.", "osssssso", "oswsmsso", ".oooooo.", "........", "........"],
        {"o": INK_DARK, "g": GOLD_HI, "s": SLIME_MINT, "w": WHITE, "m": IRON_HI},
    )

    # 32..49: 9-slice Burnished Brass Spellbook & Modal Frames
    def draw_9slice(base_idx: int, outer: RGBA, mid: RGBA, hi: RGBA, fill: RGBA) -> None:
        ox, oy = tile_xy(base_idx + 0)
        c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
        c.draw_pattern(
            ox, oy,
            ["........", "..oooooo", ".ommmmmm", ".omhhhhh", ".omhffff", ".omhffff", ".omhffff", ".omhffff"],
            {"o": outer, "m": mid, "h": hi, "f": fill},
        )
        ox, oy = tile_xy(base_idx + 1)
        c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
        c.hline(ox, oy + 1, 8, outer)
        c.hline(ox, oy + 2, 8, mid)
        c.hline(ox, oy + 3, 8, hi)
        c.fill_rect(ox, oy + 4, 8, 4, fill)
        ox, oy = tile_xy(base_idx + 2)
        c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
        c.draw_pattern(
            ox, oy,
            ["........", "oooooo..", "mmmmmmo.", "hhhhhmo.", "ffffhmo.", "ffffhmo.", "ffffhmo.", "ffffhmo."],
            {"o": outer, "m": mid, "h": hi, "f": fill},
        )
        ox, oy = tile_xy(base_idx + 3)
        c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
        c.vline(ox + 1, oy, 8, outer)
        c.vline(ox + 2, oy, 8, mid)
        c.vline(ox + 3, oy, 8, hi)
        c.fill_rect(ox + 4, oy, 4, 8, fill)
        ox, oy = tile_xy(base_idx + 4)
        c.fill_rect(ox, oy, 8, 8, fill)
        ox, oy = tile_xy(base_idx + 5)
        c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
        c.fill_rect(ox, oy, 4, 8, fill)
        c.vline(ox + 4, oy, 8, hi)
        c.vline(ox + 5, oy, 8, mid)
        c.vline(ox + 6, oy, 8, outer)
        ox, oy = tile_xy(base_idx + 6)
        c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
        c.draw_pattern(
            ox, oy,
            [".omhffff", ".omhffff", ".omhffff", ".omhffff", ".omhhhhh", ".ommmmmm", "..oooooo", "........"],
            {"o": outer, "m": mid, "h": hi, "f": fill},
        )
        ox, oy = tile_xy(base_idx + 7)
        c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
        c.fill_rect(ox, oy, 8, 4, fill)
        c.hline(ox, oy + 4, 8, hi)
        c.hline(ox, oy + 5, 8, mid)
        c.hline(ox, oy + 6, 8, outer)
        ox, oy = tile_xy(base_idx + 8)
        c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
        c.draw_pattern(
            ox, oy,
            ["ffffhmo.", "ffffhmo.", "ffffhmo.", "ffffhmo.", "hhhhhmo.", "mmmmmmo.", "oooooo..", "........"],
            {"o": outer, "m": mid, "h": hi, "f": fill},
        )

    draw_9slice(32, INK_DARK, BRASS_DARK, BRASS_MID, STONE_MID)
    draw_9slice(41, INK_DARK, BRASS_MID, GOLD_HI, STONE_MID)

    # 50..55: Bronze Ribbon Header
    ox, oy = tile_xy(50)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.draw_pattern(
        ox, oy,
        ["........", "..oooooo", ".ogggggg", ".ogbbbbb", ".ogbbbbb", ".ogbbbbb", ".ogbbbbb", ".ogbbbbb"],
        {"o": INK_DARK, "g": GOLD_HI, "b": BRASS_DARK},
    )
    ox, oy = tile_xy(51)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.hline(ox, oy + 1, 8, INK_DARK)
    c.hline(ox, oy + 2, 8, GOLD_HI)
    c.fill_rect(ox, oy + 3, 8, 5, BRASS_DARK)
    ox, oy = tile_xy(52)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.draw_pattern(
        ox, oy,
        ["........", "oooooo..", "ggggggo.", "bbbbbbo.", "bbbbbbo.", "bbbbbbo.", "bbbbbbo.", "bbbbbbo."],
        {"o": INK_DARK, "g": GOLD_HI, "b": BRASS_DARK},
    )
    ox, oy = tile_xy(53)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.vline(ox + 1, oy, 8, INK_DARK)
    c.vline(ox + 2, oy, 8, GOLD_HI)
    c.fill_rect(ox + 3, oy, 5, 8, BRASS_DARK)
    ox, oy = tile_xy(54)
    c.fill_rect(ox, oy, 8, 8, DUNGEON_BG)
    c.fill_rect(ox, oy, 5, 8, BRASS_DARK)
    c.vline(ox + 5, oy, 8, BRASS_MID)
    c.vline(ox + 6, oy, 8, INK_DARK)
    ox, oy = tile_xy(55)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.hline(ox, oy, 8, INK_DARK)
    c.hline(ox, oy + 1, 8, BRASS_MID)

    # 56..63: Recessed Crystal Scrying Well (for NEXT Slime preview)
    ox, oy = tile_xy(56)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.fill_rect(ox + 2, oy + 2, 6, 6, CAULDRON_BG)
    c.hline(ox + 2, oy + 2, 6, INK_DARK)
    c.vline(ox + 2, oy + 2, 6, INK_DARK)
    ox, oy = tile_xy(57)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.fill_rect(ox, oy + 2, 8, 6, CAULDRON_BG)
    c.hline(ox, oy + 2, 8, INK_DARK)
    ox, oy = tile_xy(58)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.fill_rect(ox, oy + 2, 6, 6, CAULDRON_BG)
    c.hline(ox, oy + 2, 6, INK_DARK)
    c.vline(ox + 5, oy + 2, 6, STONE_HI)
    ox, oy = tile_xy(59)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.fill_rect(ox + 2, oy, 6, 8, CAULDRON_BG)
    c.vline(ox + 2, oy, 8, INK_DARK)
    ox, oy = tile_xy(60)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.fill_rect(ox, oy, 6, 8, CAULDRON_BG)
    c.vline(ox + 5, oy, 8, STONE_HI)
    ox, oy = tile_xy(61)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.fill_rect(ox + 2, oy, 6, 6, CAULDRON_BG)
    c.vline(ox + 2, oy, 6, INK_DARK)
    c.hline(ox + 2, oy + 5, 6, STONE_HI)
    ox, oy = tile_xy(62)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.fill_rect(ox, oy, 8, 6, CAULDRON_BG)
    c.hline(ox, oy + 5, 8, STONE_HI)
    ox, oy = tile_xy(63)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.fill_rect(ox, oy, 6, 6, CAULDRON_BG)
    c.vline(ox + 5, oy, 6, STONE_HI)
    c.hline(ox, oy + 5, 6, STONE_HI)

    # 64..67: Solid fills & chevron
    ox, oy = tile_xy(64)
    c.fill_rect(ox, oy, 8, 8, CAULDRON_BG)
    ox, oy = tile_xy(65)
    c.fill_rect(ox, oy, 8, 8, EMBER_RED)
    c.hline(ox, oy, 8, STONE_MID)
    c.hline(ox, oy + 7, 8, STONE_MID)
    ox, oy = tile_xy(66)
    c.fill_rect(ox, oy, 8, 8, BRASS_DARK)
    ox, oy = tile_xy(67)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.draw_pattern(
        ox, oy,
        ["........", "........", "..s.....", "...s....", "....s...", "...s....", "..s.....", "........"],
        {"s": LAVENDER_MUTE},
    )

    # 68..89: 11 Mini Glowing Slime/Relic Icons
    for tier in range(11):
        draw_mini_slime_tile(c, 68 + tier, tier, False)
        draw_mini_slime_tile(c, 79 + tier, tier, True)

    # Crisp High-Contrast RPG Fonts (64 ASCII glyphs each: 32..=95)
    # 128..191: Ivory with dark shadow on DUNGEON_BG
    # 192..255: Crisp Ivory on STONE_MID card
    # 256..319: Bright White with ink shadow on EMBER_RED pill
    # 320..383: Bright Gold/Ivory with ink shadow on BRASS_DARK ribbon
    # 384..447: Soft Arcane Lavender on STONE_MID card
    for i in range(64):
        ch = chr(32 + i)
        draw_tile_glyph(c, 128 + i, ch, IVORY_TXT, DUNGEON_BG, shadow=INK_DARK)
        draw_tile_glyph(c, 192 + i, ch, IVORY_TXT, STONE_MID, shadow=INK_DARK)
        draw_tile_glyph(c, 256 + i, ch, WHITE, EMBER_RED, shadow=INK_DARK)
        px, py = tile_xy(256 + i)
        c.hline(px, py, 8, STONE_MID)
        c.hline(px, py + 7, 8, STONE_MID)
        draw_tile_glyph(c, 320 + i, ch, GOLD_HI, BRASS_DARK, shadow=INK_DARK)
        draw_tile_glyph(c, 384 + i, ch, LAVENDER_MUTE, STONE_MID)

    return c


# =============================================================================
# 2. Title Screen Background (`title_bg.png`, 240x160 = 30x20 tiles)
# =============================================================================

BIG_LETTERS: Dict[str, List[str]] = {
    "S": [".#####.", "##...##", "##.....", ".#####.", ".....##", "##...##", ".#####."],
    "L": ["##.....", "##.....", "##.....", "##.....", "##.....", "##.....", "#######"],
    "I": [".#####.", "...##..", "...##..", "...##..", "...##..", "...##..", ".#####."],
    "M": ["##...##", "###.###", "#######", "##.#.##", "##...##", "##...##", "##...##"],
    "E": ["#######", "##.....", "##.....", "#####..", "##.....", "##.....", "#######"],
    "A": ["..###..", ".##.##.", "##...##", "#######", "##...##", "##...##", "##...##"],
    "B": ["######.", "##...##", "##...##", "######.", "##...##", "##...##", "######."],
}


def draw_chunky_word(
    c: Canvas,
    ox: int,
    oy: int,
    word: str,
    scale: int,
    top_col: RGBA,
    mid_col: RGBA,
    bot_col: RGBA,
) -> None:
    cur_x = ox
    for ch in word:
        glyph = BIG_LETTERS[ch]
        for gy, row in enumerate(glyph):
            for gx, bit in enumerate(row):
                if bit == "#":
                    c.fill_rect(cur_x + gx * scale - 1, oy + gy * scale - 1, scale + 2, scale + 3, INK_DARK)
        cur_x += (len(glyph[0]) + 1) * scale

    cur_x = ox
    for ch in word:
        glyph = BIG_LETTERS[ch]
        for gy, row in enumerate(glyph):
            col = top_col if gy <= 1 else (mid_col if gy <= 4 else bot_col)
            for gx, bit in enumerate(row):
                if bit == "#":
                    c.fill_rect(cur_x + gx * scale, oy + gy * scale, scale, scale, col)
                    if gy == 0:
                        c.hline(cur_x + gx * scale, oy + gy * scale, scale, WHITE)
        cur_x += (len(glyph[0]) + 1) * scale


def draw_title_slime_emblem(c: Canvas, cx: int, cy: int, r: int, crowned: bool) -> None:
    """Draws a plump, glossy RPG slime emblem (moss or crowned king slime) on the title banner."""
    hi = KING_LIGHT if crowned else MOSS_LIGHT
    mid = KING_MID if crowned else MOSS_MID
    dark = KING_DARK if crowned else MOSS_DARK
    deep = KING_DEEP if crowned else MOSS_DEEP

    patch = Canvas(36, 36, TRANSPARENT)
    pcx, pcy = 18, 19

    # Plump classic RPG slime silhouette (full lower cheeks, gentle top dome/tip)
    rx = r - 0.6
    ry = r - 1.2
    for py in range(2, 34):
        for px in range(2, 34):
            dx = px - pcx
            dy = py - pcy
            nx = dx / rx
            ny = dy / ry
            cheek_boost = 1.0 + 0.06 * math.exp(-((ny - 0.35) / 0.45) ** 2)
            tip_narrow = 1.0 - (0.16 * ((-ny - 0.25) ** 1.6) if (not crowned and ny < -0.25) else 0.0)
            adj_nx = nx / max(0.35, cheek_boost * tip_narrow)
            adj_ny = ny * (1.06 if ny > 0.72 else 1.0)
            d = math.hypot(adj_nx, adj_ny)
            if d > 1.0:
                continue

            dot_l = -0.60 * nx - 0.80 * ny
            belly = ((nx + 0.06) / 0.54) ** 2 + ((ny - 0.50) / 0.23) ** 2
            if d > 0.80 and (0.55 * nx + 0.83 * ny) > 0.12:
                col = deep
            elif belly < 1.0 and d < 0.78:
                col = hi
            elif (0.55 * nx + 0.83 * ny) > 0.42 or d > 0.89:
                col = dark
            elif dot_l > 0.48 and d < 0.85:
                col = hi
            else:
                col = mid
            patch.set(px, py, col)

    # Cute sprout (left moss slime) or royal jeweled crown (right king slime)
    if crowned:
        ct = pcy - r + 1
        patch.fill_rect(pcx - 6, ct, 13, 4, GOLD_HI)
        patch.hline(pcx - 6, ct + 3, 13, BRASS_MID)
        for sx in (-6, -2, 2, 6):
            patch.fill_rect(pcx + sx - (0 if sx >= 0 else 0), ct - 3, 2 if abs(sx) == 2 else 1, 3, GOLD_HI)
        patch.fill_rect(pcx - 1, ct - 3, 3, 3, GOLD_HI)
        patch.set(pcx, ct - 4, GOLD_HI)
        patch.set(pcx - 5, ct - 2, WHITE)
        patch.set(pcx, ct - 3, WHITE)
        patch.set(pcx, ct + 1, EMBER_RED)
        patch.set(pcx - 4, ct + 1, SLIME_MINT)
        patch.set(pcx + 4, ct + 1, SLIME_MINT)
    else:
        # Tiny 2-leaf clover sprout nestled on moss slime crown
        st = pcy - r
        patch.vline(pcx, st - 1, 3, MOSS_DARK)
        patch.fill_rect(pcx - 3, st - 2, 3, 2, MOSS_LIGHT)
        patch.set(pcx - 2, st - 1, MOSS_MID)
        patch.fill_rect(pcx + 1, st - 2, 3, 2, MOSS_MID)
        patch.set(pcx + 2, st - 2, MOSS_LIGHT)

    # Curved white specular gloss arc
    patch.set(pcx - 6, pcy - 6, WHITE)
    patch.set(pcx - 5, pcy - 7, WHITE)
    patch.set(pcx - 4, pcy - 7, WHITE)
    patch.set(pcx - 7, pcy - 4, WHITE)

    # Crisp 4-neighbor INK_DARK auto-outline
    outline_pts: List[Tuple[int, int]] = []
    for py in range(1, 35):
        for px in range(1, 35):
            if patch.get(px, py)[3] == 0:
                if (
                    patch.get(px - 1, py)[3] > 0
                    or patch.get(px + 1, py)[3] > 0
                    or patch.get(px, py - 1)[3] > 0
                    or patch.get(px, py + 1)[3] > 0
                ):
                    outline_pts.append((px, py))
    for px, py in outline_pts:
        patch.set(px, py, INK_DARK)

    if crowned:
        patch.hline(pcx - 6, pcy - r + 5, 13, INK_DARK)

    # Expressive RPG eyes, cheeks & tucked smile
    ey = pcy + 1
    patch.fill_rect(pcx - 6, ey - 2, 3, 4, INK_DARK)
    patch.fill_rect(pcx + 4, ey - 2, 3, 4, INK_DARK)
    patch.set(pcx - 6, ey - 2, WHITE)
    patch.set(pcx + 4, ey - 2, WHITE)
    patch.fill_rect(pcx - 8, ey + 2, 2, 1, BLUSH_CORAL)
    patch.fill_rect(pcx + 7, ey + 2, 2, 1, BLUSH_CORAL)
    patch.hline(pcx - 1, ey + 2, 3, INK_DARK)
    patch.set(pcx - 2, ey + 1, INK_DARK)
    patch.set(pcx + 2, ey + 1, INK_DARK)

    # Blit patch onto title banner
    for py in range(36):
        for px in range(36):
            col = patch.get(px, py)
            if col[3] > 0:
                c.set(cx - pcx + px, cy - pcy + py, col)


def build_title_bg() -> Canvas:
    c = Canvas(240, 160, DUNGEON_BG)

    # Full dungeon apothecary stone brick wall
    for ty in range(20):
        for tx in range(30):
            ox, oy = tx * 8, ty * 8
            c.hline(ox, oy, 8, INK_DARK)
            c.vline(ox + 3, oy, 4, INK_DARK)
            c.hline(ox, oy + 4, 8, INK_DARK)
            c.vline(ox + 7, oy + 4, 4, INK_DARK)
            if (tx + ty) % 3 == 0:
                c.hline(ox + 1, oy + 1, 2, STONE_MID)
                c.hline(ox + 1, oy + 5, 4, STONE_MID)

    # Top stone crenellation / brass potion shelf trim (rows 0..1)
    c.fill_rect(0, 0, 240, 8, IRON_DARK)
    c.hline(0, 7, 240, BRASS_MID)
    c.hline(0, 8, 240, INK_DARK)
    for tx in range(0, 30, 3):
        bx = tx * 8 + 2
        c.fill_rect(bx, 2, 4, 4, GOLD_HI if tx % 6 == 0 else SLIME_MINT)
        c.set(bx, 2, WHITE)

    # Dark Arcane Slate Title Plaque framed in burnished brass (rows 2..9)
    c.fill_rect(10, 18, 220, 56, CAULDRON_BG)
    c.hline(12, 16, 216, INK_DARK)
    c.hline(12, 17, 216, GOLD_HI)
    c.hline(12, 18, 216, BRASS_MID)
    c.hline(12, 73, 216, BRASS_DARK)
    c.hline(12, 74, 216, BRASS_MID)
    c.hline(12, 75, 216, INK_DARK)
    c.vline(9, 18, 56, BRASS_MID)
    c.vline(10, 18, 56, GOLD_HI)
    c.vline(229, 18, 56, BRASS_DARK)
    c.vline(230, 18, 56, BRASS_MID)

    # Flanking glowing Moss Slime (left) and Crowned King Slime (right)
    draw_title_slime_emblem(c, 30, 47, 12, crowned=False)
    draw_title_slime_emblem(c, 210, 49, 12, crowned=True)

    # Chunky glowing emerald "SLIME"
    draw_chunky_word(c, 58, 23, "SLIME", 3, MOSS_LIGHT, SLIME_MINT, MOSS_DARK)

    # Chunky alchemy-gold "LAB" underneath
    draw_chunky_word(c, 96, 51, "LAB", 2, AMBER_LIGHT, GOLD_HI, BRASS_DARK)

    return c


# =============================================================================
# 3. 11 Glowing RPG Slimes & Arcane Relics Sprite Generator
# =============================================================================

def apply_pixel_outline(patch: Canvas, outline_col: RGBA = INK_DARK) -> None:
    """Applies a uniform 1px 4-neighbor pixel-art outline around all opaque pixels."""
    pts: List[Tuple[int, int]] = []
    for y in range(patch.h):
        for x in range(patch.w):
            if patch.get(x, y)[3] == 0:
                if (
                    patch.get(x - 1, y)[3] > 0
                    or patch.get(x + 1, y)[3] > 0
                    or patch.get(x, y - 1)[3] > 0
                    or patch.get(x, y + 1)[3] > 0
                ):
                    pts.append((x, y))
    for x, y in pts:
        patch.set(x, y, outline_col)


def draw_rounded_eye(
    c: Canvas,
    cx: int,
    cy: int,
    ew: int,
    eh: int,
    body_col: RGBA = INK_DARK,
    glint_col: RGBA = WHITE,
    iris_col: Optional[RGBA] = None,
) -> None:
    """Draws a crisp rounded 16-bit RPG pixel eye centered at (cx, cy)."""
    x0 = cx - ew // 2
    y0 = cy - eh // 2
    for dy in range(eh):
        for dx in range(ew):
            # Shave outer corners on eyes >= 3x4 so they look soft and oval!
            if ew >= 3 and eh >= 4:
                is_corner = (dx in (0, ew - 1)) and (dy in (0, eh - 1))
                if is_corner:
                    continue
            c.set(x0 + dx, y0 + dy, body_col)

    # Optional warm/luminous lower iris gleam (used on Wyrm & larger eyes)
    if iris_col is not None and ew >= 3 and eh >= 4:
        c.hline(x0 + 1, y0 + eh - 2, max(1, ew - 2), iris_col)

    # Crisp upper-left catchlight sparkle (kept restrained so eyes stay soulful & dark!)
    if ew <= 2:
        c.set(x0, y0, glint_col)
    elif ew == 3:
        c.set(x0, y0 + (1 if eh >= 4 else 0), glint_col)
    elif ew == 4:
        c.set(x0 + 1, y0 + 1, glint_col)
        c.set(x0 + 1, y0 + 2, glint_col)
    else:
        # 5x6 royal eyes: clean 2x2 upper-left sparkle (leaves rich dark pupil!)
        c.set(x0 + 1, y0 + 1, glint_col)
        c.set(x0 + 2, y0 + 1, glint_col)
        c.set(x0 + 1, y0 + 2, glint_col)


def draw_curved_specular(
    c: Canvas,
    cx: int,
    cy: int,
    rx: float,
    ry: float,
    r: int,
) -> None:
    """Draws a smooth curved white jelly gloss arc + companion dot in the upper-left."""
    if r <= 5:
        c.set(cx - 2, cy - 2, WHITE)
        return
    if r <= 7:
        c.set(cx - 3, cy - 3, WHITE)
        c.set(cx - 2, cy - 4, WHITE)
        return

    # Parametric curved crescent hugging the upper-left jelly dome
    arc_r = 0.65
    thick = 0.72 if r < 16 else (1.05 if r < 24 else 1.30)
    steps = max(12, r * 2)
    a_start = math.radians(-148.0)
    a_end = math.radians(-112.0)
    for s in range(steps + 1):
        t = s / steps
        ang = a_start + (a_end - a_start) * t
        px_f = cx + math.cos(ang) * rx * arc_r
        py_f = cy + math.sin(ang) * ry * arc_r
        # Taper thickness at the ends of the crescent!
        taper = math.sin(t * math.pi)
        rad = thick * (0.45 + 0.55 * taper)
        ir = int(math.ceil(rad))
        for oy in range(-ir, ir + 1):
            for ox in range(-ir, ir + 1):
                if ox * ox + oy * oy <= rad * rad:
                    c.set(int(round(px_f)) + ox, int(round(py_f)) + oy, WHITE)

    # Companion jelly gloss dot just below-left of the crescent
    dot_ang = math.radians(-163.0)
    dx_dot = int(round(cx + math.cos(dot_ang) * rx * 0.68))
    dy_dot = int(round(cy + math.sin(dot_ang) * ry * 0.68))
    c.set(dx_dot, dy_dot, WHITE)
    if r >= 18:
        c.set(dx_dot + 1, dy_dot, WHITE)
        c.set(dx_dot, dy_dot + 1, WHITE)


def draw_slime_face(
    c: Canvas,
    cx: int,
    cy: int,
    r: int,
    tier: int,
    hi_col: RGBA,
) -> None:
    """Draws adorable, expressive 16-bit RPG slime faces with varied tier personalities."""
    if r <= 5:
        # Tier 0: Mana Pip (tiny cute innocent eyes + 1px smile)
        c.fill_rect(cx - 2, cy - 1, 1, 2, INK_DARK)
        c.fill_rect(cx + 2, cy - 1, 1, 2, INK_DARK)
        c.set(cx, cy + 1, INK_DARK)
        return

    if r <= 7:
        # Tier 1: Dew Slime (iconic classic blue RPG slime smile!)
        c.fill_rect(cx - 4, cy - 1, 2, 2, INK_DARK)
        c.fill_rect(cx + 3, cy - 1, 2, 2, INK_DARK)
        c.set(cx - 4, cy - 1, WHITE)
        c.set(cx + 3, cy - 1, WHITE)
        c.set(cx - 4, cy + 2, BLUSH_CORAL)
        c.set(cx + 4, cy + 2, BLUSH_CORAL)
        c.hline(cx - 1, cy + 2, 3, INK_DARK)
        return

    # Tucked kawaii/RPG face geometry: eyes slightly wide-set, mouth nestled between lower eyes
    eye_sep = max(3, int(round(r * 0.36)))
    eye_y = cy
    if r <= 11:
        ew, eh = 2, 3
    elif r <= 15:
        ew, eh = 3, 4
    elif r <= 21:
        ew, eh = 4, 5
    elif r <= 27:
        ew, eh = 4, 5
    else:
        ew, eh = 5, 6

    if tier == 6:
        # Wisp Slime: crisp, smooth, blissful ^ ^ happy closed eyes (preserves underlying jelly sheen!)
        for sign in (-1, 1):
            ex = cx + sign * eye_sep
            c.hline(ex - 2, eye_y - 2, 5, INK_DARK)
            c.fill_rect(ex - 3, eye_y - 1, 2, 2, INK_DARK)
            c.fill_rect(ex + 2, eye_y - 1, 2, 2, INK_DARK)
    elif tier == 8:
        # Runic Golem Slime: warm rounded glowing cyan rune-eyes!
        for sign in (-1, 1):
            ex = cx + sign * eye_sep
            draw_rounded_eye(c, ex, eye_y, 6, 6, INK_DARK, PIP_LIGHT)
            draw_rounded_eye(c, ex, eye_y, 4, 4, PIP_MID, WHITE, iris_col=PIP_LIGHT)
    elif tier == 9:
        # Wyrm Dragon Slime: bold sparkling eyes with golden dragon-iris gleam!
        for sign in (-1, 1):
            ex = cx + sign * eye_sep
            draw_rounded_eye(c, ex, eye_y, ew, eh, INK_DARK, WHITE, iris_col=GOLD_HI)
    else:
        # Classic glossy RPG slime eyes!
        iris = hi_col if r >= 21 and tier in (7, 10) else None
        for sign in (-1, 1):
            ex = cx + sign * eye_sep
            draw_rounded_eye(c, ex, eye_y, ew, eh, INK_DARK, WHITE, iris_col=iris)

    # Soft oval cheeks tucked close beneath outer eye edges
    if tier != 8:
        blush = BLUSH_CORAL if tier not in (4, 7) else (AMBER_LIGHT if tier == 4 else WHITE)
        bw = 2 if r < 14 else (3 if r < 20 else (4 if r < 27 else 5))
        bh = 1 if r < 15 else 2
        by = eye_y + max(2, eh // 2)
        c.fill_rect(cx - eye_sep - ew // 2 - bw + 1, by, bw, bh, blush)
        c.fill_rect(cx + eye_sep + ew // 2, by, bw, bh, blush)

    # Expressive mouths tucked right between the lower half of the eyes!
    my = eye_y + max(1, eh // 2 - 1)
    if tier == 2:
        # Moss Slime: adorable tiny :3 / w cat-slime smile!
        c.set(cx - 2, my, INK_DARK)
        c.set(cx - 1, my + 1, INK_DARK)
        c.set(cx, my, INK_DARK)
        c.set(cx + 1, my + 1, INK_DARK)
        c.set(cx + 2, my, INK_DARK)
    elif tier == 4:
        # Ruby Slime: energetic cheeky open grin!
        c.hline(cx - 2, my, 5, INK_DARK)
        c.hline(cx - 2, my + 1, 5, INK_DARK)
        c.hline(cx - 1, my + 2, 3, INK_DARK)
        c.hline(cx - 1, my + 1, 3, GOLD_HI)
    elif tier == 6:
        # Wisp Slime: sweet joyful open happy mouth!
        c.hline(cx - 3, my, 7, INK_DARK)
        c.hline(cx - 2, my + 1, 5, INK_DARK)
        c.hline(cx - 1, my + 2, 3, INK_DARK)
        c.hline(cx - 1, my + 1, 3, BLUSH_CORAL)
    elif tier == 8:
        # Runic Golem: gentle glowing cyan curved smile!
        c.set(cx - 3, my, PIP_LIGHT)
        c.hline(cx - 2, my + 1, 5, PIP_LIGHT)
        c.set(cx + 3, my, PIP_LIGHT)
    elif tier == 9:
        # Wyrm Slime: confident dragon grin + cute tiny 1px white fang!
        c.set(cx - 4, my, INK_DARK)
        c.hline(cx - 3, my + 1, 7, INK_DARK)
        c.set(cx + 4, my, INK_DARK)
        c.set(cx + 2, my + 2, WHITE)
        c.set(cx + 2, my + 3, INK_DARK)
    elif tier == 10:
        # King Slime: wide, beaming, joyful open royal RPG smile!
        c.hline(cx - 5, my, 11, INK_DARK)
        c.fill_rect(cx - 4, my + 1, 9, 3, INK_DARK)
        c.hline(cx - 3, my + 4, 7, INK_DARK)
        c.hline(cx - 3, my + 1, 7, EMBER_RED)
        c.hline(cx - 3, my + 2, 7, EMBER_RED)
        c.hline(cx - 2, my + 3, 5, BLUSH_CORAL)
    else:
        # Classic warm curved RPG slime smile
        mw = 3 if r < 14 else (5 if r < 21 else 7)
        half = mw // 2
        c.set(cx - half, my, INK_DARK)
        c.hline(cx - half + 1, my + 1, max(1, mw - 2), INK_DARK)
        c.set(cx + half, my, INK_DARK)


def draw_slime_sprite(
    c: Canvas,
    ox: int,
    oy: int,
    size: int,
    tier: int,
    r: int,
) -> None:
    """Renders a cohesive, lush 16-bit RPG slime sprite with uniform 1px auto-outline."""
    pal = {
        0: (PIP_LIGHT, PIP_MID, PIP_DARK, PIP_DEEP),
        1: (DEW_LIGHT, DEW_MID, DEW_DARK, DEW_DEEP),
        2: (MOSS_LIGHT, MOSS_MID, MOSS_DARK, MOSS_DEEP),
        3: (AMBER_LIGHT, AMBER_MID, AMBER_DARK, AMBER_DEEP),
        4: (RUBY_LIGHT, RUBY_MID, RUBY_DARK, RUBY_DEEP),
        5: (VOID_LIGHT, VOID_MID, VOID_DARK, VOID_DEEP),
        6: (WISP_LIGHT, WISP_MID, WISP_DARK, WISP_DEEP),
        7: (ELIXIR_LIGHT, ELIXIR_MID, ELIXIR_DARK, ELIXIR_DEEP),
        8: (GOLEM_LIGHT, GOLEM_MID, GOLEM_DARK, GOLEM_DEEP),
        9: (WYRM_LIGHT, WYRM_MID, WYRM_DARK, WYRM_DEEP),
        10: (KING_LIGHT, KING_MID, KING_DARK, KING_DEEP),
    }[tier]
    hi, mid, dark, deep = pal

    patch = Canvas(size, size, TRANSPARENT)
    cx = size // 2
    # King Slime sits 1px lower inside its 64x64 box so its golden crown fits with full outline!
    cy = size // 2 + (1 if tier == 10 else 0)

    # Interior radii (1px inside physics radius `r` so auto-outline lands right on radius `r`!)
    if tier == 10:
        rx = r - 1.15
        ry = r - 2.35
    else:
        rx = r - 0.95
        ry = r - 1.05

    # Gentle teardrop peak on classic droplet slimes (Mana Pip, Dew, Amber)
    teardrop = 0.22 if tier in (0, 1) else (0.10 if tier == 3 else 0.0)
    # Soft plump lower cheeks on jelly slimes
    plump = 0.05 if tier not in (7, 8) else 0.02

    # 1. Paint Organic Slime Body + 4-Stop Translucent Jelly Shading
    for py in range(1, size - 1):
        for px in range(1, size - 1):
            dx = px - cx
            dy = py - cy
            nx = dx / rx
            ny = dy / ry

            # Organic plump lower cheeks + optional subtle classic slime teardrop crown
            cheek = 1.0 + plump * math.exp(-((ny - 0.32) / 0.42) ** 2)
            tip = 1.0 - (teardrop * ((-ny - 0.20) ** 1.55) if (teardrop > 0.0 and ny < -0.20) else 0.0)
            adj_nx = nx / max(0.32, cheek * tip)
            # Subtle soft flat-bottom cushion at very base for settled jelly look
            adj_ny = ny * (1.03 if ny > 0.72 else 1.0)
            d = math.hypot(adj_nx, adj_ny)
            if d > 1.0:
                continue

            dot_l = -0.60 * nx - 0.80 * ny
            shadow_dir = 0.56 * nx + 0.83 * ny

            if tier == 8:
                # Runic Golem Slime: chiseled dungeon-stone bevel facets (not jelly!)
                if d > 0.82 and shadow_dir > 0.05:
                    col = deep
                elif shadow_dir > 0.40 or d > 0.90:
                    col = dark
                elif dot_l > 0.46 and d < 0.84:
                    col = hi
                else:
                    col = mid
                # Subtle faceted corner glint along upper-left bevel
                if 0.68 < d < 0.80 and dot_l > 0.62:
                    col = hi
            elif tier == 7:
                # Elixir Potion Slime: glassy flask interior with curved wavy liquid surface!
                wave_y = -0.56 + 0.05 * math.sin(nx * 4.5)
                if ny < wave_y - 0.08:
                    # Translucent upper glass dome air pocket
                    col = WHITE if (nx < -0.18 and d < 0.85) else hi
                elif ny < wave_y + 0.07:
                    # Bright curved liquid meniscus foam line
                    col = WHITE if abs(nx) < 0.72 else hi
                else:
                    belly = ((nx + 0.04) / 0.56) ** 2 + ((ny - 0.53) / 0.24) ** 2
                    if d > 0.80 and shadow_dir > 0.08:
                        col = deep
                    elif belly < 1.0 and d < 0.78:
                        col = hi
                    elif shadow_dir > 0.42 or d > 0.90:
                        col = dark
                    elif dot_l > 0.35 and d < 0.84:
                        col = hi
                    else:
                        col = mid
            elif tier == 9:
                # Wyrm Dragon Slime: lush emerald body + scalloped warm cream-gold dragon belly!
                belly_curve = (nx / 0.62) ** 2 + ((ny - 0.62) / 0.36) ** 2
                if belly_curve < 1.0 and ny > 0.32 and d < 0.88:
                    # Warm golden dragon belly scales with gentle horizontal ridges
                    band = int((py - cy) % 5)
                    if band == 0:
                        col = BRASS_MID
                    elif nx < 0.15:
                        col = AMBER_LIGHT
                    else:
                        col = GOLD_HI
                elif d > 0.80 and shadow_dir > 0.08:
                    col = deep
                elif shadow_dir > 0.40 or d > 0.90:
                    col = dark
                elif dot_l > 0.44 and d < 0.84:
                    col = hi
                else:
                    col = mid
            else:
                # Classic Luminous Translucent Jelly Slimes (Pip..Wisp, King Slime)!
                belly = ((nx + 0.04) / 0.54) ** 2 + ((ny - 0.51) / 0.23) ** 2
                if d > 0.80 and shadow_dir > 0.08:
                    col = deep
                elif belly < 1.0 and d < 0.78:
                    # Ruby gets warm centered golden ember glow inside its lower jelly belly!
                    if tier == 4 and (nx / 0.38) ** 2 + ((ny - 0.52) / 0.16) ** 2 < 1.0:
                        col = GOLD_HI
                    else:
                        col = hi
                elif shadow_dir > 0.42 or d > 0.90:
                    col = dark
                elif dot_l > 0.46 and d < 0.84:
                    col = hi
                elif d > 0.78 and dot_l > 0.58:
                    col = hi
                else:
                    col = mid

            patch.set(px, py, col)

    # 2. Tier-Specific Interior Details (kept crisp & away from the face!)
    if tier == 3:
        # Amber Honey Slime: two tiny cute translucent honey bubbles on upper right & lower left
        for bx, by in ((cx + 5, cy - 4), (cx - 6, cy + 4)):
            patch.fill_rect(bx, by, 2, 2, AMBER_LIGHT)
            patch.set(bx, by, WHITE)
            patch.set(bx + 1, by + 1, AMBER_DARK)
    elif tier == 5:
        # Amethyst Crystal Slime: two crisp 4-point arcane star glints (not dandruff!)
        for sx, sy in ((cx + 7, cy - 5), (cx - 8, cy + 4)):
            patch.set(sx, sy, WHITE)
            patch.set(sx - 1, sy, VOID_LIGHT)
            patch.set(sx + 1, sy, VOID_LIGHT)
            patch.set(sx, sy - 1, VOID_LIGHT)
            patch.set(sx, sy + 1, VOID_LIGHT)
    elif tier == 7:
        # Elixir Flask Slime: 3 cute rising round potion bubbles inside the liquid
        for bx, by, br in ((cx - 10, cy + 5, 2), (cx + 11, cy - 2, 2), (cx + 7, cy + 10, 1)):
            if br == 2:
                patch.fill_rect(bx, by, 3, 3, ELIXIR_LIGHT)
                patch.set(bx, by, WHITE)
                patch.set(bx + 2, by + 2, ELIXIR_DARK)
            else:
                patch.fill_rect(bx, by, 2, 2, WHITE)
    elif tier == 8:
        # Runic Golem Slime: glowing cyan diamond alchemy rune carved cleanly on forehead!
        ry_top = cy - 12
        rune_pat = [
            "...o...",
            "..oco..",
            ".ocwco.",
            "ocwlwco",
            ".ocwco.",
            "..oco..",
            "...o...",
        ]
        patch.draw_pattern(
            cx - 3,
            ry_top - 3,
            rune_pat,
            {"o": GOLEM_DEEP, "c": PIP_DARK, "l": PIP_MID, "w": PIP_LIGHT},
        )
        patch.set(cx, ry_top, WHITE)
        # Tiny natural stone chip accent on lower-right rim (clean & subtle)
        patch.set(cx + 14, cy + 10, GOLEM_DEEP)
        patch.set(cx + 15, cy + 11, GOLEM_DEEP)
        patch.set(cx + 16, cy + 11, GOLEM_DEEP)
    elif tier == 9:
        # Wyrm Dragon Slime: subtle crescent emerald scale shimmer along upper brow!
        for sx, sy in ((cx - 6, cy - 13), (cx, cy - 15), (cx + 6, cy - 13), (cx - 11, cy - 8), (cx + 11, cy - 8)):
            patch.hline(sx - 1, sy, 3, WYRM_DARK)
            patch.set(sx - 2, sy - 1, WYRM_DARK)
            patch.set(sx + 2, sy - 1, WYRM_DARK)
            patch.hline(sx - 1, sy - 1, 3, WYRM_LIGHT)
    elif tier == 10:
        # King Slime: tiny royal starlight glint on the right cheek/rim
        patch.set(cx + 17, cy - 8, WHITE)
        patch.set(cx + 16, cy - 8, KING_LIGHT)
        patch.set(cx + 18, cy - 8, KING_LIGHT)
        patch.set(cx + 17, cy - 9, KING_LIGHT)
        patch.set(cx + 17, cy - 7, KING_LIGHT)

    # 3. Glossy Curved Specular Highlight Arc (skip harsh white gloss on matte stone Golem)
    if tier != 8:
        draw_curved_specular(patch, cx, cy, rx, ry, r)
    else:
        # Soft stone sheen dot on Golem's upper-left bevel
        patch.fill_rect(cx - 12, cy - 12, 3, 2, WHITE)
        patch.set(cx - 13, cy - 10, GOLEM_LIGHT)

    # 4. Crisp Silhouette Accessories (auto-outlined uniformly in Step 5!)
    if tier == 2:
        # Moss Slime: curved adorable 2-leaf clover sprout nestled on top!
        top_y = cy - int(ry)
        patch.fill_rect(cx, top_y - 2, 1, 3, MOSS_DARK)
        # Left tilted leaf
        patch.fill_rect(cx - 4, top_y - 4, 3, 2, MOSS_LIGHT)
        patch.fill_rect(cx - 3, top_y - 3, 3, 2, MOSS_MID)
        patch.set(cx - 4, top_y - 4, MOSS_LIGHT)
        # Right tilted leaf
        patch.fill_rect(cx + 1, top_y - 3, 3, 2, MOSS_MID)
        patch.fill_rect(cx + 2, top_y - 4, 3, 2, MOSS_LIGHT)
    elif tier == 3:
        # Amber Slime: cute little rounded honey-drop curl on top!
        top_y = cy - int(ry)
        patch.fill_rect(cx - 2, top_y - 2, 5, 3, AMBER_MID)
        patch.fill_rect(cx - 1, top_y - 3, 3, 2, AMBER_LIGHT)
        patch.set(cx + 1, top_y - 4, AMBER_LIGHT)
    elif tier == 4:
        # Ruby Flame Slime: lively, gently swaying fiery jelly flame tuft!
        top_y = cy - int(ry)
        flame_pat = [
            ".....g...",
            "....lgl..",
            "...lggm..",
            ".m.lggmm.",
            "mlmgggmmm",
            ".mmmmmmm.",
        ]
        patch.draw_pattern(
            cx - 4,
            top_y - 5,
            flame_pat,
            {"g": GOLD_HI, "l": RUBY_LIGHT, "m": RUBY_MID},
        )
    elif tier == 5:
        # Amethyst Crystal Slime: firmly attached faceted crystal ears at upper 45° corners!
        left_ear = [
            ".l....",
            ".ll...",
            "llml..",
            "lmmmd.",
            "lmmddd",
            ".mmddd",
        ]
        patch.draw_pattern(
            cx - 12,
            cy - 13,
            left_ear,
            {"l": VOID_LIGHT, "m": VOID_MID, "d": VOID_DARK},
        )
        right_ear = [
            "....l.",
            "...ll.",
            "..lmll",
            ".dmmml",
            "dddmml",
            "dddmm.",
        ]
        patch.draw_pattern(
            cx + 7,
            cy - 13,
            right_ear,
            {"l": VOID_LIGHT, "m": VOID_MID, "d": VOID_DARK},
        )
    elif tier == 6:
        # Spectral Frost Wisp: single graceful curling spirit-flame crest!
        top_y = cy - int(ry)
        wisp_curl = [
            "......ll..",
            ".....lwml.",
            "....lwwm..",
            "...lwwm...",
            "..lwwmm...",
            ".lwwmmm...",
            ".lmmmmmd..",
            "..mmmmdd..",
        ]
        patch.draw_pattern(
            cx - 4,
            top_y - 7,
            wisp_curl,
            {"w": WHITE, "l": WISP_LIGHT, "m": WISP_MID, "d": WISP_DARK},
        )
    elif tier == 7:
        # Elixir Potion Slime: sculpted glass flask neck, rim lip & warm wooden cork!
        top_y = cy - int(ry)
        # Cork stopper
        patch.fill_rect(cx - 4, top_y - 9, 9, 5, BRASS_MID)
        patch.fill_rect(cx - 3, top_y - 9, 5, 2, GOLD_HI)
        patch.vline(cx + 4, top_y - 9, 5, BRASS_DARK)
        patch.hline(cx - 4, top_y - 5, 9, BRASS_DARK)
        # Flared glass bottle collar & neck
        patch.fill_rect(cx - 7, top_y - 4, 15, 3, ELIXIR_LIGHT)
        patch.hline(cx - 6, top_y - 4, 10, WHITE)
        patch.hline(cx - 7, top_y - 2, 15, ELIXIR_MID)
        patch.fill_rect(cx - 5, top_y - 1, 11, 3, ELIXIR_LIGHT)
        patch.fill_rect(cx - 4, top_y - 1, 3, 2, WHITE)
    elif tier == 8:
        # Runic Golem Slime: twin glowing arcane cyan crystal clusters growing directly from shoulders!
        cryst_l = [
            "..w....",
            ".wcl...",
            ".wcld..",
            "wclld..",
            "cllddd.",
            ".ldddd.",
            "..dddd.",
        ]
        patch.draw_pattern(
            cx - 19,
            cy - 20,
            cryst_l,
            {"w": WHITE, "c": PIP_LIGHT, "l": PIP_MID, "d": PIP_DARK},
        )
        cryst_r = [
            "....w..",
            "...lcw.",
            "..dlcw.",
            "..dllcw",
            ".dddllc",
            ".ddddl.",
            ".dddd..",
        ]
        patch.draw_pattern(
            cx + 13,
            cy - 20,
            cryst_r,
            {"w": WHITE, "c": PIP_LIGHT, "l": PIP_MID, "d": PIP_DARK},
        )
    elif tier == 9:
        # Wyrm Dragon Slime: sturdy curved golden dragon horns anchored at upper 45° corners!
        horn_l = [
            "..w.....",
            ".wgl....",
            ".gglb...",
            "..gglb..",
            "...gglb.",
            "...gglbb",
            "....glbb",
            "....bbbb",
        ]
        patch.draw_pattern(
            cx - 22,
            cy - 24,
            horn_l,
            {"w": WHITE, "g": AMBER_LIGHT, "l": GOLD_HI, "b": BRASS_MID},
        )
        horn_r = [
            ".....w..",
            "....lgw.",
            "...blgg.",
            "..blgg..",
            ".blgg...",
            "bblgg...",
            "bblg....",
            "bbbb....",
        ]
        patch.draw_pattern(
            cx + 15,
            cy - 24,
            horn_r,
            {"w": WHITE, "g": AMBER_LIGHT, "l": GOLD_HI, "b": BRASS_MID},
        )
    elif tier == 10:
        # King Slime: magnificent 5-spire jeweled golden royal crown nestled on his brow!
        # Fits strictly within y = 1..12 so the 1px INK_DARK outline lands at y = 0..13!
        crown_pat = [
            ".........w.........",
            "..w.....wgw.....w..",
            ".wgw...wgggb...wgw.",
            ".gggb..ggggb..bggg.",
            ".ggggbrgggggrbgggg.",
            ".ggggggggggggggggb.",
            ".ggrggwggmggwgggrb.",
            ".ggggggggggggggggb.",
            ".bbbbbbbbbbbbbbbbb.",
        ]
        patch.draw_pattern(
            cx - 9,
            1,
            crown_pat,
            {
                "w": WHITE,
                "g": GOLD_HI,
                "b": BRASS_MID,
                "r": EMBER_RED,
                "m": SLIME_MINT,
            },
        )

    # 5. Crisp 1px Uniform INK_DARK Pixel-Art Auto-Outline around body + accessories!
    apply_pixel_outline(patch, INK_DARK)

    # Clean internal separation lines where accessories sit in front of the slime dome
    if tier == 7:
        top_y = cy - int(ry)
        patch.hline(cx - 4, top_y - 5, 9, INK_DARK)
        patch.hline(cx - 5, top_y + 1, 11, INK_DARK)
    elif tier == 10:
        patch.hline(cx - 8, 10, 17, INK_DARK)

    # 6. Expressive Proportional RPG Slime Face!
    face_y = cy + (
        0
        if r <= 7
        else (
            1
            if r <= 15
            else (3 if tier == 7 else (4 if tier == 8 else (2 if tier == 9 else 3)))
        )
    )
    draw_slime_face(patch, cx, face_y, r, tier, hi)

    # Blit finished sprite frame into the sprite sheet
    for py in range(size):
        for px in range(size):
            col = patch.get(px, py)
            if col[3] > 0:
                c.set(ox + px, oy + py, col)


def build_slime_sheets() -> Tuple[Canvas, Canvas, Canvas]:
    s16 = Canvas(32, 16, TRANSPARENT)
    draw_slime_sprite(s16, 0, 0, 16, 0, 5)
    draw_slime_sprite(s16, 16, 0, 16, 1, 7)

    s32 = Canvas(128, 32, TRANSPARENT)
    for idx, (tier, r) in enumerate([(2, 9), (3, 11), (4, 13), (5, 15)]):
        draw_slime_sprite(s32, idx * 32, 0, 32, tier, r)

    s64 = Canvas(320, 64, TRANSPARENT)
    for idx, (tier, r) in enumerate([(6, 18), (7, 21), (8, 24), (9, 27), (10, 30)]):
        draw_slime_sprite(s64, idx * 64, 0, 64, tier, r)

    return s16, s32, s64


def build_wizard_hat_sheet() -> Canvas:
    """Floating Enchanted Wizard Hat dropper (64x16 = 2 frames of 32x16)."""
    c = Canvas(64, 16, TRANSPARENT)
    cmap = {
        "o": INK_DARK,
        "d": VOID_DARK,
        "m": VOID_MID,
        "l": VOID_LIGHT,
        "b": BRASS_MID,
        "g": GOLD_HI,
        "w": WHITE,
        "e": EMBER_RED,
    }
    idle = [
        "................................",
        "...............ooo..............",
        "..............olmoo.............",
        ".............olmmmmo............",
        "............olmmmmmdo...........",
        "...........olmmmmmmmdo..........",
        "..........olbbbgggbbbdo.........",
        ".........oolbbbgggbbbdoo........",
        ".....ooooommmmmmmmmmmmmdoooo....",
        "...oolmmmmmmmmmmmmmmmmmmmmmdoo..",
        "..olmmmmmmmmmmmmmmmmmmmmmmmmmdo.",
        "...ooooooooooooooooooooooooooo..",
        "................................",
        "................................",
        "................................",
        "................................",
    ]
    drop = [
        "................................",
        "...............ooo..............",
        "..............olmoo.............",
        ".............olmmmmo............",
        "............olmmmmmdo...........",
        "...........olmmmmmmmdo..........",
        "..........olbbbgggbbbdo.........",
        ".........oolbbbgggbbbdoo........",
        ".....ooooommmmmmmmmmmmmdoooo....",
        "...oolmmmmmmmmmmmmmmmmmmmmmdoo..",
        "..olmmmmmmmmmmmmmmmmmmmmmmmmmdo.",
        "...ooooooooooooooooooooooooooo..",
        "...........ooggoooggoo..........",
        "...........ooooeeeoooo..........",
        "............ooooooooo...........",
        "................................",
    ]
    c.draw_pattern(0, 0, idle, cmap)
    c.draw_pattern(32, 0, drop, cmap)
    return c


def build_fx_sheet() -> Canvas:
    """8x8 arcane FX particles & aim-line dots (64x8 = 8 frames)."""
    c = Canvas(64, 8, TRANSPARENT)
    cmap = {
        "w": WHITE,
        "g": GOLD_HI,
        "c": PIP_MID,
        "m": SLIME_MINT,
        "r": EMBER_RED,
        "l": LAVENDER_MUTE,
        "o": INK_DARK,
    }
    frames = [
        ["........", "........", "...w....", "..wgw...", "...w....", "........", "........", "........"],
        ["........", "...g....", "...w....", ".gwcwg..", "...w....", "...g....", "........", "........"],
        ["...g....", "...w....", "..gwg...", "gwcwcwg.", "..gwg...", "...w....", "...g....", "........"],
        ["........", "..c.c...", "........", ".c...c..", "........", "..c.c...", "........", "........"],
        # Arcane gem / bubble / star confetti
        ["........", "...m....", "..mwm...", ".mmmmm..", "..mmm...", "...m....", "........", "........"],
        ["........", "...c....", "..cwc...", ".ccccc..", "..ccc...", "...c....", "........", "........"],
        ["...g....", "...g....", ".ggwgg..", "..ggg...", "..g.g...", ".g...g..", "........", "........"],
        # Glowing vertical lavender aim dots (centered at col 4 -> aligns with drop_screen_x!)
        ["....l...", "....w...", "........", "........", "....l...", "....w...", "........", "........"],
    ]
    for idx, pat in enumerate(frames):
        c.draw_pattern(idx * 8, 0, pat, cmap)
    return c


def build_badges_sheet() -> Canvas:
    c = Canvas(192, 16, TRANSPARENT)
    badges = [
        ("BREW!", SLIME_MINT, INK_DARK),
        ("CHAIN", EMBER_RED, WHITE),
        ("MAGIC", VOID_MID, WHITE),
        ("MYTH!", PIP_MID, INK_DARK),
        ("KING!", GOLD_HI, INK_DARK),
        ("BEST!", GOLD_HI, INK_DARK),
    ]
    for idx, (label, bg_col, fg_col) in enumerate(badges):
        ox = idx * 32
        c.fill_rect(ox + 2, 1, 28, 14, INK_DARK)
        c.fill_rect(ox + 1, 2, 30, 12, INK_DARK)
        c.fill_rect(ox + 2, 2, 28, 12, bg_col)
        c.hline(ox + 3, 3, 26, WHITE)
        start_x = ox + (32 - len(label) * 5) // 2
        for ci, ch in enumerate(label):
            rows = FONT_5X6.get(ch, FONT_5X6[" "])
            for dy, row in enumerate(rows):
                for dx, bit in enumerate(row):
                    if bit == "#":
                        c.set(start_x + ci * 5 + dx, 5 + dy, fg_col)
    return c


# =============================================================================
# 4. Phase-Clean 16-Bit RPG Apothecary Soundtrack (4 BGM + 9 Alchemy SFX)
# =============================================================================

def note_freq(midi: int) -> float:
    return 440.0 * (2.0 ** ((midi - 69) / 12.0))


def osc_triangle(phase: float) -> float:
    p = phase % 1.0
    return 4.0 * p - 1.0 if p < 0.5 else 3.0 - 4.0 * p


def osc_pulse(phase: float, duty: float = 0.25) -> float:
    return 1.0 if (phase % 1.0) < duty else -1.0


def osc_sine(phase: float) -> float:
    return math.sin(2.0 * math.pi * phase)


def write_wav(path: str, samples: Sequence[float], peak: float = 0.85) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    max_abs = max((abs(s) for s in samples), default=1.0)
    scale = (peak * 32767.0) / max_abs if max_abs > 1e-6 else 1.0
    pcm = bytearray()
    for s in samples:
        v = max(-32767, min(32767, int(round(s * scale))))
        pcm.extend(struct.pack("<h", v))
    with wave.open(path, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(SAMPLE_RATE)
        wf.writeframes(bytes(pcm))


def synth_sweep(
    dur_s: float,
    f_start: float,
    f_end: float,
    decay_rate: float,
    wave_fn=osc_sine,
) -> List[float]:
    n = int(round(dur_s * SAMPLE_RATE))
    out: List[float] = []
    phase = 0.0
    attack_n = max(1, int(0.004 * SAMPLE_RATE))
    tail_n = max(1, int(0.008 * SAMPLE_RATE))
    for i in range(n):
        r = i / max(1, n - 1)
        t = i / SAMPLE_RATE
        freq = f_start + (f_end - f_start) * r
        phase += freq / SAMPLE_RATE
        env = math.exp(-t * decay_rate)
        if i < attack_n:
            env *= i / attack_n
        if i > n - tail_n:
            env *= (n - i) / tail_n
        out.append(env * wave_fn(phase))
    return out


def synth_arpeggio(
    notes: Sequence[int],
    step_s: float,
    tail_s: float,
    wave_fn=osc_sine,
    harmonic: float = 0.25,
) -> List[float]:
    total_s = step_s * max(0, len(notes) - 1) + tail_s
    total_n = int(round(total_s * SAMPLE_RATE))
    buf = [0.0] * total_n
    note_n = int(round(tail_s * SAMPLE_RATE))
    attack_n = max(1, int(0.005 * SAMPLE_RATE))

    for idx, midi in enumerate(notes):
        start = int(round(idx * step_s * SAMPLE_RATE))
        freq = note_freq(midi)
        phase1 = 0.0
        phase2 = 0.0
        for i in range(note_n):
            pos = start + i
            if pos >= total_n:
                break
            t = i / SAMPLE_RATE
            phase1 += freq / SAMPLE_RATE
            phase2 += (freq * 2.0) / SAMPLE_RATE
            env = math.exp(-t * 9.5)
            if i < attack_n:
                env *= i / attack_n
            if i > note_n - 80:
                env *= (note_n - i) / 80.0
            buf[pos] += env * (wave_fn(phase1) + harmonic * osc_sine(phase2))
    return buf


def render_bgm_track(
    bpm: float,
    melody: Sequence[Tuple[int, float]],
    bass: Sequence[Tuple[int, float]],
    chords: Sequence[Tuple[Sequence[int], float]],
    lead_duty: float = 0.25,
) -> List[float]:
    sec_per_beat = 60.0 / bpm
    total_beats = sum(d for _, d in melody)
    total_samples = int(round(total_beats * sec_per_beat * SAMPLE_RATE))
    buf = [0.0] * total_samples

    def add_voice(
        notes: Sequence[Tuple[int, float]],
        gain: float,
        wave_fn,
        attack: float = 0.010,
        decay: float = 0.28,
    ) -> None:
        t_beat = 0.0
        for midi, dur in notes:
            start = int(round(t_beat * sec_per_beat * SAMPLE_RATE))
            length = int(round(dur * sec_per_beat * SAMPLE_RATE))
            if midi > 0 and length > 0:
                freq = note_freq(midi)
                phase = 0.0
                for i in range(length):
                    idx = start + i
                    if idx >= total_samples:
                        break
                    t = i / SAMPLE_RATE
                    rel = i / length
                    phase += freq / SAMPLE_RATE
                    env = min(1.0, t / max(attack, 1e-4)) * math.exp(-t / max(decay, 0.05))
                    if rel > 0.85:
                        env *= (1.0 - rel) / 0.15
                    buf[idx] += gain * env * wave_fn(phase)
            t_beat += dur

    add_voice(melody, 0.38, lambda p: 0.45 * osc_pulse(p, lead_duty) + 0.55 * osc_sine(p), 0.010, 0.30)
    add_voice(bass, 0.36, lambda p: osc_triangle(p), 0.008, 0.42)

    t_beat = 0.0
    for chord_notes, dur in chords:
        start = int(round(t_beat * sec_per_beat * SAMPLE_RATE))
        length = int(round(dur * sec_per_beat * SAMPLE_RATE))
        if length > 0:
            phases = [0.0] * len(chord_notes)
            freqs = [note_freq(m) for m in chord_notes]
            for i in range(length):
                idx = start + i
                if idx >= total_samples:
                    break
                t = i / SAMPLE_RATE
                rel = i / length
                env = min(1.0, t / 0.03) * (1.0 - 0.35 * rel)
                if rel > 0.88:
                    env *= (1.0 - rel) / 0.12
                val = 0.0
                for ci, f in enumerate(freqs):
                    phases[ci] += f / SAMPLE_RATE
                    val += osc_sine(phases[ci])
                buf[idx] += 0.11 * env * val
        t_beat += dur

    fade = min(96, total_samples // 10)
    for i in range(fade):
        w = i / fade
        buf[i] *= w
        buf[total_samples - 1 - i] *= w
    return buf


def build_all_audio() -> None:
    # Track 0: POTION (D-minor / F-major bouncy 16-bit RPG Item Shop theme!)
    mel0 = [
        (74, 0.5), (77, 0.5), (81, 0.5), (86, 0.5), (84, 1.0), (81, 1.0),
        (79, 0.5), (77, 0.5), (76, 0.5), (77, 0.5), (79, 1.5), (0, 0.5),
        (81, 0.5), (84, 0.5), (86, 0.5), (84, 0.5), (81, 1.0), (77, 1.0),
        (76, 0.5), (79, 0.5), (77, 0.5), (76, 0.5), (74, 1.5), (0, 0.5),
    ]
    bass0 = [
        (50, 1.0), (57, 1.0), (53, 1.0), (60, 1.0),
        (55, 1.0), (52, 1.0), (57, 2.0),
        (53, 1.0), (57, 1.0), (58, 1.0), (53, 1.0),
        (55, 1.0), (57, 1.0), (50, 2.0),
    ]
    chords0 = [
        ([62, 65, 69], 2.0), ([65, 69, 72], 2.0),
        ([67, 70, 74], 2.0), ([64, 69, 73], 2.0),
        ([65, 69, 72], 2.0), ([62, 65, 70], 2.0),
        ([64, 67, 69], 2.0), ([62, 65, 69], 2.0),
    ]
    write_wav(os.path.join(ASSETS_DIR, "bgm_orchard.wav"), render_bgm_track(116, mel0, bass0, chords0, 0.125))

    # Track 1: TAVERN (G-major jaunty 3/4 medieval fantasy waltz!)
    mel1 = [
        (79, 1.5), (83, 0.5), (86, 1.0), (83, 1.0), (81, 1.0), (79, 1.0),
        (76, 1.5), (79, 0.5), (81, 1.0), (74, 2.0), (0, 1.0),
        (83, 1.5), (86, 0.5), (88, 1.0), (86, 1.0), (83, 1.0), (81, 1.0),
        (79, 1.0), (81, 1.0), (78, 1.0), (79, 2.0), (0, 1.0),
    ]
    bass1 = [
        (43, 3.0), (47, 3.0), (48, 3.0), (50, 3.0),
        (43, 3.0), (48, 3.0), (50, 3.0), (43, 3.0),
    ]
    chords1 = [
        ([59, 62, 67], 3.0), ([59, 62, 67], 3.0),
        ([60, 64, 67], 3.0), ([62, 66, 69], 3.0),
        ([59, 62, 67], 3.0), ([60, 64, 67], 3.0),
        ([62, 66, 69], 3.0), ([59, 62, 67], 3.0),
    ]
    write_wav(os.path.join(ASSETS_DIR, "bgm_peach.wav"), render_bgm_track(132, mel1, bass1, chords1, 0.25))

    # Track 2: ARCANE (A-minor mysterious sparkling alchemy lab groove!)
    mel2 = [
        (81, 0.5), (84, 0.5), (88, 1.0), (86, 0.5), (84, 0.5), (83, 1.0),
        (79, 0.5), (83, 0.5), (86, 1.0), (84, 1.5), (0, 0.5),
        (77, 0.5), (81, 0.5), (84, 0.5), (88, 0.5), (86, 1.0), (83, 1.0),
        (81, 0.5), (79, 0.5), (76, 0.5), (79, 0.5), (81, 1.5), (0, 0.5),
    ]
    bass2 = [
        (45, 1.0), (52, 1.0), (48, 1.0), (55, 1.0),
        (43, 1.0), (50, 1.0), (48, 2.0),
        (41, 1.0), (48, 1.0), (43, 1.0), (50, 1.0),
        (40, 1.0), (47, 1.0), (45, 2.0),
    ]
    chords2 = [
        ([60, 64, 69], 4.0),
        ([59, 62, 67], 2.0), ([60, 64, 67], 2.0),
        ([60, 65, 69], 2.0), ([59, 62, 67], 2.0),
        ([59, 64, 68], 2.0), ([60, 64, 69], 2.0),
    ]
    write_wav(os.path.join(ASSETS_DIR, "bgm_melon.wav"), render_bgm_track(114, mel2, bass2, chords2, 0.50))

    # Track 3: DUNGEON (E-minor chill torchlit sanctuary chords)
    mel3 = [
        (76, 1.0), (79, 1.0), (83, 1.5), (79, 0.5),
        (78, 1.0), (76, 1.0), (71, 2.0),
        (76, 0.5), (78, 0.5), (79, 1.0), (84, 1.5), (83, 0.5),
        (79, 1.0), (78, 1.0), (76, 2.0),
    ]
    bass3 = [
        (52, 2.0), (47, 2.0), (48, 2.0), (47, 2.0),
        (45, 2.0), (48, 2.0), (47, 2.0), (52, 2.0),
    ]
    chords3 = [
        ([64, 67, 71, 74], 4.0),
        ([60, 64, 67, 71], 4.0),
        ([57, 60, 64, 67], 4.0),
        ([59, 63, 66, 71], 2.0), ([64, 67, 71], 2.0),
    ]
    write_wav(os.path.join(ASSETS_DIR, "bgm_twilight.wav"), render_bgm_track(90, mel3, bass3, chords3, 0.50))

    # Phase-clean, click-free tactile Alchemy SFX!
    write_wav(os.path.join(ASSETS_DIR, "sfx_move.wav"), synth_sweep(0.036, 700.0, 650.0, 65.0, osc_triangle))
    write_wav(os.path.join(ASSETS_DIR, "sfx_switch.wav"), synth_arpeggio([74, 81], 0.024, 0.055, osc_triangle, 0.15))
    write_wav(os.path.join(ASSETS_DIR, "sfx_drop.wav"), synth_sweep(0.075, 500.0, 260.0, 30.0, osc_sine))
    write_wav(os.path.join(ASSETS_DIR, "sfx_bounce.wav"), synth_sweep(0.052, 185.0, 110.0, 48.0, osc_sine))
    write_wav(os.path.join(ASSETS_DIR, "sfx_merge_low.wav"), synth_arpeggio([74, 81], 0.042, 0.105, osc_sine, 0.22))
    write_wav(os.path.join(ASSETS_DIR, "sfx_merge_mid.wav"), synth_arpeggio([74, 78, 81], 0.048, 0.135, osc_sine, 0.25))
    write_wav(os.path.join(ASSETS_DIR, "sfx_merge_high.wav"), synth_arpeggio([74, 78, 81, 86], 0.052, 0.175, osc_triangle, 0.25))
    write_wav(os.path.join(ASSETS_DIR, "sfx_suika.wav"), synth_arpeggio([74, 78, 81, 85, 86], 0.068, 0.28, osc_triangle, 0.30))
    write_wav(os.path.join(ASSETS_DIR, "sfx_gameover.wav"), synth_arpeggio([76, 74, 72, 69], 0.100, 0.22, osc_triangle, 0.10))


def main() -> int:
    os.makedirs(ASSETS_DIR, exist_ok=True)

    bg_tiles = build_bg_tiles()
    max_bg = verify_4bpp_tiles(bg_tiles, "bg_tiles.png", bg_key=DUNGEON_BG)
    bg_tiles.write_png(os.path.join(ASSETS_DIR, "bg_tiles.png"))

    title_bg = build_title_bg()
    max_title = verify_4bpp_tiles(title_bg, "title_bg.png", bg_key=DUNGEON_BG)
    title_bg.write_png(os.path.join(ASSETS_DIR, "title_bg.png"))

    s16, s32, s64 = build_slime_sheets()
    m16 = verify_sprite_frames(s16, 16, 16, "spr_fruits_16.png")
    m32 = verify_sprite_frames(s32, 32, 32, "spr_fruits_32.png")
    m64 = verify_sprite_frames(s64, 64, 64, "spr_fruits_64.png")
    s16.write_png(os.path.join(ASSETS_DIR, "spr_fruits_16.png"))
    s32.write_png(os.path.join(ASSETS_DIR, "spr_fruits_32.png"))
    s64.write_png(os.path.join(ASSETS_DIR, "spr_fruits_64.png"))

    hat = build_wizard_hat_sheet()
    mh = verify_sprite_frames(hat, 32, 16, "spr_cloud.png")
    hat.write_png(os.path.join(ASSETS_DIR, "spr_cloud.png"))

    fx = build_fx_sheet()
    mfx = verify_sprite_frames(fx, 8, 8, "spr_fx.png")
    fx.write_png(os.path.join(ASSETS_DIR, "spr_fx.png"))

    badges = build_badges_sheet()
    mb = verify_sprite_frames(badges, 32, 16, "spr_badges.png")
    badges.write_png(os.path.join(ASSETS_DIR, "spr_badges.png"))

    build_all_audio()

    print(
        f"Generated all SLIME LAB GBA assets in {ASSETS_DIR}\n"
        f"  4bpp max opaque colors: bg_tiles={max_bg}, title_bg={max_title}, "
        f"slimes16={m16}, slimes32={m32}, slimes64={m64}, hat={mh}, fx={mfx}, badges={mb}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
