//! `#![no_std]`, zero-`alloc` OmniBuf Wire Specification v1 DRAFT-1 codec
//! matching `proto/suika/v1/save.proto`.
//!
//! Emits self-describing OmniBuf packets (`Field #0` inline `SchemaMeta` +
//! Prefix-Varint wire tags) so every GBA SRAM save can be inspected directly
//! with the `omnibuf` CLI (blind or schema-aware via `buf build` descriptors)
//! and supports forward/backward Protobuf schema evolution.

use crate::fruits::{MAX_SPAWN_TIER, MAX_TIER};
use crate::save::{SaveData, SavedFruit, SavedRun};
use crate::{BGM_TRACK_COUNT, MAX_FRUITS};

/// Generous fixed stack buffer size for encoding a self-describing `suika.v1.SaveData` packet
/// containing up to 48 fruits + Field #0 schema metadata.
pub const MAX_SAVE_PACKET_LEN: usize = 2048;

// OmniBuf v1 wire types (Spec §3)
const WIRE_UINT: u8 = 0;
const WIRE_SINT: u8 = 1;
const WIRE_BOOL_FALSE: u8 = 2;
const WIRE_BOOL_TRUE: u8 = 3;
const WIRE_FIXED32: u8 = 4;
const WIRE_FIXED64: u8 = 5;
const WIRE_SFIXED32: u8 = 6;
const WIRE_SFIXED64: u8 = 7;
const WIRE_FLOAT32: u8 = 8;
const WIRE_FLOAT64: u8 = 9;
const WIRE_STRING: u8 = 10;
const WIRE_BYTES: u8 = 11;
const WIRE_SUB_MSG: u8 = 12;
const WIRE_ARRAY: u8 = 13;
const WIRE_MAP: u8 = 14;
const WIRE_EXTENDED: u8 = 15;

const MAX_SKIP_DEPTH: usize = 16;

// =============================================================================
// Prefix-Varint & ZigZag Primitives (Spec §2)
// =============================================================================

#[inline]
const fn encode_zigzag(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}

#[inline]
const fn decode_zigzag(u: u64) -> i64 {
    ((u >> 1) as i64) ^ -((u & 1) as i64)
}

struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> Writer<'a> {
    fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn push(&mut self, b: u8) -> Option<()> {
        if self.pos >= self.buf.len() {
            return None;
        }
        self.buf[self.pos] = b;
        self.pos += 1;
        Some(())
    }

    fn push_slice(&mut self, s: &[u8]) -> Option<()> {
        let end = self.pos.checked_add(s.len())?;
        if end > self.buf.len() {
            return None;
        }
        self.buf[self.pos..end].copy_from_slice(s);
        self.pos = end;
        Some(())
    }

    fn push_varint(&mut self, v: u64) -> Option<()> {
        if v <= 127 {
            self.push(((v as u8) << 1) | 1)
        } else if v <= 16_383 {
            let u = ((v as u16) << 2) | 2;
            self.push_slice(&u.to_le_bytes())
        } else if v <= 536_870_911 {
            let u = ((v as u32) << 3) | 4;
            self.push_slice(&u.to_le_bytes())
        } else {
            self.push(0x00)?;
            self.push_slice(&v.to_le_bytes())
        }
    }

    fn push_tag(&mut self, field_num: u32, wire_type: u8) -> Option<()> {
        let tag = ((field_num as u64) << 4) | ((wire_type & 0x0F) as u64);
        self.push_varint(tag)
    }

    fn push_uint(&mut self, field_num: u32, val: u64) -> Option<()> {
        if val == 0 {
            return Some(());
        }
        self.push_tag(field_num, WIRE_UINT)?;
        self.push_varint(val)
    }

    fn push_sint(&mut self, field_num: u32, val: i64) -> Option<()> {
        if val == 0 {
            return Some(());
        }
        self.push_tag(field_num, WIRE_SINT)?;
        self.push_varint(encode_zigzag(val))
    }

    fn push_bool(&mut self, field_num: u32, val: bool) -> Option<()> {
        if !val {
            return Some(());
        }
        self.push_tag(field_num, WIRE_BOOL_TRUE)
    }

    fn push_str_val(&mut self, s: &str) -> Option<()> {
        self.push_varint(s.len() as u64)?;
        self.push_slice(s.as_bytes())
    }

    fn push_string(&mut self, field_num: u32, s: &str) -> Option<()> {
        if s.is_empty() {
            return Some(());
        }
        self.push_tag(field_num, WIRE_STRING)?;
        self.push_str_val(s)
    }

    fn begin_len2(&mut self) -> Option<usize> {
        let len_pos = self.pos;
        self.push_slice(&[0, 0])?;
        Some(len_pos)
    }

    fn finish_len2(&mut self, len_pos: usize) -> Option<()> {
        let body_len = self.pos.checked_sub(len_pos + 2)?;
        if body_len > 16_383 {
            return None;
        }
        let encoded = ((body_len as u16) << 2) | 2;
        self.buf[len_pos..len_pos + 2].copy_from_slice(&encoded.to_le_bytes());
        Some(())
    }

    fn push_submsg<F>(&mut self, field_num: u32, f: F) -> Option<()>
    where
        F: FnOnce(&mut Self) -> Option<()>,
    {
        self.push_tag(field_num, WIRE_SUB_MSG)?;
        let len_pos = self.begin_len2()?;
        f(self)?;
        self.finish_len2(len_pos)
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.buf.len()
    }

    fn read_byte(&mut self) -> Option<u8> {
        let b = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    fn read_exact(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        if end > self.buf.len() {
            return None;
        }
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Some(s)
    }

    fn read_varint(&mut self) -> Option<u64> {
        let b0 = *self.buf.get(self.pos)?;
        match b0.trailing_zeros() {
            0 => {
                self.pos += 1;
                Some((b0 >> 1) as u64)
            }
            1 => {
                let s = self.read_exact(2)?;
                let raw = u16::from_le_bytes([s[0], s[1]]);
                Some((raw >> 2) as u64)
            }
            2 => {
                let s = self.read_exact(4)?;
                let raw = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                Some((raw >> 3) as u64)
            }
            8 => {
                let s = self.read_exact(9)?;
                Some(u64::from_le_bytes([
                    s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8],
                ]))
            }
            _ => None,
        }
    }

    fn read_tag(&mut self) -> Option<(u32, u8)> {
        let raw = self.read_varint()?;
        let wt = (raw & 0x0F) as u8;
        let field_num = (raw >> 4) as u32;
        Some((field_num, wt))
    }

    fn read_len_slice(&mut self) -> Option<&'a [u8]> {
        let len = self.read_varint()? as usize;
        self.read_exact(len)
    }

    fn skip_value(&mut self, wire_type: u8, depth: usize) -> Option<()> {
        if depth > MAX_SKIP_DEPTH {
            return None;
        }
        match wire_type {
            WIRE_UINT | WIRE_SINT => {
                let _ = self.read_varint()?;
                Some(())
            }
            WIRE_BOOL_FALSE | WIRE_BOOL_TRUE => Some(()),
            WIRE_FIXED32 | WIRE_SFIXED32 | WIRE_FLOAT32 => {
                let _ = self.read_exact(4)?;
                Some(())
            }
            WIRE_FIXED64 | WIRE_SFIXED64 | WIRE_FLOAT64 => {
                let _ = self.read_exact(8)?;
                Some(())
            }
            WIRE_STRING | WIRE_BYTES | WIRE_SUB_MSG | WIRE_ARRAY | WIRE_MAP | WIRE_EXTENDED => {
                let _ = self.read_len_slice()?;
                Some(())
            }
            _ => None,
        }
    }
}

// =============================================================================
// Field #0 Inline SchemaMeta (`suika.v1.SaveData`)
// =============================================================================

fn write_fields_map(w: &mut Writer<'_>, entries: &[(u32, &str)]) -> Option<()> {
    w.push_tag(2, WIRE_MAP)?;
    let len_pos = w.begin_len2()?;
    w.push(WIRE_UINT)?;
    w.push(WIRE_STRING)?;
    w.push_varint(entries.len() as u64)?;
    for &(id, name) in entries {
        w.push_varint(id as u64)?;
        w.push_str_val(name)?;
    }
    w.finish_len2(len_pos)
}

fn write_field0_save_data(w: &mut Writer<'_>, include_active_run_child: bool) -> Option<()> {
    w.push_submsg(0, |w| {
        w.push_string(1, "suika.v1.SaveData")?;
        write_fields_map(
            w,
            &[
                (1, "version"),
                (2, "high_score"),
                (3, "total_games"),
                (4, "total_merges"),
                (5, "total_watermelons"),
                (6, "best_combo"),
                (7, "bgm_track"),
                (8, "bgm_muted"),
                (9, "sfx_muted"),
                (10, "active_run"),
            ],
        )?;

        if include_active_run_child {
            w.push_tag(3, WIRE_MAP)?;
            let ch_len = w.begin_len2()?;
            w.push(WIRE_UINT)?;
            w.push(WIRE_SUB_MSG)?;
            w.push_varint(1)?; // 1 child: field 10 (active_run)

            w.push_varint(10)?;
            let run_meta_len = w.begin_len2()?;
            w.push_string(1, "suika.v1.SavedRun")?;
            write_fields_map(
                w,
                &[
                    (1, "fruits"),
                    (2, "current_tier"),
                    (3, "next_tier"),
                    (4, "dropper_x_fp"),
                    (5, "score"),
                    (6, "merges"),
                    (7, "watermelons"),
                    (8, "max_tier"),
                    (9, "drops"),
                    (10, "best_combo"),
                    (11, "rng_state"),
                ],
            )?;

            // SavedRun child: field 1 (fruits -> SavedFruit)
            w.push_tag(3, WIRE_MAP)?;
            let f_ch_len = w.begin_len2()?;
            w.push(WIRE_UINT)?;
            w.push(WIRE_SUB_MSG)?;
            w.push_varint(1)?;

            w.push_varint(1)?;
            let fruit_meta_len = w.begin_len2()?;
            w.push_string(1, "suika.v1.SavedFruit")?;
            write_fields_map(
                w,
                &[
                    (1, "tier"),
                    (2, "x_fp"),
                    (3, "y_fp"),
                    (4, "vx_fp"),
                    (5, "vy_fp"),
                    (6, "angle"),
                    (7, "omega"),
                ],
            )?;
            w.finish_len2(fruit_meta_len)?;
            w.finish_len2(f_ch_len)?;

            w.finish_len2(run_meta_len)?;
            w.finish_len2(ch_len)?;
        }
        Some(())
    })
}

// =============================================================================
// Encode / Decode `suika.v1.SaveData`
// =============================================================================

fn write_saved_fruit_body(w: &mut Writer<'_>, f: &SavedFruit) -> Option<()> {
    w.push_uint(1, f.tier as u64)?;
    w.push_sint(2, f.x_fp as i64)?;
    w.push_sint(3, f.y_fp as i64)?;
    w.push_sint(4, f.vx_fp as i64)?;
    w.push_sint(5, f.vy_fp as i64)?;
    w.push_uint(6, f.angle as u64)?;
    w.push_sint(7, f.omega as i64)
}

fn write_saved_run_body(w: &mut Writer<'_>, run: &SavedRun) -> Option<()> {
    let count = (run.fruit_count as usize).min(MAX_FRUITS);
    if count > 0 {
        w.push_tag(1, WIRE_ARRAY)?;
        let arr_len = w.begin_len2()?;
        w.push(WIRE_SUB_MSG)?;
        w.push_varint(count as u64)?;
        for f in run.fruits.iter().take(count) {
            let elem_len = w.begin_len2()?;
            write_saved_fruit_body(w, f)?;
            w.finish_len2(elem_len)?;
        }
        w.finish_len2(arr_len)?;
    }

    w.push_uint(2, run.current_tier as u64)?;
    w.push_uint(3, run.next_tier as u64)?;
    w.push_sint(4, run.dropper_x_fp as i64)?;
    w.push_uint(5, run.score as u64)?;
    w.push_uint(6, run.merges as u64)?;
    w.push_uint(7, run.watermelons as u64)?;
    w.push_uint(8, run.max_tier as u64)?;
    w.push_uint(9, run.drops as u64)?;
    w.push_uint(10, run.best_combo as u64)?;
    w.push_uint(11, run.rng_state as u64)
}

/// Encodes `SaveData` as a self-describing OmniBuf v1 packet (`Field #0` + payload)
/// conforming to `proto/suika/v1/save.proto`. Returns the written byte length.
pub fn encode_save_data(data: &SaveData, out: &mut [u8]) -> Option<usize> {
    encode_save_data_opts(data, out, true)
}

/// Encodes `SaveData` as an OmniBuf v1 packet, optionally omitting `Field #0`.
pub fn encode_save_data_opts(
    data: &SaveData,
    out: &mut [u8],
    self_describing: bool,
) -> Option<usize> {
    let mut w = Writer::new(out);

    if self_describing {
        write_field0_save_data(&mut w, data.active_run.is_some())?;
    }

    w.push_uint(1, data.version as u64)?;
    w.push_uint(2, data.high_score as u64)?;
    w.push_uint(3, data.total_games as u64)?;
    w.push_uint(4, data.total_merges as u64)?;
    w.push_uint(5, data.total_watermelons as u64)?;
    w.push_uint(6, data.best_combo as u64)?;
    w.push_uint(7, data.bgm_track as u64)?;
    w.push_bool(8, data.bgm_muted)?;
    w.push_bool(9, data.sfx_muted)?;

    if let Some(ref run) = data.active_run {
        w.push_submsg(10, |w| write_saved_run_body(w, run))?;
    }

    Some(w.pos)
}

fn decode_saved_fruit(bytes: &[u8]) -> Option<SavedFruit> {
    let mut r = Reader::new(bytes);
    let mut f = SavedFruit::EMPTY;

    while !r.is_eof() {
        let (field_num, wt) = r.read_tag()?;
        match (field_num, wt) {
            (0, WIRE_SUB_MSG) => {
                let _ = r.read_len_slice()?;
            }
            (1, WIRE_UINT) => f.tier = (r.read_varint()? as u8).min(MAX_TIER),
            (2, WIRE_SINT) => f.x_fp = decode_zigzag(r.read_varint()?) as i32,
            (3, WIRE_SINT) => f.y_fp = decode_zigzag(r.read_varint()?) as i32,
            (4, WIRE_SINT) => f.vx_fp = decode_zigzag(r.read_varint()?) as i32,
            (5, WIRE_SINT) => f.vy_fp = decode_zigzag(r.read_varint()?) as i32,
            (6, WIRE_UINT) => f.angle = r.read_varint()? as u16,
            (7, WIRE_SINT) => f.omega = decode_zigzag(r.read_varint()?) as i16,
            _ => r.skip_value(wt, 0)?,
        }
    }

    Some(f)
}

fn decode_saved_run(bytes: &[u8]) -> Option<SavedRun> {
    let mut r = Reader::new(bytes);
    let mut run = SavedRun {
        fruits: [SavedFruit::EMPTY; MAX_FRUITS],
        fruit_count: 0,
        current_tier: 0,
        next_tier: 0,
        dropper_x_fp: 0,
        score: 0,
        merges: 0,
        watermelons: 0,
        max_tier: 0,
        drops: 0,
        best_combo: 0,
        rng_state: 0,
    };

    while !r.is_eof() {
        let (field_num, wt) = r.read_tag()?;
        match (field_num, wt) {
            (0, WIRE_SUB_MSG) => {
                let _ = r.read_len_slice()?;
            }
            (1, WIRE_ARRAY) => {
                let arr_bytes = r.read_len_slice()?;
                let mut ar = Reader::new(arr_bytes);
                let elem_wt = ar.read_byte()?;
                if elem_wt != WIRE_SUB_MSG {
                    return None;
                }
                let count = ar.read_varint()? as usize;
                let mut stored = 0usize;
                for _ in 0..count {
                    let elem = ar.read_len_slice()?;
                    if stored < MAX_FRUITS {
                        run.fruits[stored] = decode_saved_fruit(elem)?;
                        stored += 1;
                    }
                }
                run.fruit_count = stored as u8;
            }
            (2, WIRE_UINT) => run.current_tier = (r.read_varint()? as u8).min(MAX_SPAWN_TIER),
            (3, WIRE_UINT) => run.next_tier = (r.read_varint()? as u8).min(MAX_SPAWN_TIER),
            (4, WIRE_SINT) => run.dropper_x_fp = decode_zigzag(r.read_varint()?) as i32,
            (5, WIRE_UINT) => run.score = r.read_varint()? as u32,
            (6, WIRE_UINT) => run.merges = r.read_varint()? as u32,
            (7, WIRE_UINT) => run.watermelons = r.read_varint()? as u32,
            (8, WIRE_UINT) => run.max_tier = (r.read_varint()? as u8).min(MAX_TIER),
            (9, WIRE_UINT) => run.drops = r.read_varint()? as u32,
            (10, WIRE_UINT) => run.best_combo = r.read_varint()? as u16,
            (11, WIRE_UINT) => run.rng_state = r.read_varint()? as u32,
            _ => r.skip_value(wt, 0)?,
        }
    }

    Some(run)
}

/// Decodes an OmniBuf v1 packet conforming to `proto/suika/v1/save.proto`
/// (with or without `Field #0`, skipping any unknown future fields).
pub fn decode_save_data(bytes: &[u8]) -> Option<SaveData> {
    let mut r = Reader::new(bytes);
    let mut data = SaveData {
        version: 0,
        high_score: 0,
        total_games: 0,
        total_merges: 0,
        total_watermelons: 0,
        best_combo: 0,
        bgm_track: 0,
        bgm_muted: false,
        sfx_muted: false,
        active_run: None,
    };

    while !r.is_eof() {
        let (field_num, wt) = r.read_tag()?;
        match (field_num, wt) {
            (0, WIRE_SUB_MSG) => {
                let _ = r.read_len_slice()?;
            }
            (1, WIRE_UINT) => data.version = r.read_varint()? as u8,
            (2, WIRE_UINT) => data.high_score = r.read_varint()? as u32,
            (3, WIRE_UINT) => data.total_games = r.read_varint()? as u32,
            (4, WIRE_UINT) => data.total_merges = r.read_varint()? as u32,
            (5, WIRE_UINT) => data.total_watermelons = r.read_varint()? as u32,
            (6, WIRE_UINT) => data.best_combo = r.read_varint()? as u16,
            (7, WIRE_UINT) => data.bgm_track = (r.read_varint()? as u8) % BGM_TRACK_COUNT,
            (8, WIRE_BOOL_FALSE) => data.bgm_muted = false,
            (8, WIRE_BOOL_TRUE) => data.bgm_muted = true,
            (9, WIRE_BOOL_FALSE) => data.sfx_muted = false,
            (9, WIRE_BOOL_TRUE) => data.sfx_muted = true,
            (10, WIRE_SUB_MSG) => {
                let sub = r.read_len_slice()?;
                data.active_run = Some(decode_saved_run(sub)?);
            }
            _ => r.skip_value(wt, 0)?,
        }
    }

    Some(data)
}
