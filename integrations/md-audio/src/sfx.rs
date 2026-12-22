use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SfxKind {
    Cursor,
    Confirm,
    Cancel,
    Attack,
    Skill,
    Heal,
    Save,
    Load,
    Error,
}

impl SfxKind {
    pub fn filename(self) -> &'static str {
        match self {
            Self::Cursor => "sfx_cursor.wav",
            Self::Confirm => "sfx_confirm.wav",
            Self::Cancel => "sfx_cancel.wav",
            Self::Attack => "sfx_attack.wav",
            Self::Skill => "sfx_skill.wav",
            Self::Heal => "sfx_heal.wav",
            Self::Save => "sfx_save.wav",
            Self::Load => "sfx_load.wav",
            Self::Error => "sfx_error.wav",
        }
    }

    pub fn symbol_name(self) -> &'static str {
        match self {
            Self::Cursor => "sfx_cursor",
            Self::Confirm => "sfx_confirm",
            Self::Cancel => "sfx_cancel",
            Self::Attack => "sfx_attack",
            Self::Skill => "sfx_skill",
            Self::Heal => "sfx_heal",
            Self::Save => "sfx_save",
            Self::Load => "sfx_load",
            Self::Error => "sfx_error",
        }
    }
}

/// Generates a deterministic mono 16-bit PCM WAV file at 22050 Hz for SGDK `rescomp` (`XGM2 13300`).
pub fn generate_sfx_wav(kind: SfxKind) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 22050;
    let duration_ms: u32 = match kind {
        SfxKind::Cursor => 55,
        SfxKind::Confirm => 120,
        SfxKind::Cancel => 110,
        SfxKind::Attack => 160,
        SfxKind::Skill => 220,
        SfxKind::Heal => 240,
        SfxKind::Save => 250,
        SfxKind::Load => 250,
        SfxKind::Error => 160,
    };
    let sample_count = (SAMPLE_RATE * duration_ms / 1000) as usize;
    let mut pcm = Vec::with_capacity(sample_count * 2);

    let mut lfsr: u32 = 0xACE1;
    let mut phase = 0.0_f64;

    for i in 0..sample_count {
        let t = i as f64 / f64::from(SAMPLE_RATE);
        let u = i as f64 / sample_count as f64;
        let env = (1.0 - u).powf(1.4);

        let sig = match kind {
            SfxKind::Cursor => {
                let f = 1046.5;
                phase += TAU * f / f64::from(SAMPLE_RATE);
                if phase.sin() >= 0.0 { 0.45 } else { -0.45 }
            }
            SfxKind::Confirm => {
                let f = if u < 0.45 { 659.25 } else { 987.77 };
                phase += TAU * f / f64::from(SAMPLE_RATE);
                if phase.sin() >= 0.0 { 0.55 } else { -0.55 }
            }
            SfxKind::Cancel => {
                let f = 523.25 - 240.0 * u;
                phase += TAU * f / f64::from(SAMPLE_RATE);
                phase.sin() * 0.55
            }
            SfxKind::Attack => {
                // Short white noise burst + low thud
                let bit = (lfsr ^ (lfsr >> 2) ^ (lfsr >> 3) ^ (lfsr >> 5)) & 1;
                lfsr = (lfsr >> 1) | (bit << 15);
                let noise = if (lfsr & 1) == 0 { 0.65 } else { -0.65 };
                let thud = (TAU * (180.0 - 110.0 * u) * t).sin() * 0.6;
                0.55 * noise + 0.45 * thud
            }
            SfxKind::Skill => {
                let f = 440.0 + 660.0 * (u * 3.0).sin().abs();
                phase += TAU * f / f64::from(SAMPLE_RATE);
                phase.sin() * 0.65
            }
            SfxKind::Heal => {
                let notes = [523.25, 659.25, 783.99, 1046.5];
                let idx = ((u * 4.0) as usize).min(3);
                phase += TAU * notes[idx] / f64::from(SAMPLE_RATE);
                phase.sin() * 0.6
            }
            SfxKind::Save => {
                let notes = [587.33, 739.99, 880.0, 1174.66];
                let idx = ((u * 4.0) as usize).min(3);
                phase += TAU * notes[idx] / f64::from(SAMPLE_RATE);
                0.55 * phase.sin() + 0.15 * (2.0 * phase).sin()
            }
            SfxKind::Load => {
                let notes = [440.0, 554.37, 659.25, 880.0];
                let idx = ((u * 4.0) as usize).min(3);
                phase += TAU * notes[idx] / f64::from(SAMPLE_RATE);
                phase.sin() * 0.6
            }
            SfxKind::Error => {
                let f = 185.0;
                phase += TAU * f / f64::from(SAMPLE_RATE);
                if phase.sin() >= 0.0 { 0.55 } else { -0.55 }
            }
        };

        let sample = (sig * env * 26000.0).clamp(-32767.0, 32767.0) as i16;
        pcm.extend_from_slice(&sample.to_le_bytes());
    }

    let data_bytes = pcm.len() as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = SAMPLE_RATE * 2;
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format = 1
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}
