//! Canonical read-only LCF binary parser for RPG Maker 2003 (`RPG_RT.ldb`, `Map*.lmu`).
//!
//! Centralizes decoding of ChipSets, Map tile layers, CommonEvents, MoveRoutes, and System
//! configuration in `project-core` so downstream IR and backend crates do not duplicate LCF parsing.

use crate::lcf_binary::read_varint;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const LOWER_PASSABILITY_COUNT: usize = 162;
pub const UPPER_PASSABILITY_COUNT: usize = 144;
pub const PASS_DOWN: u8 = 0x01;
pub const PASS_LEFT: u8 = 0x02;
pub const PASS_RIGHT: u8 = 0x04;
pub const PASS_UP: u8 = 0x08;
pub const PASS_ABOVE: u8 = 0x10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedChipset {
    pub id: u32,
    pub name: String,
    pub chipset_name: String,
    pub terrain_data: Vec<u16>,
    pub lower_masks: Vec<u8>,
    pub upper_masks: Vec<u8>,
    pub animation_type: u32,
    pub animation_speed: u32,
    pub unknown_chunks: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedMapLayers {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub chipset_id: u32,
    pub scroll_type: i32,
    pub lower_layer: Vec<u32>,
    pub upper_layer: Vec<u32>,
    pub unknown_chunks: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedEventCommand {
    pub code: i32,
    pub indent: i32,
    pub text: String,
    pub parameters: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedCommonEvent {
    pub id: u32,
    pub name: String,
    /// RM2K3 trigger: 0 = Call, 1 = Autorun, 2 = Parallel.
    pub trigger: u32,
    pub switch_flag: bool,
    pub switch_id: u32,
    pub commands: Vec<ParsedEventCommand>,
    pub unknown_chunks: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedMoveCommand {
    pub code: u32,
    pub string_param: String,
    pub parameters: Vec<i32>,
    pub known: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedMoveRoute {
    pub commands: Vec<ParsedMoveCommand>,
    pub repeat: bool,
    pub skippable: bool,
    pub unknown_chunks: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedMusic {
    pub name: String,
    pub fadein: u32,
    pub volume: u32,
    pub tempo: u32,
    pub balance: u32,
}

impl Default for ParsedMusic {
    fn default() -> Self {
        Self {
            name: "(OFF)".to_owned(),
            fadein: 0,
            volume: 100,
            tempo: 100,
            balance: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedSound {
    pub name: String,
    pub volume: u32,
    pub tempo: u32,
    pub balance: u32,
}

impl Default for ParsedSound {
    fn default() -> Self {
        Self {
            name: "(OFF)".to_owned(),
            volume: 100,
            tempo: 100,
            balance: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedSystem {
    pub ldb_id: u32,
    pub boat_name: String,
    pub ship_name: String,
    pub airship_name: String,
    pub title_name: String,
    pub gameover_name: String,
    pub system_name: String,
    pub system2_name: String,
    pub party: Vec<u32>,
    pub menu_commands: Vec<u16>,
    pub title_music: ParsedMusic,
    pub battle_music: ParsedMusic,
    pub battle_end_music: ParsedMusic,
    pub inn_music: ParsedMusic,
    pub cursor_se: ParsedSound,
    pub decision_se: ParsedSound,
    pub cancel_se: ParsedSound,
    pub buzzer_se: ParsedSound,
    pub message_stretch: u32,
    pub font_id: u32,
    pub unknown_chunks: Vec<u32>,
}

impl Default for ParsedSystem {
    fn default() -> Self {
        Self {
            ldb_id: 2003,
            boat_name: String::new(),
            ship_name: String::new(),
            airship_name: String::new(),
            title_name: String::new(),
            gameover_name: String::new(),
            system_name: String::new(),
            system2_name: String::new(),
            party: vec![1],
            menu_commands: Vec::new(),
            title_music: ParsedMusic::default(),
            battle_music: ParsedMusic::default(),
            battle_end_music: ParsedMusic::default(),
            inn_music: ParsedMusic::default(),
            cursor_se: ParsedSound::default(),
            decision_se: ParsedSound::default(),
            cancel_se: ParsedSound::default(),
            buzzer_se: ParsedSound::default(),
            message_stretch: 0,
            font_id: 0,
            unknown_chunks: Vec::new(),
        }
    }
}

fn read_u32(buf: &[u8], pos: &mut usize) -> Result<u32, String> {
    read_varint(buf, pos, buf.len())
        .map_err(|err| format!("{} at offset {}: {}", err.code, err.offset, err.message))
}

fn read_i32_ber(buf: &[u8], pos: &mut usize) -> Result<i32, String> {
    read_u32(buf, pos).map(|v| v as i32)
}

fn read_chunks<'a>(buf: &'a [u8], pos: &mut usize) -> Result<Vec<(u32, &'a [u8])>, String> {
    let mut chunks = Vec::new();
    while *pos < buf.len() {
        let tag = read_u32(buf, pos)?;
        if tag == 0 {
            break;
        }
        let len = read_u32(buf, pos)? as usize;
        let end = pos
            .checked_add(len)
            .ok_or_else(|| "LCF chunk length overflow".to_owned())?;
        let slice = buf
            .get(*pos..end)
            .ok_or_else(|| format!("LCF chunk {tag:#x} exceeds buffer (len={len})"))?;
        *pos = end;
        chunks.push((tag, slice));
    }
    Ok(chunks)
}

fn skip_lcf_header<'a>(
    buf: &'a [u8],
    expected_prefix: Option<&str>,
) -> Result<(usize, &'a [u8]), String> {
    let mut pos = 0usize;
    let len = read_u32(buf, &mut pos)? as usize;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| "LCF header length overflow".to_owned())?;
    let header = buf
        .get(pos..end)
        .ok_or_else(|| "LCF header exceeds buffer".to_owned())?;
    if let Some(prefix) = expected_prefix
        && header != prefix.as_bytes()
    {
        return Err(format!(
            "unexpected LCF header '{}', expected '{prefix}'",
            String::from_utf8_lossy(header)
        ));
    }
    Ok((end, header))
}

fn decode_u32_scalar(bytes: &[u8]) -> Result<u32, String> {
    let mut pos = 0usize;
    read_u32(bytes, &mut pos)
}

fn decode_bool_scalar(bytes: &[u8]) -> Result<bool, String> {
    Ok(decode_u32_scalar(bytes)? != 0)
}

fn decode_u16_le_vec(bytes: &[u8]) -> Result<Vec<u16>, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(format!(
            "odd byte length {} while decoding u16-LE array",
            bytes.len()
        ));
    }
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[lo, hi]| u16::from_le_bytes([lo, hi]))
        .collect())
}

fn decode_string_lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn parse_music(bytes: &[u8]) -> Result<ParsedMusic, String> {
    let mut pos = 0usize;
    let chunks = read_chunks(bytes, &mut pos)?;
    let mut music = ParsedMusic::default();
    for (tag, payload) in chunks {
        match tag {
            0x01 => music.name = decode_string_lossy(payload),
            0x02 => music.fadein = decode_u32_scalar(payload)?,
            0x03 => music.volume = decode_u32_scalar(payload)?,
            0x04 => music.tempo = decode_u32_scalar(payload)?,
            0x05 => music.balance = decode_u32_scalar(payload)?,
            _ => {}
        }
    }
    Ok(music)
}

fn parse_sound(bytes: &[u8]) -> Result<ParsedSound, String> {
    let mut pos = 0usize;
    let chunks = read_chunks(bytes, &mut pos)?;
    let mut sound = ParsedSound::default();
    for (tag, payload) in chunks {
        match tag {
            0x01 => sound.name = decode_string_lossy(payload),
            0x03 => sound.volume = decode_u32_scalar(payload)?,
            0x04 => sound.tempo = decode_u32_scalar(payload)?,
            0x05 => sound.balance = decode_u32_scalar(payload)?,
            _ => {}
        }
    }
    Ok(sound)
}

fn parse_event_commands(bytes: &[u8]) -> Result<Vec<ParsedEventCommand>, String> {
    let mut pos = 0usize;
    let mut commands = Vec::new();
    while pos < bytes.len() {
        let code = read_i32_ber(bytes, &mut pos)?;
        let indent = read_i32_ber(bytes, &mut pos)?;
        let str_len = read_u32(bytes, &mut pos)? as usize;
        let str_end = pos
            .checked_add(str_len)
            .ok_or_else(|| "event command string length overflow".to_owned())?;
        let str_slice = bytes
            .get(pos..str_end)
            .ok_or_else(|| "event command string exceeds buffer".to_owned())?;
        let text = decode_string_lossy(str_slice);
        pos = str_end;
        let param_count = read_u32(bytes, &mut pos)? as usize;
        let mut parameters = Vec::with_capacity(param_count.min(64));
        for _ in 0..param_count {
            parameters.push(read_i32_ber(bytes, &mut pos)?);
        }
        commands.push(ParsedEventCommand {
            code,
            indent,
            text,
            parameters,
        });
        if code == 0 && indent == 0 && pos >= bytes.len() {
            break;
        }
    }
    Ok(commands)
}

/// Parses `ChipSet` records (`0x14` in `RPG_RT.ldb`) in read-only mode.
pub fn parse_ldb_chipsets(ldb_bytes: &[u8]) -> Result<BTreeMap<u32, ParsedChipset>, String> {
    let (mut pos, _) = skip_lcf_header(ldb_bytes, Some("LcfDataBase"))?;
    let root_chunks = read_chunks(ldb_bytes, &mut pos)?;
    let mut chipsets = BTreeMap::new();

    for (tag, payload) in root_chunks {
        if tag != 0x14 {
            continue;
        }
        let mut cpos = 0usize;
        let count = read_u32(payload, &mut cpos)?;
        for _ in 0..count {
            let id = read_u32(payload, &mut cpos)?;
            let fields = read_chunks(payload, &mut cpos)?;
            let mut upper_masks = vec![0x0f; UPPER_PASSABILITY_COUNT];
            upper_masks[0] = PASS_ABOVE | PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP;
            let mut spec = ParsedChipset {
                id,
                name: String::new(),
                chipset_name: String::new(),
                terrain_data: vec![1; LOWER_PASSABILITY_COUNT],
                lower_masks: vec![0x0f; LOWER_PASSABILITY_COUNT],
                upper_masks,
                animation_type: 0,
                animation_speed: 0,
                unknown_chunks: Vec::new(),
            };
            for (ftag, fval) in fields {
                match ftag {
                    0x01 => spec.name = decode_string_lossy(fval),
                    0x02 => spec.chipset_name = decode_string_lossy(fval),
                    0x03 => spec.terrain_data = decode_u16_le_vec(fval)?,
                    0x04 => spec.lower_masks = fval.to_vec(),
                    0x05 => spec.upper_masks = fval.to_vec(),
                    0x0b => spec.animation_type = decode_u32_scalar(fval)?,
                    0x0c => spec.animation_speed = decode_u32_scalar(fval)?,
                    other => spec.unknown_chunks.push(other),
                }
            }
            chipsets.insert(id, spec);
        }
    }

    Ok(chipsets)
}

/// Parses `Map*.lmu` dimensions, chipset_id, `scroll_type`, `lower_layer`, and `upper_layer`.
pub fn parse_lmu_map_layers(
    lmu_bytes: &[u8],
    map_id: u32,
    map_name: &str,
) -> Result<ParsedMapLayers, String> {
    let (mut pos, _) = skip_lcf_header(lmu_bytes, Some("LcfMapUnit"))?;
    let chunks = read_chunks(lmu_bytes, &mut pos)?;
    let mut width = 20u32;
    let mut height = 15u32;
    let mut chipset_id = 1u32;
    let mut scroll_type = 0i32;
    let mut lower_layer = Vec::new();
    let mut upper_layer = Vec::new();
    let mut unknown_chunks = Vec::new();

    for (tag, payload) in chunks {
        match tag {
            0x01 => chipset_id = decode_u32_scalar(payload)?,
            0x02 => width = decode_u32_scalar(payload)?,
            0x03 => height = decode_u32_scalar(payload)?,
            0x0b => scroll_type = decode_u32_scalar(payload)? as i32,
            0x47 => {
                lower_layer = decode_u16_le_vec(payload)?
                    .into_iter()
                    .map(u32::from)
                    .collect();
            }
            0x48 => {
                upper_layer = decode_u16_le_vec(payload)?
                    .into_iter()
                    .map(u32::from)
                    .collect();
            }
            0x1f..=0x2a | 0x51 | 0x5b => {
                // Known RM2K3 LcfMapUnit chunks (parallax, events, save_count) handled elsewhere.
            }
            other => unknown_chunks.push(other),
        }
    }

    let expected = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| format!("Map {map_id} dimensions {width}x{height} overflow"))?;
    if lower_layer.len() != expected {
        return Err(format!(
            "Map {map_id} lower_layer length {} != width*height ({expected})",
            lower_layer.len()
        ));
    }
    if upper_layer.len() != expected {
        return Err(format!(
            "Map {map_id} upper_layer length {} != width*height ({expected})",
            upper_layer.len()
        ));
    }

    Ok(ParsedMapLayers {
        id: map_id,
        name: map_name.to_owned(),
        width,
        height,
        chipset_id,
        scroll_type,
        lower_layer,
        upper_layer,
        unknown_chunks,
    })
}

/// Parses `CommonEvent` records (`0x19` in `RPG_RT.ldb`) in read-only mode.
pub fn parse_ldb_common_events(ldb_bytes: &[u8]) -> Result<Vec<ParsedCommonEvent>, String> {
    let (mut pos, _) = skip_lcf_header(ldb_bytes, Some("LcfDataBase"))?;
    let root_chunks = read_chunks(ldb_bytes, &mut pos)?;
    let mut events = Vec::new();

    for (tag, payload) in root_chunks {
        if tag != 0x19 {
            continue;
        }
        let mut cpos = 0usize;
        let count = read_u32(payload, &mut cpos)?;
        for _ in 0..count {
            let id = read_u32(payload, &mut cpos)?;
            let fields = read_chunks(payload, &mut cpos)?;
            let mut ce = ParsedCommonEvent {
                id,
                name: String::new(),
                trigger: 0,
                switch_flag: false,
                switch_id: 1,
                commands: Vec::new(),
                unknown_chunks: Vec::new(),
            };
            for (ftag, fval) in fields {
                match ftag {
                    0x01 => ce.name = decode_string_lossy(fval),
                    0x0b => ce.trigger = decode_u32_scalar(fval)?,
                    0x0c => ce.switch_flag = decode_bool_scalar(fval)?,
                    0x0d => ce.switch_id = decode_u32_scalar(fval)?,
                    0x15 => {} // event_commands_size (redundant with 0x16 payload len)
                    0x16 => ce.commands = parse_event_commands(fval)?,
                    other => ce.unknown_chunks.push(other),
                }
            }
            events.push(ce);
        }
    }

    events.sort_by_key(|e| e.id);
    Ok(events)
}

/// Parses an RM2K3 `MoveRoute` LCF chunk payload (`0x0b`, `0x0c`, `0x15`, `0x16`).
pub fn parse_move_route_bytes(bytes: &[u8]) -> Result<ParsedMoveRoute, String> {
    let mut pos = 0usize;
    let chunks = read_chunks(bytes, &mut pos)?;
    let mut route = ParsedMoveRoute {
        commands: Vec::new(),
        repeat: true,
        skippable: false,
        unknown_chunks: Vec::new(),
    };
    for (tag, payload) in chunks {
        match tag {
            0x0b => {} // move_commands_size
            0x0c => route.commands = parse_move_commands(payload)?,
            0x15 => route.repeat = decode_bool_scalar(payload)?,
            0x16 => route.skippable = decode_bool_scalar(payload)?,
            other => route.unknown_chunks.push(other),
        }
    }
    Ok(route)
}

/// Parses the packed RM2K3 `MoveCommand` byte stream inside `MoveRoute` chunk `0x0c`.
pub fn parse_move_commands(bytes: &[u8]) -> Result<Vec<ParsedMoveCommand>, String> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos < bytes.len() {
        let code = read_u32(bytes, &mut pos)?;
        let (string_param, parameters, known) = match code {
            0..=31 | 36..=44 => (String::new(), Vec::new(), true),
            32 | 33 => {
                // SwitchOn / SwitchOff: 1 varint switch_id
                let sw = read_i32_ber(bytes, &mut pos)?;
                (String::new(), vec![sw], true)
            }
            34 => {
                // ChangeGraphic: str_len + string + character_index
                let slen = read_u32(bytes, &mut pos)? as usize;
                let send = pos
                    .checked_add(slen)
                    .ok_or_else(|| "MoveCommand ChangeGraphic string overflow".to_owned())?;
                let sbytes = bytes
                    .get(pos..send)
                    .ok_or_else(|| "MoveCommand ChangeGraphic string truncated".to_owned())?;
                pos = send;
                let idx = read_i32_ber(bytes, &mut pos)?;
                (decode_string_lossy(sbytes), vec![idx], true)
            }
            35 => {
                // PlaySoundEffect: str_len + string + volume + tempo + balance
                let slen = read_u32(bytes, &mut pos)? as usize;
                let send = pos
                    .checked_add(slen)
                    .ok_or_else(|| "MoveCommand PlaySE string overflow".to_owned())?;
                let sbytes = bytes
                    .get(pos..send)
                    .ok_or_else(|| "MoveCommand PlaySE string truncated".to_owned())?;
                pos = send;
                let vol = read_i32_ber(bytes, &mut pos)?;
                let tempo = read_i32_ber(bytes, &mut pos)?;
                let bal = read_i32_ber(bytes, &mut pos)?;
                (decode_string_lossy(sbytes), vec![vol, tempo, bal], true)
            }
            _ => (String::new(), Vec::new(), false),
        };
        out.push(ParsedMoveCommand {
            code,
            string_param,
            parameters,
            known,
        });
    }
    Ok(out)
}

/// Parses the `System` object (`0x16` in `RPG_RT.ldb`) in read-only mode.
pub fn parse_ldb_system(ldb_bytes: &[u8]) -> Result<ParsedSystem, String> {
    let (mut pos, _) = skip_lcf_header(ldb_bytes, Some("LcfDataBase"))?;
    let root_chunks = read_chunks(ldb_bytes, &mut pos)?;
    let mut sys = ParsedSystem::default();

    for (tag, payload) in root_chunks {
        if tag != 0x16 {
            continue;
        }
        let mut spos = 0usize;
        let fields = read_chunks(payload, &mut spos)?;
        for (ftag, fval) in fields {
            match ftag {
                0x0a => sys.ldb_id = decode_u32_scalar(fval)?,
                0x0b => sys.boat_name = decode_string_lossy(fval),
                0x0c => sys.ship_name = decode_string_lossy(fval),
                0x0d => sys.airship_name = decode_string_lossy(fval),
                0x11 => sys.title_name = decode_string_lossy(fval),
                0x12 => sys.gameover_name = decode_string_lossy(fval),
                0x13 => sys.system_name = decode_string_lossy(fval),
                0x14 => sys.system2_name = decode_string_lossy(fval),
                0x16 => {
                    sys.party = decode_u16_le_vec(fval)?
                        .into_iter()
                        .map(u32::from)
                        .collect();
                }
                0x1b => sys.menu_commands = decode_u16_le_vec(fval)?,
                0x1f => sys.title_music = parse_music(fval)?,
                0x20 => sys.battle_music = parse_music(fval)?,
                0x21 => sys.battle_end_music = parse_music(fval)?,
                0x22 => sys.inn_music = parse_music(fval)?,
                0x29 => sys.cursor_se = parse_sound(fval)?,
                0x2a => sys.decision_se = parse_sound(fval)?,
                0x2b => sys.cancel_se = parse_sound(fval)?,
                0x2c => sys.buzzer_se = parse_sound(fval)?,
                0x47 => sys.message_stretch = decode_u32_scalar(fval)?,
                0x48 => sys.font_id = decode_u32_scalar(fval)?,
                0x0e..=0x10
                | 0x15
                | 0x1a
                | 0x23..=0x26
                | 0x2d..=0x34
                | 0x3d..=0x42
                | 0x51..=0x61 => {
                    // Known RM2K3 System chunks outside current P1 subset.
                }
                other => sys.unknown_chunks.push(other),
            }
        }
    }

    Ok(sys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcf_binary::encode_varint;

    fn chunk(tag: u32, payload: &[u8]) -> Vec<u8> {
        let mut out = encode_varint(tag);
        out.extend(encode_varint(payload.len() as u32));
        out.extend(payload);
        out
    }

    fn ldb_with_chunks(chunks: &[u8]) -> Vec<u8> {
        let mut ldb = encode_varint(11);
        ldb.extend(b"LcfDataBase");
        ldb.extend(chunks);
        ldb.push(0);
        ldb
    }

    #[test]
    fn parses_chipsets_common_events_and_system_with_unknown_chunk_diagnostics() {
        // ChipSet 1 with default masks + unknown chunk 0x7f
        let mut cs_rec = encode_varint(1);
        cs_rec.extend(chunk(0x01, b"Interior"));
        cs_rec.extend(chunk(0x02, b"Interior"));
        cs_rec.extend(chunk(0x7f, &[1, 2]));
        cs_rec.push(0);
        let mut cs_table = encode_varint(1);
        cs_table.extend(cs_rec);

        // CommonEvent 20 with trigger=2 (Parallel), switch_flag=1, switch_id=7, 1 command
        let mut cmd_bytes = encode_varint(10210); // ControlSwitch
        cmd_bytes.extend(encode_varint(0)); // indent
        cmd_bytes.extend(encode_varint(0)); // empty string
        cmd_bytes.extend(encode_varint(2)); // 2 params
        cmd_bytes.extend(encode_varint(7));
        cmd_bytes.extend(encode_varint(0));
        let mut ce_rec = encode_varint(20);
        ce_rec.extend(chunk(0x01, b"GlobalTimer"));
        ce_rec.extend(chunk(0x0b, &encode_varint(2)));
        ce_rec.extend(chunk(0x0c, &encode_varint(1)));
        ce_rec.extend(chunk(0x0d, &encode_varint(7)));
        ce_rec.extend(chunk(0x16, &cmd_bytes));
        ce_rec.push(0);
        let mut ce_table = encode_varint(1);
        ce_table.extend(ce_rec);

        // System with System/System2 names, party [1, 2], battle_music, cursor_se, font_id=1
        let mut bmusic = chunk(0x01, b"Battle1");
        bmusic.extend(chunk(0x03, &encode_varint(90)));
        bmusic.push(0);
        let mut cse = chunk(0x01, b"Cursor1");
        cse.push(0);
        let mut sys_body = chunk(0x13, b"System");
        sys_body.extend(chunk(0x14, b"System2A"));
        sys_body.extend(chunk(0x16, &[1, 0, 2, 0]));
        sys_body.extend(chunk(0x20, &bmusic));
        sys_body.extend(chunk(0x29, &cse));
        sys_body.extend(chunk(0x48, &encode_varint(1)));
        sys_body.push(0);

        let mut root = chunk(0x14, &cs_table);
        root.extend(chunk(0x16, &sys_body));
        root.extend(chunk(0x19, &ce_table));
        let ldb = ldb_with_chunks(&root);

        let chipsets = parse_ldb_chipsets(&ldb).expect("chipsets parse");
        assert_eq!(chipsets[&1].name, "Interior");
        assert_eq!(chipsets[&1].upper_masks[0], 0x1f);
        assert_eq!(chipsets[&1].unknown_chunks, vec![0x7f]);

        let common_events = parse_ldb_common_events(&ldb).expect("common events parse");
        assert_eq!(common_events.len(), 1);
        assert_eq!(common_events[0].id, 20);
        assert_eq!(common_events[0].trigger, 2);
        assert!(common_events[0].switch_flag);
        assert_eq!(common_events[0].switch_id, 7);
        assert_eq!(common_events[0].commands.len(), 1);
        assert_eq!(common_events[0].commands[0].code, 10210);

        let sys = parse_ldb_system(&ldb).expect("system parse");
        assert_eq!(sys.system_name, "System");
        assert_eq!(sys.system2_name, "System2A");
        assert_eq!(sys.party, vec![1, 2]);
        assert_eq!(sys.battle_music.name, "Battle1");
        assert_eq!(sys.battle_music.volume, 90);
        assert_eq!(sys.cursor_se.name, "Cursor1");
        assert_eq!(sys.font_id, 1);
    }

    #[test]
    fn parses_move_route_with_typed_subcommands_and_unknown_opcode() {
        let mut stream = Vec::new();
        stream.extend(encode_varint(0)); // MoveUp
        stream.extend(encode_varint(32)); // SwitchOn
        stream.extend(encode_varint(5)); // switch 5
        stream.extend(encode_varint(34)); // ChangeGraphic
        stream.extend(encode_varint(6));
        stream.extend(b"Actor1");
        stream.extend(encode_varint(2));
        stream.extend(encode_varint(99)); // Unknown move command

        let mut route_bytes = chunk(0x0c, &stream);
        route_bytes.extend(chunk(0x15, &encode_varint(0))); // repeat=false
        route_bytes.extend(chunk(0x16, &encode_varint(1))); // skippable=true
        route_bytes.push(0);

        let route = parse_move_route_bytes(&route_bytes).expect("move route parses");
        assert!(!route.repeat);
        assert!(route.skippable);
        assert_eq!(route.commands.len(), 4);
        assert!(route.commands[0].known && route.commands[0].code == 0);
        assert_eq!(route.commands[1].parameters, vec![5]);
        assert_eq!(route.commands[2].string_param, "Actor1");
        assert_eq!(route.commands[2].parameters, vec![2]);
        assert!(!route.commands[3].known && route.commands[3].code == 99);
    }

    #[test]
    fn rejects_truncated_or_invalid_header_lcf_inputs() {
        assert!(parse_ldb_chipsets(b"\x05WRONG").is_err());
        assert!(parse_lmu_map_layers(b"\x0bLcfDataBase", 1, "Bad").is_err());
        let mut bad_lmu = encode_varint(10);
        bad_lmu.extend(b"LcfMapUnit");
        bad_lmu.extend(chunk(0x02, &encode_varint(2)));
        bad_lmu.extend(chunk(0x03, &encode_varint(2)));
        bad_lmu.extend(chunk(0x47, &[0, 0])); // only 1 tile instead of 4
        bad_lmu.extend(chunk(0x48, &[0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(parse_lmu_map_layers(&bad_lmu, 2, "Trunc").is_err());

        // Odd byte length in u16-LE layer payload must fail closed.
        let mut odd_lmu = encode_varint(10);
        odd_lmu.extend(b"LcfMapUnit");
        odd_lmu.extend(chunk(0x02, &encode_varint(1)));
        odd_lmu.extend(chunk(0x03, &encode_varint(1)));
        odd_lmu.extend(chunk(0x47, &[0, 0, 1]));
        odd_lmu.extend(chunk(0x48, &[0, 0]));
        assert!(parse_lmu_map_layers(&odd_lmu, 3, "Odd").is_err());

        // Truncated varint / chunk payload in LDB must fail closed.
        let mut trunc_ldb = encode_varint(11);
        trunc_ldb.extend(b"LcfDataBase");
        trunc_ldb.extend([0x14, 0x10, 0x01]); // claims 16 bytes, only 1 present
        assert!(parse_ldb_chipsets(&trunc_ldb).is_err());
        assert!(parse_ldb_common_events(&trunc_ldb).is_err());
        assert!(parse_ldb_system(&trunc_ldb).is_err());
    }

    #[test]
    fn parses_real_fixtures_read_only_with_consistent_dimensions() {
        let minimal = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/ci/minimal-lcf");
        let ldb = std::fs::read(minimal.join("RPG_RT.ldb")).expect("minimal ldb");
        let _chipsets = parse_ldb_chipsets(&ldb).expect("minimal chipsets");
        let sys = parse_ldb_system(&ldb).expect("minimal system");
        assert!(!sys.party.is_empty());

        let map1_bytes = std::fs::read(minimal.join("Map0001.lmu")).expect("minimal map1");
        let map1 = parse_lmu_map_layers(&map1_bytes, 1, "Map0001").expect("parse map1");
        assert_eq!(map1.width, 20);
        assert_eq!(map1.height, 15);
        assert_eq!(map1.lower_layer.len(), 300);
        assert_eq!(map1.upper_layer.len(), 300);

        if let Ok(home) = std::env::var("HOME") {
            let qa_fixture = std::path::PathBuf::from(home)
                .join(".local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture");
            if qa_fixture.is_dir() {
                let qa_ldb = std::fs::read(qa_fixture.join("RPG_RT.ldb")).expect("qa ldb");
                let qa_chipsets = parse_ldb_chipsets(&qa_ldb).expect("qa chipsets");
                assert!(!qa_chipsets.is_empty());
                let qa_common = parse_ldb_common_events(&qa_ldb).expect("qa common events");
                assert!(
                    qa_common.iter().any(|ce| ce.id == 20),
                    "QA fixture must expose CommonEvent id=20"
                );
                let qa_sys = parse_ldb_system(&qa_ldb).expect("qa system");
                assert!(!qa_sys.system_name.is_empty());

                for map_id in [2u32, 3u32] {
                    let lmu_path = qa_fixture.join(format!("Map{map_id:04}.lmu"));
                    if lmu_path.is_file() {
                        let bytes = std::fs::read(&lmu_path).expect("qa map bytes");
                        let parsed = parse_lmu_map_layers(&bytes, map_id, "QA")
                            .unwrap_or_else(|e| panic!("Map{map_id:04}.lmu failed: {e}"));
                        assert_eq!(
                            parsed.lower_layer.len(),
                            (parsed.width as usize) * (parsed.height as usize)
                        );
                        assert_eq!(
                            parsed.upper_layer.len(),
                            (parsed.width as usize) * (parsed.height as usize)
                        );
                    }
                }
            }
        }
    }
}
