#!/usr/bin/env python3
"""
Asset generator for SLIME LAB (16-Bit RPG Apothecary & Alchemy Cauldron theme).
Zero external dependencies — runs with stock /usr/bin/python3 (stdlib only).

Generates:
  - slime_gba/assets/bg_tiles.png       (256x160, 32x20 tiles, 4bpp GBA palette safe)
  - slime_gba/assets/title_bg.png       (240x160, 30x20 tiles, 4bpp GBA palette safe)
  - slime_gba/assets/spr_fruits_16.png  (32x16,   2 frames of 16x16: Mana Pip, Dew Slime)
  - slime_gba/assets/spr_fruits_32.png  (128x32,  4 frames of 32x32: Moss..Amethyst)
  - slime_gba/assets/spr_fruits_64.png  (320x64,  5 frames of 64x64: Wisp..King Slime)
  - slime_gba/assets/spr_cloud.png      (64x16,   2 frames of 32x16: Enchanted Wizard Hat)
  - slime_gba/assets/spr_fx.png         (64x8,    8 frames of 8x8: Arcane sparkles, runes, aim dot)
  - slime_gba/assets/spr_badges.png     (192x16,  6 frames of 32x16: RPG popup badges)
  - slime_gba/assets/bgm_*.wav          (4 16-bit RPG apothecary tracks, 18157 Hz mono PCM)
  - slime_gba/assets/sfx_*.wav          (9 phase-clean alchemy SFX, 18157 Hz mono PCM)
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
ASSETS_DIR = os.path.join(REPO_ROOT, "slime_gba", "assets")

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
# Custom Crisp 5x7 (+1px descender) Pixel Bitmap Font (ASCII 32..=126)
# =============================================================================

FONT_5X6: Dict[str, List[str]] = {
    " ": [".....", ".....", ".....", ".....", ".....", ".....", "....."],
    "!": ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."],
    '"': [".#.#.", ".#.#.", ".....", ".....", ".....", ".....", "....."],
    "#": [".#.#.", "#####", ".#.#.", ".#.#.", "#####", ".#.#.", "....."],
    "$": ["..#..", ".####", "#.#..", ".###.", "..#.#", "####.", "..#.."],
    "%": ["##..#", "##.#.", "..#..", ".#...", "#.##.", "#..##", "....."],
    "&": [".##..", "#..#.", ".##..", "#.#.#", "#..#.", ".##.#", "....."],
    "'": ["..#..", "..#..", ".....", ".....", ".....", ".....", "....."],
    "(": ["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."],
    ")": [".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."],
    "*": [".....", "#.#.#", ".###.", "#####", ".###.", "#.#.#", "....."],
    "+": [".....", "..#..", "..#..", "#####", "..#..", "..#..", "....."],
    ",": [".....", ".....", ".....", ".....", "..#..", "..#..", ".#..."],
    "-": [".....", ".....", ".....", "#####", ".....", ".....", "....."],
    ".": [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."],
    "/": ["....#", "...#.", "...#.", "..#..", ".#...", ".#...", "#...."],
    "0": [".###.", "#..##", "#.#.#", "#.#.#", "##..#", "#...#", ".###."],
    "1": ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."],
    "2": [".###.", "#...#", "....#", "..##.", ".#...", "#....", "#####"],
    "3": [".###.", "#...#", "....#", "..##.", "....#", "#...#", ".###."],
    "4": ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
    "5": ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
    "6": [".###.", "#....", "####.", "#...#", "#...#", "#...#", ".###."],
    "7": ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."],
    "8": [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
    "9": [".###.", "#...#", "#...#", ".####", "....#", "#...#", ".###."],
    ":": [".....", "..#..", "..#..", ".....", "..#..", "..#..", "....."],
    ";": [".....", "..#..", "..#..", ".....", "..#..", "..#..", ".#..."],
    "<": ["...#.", "..#..", ".#...", "#....", ".#...", "..#..", "...#."],
    "=": [".....", ".....", "#####", ".....", "#####", ".....", "....."],
    ">": [".#...", "..#..", "...#.", "....#", "...#.", "..#..", ".#..."],
    "?": [".###.", "#...#", "...#.", "..#..", "..#..", ".....", "..#.."],
    "@": [".###.", "#...#", "#.###", "#.#.#", "#.###", "#....", ".###."],
    "A": [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "B": ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
    "C": [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
    "D": ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
    "E": ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    "F": ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
    "G": [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".###."],
    "H": ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "I": [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
    "J": ["..###", "...#.", "...#.", "...#.", "#..#.", "#..#.", ".##.."],
    "K": ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
    "L": ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
    "M": ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
    "N": ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
    "O": [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "P": ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
    "Q": [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
    "R": ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
    "S": [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
    "T": ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "U": ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "V": ["#...#", "#...#", "#...#", "#...#", ".#.#.", ".#.#.", "..#.."],
    "W": ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"],
    "X": ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
    "Y": ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
    "Z": ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
    "[": [".###.", ".#...", ".#...", ".#...", ".#...", ".#...", ".###."],
    "\\": ["#....", ".#...", ".#...", "..#..", "...#.", "...#.", "....#"],
    "]": [".###.", "...#.", "...#.", "...#.", "...#.", "...#.", ".###."],
    "^": ["..#..", ".#.#.", "#...#", ".....", ".....", ".....", "....."],
    "_": [".....", ".....", ".....", ".....", ".....", ".....", "#####"],
    "`": [".#...", "..#..", ".....", ".....", ".....", ".....", "....."],
    "a": [".....", ".....", ".###.", "....#", ".####", "#...#", ".####"],
    "b": ["#....", "#....", "####.", "#...#", "#...#", "#...#", "####."],
    "c": [".....", ".....", ".###.", "#...#", "#....", "#...#", ".###."],
    "d": ["....#", "....#", ".####", "#...#", "#...#", "#...#", ".####"],
    "e": [".....", ".....", ".###.", "#...#", "#####", "#....", ".###."],
    "f": ["..##.", ".#...", ".#...", "####.", ".#...", ".#...", ".#..."],
    "g": [".....", ".....", ".####", "#...#", "#...#", ".####", "....#", ".###."],
    "h": ["#....", "#....", "####.", "#...#", "#...#", "#...#", "#...#"],
    "i": ["..#..", ".....", ".##..", "..#..", "..#..", "..#..", ".###."],
    "j": ["...#.", ".....", "..##.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
    "k": ["#....", "#....", "#..#.", "#.#..", "##...", "#.#..", "#..#."],
    "l": [".##..", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
    "m": [".....", ".....", "##.##", "#.#.#", "#.#.#", "#.#.#", "#...#"],
    "n": [".....", ".....", "####.", "#...#", "#...#", "#...#", "#...#"],
    "o": [".....", ".....", ".###.", "#...#", "#...#", "#...#", ".###."],
    "p": [".....", ".....", "####.", "#...#", "#...#", "####.", "#....", "#...."],
    "q": [".....", ".....", ".####", "#...#", "#...#", ".####", "....#", "....#"],
    "r": [".....", ".....", ".#.##", ".##..", ".#...", ".#...", ".#..."],
    "s": [".....", ".....", ".####", "#....", ".###.", "....#", "####."],
    "t": [".#...", ".#...", "####.", ".#...", ".#...", ".#...", "..##."],
    "u": [".....", ".....", "#...#", "#...#", "#...#", "#...#", ".####"],
    "v": [".....", ".....", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
    "w": [".....", ".....", "#...#", "#...#", "#.#.#", "#.#.#", ".#.#."],
    "x": [".....", ".....", "#...#", ".#.#.", "..#..", ".#.#.", "#...#"],
    "y": [".....", ".....", "#...#", "#...#", "#...#", ".####", "....#", ".###."],
    "z": [".....", ".....", "#####", "...#.", "..#..", ".#...", "#####"],
    "{": ["..##.", ".#...", ".#...", "##...", ".#...", ".#...", "..##."],
    "|": ["..#..", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "}": [".##..", "...#.", "...#.", "...##", "...#.", "...#.", ".##.."],
    "~": [".....", ".....", ".##.#", "#..#.", ".....", ".....", "....."],
}


def draw_tile_glyph(
    c: Canvas,
    tile_idx: int,
    ch: str,
    fg: RGBA,
    bg: RGBA,
    shadow: Optional[RGBA] = None,
    border_bottom: Optional[RGBA] = None,
) -> None:
    tx = (tile_idx % 32) * 8
    ty = (tile_idx // 32) * 8
    c.fill_rect(tx, ty, 8, 8, bg)
    if border_bottom is not None:
        c.hline(tx, ty + 7, 8, border_bottom)
    rows = FONT_5X6.get(ch, FONT_5X6[" "])
    if shadow is not None:
        for dy, row in enumerate(rows):
            if 1 + dy >= 8:
                continue
            for dx, bit in enumerate(row):
                if bit == "#":
                    c.set(tx + 2 + dx, ty + 1 + dy, shadow)
    for dy, row in enumerate(rows):
        if dy >= 8:
            continue
        for dx, bit in enumerate(row):
            if bit == "#":
                c.set(tx + 1 + dx, ty + dy, fg)


def tile_xy(idx: int) -> Tuple[int, int]:
    return (idx % 32) * 8, (idx // 32) * 8


# =============================================================================
# 1. Background Tileset (`bg_tiles.png`, 256x160 = 32x20 = 640 tiles)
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
    c = Canvas(256, 160, DUNGEON_BG)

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

    # 23..25: Active Ruby-Crimson Menu Pill (7px tall rows 0..6, STONE_MID gap on row 7)
    ox, oy = tile_xy(23)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.draw_pattern(
        ox, oy,
        ["..pppppp", ".pgggggg", ".ppppppp", ".ppppppp", ".ppppppp", ".ppppppp", "..pppppp", "........"],
        {"p": EMBER_RED, "g": GOLD_HI},
    )

    ox, oy = tile_xy(24)
    c.fill_rect(ox, oy, 8, 8, STONE_MID)
    c.draw_pattern(
        ox, oy,
        ["pppppp..", "ggggggp.", "ppppppp.", "ppppppp.", "ppppppp.", "ppppppp.", "pppppp..", "........"],
        {"p": EMBER_RED, "g": GOLD_HI},
    )

    ox, oy = tile_xy(25)
    c.fill_rect(ox, oy, 8, 8, EMBER_RED)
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

    # Crisp High-Contrast RPG Fonts (ASCII 32..=95 in rows 4..=13, ASCII 96..=126 in rows 14..=18)
    # Upper (32..=95):
    #   128..191: Ivory with dark shadow on DUNGEON_BG
    #   192..255: Crisp Ivory on STONE_MID card
    #   256..319: Bright White with ink shadow on EMBER_RED pill
    #   320..383: Bright Gold/Ivory with ink shadow on BRASS_DARK ribbon
    #   384..447: Soft Arcane Lavender on STONE_MID card
    for i in range(64):
        ch = chr(32 + i)
        draw_tile_glyph(c, 128 + i, ch, IVORY_TXT, DUNGEON_BG, shadow=INK_DARK)
        draw_tile_glyph(c, 192 + i, ch, IVORY_TXT, STONE_MID, shadow=INK_DARK)
        draw_tile_glyph(c, 256 + i, ch, WHITE, EMBER_RED, shadow=INK_DARK, border_bottom=STONE_MID)
        draw_tile_glyph(c, 320 + i, ch, GOLD_HI, BRASS_DARK, shadow=INK_DARK)
        draw_tile_glyph(c, 384 + i, ch, LAVENDER_MUTE, STONE_MID)

    # Lowercase & symbols (96..=126):
    #   448..479: Ivory on DUNGEON_BG
    #   480..511: Ivory on STONE_MID card
    #   512..543: White on EMBER_RED pill
    #   544..575: Gold on BRASS_DARK ribbon
    #   576..607: Soft Arcane Lavender on STONE_MID card
    for i in range(31):
        ch = chr(96 + i)
        draw_tile_glyph(c, 448 + i, ch, IVORY_TXT, DUNGEON_BG, shadow=INK_DARK)
        draw_tile_glyph(c, 480 + i, ch, IVORY_TXT, STONE_MID, shadow=INK_DARK)
        draw_tile_glyph(c, 512 + i, ch, WHITE, EMBER_RED, shadow=INK_DARK, border_bottom=STONE_MID)
        draw_tile_glyph(c, 544 + i, ch, GOLD_HI, BRASS_DARK, shadow=INK_DARK)
        draw_tile_glyph(c, 576 + i, ch, LAVENDER_MUTE, STONE_MID)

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
                        c.set(start_x + ci * 5 + dx, 4 + dy, fg_col)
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


class RpgLCG:
    """Deterministic PRNG for crisp medieval percussion."""

    def __init__(self, seed: int = 2026) -> None:
        self.state = seed & 0xFFFFFFFF

    def next_float(self) -> float:
        self.state = (1664525 * self.state + 1013904223) & 0xFFFFFFFF
        return (self.state / 2147483648.0) - 1.0


def one_pole_lowpass(samples: List[float], cutoff_hz: float, circular: bool = True) -> List[float]:
    rc = 1.0 / (2.0 * math.pi * cutoff_hz)
    dt = 1.0 / SAMPLE_RATE
    alpha = dt / (rc + dt)
    out = [0.0] * len(samples)
    y = 0.0
    if circular and samples:
        warm = min(len(samples), 2048)
        for i in range(len(samples) - warm, len(samples)):
            y += alpha * (samples[i] - y)
    for i, x in enumerate(samples):
        y += alpha * (x - y)
        out[i] = y
    return out


class RpgTrackBuilder:
    """Band-limited 16-bit RPG apothecary soundtrack synthesizer with exact circular wrap."""

    def __init__(self, bpm: float, total_steps: int, steps_per_beat: int = 4, seed: int = 1337) -> None:
        self.step_samples = int(round((60.0 / bpm / steps_per_beat) * SAMPLE_RATE))
        self.total_steps = total_steps
        self.total_samples = total_steps * self.step_samples
        self.buf = [0.0] * self.total_samples
        self.rng = RpgLCG(seed)

    def add_chords(
        self,
        chords: Sequence[Tuple[int, int, Sequence[int]]],
        style: str = "lute",
        amp: float = 0.078,
        strum_sec: float = 0.011,
    ) -> None:
        """
        Styles:
          - 'lute': warm plucked medieval lute/harp strum
          - 'strings': lush warm sanctuary string/organ pad
          - 'harpsi': crisp baroque harpsichord comping
        """
        buf = self.buf
        total = self.total_samples
        sr = SAMPLE_RATE
        step_s = self.step_samples
        sin = math.sin
        exp = math.exp
        two_pi = 2.0 * math.pi

        for step, dur_steps, notes in chords:
            base_start = step * step_s
            dur_sec = dur_steps * step_s / sr
            rel_sec = 0.30 if style == "strings" else 0.16
            note_len = int((dur_sec + rel_sec) * sr)
            inv_rel = 1.0 / rel_sec
            amp_v = amp / math.sqrt(max(1.0, len(notes) / 3.0))
            for v_idx, midi in enumerate(notes):
                freq = note_freq(midi)
                w1 = two_pi * freq / sr
                strum = 0 if style == "strings" else int(v_idx * strum_sec * sr)
                start = (base_start + strum) % total
                if style == "strings":
                    w2, w3 = 2.0 * w1, 3.0 * w1
                    for n in range(note_len):
                        t = n / sr
                        att = 1.0 if t >= 0.085 else (t / 0.085)
                        rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) * inv_rel)
                        env = att * rel
                        if env <= 4e-4:
                            continue
                        s = 0.78 * sin(w1 * n) + 0.16 * sin(w2 * n) + 0.06 * sin(w3 * n)
                        buf[(start + n) % total] += s * env * amp_v
                elif style == "harpsi":
                    w2, w3, w4 = 2.0 * w1, 3.0 * w1, 4.0 * w1
                    for n in range(note_len):
                        t = n / sr
                        att = 1.0 if t >= 0.003 else (t / 0.003)
                        dec = exp(-t * 4.5)
                        rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) * inv_rel)
                        env = att * dec * rel
                        if env <= 5e-4:
                            if t > 0.02:
                                break
                            continue
                        br = exp(-t * 10.0)
                        s = (
                            0.55 * sin(w1 * n)
                            + 0.30 * sin(w2 * n)
                            + (0.16 * br + 0.04) * sin(w3 * n)
                            + (0.12 * br) * sin(w4 * n)
                        )
                        buf[(start + n) % total] += s * env * amp_v
                else:  # lute
                    w2, w3 = 2.0 * w1, 3.0 * w1
                    for n in range(note_len):
                        t = n / sr
                        att = 1.0 if t >= 0.004 else (t / 0.004)
                        dec = exp(-t * 3.2)
                        rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) * inv_rel)
                        env = att * dec * rel
                        if env <= 5e-4:
                            if t > 0.02:
                                break
                            continue
                        pluck = exp(-t * 16.0) * 0.22
                        s = 0.76 * sin(w1 * n) + (0.20 + pluck) * sin(w2 * n) + (0.06 + pluck * 0.5) * sin(w3 * n)
                        buf[(start + n) % total] += s * env * amp_v

    def add_bass(
        self,
        notes: Sequence[Tuple[int, int, int]],
        amp: float = 0.24,
        decay_rate: float = 1.8,
        plucked: bool = False,
    ) -> None:
        buf = self.buf
        total = self.total_samples
        sr = SAMPLE_RATE
        step_s = self.step_samples
        sin = math.sin
        exp = math.exp
        two_pi = 2.0 * math.pi
        for step, dur_steps, midi in notes:
            if midi <= 0:
                continue
            start = (step * step_s) % total
            dur_sec = dur_steps * step_s / sr
            rel_sec = 0.08
            note_len = int((dur_sec + rel_sec) * sr)
            inv_rel = 1.0 / rel_sec
            freq = note_freq(midi)
            w1 = two_pi * freq / sr
            w2 = 2.0 * w1
            w3 = 3.0 * w1
            for n in range(note_len):
                t = n / sr
                att = 1.0 if t >= 0.010 else (t / 0.010)
                dec = exp(-t * (decay_rate * (1.6 if plucked else 1.0)))
                rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) * inv_rel)
                env = att * dec * rel
                if env <= 5e-4:
                    if t > 0.02:
                        break
                    continue
                s = 0.80 * sin(w1 * n) + 0.19 * sin(w2 * n) + 0.07 * sin(w3 * n)
                buf[(start + n) % total] += s * env * amp

    def add_voice(
        self,
        notes: Sequence[Tuple[int, int, int]],
        style: str = "flute",
        amp: float = 0.155,
        echo_steps: int = 3,
        echo_gain: float = 0.20,
    ) -> None:
        """
        Styles:
          - 'flute': airy medieval ocarina/whistle with gentle delayed vibrato
          - 'oboe': charming baroque woodwind reed (odd+even balanced harmonics)
          - 'celesta': shimmering alchemy bell/glockenspiel
          - 'harp': bright crystalline harp arpeggio pluck
          - 'marimba': playful bouncy wooden apothecary mallet
        """
        buf = self.buf
        total = self.total_samples
        sr = SAMPLE_RATE
        step_s = self.step_samples
        echo_off = echo_steps * step_s
        sin = math.sin
        exp = math.exp
        two_pi = 2.0 * math.pi

        for step, dur_steps, midi in notes:
            if midi <= 0:
                continue
            start = (step * step_s) % total
            dur_sec = dur_steps * step_s / sr
            rel_sec = 0.22 if style in ("celesta", "harp", "flute") else 0.14
            note_len = int((dur_sec + rel_sec) * sr)
            inv_rel = 1.0 / rel_sec
            freq = note_freq(midi)
            w1 = two_pi * freq / sr
            phase = 0.0
            for n in range(note_len):
                t = n / sr
                rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) * inv_rel)
                if style == "flute":
                    att = 1.0 if t >= 0.018 else (t / 0.018)
                    dec = exp(-t * 1.15)
                    env = att * dec * rel
                    if env <= 4e-4:
                        if t > 0.03:
                            break
                        continue
                    vib = 1.0 + (0.006 * sin(two_pi * 5.6 * t) if t > 0.12 else 0.0)
                    phase += w1 * vib
                    s = (0.80 * sin(phase) + 0.18 * sin(2.0 * phase) + 0.05 * sin(3.0 * phase)) * env
                elif style == "oboe":
                    att = 1.0 if t >= 0.014 else (t / 0.014)
                    dec = exp(-t * 1.25)
                    env = att * dec * rel
                    if env <= 4e-4:
                        if t > 0.03:
                            break
                        continue
                    vib = 1.0 + (0.0055 * sin(two_pi * 5.8 * t) if t > 0.12 else 0.0)
                    phase += w1 * vib
                    s = (
                        0.58 * sin(phase)
                        + 0.34 * sin(2.0 * phase)
                        + 0.22 * sin(3.0 * phase)
                        + 0.08 * sin(4.0 * phase)
                    ) * env
                elif style == "celesta":
                    att = 1.0 if t >= 0.004 else (t / 0.004)
                    dec = exp(-t * 4.0)
                    env = att * dec * rel
                    if env <= 4e-4:
                        if t > 0.02:
                            break
                        continue
                    glint = exp(-t * 18.0) * 0.24
                    s = (0.80 * sin(w1 * n) + 0.18 * sin(2.0 * w1 * n) + (0.04 + glint) * sin(3.0 * w1 * n)) * env
                elif style == "harp":
                    att = 1.0 if t >= 0.003 else (t / 0.003)
                    dec = exp(-t * 5.2)
                    env = att * dec * rel
                    if env <= 4e-4:
                        if t > 0.02:
                            break
                        continue
                    br = exp(-t * 14.0) * 0.22
                    s = (0.76 * sin(w1 * n) + (0.20 + br) * sin(2.0 * w1 * n) + (0.06 + br * 0.5) * sin(3.0 * w1 * n)) * env
                else:  # marimba
                    att = 1.0 if t >= 0.004 else (t / 0.004)
                    dec = exp(-t * 4.8)
                    env = att * dec * rel
                    if env <= 4e-4:
                        if t > 0.02:
                            break
                        continue
                    wood = exp(-t * 30.0) * 0.22
                    s = (0.82 * sin(w1 * n) + 0.16 * sin(2.0 * w1 * n) + wood * sin(3.98 * w1 * n)) * env
                val = s * amp
                buf[(start + n) % total] += val
                if echo_gain > 0.0:
                    buf[(start + echo_off + n) % total] += val * echo_gain

    def add_bodhran(self, steps: Sequence[Tuple[int, float]], f_base: float = 68.0, amp: float = 0.17) -> None:
        """Warm medieval hand-drum / frame drum."""
        buf = self.buf
        total = self.total_samples
        sr = SAMPLE_RATE
        step_s = self.step_samples
        klen = int(0.105 * sr)
        wave_d = []
        ph = 0.0
        for n in range(klen):
            t = n / sr
            f = f_base + 54.0 * math.exp(-t * 30.0)
            ph += 2.0 * math.pi * f / sr
            env = min(1.0, t / 0.004) * math.exp(-t * 22.0)
            wave_d.append((math.sin(ph) + 0.18 * math.sin(2.0 * ph)) * env * amp)
        for st, g in steps:
            base = (st * step_s) % total
            for n, v in enumerate(wave_d):
                buf[(base + n) % total] += v * g

    def add_woodblock(self, steps: Sequence[Tuple[int, float]], freq: float = 660.0, amp: float = 0.062) -> None:
        buf = self.buf
        total = self.total_samples
        sr = SAMPLE_RATE
        step_s = self.step_samples
        wlen = int(0.036 * sr)
        w1 = 2.0 * math.pi * freq / sr
        w2 = 2.0 * math.pi * (freq * 1.52) / sr
        wave_w = []
        for n in range(wlen):
            t = n / sr
            env = min(1.0, t / 0.0015) * math.exp(-t * 92.0)
            wave_w.append((0.72 * math.sin(w1 * n) + 0.28 * math.sin(w2 * n)) * env * amp)
        for st, g in steps:
            base = (st * step_s) % total
            for n, v in enumerate(wave_w):
                buf[(base + n) % total] += v * g

    def add_tambourine(self, steps: Sequence[Tuple[int, float]], amp: float = 0.034) -> None:
        buf = self.buf
        total = self.total_samples
        sr = SAMPLE_RATE
        step_s = self.step_samples
        tlen = int(0.044 * sr)
        rng = self.rng
        for st, g in steps:
            base = (st * step_s) % total
            prev = 0.0
            for n in range(tlen):
                t = n / sr
                w = rng.next_float()
                hp = w - 0.72 * prev
                prev = w
                jingle = 0.25 * math.sin(2.0 * math.pi * 4650.0 * t)
                env = min(1.0, t / 0.003) * math.exp(-t * 62.0)
                buf[(base + n) % total] += (hp + jingle) * env * amp * g

    def master(self, cutoff_hz: float = 4600.0) -> List[float]:
        buf = one_pole_lowpass(self.buf, cutoff_hz=cutoff_hz, circular=True)
        buf = [math.tanh(x * 1.12) for x in buf]
        peak = max(abs(x) for x in buf) or 1.0
        scale = 0.88 / peak
        return [x * scale for x in buf]


def generate_bgm_potion() -> List[float]:
    """
    Track 0 ("POTION" / bgm_orchard.wav): 32-bar bouncy 16-bit RPG Item Shop suite (~65.1s at 118 BPM).
      A  (bars  0-7):  Dm | F | Gm | A7 | F | Bb | Gm->A7 | Dm
      A' (bars  8-15): Baroque harpsichord counter-arpeggios + joyful melody ornaments
      B  (bars 16-23): Sunlit F-major marketplace bridge: F | C | Dm | Am | Bb | F | Gm | A7
      C  (bars 24-31): Bustling shop climax with sparkling celesta harmony & lively medieval percussion
    """
    tb = RpgTrackBuilder(bpm=118.0, total_steps=32 * 16, steps_per_beat=4, seed=4101)

    Dm  = [62, 65, 69]
    F   = [65, 69, 72]
    Gm  = [62, 67, 70]
    A7  = [61, 64, 67, 69]
    Bb  = [62, 65, 70]
    C   = [60, 64, 67]
    C7  = [60, 64, 67, 70]
    Am  = [60, 64, 69]

    # 1. Bouncy Lute Chords (all 32 bars, oom-pah bounce on off-beats)
    prog = [
        # A (0-7)
        (Dm, F), (Gm, A7), (F, Bb), (Gm, Dm),
        (Dm, F), (Gm, A7), (Bb, A7), (Dm, Dm),
        # A' (8-15)
        (Dm, F), (Gm, A7), (F, Bb), (Gm, A7),
        (Dm, C), (Bb, F), (Gm, A7), (Dm, C7),
        # B (16-23): bright F-major bridge
        (F, F), (C, C), (Dm, Dm), (Am, Am),
        (Bb, Bb), (F, F), (Gm, Gm), (A7, A7),
        # C (24-31): energetic reprise
        (Dm, F), (Gm, C7), (F, Bb), (Gm, A7),
        (Dm, F), (Bb, Gm), (A7, A7), (Dm, A7),
    ]
    lute_chords: List[Tuple[int, int, Sequence[int]]] = []
    for b, (c1, c2) in enumerate(prog):
        base = b * 16
        if 16 <= b < 24:  # B: open lyrical strums
            lute_chords += [(base, 6, c1), (base + 6, 4, c1), (base + 10, 6, c2)]
        else:
            lute_chords += [(base + 2, 4, c1), (base + 6, 2, c1), (base + 10, 4, c2), (base + 14, 2, c2)]
    tb.add_chords(lute_chords, style="lute", amp=0.072)

    # Warm sanctuary strings join in B & C
    str_chords = [
        (b * 16, 16, prog[b][0]) for b in range(16, 32)
    ]
    tb.add_chords(str_chords, style="strings", amp=0.036)

    # 2. Bouncy Walking Cello Bass (32 bars)
    bass_bars = [
        # A (0-7)
        (50, 57, 53, 60), (55, 58, 57, 52), (53, 57, 58, 53), (55, 57, 50, 57),
        (50, 57, 53, 60), (55, 52, 57, 61), (58, 53, 57, 52), (50, 57, 53, 50),
        # A' (8-15)
        (50, 53, 57, 60), (55, 58, 57, 52), (53, 60, 58, 53), (55, 58, 57, 52),
        (50, 57, 48, 55), (46, 53, 53, 57), (55, 58, 57, 61), (50, 53, 48, 52),
        # B (16-23): F major
        (53, 57, 60, 57), (48, 52, 55, 52), (50, 53, 57, 53), (45, 48, 52, 48),
        (46, 50, 53, 50), (53, 57, 60, 57), (55, 58, 62, 58), (57, 52, 57, 55),
        # C (24-31)
        (50, 57, 53, 60), (55, 58, 48, 55), (53, 60, 58, 53), (55, 58, 57, 52),
        (50, 57, 53, 57), (46, 53, 55, 58), (57, 61, 57, 52), (50, 53, 57, 55),
    ]
    bass: List[Tuple[int, int, int]] = []
    for b, (n0, n1, n2, n3) in enumerate(bass_bars):
        base = b * 16
        bass += [(base, 4, n0), (base + 4, 4, n1), (base + 8, 4, n2), (base + 12, 4, n3)]
    tb.add_bass(bass, amp=0.22, decay_rate=1.8, plucked=True)

    # 3. Harpsichord / Harp sparkle arpeggio in A' (bars 8-15) & C (bars 24-31)
    arp_notes: List[Tuple[int, int, int]] = []
    for b in list(range(8, 16)) + list(range(24, 32)):
        c1, c2 = prog[b]
        base = b * 16
        seq = [c1[0], c1[1], c1[2], c1[1], c2[0], c2[1], c2[2], c2[1]]
        for i, m in enumerate(seq):
            arp_notes.append((base + i * 2, 2, m + 12))
    tb.add_voice(arp_notes, style="harp", amp=0.052, echo_steps=3, echo_gain=0.10)

    # 4. Main Lead Melody (bright ocarina/flute, 32 bars)
    melody = [
        # A (0-7): iconic bouncy shop hook
        (0, 2, 74), (2, 2, 77), (4, 2, 81), (6, 2, 86), (8, 4, 84), (12, 4, 81),
        (16, 2, 79), (18, 2, 77), (20, 2, 76), (22, 2, 77), (24, 6, 79),
        (32, 2, 81), (34, 2, 84), (36, 2, 86), (38, 2, 84), (40, 4, 81), (44, 4, 77),
        (48, 2, 76), (50, 2, 79), (52, 2, 77), (54, 2, 76), (56, 6, 74),
        (64, 2, 74), (66, 2, 77), (68, 2, 81), (70, 2, 86), (72, 4, 88), (76, 4, 86),
        (80, 2, 84), (82, 2, 82), (84, 2, 81), (86, 2, 79), (88, 6, 81),
        (96, 2, 82), (98, 2, 86), (100, 2, 84), (102, 2, 82), (104, 4, 81), (108, 4, 79),
        (112, 4, 77), (116, 4, 76), (120, 6, 74),
        # A' (8-15): spirited ornamented variation
        (128, 2, 74), (130, 2, 77), (132, 2, 81), (134, 2, 86), (136, 2, 88), (138, 2, 86), (140, 4, 84),
        (144, 2, 82), (146, 2, 81), (148, 2, 79), (150, 2, 81), (152, 6, 85),
        (160, 2, 86), (162, 2, 84), (164, 2, 81), (166, 2, 84), (168, 4, 82), (172, 4, 79),
        (176, 2, 79), (178, 2, 81), (180, 2, 82), (182, 2, 81), (184, 6, 85),
        (192, 2, 86), (194, 2, 84), (196, 2, 81), (198, 2, 77), (200, 4, 79), (204, 4, 84),
        (208, 2, 82), (210, 2, 81), (212, 2, 79), (214, 2, 77), (216, 4, 81), (220, 4, 77),
        (224, 2, 79), (226, 2, 82), (228, 2, 81), (230, 2, 79), (232, 4, 76), (236, 4, 79),
        (240, 6, 74), (248, 4, 76), (252, 4, 79),
        # B (16-23): sunlit F-major marketplace bridge!
        (256, 6, 81), (262, 2, 84), (264, 4, 86), (268, 4, 84),
        (272, 6, 88), (278, 2, 86), (280, 6, 84),
        (288, 4, 86), (292, 2, 84), (294, 2, 81), (296, 4, 84), (300, 4, 81),
        (304, 6, 79), (310, 2, 81), (312, 6, 76),
        (320, 4, 82), (324, 2, 81), (326, 2, 79), (328, 4, 82), (332, 4, 86),
        (336, 6, 84), (342, 2, 81), (344, 6, 77),
        (352, 4, 79), (356, 4, 82), (360, 4, 86), (364, 4, 84),
        (368, 6, 85), (374, 4, 81), (378, 4, 79), (382, 2, 76),
        # C (24-31): festive shop climax
        (384, 2, 86), (386, 2, 84), (388, 2, 81), (390, 2, 86), (392, 4, 89), (396, 4, 88),
        (400, 2, 86), (402, 2, 82), (404, 2, 79), (406, 2, 82), (408, 6, 84),
        (416, 2, 84), (418, 2, 86), (420, 2, 89), (422, 2, 86), (424, 4, 82), (428, 4, 81),
        (432, 2, 79), (434, 2, 82), (436, 2, 81), (438, 2, 79), (440, 6, 85),
        (448, 2, 86), (450, 2, 84), (452, 2, 81), (454, 2, 77), (456, 4, 81), (460, 4, 84),
        (464, 2, 82), (466, 2, 86), (468, 2, 84), (470, 2, 82), (472, 4, 81), (476, 4, 79),
        (480, 4, 76), (484, 4, 79), (488, 4, 85), (492, 4, 81),
        (496, 8, 74), (504, 4, 76), (508, 4, 79),
    ]
    tb.add_voice(melody, style="flute", amp=0.155, echo_steps=3, echo_gain=0.18)

    # 5. Sparkling Celesta Countermelody (answers in B, harmonizes in C)
    celesta = [
        # B twinkling answers
        (264, 4, 77), (280, 4, 79), (296, 4, 77), (312, 4, 72),
        (328, 4, 77), (344, 4, 72), (360, 4, 79), (376, 4, 76),
        # C bright harmony
        (384, 4, 81), (392, 4, 84), (400, 4, 79), (408, 6, 79),
        (416, 4, 81), (424, 4, 77), (432, 4, 74), (440, 6, 76),
        (448, 4, 81), (456, 4, 77), (464, 4, 77), (472, 4, 74),
        (480, 4, 73), (488, 4, 76), (496, 8, 77),
    ]
    tb.add_voice(celesta, style="celesta", amp=0.072, echo_steps=6, echo_gain=0.18)

    # 6. Medieval Apothecary Percussion (Bodhran + Woodblock + Tambourine)
    bodhran: List[Tuple[int, float]] = []
    wood: List[Tuple[int, float]] = []
    tamb: List[Tuple[int, float]] = []
    for b in range(32):
        base = b * 16
        if 16 <= b < 20:  # Lighter sunlit bridge
            bodhran.append((base + 0, 0.70))
            wood += [(base + 4, 0.75), (base + 12, 0.75)]
            tamb += [(base + 4, 0.70), (base + 12, 0.80)]
        else:
            bodhran += [(base + 0, 1.0), (base + 8, 0.88)]
            if b >= 8 and b % 2 == 1:
                bodhran.append((base + 14, 0.65))
            wood += [(base + 4, 0.90), (base + 12, 0.90)]
            if b in (15, 23, 31):
                wood += [(base + 10, 0.65), (base + 14, 0.85), (base + 15, 0.95)]
            if b >= 8:
                for o in (2, 6, 10, 14):
                    tamb.append((base + o, 0.70 if o in (6, 14) else 0.95))
    tb.add_bodhran(bodhran, f_base=68.0, amp=0.165)
    tb.add_woodblock(wood, freq=680.0, amp=0.056)
    tb.add_tambourine(tamb, amp=0.030)
    return tb.master(cutoff_hz=4800.0)


def generate_bgm_tavern() -> List[float]:
    """
    Track 1 ("TAVERN" / bgm_peach.wav): 48-bar jaunty 3/4 medieval fantasy waltz (~65.5s at 132 BPM).
      A  (bars  0-11): G | G/B | C | D7 | G | C | D7 | G | Em | C | Am | D7
      A' (bars 12-23): Ornamented whistle reprise + twinkling celesta chimes on beat 3
      B  (bars 24-35): Bittersweet E-minor hearthside waltz with warm strings & harp arpeggios
      C  (bars 36-47): Festive tavern finale with whistle + reed harmony in 3rds
    """
    # 12 steps per 3/4 bar (4 steps per beat) -> 48 * 12 = 576 steps
    tb = RpgTrackBuilder(bpm=132.0, total_steps=48 * 12, steps_per_beat=4, seed=5203)

    G  = [59, 62, 67]
    C  = [60, 64, 67]
    D7 = [60, 62, 66, 69]
    D  = [62, 66, 69]
    Em = [59, 64, 67]
    Bm = [59, 62, 66]
    Am = [60, 64, 69]
    B7 = [59, 63, 66, 69]

    prog = [
        # A (0-11)
        (43, G), (47, G), (48, C), (50, D7),
        (43, G), (48, C), (50, D7), (43, G),
        (40, Em), (48, C), (45, Am), (50, D7),
        # A' (12-23)
        (43, G), (47, G), (48, C), (50, D7),
        (43, G), (40, Em), (45, Am), (50, D7),
        (48, C), (43, G), (45, Am), (50, D7),
        # B (24-35): E minor bittersweet bridge
        (40, Em), (47, Bm), (48, C), (43, G),
        (45, Am), (40, Em), (48, C), (47, B7),
        (40, Em), (45, Am), (50, D), (50, D7),
        # C (36-47): festive toast finale
        (43, G), (42, D), (40, Em), (47, Bm),
        (48, C), (43, G), (45, Am), (50, D7),
        (43, G), (48, C), (50, D7), (43, G),
    ]

    # Waltz oom-pah-pah lute on beats 2 & 3 + cello bass on beat 1
    lute: List[Tuple[int, int, Sequence[int]]] = []
    bass: List[Tuple[int, int, int]] = []
    for b, (root, ch) in enumerate(prog):
        base = b * 12
        bass.append((base, 8, root))
        bass.append((base + 8, 4, root + 7))
        lute += [(base + 4, 4, ch), (base + 8, 4, ch)]
    tb.add_chords(lute, style="lute", amp=0.072, strum_sec=0.008)
    tb.add_bass(bass, amp=0.22, decay_rate=1.6)

    # Warm strings pad in B & C
    str_pad = [(b * 12, 12, prog[b][1]) for b in range(24, 48)]
    tb.add_chords(str_pad, style="strings", amp=0.038)

    # Harp arpeggio sweep in B (bars 24-35)
    harp_b: List[Tuple[int, int, int]] = []
    for b in range(24, 36):
        _, ch = prog[b]
        base = b * 12
        notes = [ch[0] + 12, ch[1] + 12, ch[2] + 12, ch[1] + 12, ch[2] + 12, ch[0] + 24]
        for i, m in enumerate(notes):
            harp_b.append((base + i * 2, 2, m))
    tb.add_voice(harp_b, style="harp", amp=0.050, echo_steps=0, echo_gain=0.0)

    # Tin-Whistle Waltz Lead (48 bars of 3/4)
    def waltz_bars(bars_list: Sequence[Sequence[Tuple[int, int, int]]], start_bar: int) -> List[Tuple[int, int, int]]:
        out = []
        for idx, bar_events in enumerate(bars_list):
            base = (start_bar + idx) * 12
            for off, dur, midi in bar_events:
                out.append((base + off, dur, midi))
        return out

    mel = []
    # A (bars 0-11)
    mel += waltz_bars([
        [(0, 6, 79), (6, 2, 83), (8, 4, 86)],
        [(0, 4, 83), (4, 4, 81), (8, 4, 79)],
        [(0, 6, 76), (6, 2, 79), (8, 4, 81)],
        [(0, 8, 74)],
        [(0, 6, 83), (6, 2, 86), (8, 4, 88)],
        [(0, 4, 86), (4, 4, 83), (8, 4, 81)],
        [(0, 4, 79), (4, 4, 81), (8, 4, 78)],
        [(0, 8, 79)],
        [(0, 6, 83), (6, 2, 81), (8, 4, 79)],
        [(0, 4, 76), (4, 4, 79), (8, 4, 84)],
        [(0, 6, 81), (6, 2, 79), (8, 4, 76)],
        [(0, 8, 78), (8, 4, 74)],
    ], 0)
    # A' (bars 12-23): brighter ornamented variation
    mel += waltz_bars([
        [(0, 4, 79), (4, 2, 81), (6, 2, 83), (8, 4, 86)],
        [(0, 4, 88), (4, 4, 86), (8, 4, 83)],
        [(0, 6, 84), (6, 2, 83), (8, 4, 79)],
        [(0, 6, 81), (6, 2, 79), (8, 4, 78)],
        [(0, 6, 83), (6, 2, 86), (8, 4, 91)],
        [(0, 4, 88), (4, 4, 86), (8, 4, 83)],
        [(0, 6, 84), (6, 2, 81), (8, 4, 79)],
        [(0, 8, 81)],
        [(0, 4, 84), (4, 4, 83), (8, 4, 79)],
        [(0, 4, 83), (4, 4, 81), (8, 4, 79)],
        [(0, 4, 76), (4, 4, 79), (8, 4, 81)],
        [(0, 8, 78), (8, 4, 81)],
    ], 12)
    # B (bars 24-35): sweeping bittersweet E-minor hearthside waltz
    mel += waltz_bars([
        [(0, 6, 83), (6, 2, 86), (8, 4, 88)],
        [(0, 6, 86), (6, 2, 83), (8, 4, 78)],
        [(0, 6, 79), (6, 2, 81), (8, 4, 84)],
        [(0, 8, 83), (8, 4, 79)],
        [(0, 6, 81), (6, 2, 84), (8, 4, 88)],
        [(0, 6, 86), (6, 2, 83), (8, 4, 79)],
        [(0, 6, 84), (6, 2, 83), (8, 4, 79)],
        [(0, 8, 78), (8, 4, 83)],
        [(0, 6, 88), (6, 2, 86), (8, 4, 83)],
        [(0, 6, 84), (6, 2, 81), (8, 4, 79)],
        [(0, 6, 81), (6, 2, 83), (8, 4, 86)],
        [(0, 8, 81), (8, 4, 78)],
    ], 24)
    # C (bars 36-47): joyful soaring tavern finale
    mel += waltz_bars([
        [(0, 6, 86), (6, 2, 88), (8, 4, 91)],
        [(0, 6, 90), (6, 2, 86), (8, 4, 81)],
        [(0, 6, 83), (6, 2, 86), (8, 4, 88)],
        [(0, 8, 86), (8, 4, 83)],
        [(0, 6, 84), (6, 2, 83), (8, 4, 79)],
        [(0, 6, 83), (6, 2, 81), (8, 4, 79)],
        [(0, 4, 76), (4, 4, 81), (8, 4, 84)],
        [(0, 8, 86), (8, 4, 81)],
        [(0, 6, 83), (6, 2, 86), (8, 4, 88)],
        [(0, 4, 84), (4, 4, 83), (8, 4, 79)],
        [(0, 4, 81), (4, 4, 79), (8, 4, 78)],
        [(0, 10, 79)],
    ], 36)
    tb.add_voice(mel, style="flute", amp=0.152, echo_steps=3, echo_gain=0.15)

    # Celesta chimes in A' + warm reed harmony in C
    chimes = [(b * 12 + 8, 4, prog[b][1][2] + 12) for b in range(12, 24)]
    tb.add_voice(chimes, style="celesta", amp=0.062, echo_steps=4, echo_gain=0.15)

    harmony_c = waltz_bars([
        [(0, 8, 79), (8, 4, 83)], [(0, 8, 81), (8, 4, 78)],
        [(0, 8, 79), (8, 4, 83)], [(0, 8, 78), (8, 4, 74)],
        [(0, 8, 76), (8, 4, 79)], [(0, 8, 74), (8, 4, 79)],
        [(0, 8, 76), (8, 4, 79)], [(0, 8, 78), (8, 4, 74)],
        [(0, 8, 79), (8, 4, 83)], [(0, 8, 79), (8, 4, 76)],
        [(0, 8, 76), (8, 4, 74)], [(0, 10, 74)],
    ], 36)
    tb.add_voice(harmony_c, style="oboe", amp=0.068, echo_steps=0, echo_gain=0.0)

    # 3/4 Waltz Percussion: bodhran on beat 1, tambourine on beats 2 & 3
    bodhran: List[Tuple[int, float]] = []
    tamb: List[Tuple[int, float]] = []
    wood: List[Tuple[int, float]] = []
    for b in range(48):
        base = b * 12
        if 24 <= b < 30:  # gentle hearthside breath in B1
            bodhran.append((base, 0.65))
            tamb.append((base + 8, 0.55))
        else:
            bodhran.append((base, 1.0))
            tamb += [(base + 4, 0.85), (base + 8, 0.70)]
            if b in (11, 23, 35, 47):
                wood += [(base + 4, 0.70), (base + 8, 0.85), (base + 10, 0.90)]
    tb.add_bodhran(bodhran, f_base=64.0, amp=0.16)
    tb.add_woodblock(wood, freq=720.0, amp=0.055)
    tb.add_tambourine(tamb, amp=0.032)
    return tb.master(cutoff_hz=4700.0)


def generate_bgm_arcane() -> List[float]:
    """
    Track 2 ("ARCANE" / bgm_melon.wav): 32-bar mysterious sparkling alchemy lab (~66.2s at 116 BPM).
      A  (bars  0-7):  Am | G->C | F | G | E7 | Am | Dm | E7
      A' (bars  8-15): Sparkling glass-celesta counter-chimes + deeper bodhran pulse
      B  (bars 16-23): Mystical C-major/F-Lydian discovery bridge: Fmaj7 | G | Em7 | Am | Dm7 | G | Cmaj7 | E7
      C  (bars 24-31): Brewing transmutation climax with high-register oboe + cascading harp
    """
    tb = RpgTrackBuilder(bpm=116.0, total_steps=32 * 16, steps_per_beat=4, seed=6307)

    Am    = [57, 60, 64]
    G     = [55, 59, 62]
    C     = [60, 64, 67]
    F     = [53, 57, 60]
    Fmaj7 = [53, 57, 60, 64]
    Dm    = [50, 57, 60, 62]
    E7    = [52, 56, 59, 62]
    Em7   = [52, 55, 59, 62]
    Cmaj7 = [60, 64, 67, 71]

    # 1. Swirling Alchemy Harp/Celesta 8th-note Arpeggio Bed (all 32 bars!)
    arp_prog = [
        # A (0-7)
        (Am, Am), (G, C), (F, G), (E7, Am),
        (Am, G), (F, E7), (Dm, F), (E7, E7),
        # A' (8-15)
        (Am, Am), (G, C), (F, G), (E7, Am),
        (Dm, G), (C, F), (Dm, E7), (Am, E7),
        # B (16-23): mystical discovery bridge
        (Fmaj7, Fmaj7), (G, G), (Em7, Em7), (Am, Am),
        (Dm, Dm), (G, G), (Cmaj7, Cmaj7), (E7, E7),
        # C (24-31): climactic transmutation
        (Am, Am), (F, F), (Dm, G), (C, E7),
        (Am, G), (F, Dm), (E7, E7), (Am, E7),
    ]
    arp_notes: List[Tuple[int, int, int]] = []
    for b, (c1, c2) in enumerate(arp_prog):
        base = b * 16
        seq1 = [c1[0] + 12, c1[1] + 12, c1[2] + 12, c1[1] + 12]
        seq2 = [c2[0] + 12, c2[1] + 12, c2[2] + 12, c2[1] + 12]
        for i, m in enumerate(seq1 + seq2):
            arp_notes.append((base + i * 2, 2, m))
    tb.add_voice(arp_notes, style="harp", amp=0.068, echo_steps=3, echo_gain=0.14)

    # Lush mysterious strings pad (subtle in A, fuller in B & C)
    pads = []
    for b, (c1, c2) in enumerate(arp_prog):
        base = b * 16
        if c1 == c2:
            pads.append((base, 16, c1))
        else:
            pads += [(base, 8, c1), (base + 8, 8, c2)]
    tb.add_chords(pads, style="strings", amp=0.044)

    # 2. Plucked Resonant Contrabass (32 bars)
    bass_bars = [
        # A (0-7)
        (45, 52, 48, 52), (43, 50, 48, 55), (41, 48, 43, 50), (40, 47, 45, 52),
        (45, 52, 43, 50), (41, 48, 40, 47), (38, 45, 41, 48), (40, 44, 47, 52),
        # A' (8-15)
        (45, 52, 48, 55), (43, 50, 48, 52), (41, 48, 43, 50), (40, 47, 45, 52),
        (38, 45, 43, 50), (48, 52, 41, 48), (38, 45, 40, 47), (45, 48, 40, 44),
        # B (16-23)
        (41, 48, 53, 48), (43, 50, 55, 50), (40, 47, 52, 47), (45, 52, 57, 52),
        (38, 45, 50, 45), (43, 50, 55, 50), (48, 52, 55, 52), (40, 44, 47, 52),
        # C (24-31)
        (45, 52, 45, 52), (41, 48, 41, 48), (38, 45, 43, 50), (48, 55, 40, 47),
        (45, 52, 43, 50), (41, 48, 38, 45), (40, 44, 47, 52), (45, 48, 40, 47),
    ]
    bass: List[Tuple[int, int, int]] = []
    for b, (n0, n1, n2, n3) in enumerate(bass_bars):
        base = b * 16
        bass += [(base, 4, n0), (base + 4, 4, n1), (base + 8, 4, n2), (base + 12, 4, n3)]
    tb.add_bass(bass, amp=0.22, decay_rate=1.6, plucked=True)

    # 3. Haunting Oboe / Reed Lead Melody (32 bars)
    melody = [
        # A (0-7): mysterious arcane alchemy motif
        (0, 2, 81), (2, 2, 84), (4, 4, 88), (8, 2, 86), (10, 2, 84), (12, 4, 83),
        (16, 2, 79), (18, 2, 83), (20, 4, 86), (24, 6, 84),
        (32, 2, 77), (34, 2, 81), (36, 2, 84), (38, 2, 88), (40, 4, 86), (44, 4, 83),
        (48, 2, 80), (50, 2, 83), (52, 4, 88), (56, 6, 81),
        (64, 2, 81), (66, 2, 84), (68, 4, 88), (72, 2, 86), (74, 2, 83), (76, 4, 79),
        (80, 2, 81), (82, 2, 84), (84, 4, 81), (88, 6, 80),
        (96, 2, 77), (98, 2, 81), (100, 4, 86), (104, 4, 84), (108, 4, 81),
        (112, 6, 80), (118, 2, 83), (120, 6, 76),
        # A' (8-15): expressive melodic expansion
        (128, 2, 81), (130, 2, 84), (132, 2, 88), (134, 2, 91), (136, 4, 88), (140, 4, 84),
        (144, 2, 83), (146, 2, 86), (148, 4, 88), (152, 6, 84),
        (160, 2, 81), (162, 2, 84), (164, 4, 89), (168, 4, 86), (172, 4, 83),
        (176, 2, 80), (178, 2, 83), (180, 4, 86), (184, 6, 81),
        (192, 2, 86), (194, 2, 84), (196, 4, 81), (200, 4, 83), (204, 4, 86),
        (208, 2, 88), (210, 2, 86), (212, 4, 84), (216, 6, 81),
        (224, 2, 77), (226, 2, 81), (228, 4, 84), (232, 4, 83), (236, 4, 80),
        (240, 8, 81), (248, 4, 80), (252, 4, 76),
        # B (16-23): glowing discovery bridge (Fmaj7 -> G -> Em7 -> Am -> Dm -> G -> Cmaj7 -> E7)
        (256, 6, 84), (262, 2, 88), (264, 4, 89), (268, 4, 88),
        (272, 6, 86), (278, 2, 83), (280, 6, 79),
        (288, 6, 83), (294, 2, 86), (296, 4, 88), (300, 4, 86),
        (304, 8, 84), (312, 6, 81),
        (320, 6, 86), (326, 2, 84), (328, 4, 81), (332, 4, 84),
        (336, 6, 83), (342, 2, 86), (344, 6, 91),
        (352, 8, 88), (360, 4, 86), (364, 4, 84),
        (368, 6, 83), (374, 4, 80), (378, 4, 83), (382, 2, 86),
        # C (24-31): dramatic high arcane climax
        (384, 2, 88), (386, 2, 91), (388, 4, 93), (392, 4, 91), (396, 4, 88),
        (400, 2, 89), (402, 2, 88), (404, 4, 84), (408, 6, 81),
        (416, 2, 86), (418, 2, 84), (420, 4, 81), (424, 4, 83), (428, 4, 86),
        (432, 4, 88), (436, 4, 84), (440, 6, 80),
        (448, 2, 81), (450, 2, 84), (452, 4, 88), (456, 4, 86), (460, 4, 83),
        (464, 2, 84), (466, 2, 81), (468, 4, 77), (472, 6, 81),
        (480, 4, 83), (484, 4, 80), (488, 4, 83), (492, 4, 86),
        (496, 8, 81), (504, 4, 80), (508, 4, 76),
    ]
    tb.add_voice(melody, style="oboe", amp=0.145, echo_steps=3, echo_gain=0.22)

    # 4. Crystalline Celesta Counter-Chimes (A', B, C)
    celesta = [
        (136, 4, 84), (152, 4, 79), (168, 4, 81), (184, 4, 76),
        (200, 4, 79), (216, 4, 77), (232, 4, 76), (248, 4, 76),
        (264, 6, 81), (280, 6, 83), (296, 6, 79), (312, 6, 76),
        (328, 6, 77), (344, 6, 83), (360, 6, 84), (376, 6, 80),
        (388, 4, 84), (404, 4, 81), (420, 4, 77), (436, 4, 79),
        (452, 4, 84), (468, 4, 81), (484, 4, 76), (496, 8, 84),
    ]
    tb.add_voice(celesta, style="celesta", amp=0.068, echo_steps=6, echo_gain=0.22)

    # 5. Enchanted Tick-Tock & Bodhran Pulse
    bodhran: List[Tuple[int, float]] = []
    wood: List[Tuple[int, float]] = []
    tamb: List[Tuple[int, float]] = []
    for b in range(32):
        base = b * 16
        if 16 <= b < 20:  # weightless discovery bridge
            bodhran.append((base, 0.65))
            wood += [(base + 6, 0.65), (base + 12, 0.70)]
        else:
            bodhran += [(base, 0.95), (base + 10, 0.80)]
            wood += [(base + 4, 0.85), (base + 12, 0.85)]
            if b >= 8:
                for o in (2, 6, 10, 14):
                    tamb.append((base + o, 0.65 if o % 4 == 2 else 0.85))
            if b in (15, 23, 31):
                wood += [(base + 13, 0.60), (base + 14, 0.78), (base + 15, 0.92)]
    tb.add_bodhran(bodhran, f_base=60.0, amp=0.155)
    tb.add_woodblock(wood, freq=780.0, amp=0.052)
    tb.add_tambourine(tamb, amp=0.026)
    return tb.master(cutoff_hz=4600.0)


def generate_bgm_dungeon() -> List[float]:
    """
    Track 3 ("DUNGEON" / bgm_twilight.wav): 24-bar torchlit RPG sanctuary (~61.3s at 94 BPM).
      A (bars  0-7):  Em9 | Cmaj7 | Am7 | B7->Em | Em9 | D6 | Cmaj7 | B7
      B (bars  8-15): Hopeful G-major torchlit sanctuary bridge: G | D | Em | Bm | C | G | Am7 | B7
      C (bars 16-23): Resonant layered reprise with soaring flute, celesta halo, and ceremonial drum
    """
    tb = RpgTrackBuilder(bpm=94.0, total_steps=24 * 16, steps_per_beat=4, seed=7409)

    Em9   = [52, 59, 62, 66, 67]
    Cmaj7 = [48, 55, 59, 64]
    Am7   = [45, 52, 55, 60]
    B7    = [47, 51, 57, 59]
    Em    = [52, 55, 59, 64]
    D6    = [50, 57, 59, 66]
    G     = [55, 59, 62, 67]
    D     = [50, 57, 62, 66]
    Bm    = [47, 54, 59, 62]

    # 1. Warm Sanctuary Strings Pad (all 24 bars)
    pad_bars = [
        # A (0-7)
        (0, 16, Em9), (16, 16, Cmaj7), (32, 16, Am7), (48, 8, B7), (56, 8, Em),
        (64, 16, Em9), (80, 16, D6), (96, 16, Cmaj7), (112, 16, B7),
        # B (8-15): hopeful G-major sanctuary lift
        (128, 16, G), (144, 16, D), (160, 16, Em9), (176, 16, Bm),
        (192, 16, Cmaj7), (208, 16, G), (224, 16, Am7), (240, 16, B7),
        # C (16-23): resonant noble climax
        (256, 16, Em9), (272, 16, Cmaj7), (288, 16, D), (304, 16, G),
        (320, 16, Am7), (336, 16, Cmaj7), (352, 16, B7), (368, 16, Em),
    ]
    tb.add_chords(pad_bars, style="strings", amp=0.068)

    # 2. Gentle Flowing Harp Arpeggio (all 24 bars)
    arp_defs = [
        [64, 67, 71, 74, 71, 67, 74, 71], [60, 64, 67, 71, 72, 71, 67, 64],
        [57, 60, 64, 67, 72, 67, 64, 60], [59, 63, 66, 71, 64, 67, 71, 67],
        [64, 67, 71, 74, 76, 74, 71, 67], [62, 66, 69, 71, 74, 71, 69, 66],
        [60, 64, 67, 71, 76, 71, 67, 64], [59, 63, 66, 71, 75, 71, 66, 63],
        # B (8-15)
        [62, 67, 71, 74, 79, 74, 71, 67], [62, 66, 69, 74, 78, 74, 69, 66],
        [64, 67, 71, 74, 76, 74, 71, 67], [59, 62, 66, 71, 74, 71, 66, 62],
        [60, 64, 67, 72, 76, 72, 67, 64], [62, 67, 71, 74, 79, 74, 71, 67],
        [60, 64, 69, 72, 76, 72, 69, 64], [59, 63, 66, 71, 75, 71, 66, 63],
        # C (16-23)
        [64, 67, 71, 74, 79, 76, 74, 71], [60, 64, 67, 71, 76, 72, 71, 67],
        [62, 66, 69, 74, 78, 74, 69, 66], [62, 67, 71, 74, 79, 74, 71, 67],
        [60, 64, 69, 72, 76, 72, 69, 64], [60, 64, 67, 72, 76, 74, 71, 67],
        [59, 63, 66, 71, 75, 74, 71, 66], [64, 67, 71, 76, 71, 67, 64, 67],
    ]
    arp_notes: List[Tuple[int, int, int]] = []
    for b, seq in enumerate(arp_defs):
        for i, m in enumerate(seq):
            arp_notes.append((b * 16 + i * 2, 2, m))
    tb.add_voice(arp_notes, style="harp", amp=0.062, echo_steps=3, echo_gain=0.14)

    # 3. Deep Sanctuary Cello Bass (24 bars)
    bass_pairs = [
        (52, 47), (48, 43), (45, 48), (47, 52),
        (52, 47), (50, 45), (48, 43), (47, 42),
        (43, 50), (50, 45), (52, 47), (47, 42),
        (48, 43), (43, 50), (45, 48), (47, 42),
        (52, 47), (48, 43), (50, 45), (43, 50),
        (45, 52), (48, 43), (47, 42), (52, 47),
    ]
    bass: List[Tuple[int, int, int]] = []
    for b, (n1, n2) in enumerate(bass_pairs):
        bass += [(b * 16, 10, n1), (b * 16 + 10, 6, n2)]
    tb.add_bass(bass, amp=0.22, decay_rate=1.05)

    # 4. Expressive Torchlit Flute Melody (24 bars)
    melody = [
        # A (0-7)
        (0, 4, 76), (4, 4, 79), (8, 6, 83), (14, 2, 79),
        (16, 4, 78), (20, 4, 76), (24, 8, 71),
        (32, 2, 76), (34, 2, 78), (36, 4, 79), (40, 6, 84), (46, 2, 83),
        (48, 4, 79), (52, 4, 78), (56, 8, 76),
        (64, 4, 79), (68, 4, 83), (72, 6, 86), (78, 2, 83),
        (80, 4, 81), (84, 4, 78), (88, 8, 74),
        (96, 4, 76), (100, 4, 79), (104, 6, 83), (110, 2, 79),
        (112, 8, 78), (120, 6, 75),
        # B (8-15): warm hopeful G-major sanctuary bridge
        (128, 6, 83), (134, 2, 86), (136, 4, 88), (140, 4, 86),
        (144, 6, 81), (150, 2, 83), (152, 8, 86),
        (160, 6, 83), (166, 2, 81), (168, 4, 79), (172, 4, 76),
        (176, 8, 78), (184, 6, 74),
        (192, 6, 79), (198, 2, 81), (200, 4, 84), (204, 4, 83),
        (208, 6, 86), (214, 2, 83), (216, 8, 79),
        (224, 4, 81), (228, 4, 84), (232, 4, 83), (236, 4, 81),
        (240, 8, 78), (248, 6, 83),
        # C (16-23): soaring noble reprise
        (256, 6, 88), (262, 2, 86), (264, 4, 83), (268, 4, 79),
        (272, 6, 84), (278, 2, 83), (280, 8, 79),
        (288, 6, 81), (294, 2, 83), (296, 4, 86), (300, 4, 81),
        (304, 8, 83), (312, 6, 79),
        (320, 4, 81), (324, 4, 84), (328, 6, 88), (334, 2, 86),
        (336, 4, 84), (340, 4, 83), (344, 8, 79),
        (352, 6, 78), (358, 2, 79), (360, 4, 81), (364, 4, 78),
        (368, 12, 76),
    ]
    tb.add_voice(melody, style="flute", amp=0.148, echo_steps=6, echo_gain=0.26)

    # 5. Sparkling Celesta Sanctuary Halo (B & C)
    celesta = [
        (136, 6, 79), (152, 6, 78), (168, 6, 76), (184, 6, 74),
        (200, 6, 76), (216, 6, 74), (232, 6, 76), (248, 6, 75),
        (264, 6, 79), (280, 6, 76), (296, 6, 78), (312, 6, 74),
        (328, 6, 81), (344, 6, 76), (360, 6, 75), (372, 10, 79),
    ]
    tb.add_voice(celesta, style="celesta", amp=0.068, echo_steps=6, echo_gain=0.25)

    # 6. Sparse Ceremonial Frame-Drum & Soft Chime Accents
    bodhran: List[Tuple[int, float]] = []
    tamb: List[Tuple[int, float]] = []
    for b in range(24):
        base = b * 16
        bodhran.append((base, 0.85 if b < 16 else 1.0))
        if b >= 8:
            bodhran.append((base + 10, 0.65))
            tamb.append((base + 8, 0.55 if b < 16 else 0.72))
    tb.add_bodhran(bodhran, f_base=56.0, amp=0.145)
    tb.add_tambourine(tamb, amp=0.024)
    return tb.master(cutoff_hz=3800.0)


def build_all_audio() -> None:
    write_wav(os.path.join(ASSETS_DIR, "bgm_orchard.wav"), generate_bgm_potion(), peak=0.88)
    write_wav(os.path.join(ASSETS_DIR, "bgm_peach.wav"), generate_bgm_tavern(), peak=0.88)
    write_wav(os.path.join(ASSETS_DIR, "bgm_melon.wav"), generate_bgm_arcane(), peak=0.88)
    write_wav(os.path.join(ASSETS_DIR, "bgm_twilight.wav"), generate_bgm_dungeon(), peak=0.88)

    # Phase-clean, click-free tactile Alchemy SFX!
    write_wav(os.path.join(ASSETS_DIR, "sfx_move.wav"), synth_sweep(0.036, 700.0, 650.0, 65.0, osc_triangle))
    write_wav(os.path.join(ASSETS_DIR, "sfx_switch.wav"), synth_arpeggio([74, 81], 0.024, 0.055, osc_triangle, 0.15))
    write_wav(os.path.join(ASSETS_DIR, "sfx_drop.wav"), synth_sweep(0.075, 500.0, 260.0, 30.0, osc_sine))
    write_wav(os.path.join(ASSETS_DIR, "sfx_bounce.wav"), synth_sweep(0.052, 185.0, 110.0, 48.0, osc_sine))
    write_wav(os.path.join(ASSETS_DIR, "sfx_merge_low.wav"), synth_arpeggio([74, 81], 0.042, 0.105, osc_sine, 0.22))
    write_wav(os.path.join(ASSETS_DIR, "sfx_merge_mid.wav"), synth_arpeggio([74, 78, 81], 0.048, 0.135, osc_sine, 0.25))
    write_wav(os.path.join(ASSETS_DIR, "sfx_merge_high.wav"), synth_arpeggio([74, 78, 81, 86], 0.052, 0.175, osc_triangle, 0.25))
    write_wav(os.path.join(ASSETS_DIR, "sfx_king.wav"), synth_arpeggio([74, 78, 81, 85, 86], 0.068, 0.28, osc_triangle, 0.30))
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
