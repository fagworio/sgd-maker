use serde::{Deserialize, Serialize};

const VGM_HEADER_LEN: usize = 0x40;
const YM2612_CLOCK_NTSC: u32 = 7_670_454;
const PSG_CLOCK_NTSC: u32 = 3_579_545;
const SAMPLES_PER_NTSC_FRAME: u32 = 735;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDiagnostic {
    pub code: String,
    pub message: String,
}

/// 4-operator YM2612 FM instrument patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FmPatch {
    pub algorithm: u8,
    pub feedback: u8,
    /// [DT/MUL] for 4 operators (OP1, OP2, OP3, OP4).
    pub dt_mul: [u8; 4],
    /// [TL] total level (0=loudest, 127=silent) for 4 operators.
    pub tl: [u8; 4],
    /// [RS/AR] attack rate.
    pub rs_ar: [u8; 4],
    /// [AM/D1R] decay 1 rate.
    pub am_d1r: [u8; 4],
    /// [D2R] sustain decay rate.
    pub d2r: [u8; 4],
    /// [D1L/RR] sustain level + release rate.
    pub d1l_rr: [u8; 4],
}

impl FmPatch {
    /// Warm brassy RPG lead (Algo 4: two 2-op stacks).
    pub const fn rpg_lead() -> Self {
        Self {
            algorithm: 4,
            feedback: 5,
            dt_mul: [0x01, 0x01, 0x02, 0x01],
            tl: [0x22, 0x10, 0x26, 0x12],
            rs_ar: [0x1F, 0x1C, 0x1F, 0x1B],
            am_d1r: [0x0A, 0x07, 0x0B, 0x07],
            d2r: [0x02, 0x02, 0x03, 0x02],
            d1l_rr: [0x36, 0x27, 0x36, 0x27],
        }
    }

    /// Punchy FM bass (Algo 2 / Algo 0 classic slap/synth bass).
    pub const fn fm_bass() -> Self {
        Self {
            algorithm: 0,
            feedback: 6,
            dt_mul: [0x01, 0x01, 0x01, 0x01],
            tl: [0x24, 0x28, 0x20, 0x0E],
            rs_ar: [0x1F, 0x1F, 0x1F, 0x1E],
            am_d1r: [0x0D, 0x0B, 0x0A, 0x08],
            d2r: [0x04, 0x03, 0x03, 0x03],
            d1l_rr: [0x47, 0x47, 0x37, 0x28],
        }
    }

    /// Soft pad/bell harmony for RPG chords and battle tension.
    pub const fn rpg_pad() -> Self {
        Self {
            algorithm: 5,
            feedback: 3,
            dt_mul: [0x11, 0x02, 0x71, 0x01],
            tl: [0x28, 0x18, 0x1A, 0x18],
            rs_ar: [0x18, 0x14, 0x16, 0x15],
            am_d1r: [0x06, 0x05, 0x06, 0x05],
            d2r: [0x02, 0x02, 0x02, 0x02],
            d1l_rr: [0x25, 0x25, 0x25, 0x25],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteEvent {
    /// MIDI note (e.g. 60 = C4) or None for rest.
    pub midi: Option<u8>,
    /// Duration in NTSC frames (60 frames = 1 second).
    pub frames: u16,
}

impl NoteEvent {
    pub const fn note(midi: u8, frames: u16) -> Self {
        Self {
            midi: Some(midi),
            frames,
        }
    }

    pub const fn rest(frames: u16) -> Self {
        Self { midi: None, frames }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackScore {
    pub name: String,
    pub looping: bool,
    pub fm_lead_patch: FmPatch,
    pub fm_bass_patch: FmPatch,
    pub fm_pad_patch: FmPatch,
    pub fm_lead: Vec<NoteEvent>,
    pub fm_bass: Vec<NoteEvent>,
    pub fm_pad: Vec<NoteEvent>,
    pub psg_arp: Vec<NoteEvent>,
}

fn midi_to_hz(midi: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0)
}

/// Computes `(block, fnum)` for YM2612 at 7.670454 MHz NTSC.
pub fn midi_to_ym2612_fnum(midi: u8) -> (u8, u16) {
    let freq = midi_to_hz(midi.clamp(24, 108));
    for block in 0..=7u8 {
        let shift = 20u32.saturating_sub(u32::from(block));
        let scale = f64::from(1u32 << shift);
        let fnum = ((freq * 144.0 * scale) / f64::from(YM2612_CLOCK_NTSC)).round();
        if (600.0..=1250.0).contains(&fnum) || block == 7 {
            return (block, (fnum as u16).clamp(1, 0x7FF));
        }
    }
    (4, 644)
}

/// Computes 10-bit period divider for SN76489 PSG at 3.579545 MHz NTSC.
pub fn midi_to_psg_divider(midi: u8) -> u16 {
    let freq = midi_to_hz(midi.clamp(45, 108));
    let div = (f64::from(PSG_CLOCK_NTSC) / (32.0 * freq)).round() as u16;
    div.clamp(1, 0x3FF)
}

fn emit_ym_p0(buf: &mut Vec<u8>, reg: u8, val: u8) {
    buf.push(0x52);
    buf.push(reg);
    buf.push(val);
}

fn emit_psg(buf: &mut Vec<u8>, val: u8) {
    buf.push(0x50);
    buf.push(val);
}

fn emit_patch_ch(buf: &mut Vec<u8>, ch: u8, patch: &FmPatch) {
    // Operator register offsets in YM2612: OP1=0, OP3=4, OP2=8, OP4=12
    const OP_OFFSETS: [u8; 4] = [0x00, 0x08, 0x04, 0x0C];
    for (op_idx, &op_off) in OP_OFFSETS.iter().enumerate() {
        let base = ch + op_off;
        emit_ym_p0(buf, 0x30 + base, patch.dt_mul[op_idx]);
        emit_ym_p0(buf, 0x40 + base, patch.tl[op_idx]);
        emit_ym_p0(buf, 0x50 + base, patch.rs_ar[op_idx]);
        emit_ym_p0(buf, 0x60 + base, patch.am_d1r[op_idx]);
        emit_ym_p0(buf, 0x70 + base, patch.d2r[op_idx]);
        emit_ym_p0(buf, 0x80 + base, patch.d1l_rr[op_idx]);
        emit_ym_p0(buf, 0x90 + base, 0x00);
    }
    emit_ym_p0(
        buf,
        0xB0 + ch,
        ((patch.feedback & 0x07) << 3) | (patch.algorithm & 0x07),
    );
    emit_ym_p0(buf, 0xB4 + ch, 0xC0); // L+R stereo output
}

fn total_frames(events: &[NoteEvent]) -> u32 {
    events.iter().map(|e| u32::from(e.frames)).sum()
}

struct TrackCursor<'a> {
    events: &'a [NoteEvent],
    idx: usize,
    rem: u16,
    active_midi: Option<u8>,
}

impl<'a> TrackCursor<'a> {
    fn new(events: &'a [NoteEvent]) -> Self {
        Self {
            events,
            idx: 0,
            rem: 0,
            active_midi: None,
        }
    }
}

/// Compiles a structured `TrackScore` into a deterministic VGM 1.50 binary (`YM2612` + `SN76489`).
pub fn compile_score_to_vgm(score: &TrackScore) -> Vec<u8> {
    let mut vgm = vec![0u8; VGM_HEADER_LEN];

    // Setup patches before the loop point so loops stay compact and glitch-free.
    emit_patch_ch(&mut vgm, 0, &score.fm_lead_patch);
    emit_patch_ch(&mut vgm, 1, &score.fm_bass_patch);
    emit_patch_ch(&mut vgm, 2, &score.fm_pad_patch);
    // Mute all PSG channels initially.
    emit_psg(&mut vgm, 0x9F);
    emit_psg(&mut vgm, 0xBF);
    emit_psg(&mut vgm, 0xDF);
    emit_psg(&mut vgm, 0xFF);

    let loop_byte_offset = vgm.len();

    let max_frames = [
        total_frames(&score.fm_lead),
        total_frames(&score.fm_bass),
        total_frames(&score.fm_pad),
        total_frames(&score.psg_arp),
    ]
    .into_iter()
    .max()
    .unwrap_or(60)
    .max(1);

    let mut cursors = [
        TrackCursor::new(&score.fm_lead),
        TrackCursor::new(&score.fm_bass),
        TrackCursor::new(&score.fm_pad),
    ];
    let mut psg_cursor = TrackCursor::new(&score.psg_arp);

    for _frame in 0..max_frames {
        // Step FM channels 0, 1, 2
        for (ch, cur) in cursors.iter_mut().enumerate() {
            if cur.rem == 0 {
                if cur.idx < cur.events.len() {
                    let ev = cur.events[cur.idx];
                    cur.idx += 1;
                    cur.rem = ev.frames.max(1);
                    if cur.active_midi.is_some() {
                        emit_ym_p0(&mut vgm, 0x28, ch as u8);
                    }
                    if let Some(midi) = ev.midi {
                        let (block, fnum) = midi_to_ym2612_fnum(midi);
                        let msb = ((block & 0x07) << 3) | ((fnum >> 8) as u8 & 0x07);
                        let lsb = (fnum & 0xFF) as u8;
                        emit_ym_p0(&mut vgm, 0xA4 + ch as u8, msb);
                        emit_ym_p0(&mut vgm, 0xA0 + ch as u8, lsb);
                        emit_ym_p0(&mut vgm, 0x28, 0xF0 | ch as u8);
                    }
                    cur.active_midi = ev.midi;
                } else if cur.active_midi.take().is_some() {
                    emit_ym_p0(&mut vgm, 0x28, ch as u8);
                }
            }
            if cur.rem == 2 && cur.active_midi.is_some() {
                // Short gate release before next note attack
                emit_ym_p0(&mut vgm, 0x28, ch as u8);
                cur.active_midi = None;
            }
            cur.rem = cur.rem.saturating_sub(1);
        }

        // Step PSG channel 0
        if psg_cursor.rem == 0 {
            if psg_cursor.idx < psg_cursor.events.len() {
                let ev = psg_cursor.events[psg_cursor.idx];
                psg_cursor.idx += 1;
                psg_cursor.rem = ev.frames.max(1);
                if let Some(midi) = ev.midi {
                    let div = midi_to_psg_divider(midi);
                    emit_psg(&mut vgm, 0x80 | (div as u8 & 0x0F));
                    emit_psg(&mut vgm, ((div >> 4) & 0x3F) as u8);
                    emit_psg(&mut vgm, 0x93); // attenuation 3 (balanced under FM)
                } else {
                    emit_psg(&mut vgm, 0x9F);
                }
                psg_cursor.active_midi = ev.midi;
            } else if psg_cursor.active_midi.take().is_some() {
                emit_psg(&mut vgm, 0x9F);
            }
        }
        psg_cursor.rem = psg_cursor.rem.saturating_sub(1);

        // Wait 1 NTSC frame (60 Hz)
        vgm.push(0x62);
    }

    // End keys cleanly before loop/end
    for ch in 0..3u8 {
        emit_ym_p0(&mut vgm, 0x28, ch);
    }
    emit_psg(&mut vgm, 0x9F);
    vgm.push(0x66);

    let total_samples = max_frames * SAMPLES_PER_NTSC_FRAME;
    let eof_offset = (vgm.len() - 4) as u32;
    let (loop_offset_rel, loop_samples) = if score.looping {
        ((loop_byte_offset - 0x1C) as u32, total_samples)
    } else {
        (0, 0)
    };

    vgm[0x00..0x04].copy_from_slice(b"Vgm ");
    vgm[0x04..0x08].copy_from_slice(&eof_offset.to_le_bytes());
    vgm[0x08..0x0C].copy_from_slice(&0x0000_0150u32.to_le_bytes());
    vgm[0x0C..0x10].copy_from_slice(&PSG_CLOCK_NTSC.to_le_bytes());
    vgm[0x18..0x1C].copy_from_slice(&total_samples.to_le_bytes());
    vgm[0x1C..0x20].copy_from_slice(&loop_offset_rel.to_le_bytes());
    vgm[0x20..0x24].copy_from_slice(&loop_samples.to_le_bytes());
    vgm[0x24..0x28].copy_from_slice(&60u32.to_le_bytes());
    vgm[0x28..0x2A].copy_from_slice(&0x0009u16.to_le_bytes());
    vgm[0x2A] = 16;
    vgm[0x2C..0x30].copy_from_slice(&YM2612_CLOCK_NTSC.to_le_bytes());
    vgm[0x34..0x38].copy_from_slice(&((VGM_HEADER_LEN - 0x34) as u32).to_le_bytes());

    vgm
}

/// Town / field exploration theme (4 bars, A minor / C major adventure motif, loops seamlessly).
pub fn default_explore_score() -> TrackScore {
    TrackScore {
        name: "ExploreTheme".to_string(),
        looping: true,
        fm_lead_patch: FmPatch::rpg_lead(),
        fm_bass_patch: FmPatch::fm_bass(),
        fm_pad_patch: FmPatch::rpg_pad(),
        fm_lead: vec![
            NoteEvent::note(69, 24),
            NoteEvent::note(72, 24),
            NoteEvent::note(76, 24),
            NoteEvent::note(79, 24),
            NoteEvent::note(76, 24),
            NoteEvent::note(74, 24),
            NoteEvent::note(72, 48),
            NoteEvent::note(67, 24),
            NoteEvent::note(71, 24),
            NoteEvent::note(74, 24),
            NoteEvent::note(76, 24),
            NoteEvent::note(74, 24),
            NoteEvent::note(71, 24),
            NoteEvent::note(69, 48),
        ],
        fm_bass: vec![
            NoteEvent::note(45, 48),
            NoteEvent::note(45, 48),
            NoteEvent::note(41, 48),
            NoteEvent::note(48, 48),
            NoteEvent::note(43, 48),
            NoteEvent::note(43, 48),
            NoteEvent::note(40, 48),
            NoteEvent::note(45, 48),
        ],
        fm_pad: vec![
            NoteEvent::note(57, 96),
            NoteEvent::note(60, 96),
            NoteEvent::note(59, 96),
            NoteEvent::note(57, 96),
        ],
        psg_arp: vec![
            NoteEvent::note(76, 12),
            NoteEvent::note(81, 12),
            NoteEvent::note(84, 12),
            NoteEvent::note(81, 12),
            NoteEvent::note(76, 12),
            NoteEvent::note(81, 12),
            NoteEvent::note(84, 12),
            NoteEvent::note(81, 12),
            NoteEvent::note(77, 12),
            NoteEvent::note(81, 12),
            NoteEvent::note(84, 12),
            NoteEvent::note(81, 12),
            NoteEvent::note(72, 12),
            NoteEvent::note(76, 12),
            NoteEvent::note(79, 12),
            NoteEvent::note(76, 12),
            NoteEvent::note(74, 12),
            NoteEvent::note(79, 12),
            NoteEvent::note(83, 12),
            NoteEvent::note(79, 12),
            NoteEvent::note(74, 12),
            NoteEvent::note(79, 12),
            NoteEvent::note(83, 12),
            NoteEvent::note(79, 12),
            NoteEvent::note(76, 12),
            NoteEvent::note(79, 12),
            NoteEvent::note(83, 12),
            NoteEvent::note(79, 12),
            NoteEvent::note(76, 12),
            NoteEvent::note(81, 12),
            NoteEvent::note(84, 12),
            NoteEvent::note(81, 12),
        ],
    }
}

/// High-energy ATB battle theme (driving FM bassline + urgent melody + PSG ostinato).
pub fn default_battle_score() -> TrackScore {
    TrackScore {
        name: "BattleTheme".to_string(),
        looping: true,
        fm_lead_patch: FmPatch::rpg_lead(),
        fm_bass_patch: FmPatch::fm_bass(),
        fm_pad_patch: FmPatch::rpg_pad(),
        fm_lead: vec![
            NoteEvent::note(76, 16),
            NoteEvent::note(76, 8),
            NoteEvent::note(79, 16),
            NoteEvent::note(78, 8),
            NoteEvent::note(76, 16),
            NoteEvent::note(74, 16),
            NoteEvent::note(72, 16),
            NoteEvent::note(74, 16),
            NoteEvent::note(76, 16),
            NoteEvent::note(79, 16),
            NoteEvent::note(81, 16),
            NoteEvent::note(83, 16),
            NoteEvent::note(79, 24),
            NoteEvent::note(76, 24),
        ],
        fm_bass: vec![
            NoteEvent::note(40, 12),
            NoteEvent::note(40, 12),
            NoteEvent::note(52, 12),
            NoteEvent::note(40, 12),
            NoteEvent::note(43, 12),
            NoteEvent::note(43, 12),
            NoteEvent::note(55, 12),
            NoteEvent::note(43, 12),
            NoteEvent::note(45, 12),
            NoteEvent::note(45, 12),
            NoteEvent::note(57, 12),
            NoteEvent::note(45, 12),
            NoteEvent::note(47, 12),
            NoteEvent::note(47, 12),
            NoteEvent::note(59, 12),
            NoteEvent::note(47, 12),
        ],
        fm_pad: vec![
            NoteEvent::note(64, 48),
            NoteEvent::note(67, 48),
            NoteEvent::note(69, 48),
            NoteEvent::note(71, 48),
        ],
        psg_arp: vec![
            NoteEvent::note(64, 8),
            NoteEvent::note(71, 8),
            NoteEvent::note(76, 8),
            NoteEvent::note(64, 8),
            NoteEvent::note(71, 8),
            NoteEvent::note(76, 8),
            NoteEvent::note(67, 8),
            NoteEvent::note(74, 8),
            NoteEvent::note(79, 8),
            NoteEvent::note(67, 8),
            NoteEvent::note(74, 8),
            NoteEvent::note(79, 8),
            NoteEvent::note(69, 8),
            NoteEvent::note(76, 8),
            NoteEvent::note(81, 8),
            NoteEvent::note(69, 8),
            NoteEvent::note(76, 8),
            NoteEvent::note(81, 8),
            NoteEvent::note(71, 8),
            NoteEvent::note(78, 8),
            NoteEvent::note(83, 8),
            NoteEvent::note(71, 8),
            NoteEvent::note(78, 8),
            NoteEvent::note(83, 8),
        ],
    }
}

/// Short non-looping RPG victory fanfare.
pub fn default_victory_score() -> TrackScore {
    TrackScore {
        name: "VictoryFanfare".to_string(),
        looping: false,
        fm_lead_patch: FmPatch::rpg_lead(),
        fm_bass_patch: FmPatch::fm_bass(),
        fm_pad_patch: FmPatch::rpg_pad(),
        fm_lead: vec![
            NoteEvent::note(72, 12),
            NoteEvent::note(72, 12),
            NoteEvent::note(72, 12),
            NoteEvent::note(72, 36),
            NoteEvent::note(68, 24),
            NoteEvent::note(70, 24),
            NoteEvent::note(72, 48),
        ],
        fm_bass: vec![
            NoteEvent::note(48, 36),
            NoteEvent::note(48, 36),
            NoteEvent::note(44, 24),
            NoteEvent::note(46, 24),
            NoteEvent::note(48, 48),
        ],
        fm_pad: vec![
            NoteEvent::note(60, 72),
            NoteEvent::note(56, 24),
            NoteEvent::note(58, 24),
            NoteEvent::note(60, 48),
        ],
        psg_arp: vec![
            NoteEvent::note(84, 12),
            NoteEvent::note(84, 12),
            NoteEvent::note(84, 12),
            NoteEvent::note(88, 36),
            NoteEvent::note(80, 24),
            NoteEvent::note(82, 24),
            NoteEvent::note(84, 48),
        ],
    }
}

/// Minimal read-only Standard MIDI File (`MThd`) note-on extractor for RM2K3 BGM conversion preview.
/// Never reads proprietary files silently; validates header and emits explicit diagnostics on error.
pub fn parse_smf_note_preview(bytes: &[u8]) -> Result<Vec<u8>, AudioDiagnostic> {
    if bytes.len() < 14 || &bytes[0..4] != b"MThd" {
        return Err(AudioDiagnostic {
            code: "INVALID_SMF_HEADER".to_string(),
            message: "Expected Standard MIDI File header (MThd)".to_string(),
        });
    }
    let mut notes = Vec::new();
    let mut pos = 14usize;
    while pos + 8 <= bytes.len() {
        let tag = &bytes[pos..pos + 4];
        let len = u32::from_be_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        pos += 8;
        let end = pos.saturating_add(len).min(bytes.len());
        if tag == b"MTrk" {
            let track = &bytes[pos..end];
            let mut i = 0usize;
            while i < track.len() {
                // skip VLQ delta-time
                while i < track.len() && (track[i] & 0x80) != 0 {
                    i += 1;
                }
                i += 1;
                if i >= track.len() {
                    break;
                }
                let st = track[i];
                i += 1;
                if (st & 0xF0) == 0x90 && i + 1 < track.len() {
                    let note = track[i];
                    let vel = track[i + 1];
                    i += 2;
                    if vel > 0 {
                        notes.push(note);
                    }
                } else if (st & 0xF0) == 0xC0 || (st & 0xF0) == 0xD0 {
                    i = i.saturating_add(1);
                } else if st == 0xFF && i + 1 < track.len() {
                    let meta_len = track[i + 1] as usize;
                    i = i.saturating_add(2 + meta_len);
                } else if (st & 0x80) != 0 {
                    i = i.saturating_add(2);
                }
            }
        }
        pos = end;
    }
    if notes.is_empty() {
        return Err(AudioDiagnostic {
            code: "SMF_NO_NOTES".to_string(),
            message: "No MIDI Note-On events found in MTrk chunks".to_string(),
        });
    }
    Ok(notes)
}
