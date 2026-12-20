//! Version 1 wire container shared by an AOT producer and a C/SGDK reader.
//!
//! The container deliberately knows nothing about RPG Maker semantics. Domain
//! sections (Semantic IR, presentation, target data, assets) define their own
//! schemas and are integrated by the exporter in a later step.

use std::fmt;

pub const MAGIC: &[u8; 4] = b"SGDP";
pub const MAJOR_VERSION: u16 = 1;
pub const MINOR_VERSION: u16 = 0;
pub const HEADER_SIZE: usize = 32;
pub const DIRECTORY_ENTRY_SIZE: usize = 28;
pub const MAX_SECTIONS: usize = 256;
pub const MANIFEST_TYPE: [u8; 4] = *b"MANF";
pub const MANIFEST_ID: u32 = 0;
pub const FLAG_REQUIRED: u16 = 1;
pub const MANIFEST_MAGIC: &[u8; 4] = b"SGMF";
pub const MANIFEST_FIXED_SIZE: usize = 26;
pub const MANIFEST_MAX_TOKEN_BYTES: usize = 1024;
pub const PRESENTATION_TYPE: [u8; 4] = *b"PRES";
pub const PRESENTATION_MAGIC: &[u8; 4] = b"PUI1";
pub const PRESENTATION_SCHEMA_VERSION: u16 = 1;
pub const PRESENTATION_HEADER_SIZE: usize = 12;
pub const PRESENTATION_COMPONENT_SIZE: usize = 20;
pub const PRESENTATION_MAX_COMPONENTS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageError {
    Truncated,
    BadMagic,
    UnsupportedVersion { major: u16, minor: u16 },
    UnsupportedCapabilities(u32),
    InvalidHeader,
    TooManySections(usize),
    MissingManifest,
    InvalidManifest,
    InvalidPresentation,
    DuplicateSection { section_type: [u8; 4], id: u32 },
    UnsortedDirectory,
    InvalidSection { section_type: [u8; 4], id: u32 },
    Overlap,
    NonZeroPadding,
    ChecksumMismatch,
    UnknownRequiredSection([u8; 4]),
    SizeOverflow,
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for PackageError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PresentationKind {
    Window = 1,
    Text = 2,
    Sprite = 3,
    Gauge = 4,
    List = 5,
}

impl TryFrom<u8> for PresentationKind {
    type Error = PackageError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Window),
            2 => Ok(Self::Text),
            3 => Ok(Self::Sprite),
            4 => Ok(Self::Gauge),
            5 => Ok(Self::List),
            _ => Err(PackageError::InvalidPresentation),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PresentationAlignment {
    Start = 0,
    Center = 1,
    End = 2,
}

impl TryFrom<u8> for PresentationAlignment {
    type Error = PackageError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Start),
            1 => Ok(Self::Center),
            2 => Ok(Self::End),
            _ => Err(PackageError::InvalidPresentation),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationComponentV1 {
    pub id: u16,
    pub kind: PresentationKind,
    pub alignment: PresentationAlignment,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub style_id: u16,
    pub binding_id: u16,
    pub content_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationSceneV1 {
    pub canvas_width: u16,
    pub canvas_height: u16,
    pub components: Vec<PresentationComponentV1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationSceneV1View<'a> {
    bytes: &'a [u8],
    pub canvas_width: u16,
    pub canvas_height: u16,
    pub component_count: u16,
}

impl PresentationSceneV1View<'_> {
    pub fn component_at(&self, index: usize) -> Result<PresentationComponentV1, PackageError> {
        if index >= self.component_count as usize {
            return Err(PackageError::InvalidPresentation);
        }
        let offset = PRESENTATION_HEADER_SIZE + index * PRESENTATION_COMPONENT_SIZE;
        Ok(PresentationComponentV1 {
            id: get_u16(self.bytes, offset)?,
            kind: self.bytes[offset + 2].try_into()?,
            alignment: self.bytes[offset + 3].try_into()?,
            x: get_u16(self.bytes, offset + 4)?,
            y: get_u16(self.bytes, offset + 6)?,
            width: get_u16(self.bytes, offset + 8)?,
            height: get_u16(self.bytes, offset + 10)?,
            style_id: get_u16(self.bytes, offset + 12)?,
            binding_id: get_u16(self.bytes, offset + 14)?,
            content_id: get_u32(self.bytes, offset + 16)?,
        })
    }
}

pub fn encode_presentation_v1(scene: &PresentationSceneV1) -> Result<Vec<u8>, PackageError> {
    if scene.canvas_width == 0
        || scene.canvas_height == 0
        || scene.components.len() > PRESENTATION_MAX_COMPONENTS
        || scene.components.len() > u16::MAX as usize
    {
        return Err(PackageError::InvalidPresentation);
    }
    let mut ids = std::collections::BTreeSet::new();
    for component in &scene.components {
        if component.width == 0
            || component.height == 0
            || u32::from(component.x) + u32::from(component.width) > u32::from(scene.canvas_width)
            || u32::from(component.y) + u32::from(component.height) > u32::from(scene.canvas_height)
            || !ids.insert(component.id)
        {
            return Err(PackageError::InvalidPresentation);
        }
    }
    let length = PRESENTATION_HEADER_SIZE
        .checked_add(
            scene
                .components
                .len()
                .checked_mul(PRESENTATION_COMPONENT_SIZE)
                .ok_or(PackageError::SizeOverflow)?,
        )
        .ok_or(PackageError::SizeOverflow)?;
    let mut out = vec![0u8; length];
    out[..4].copy_from_slice(PRESENTATION_MAGIC);
    put_u16(&mut out, 4, PRESENTATION_SCHEMA_VERSION);
    put_u16(&mut out, 6, scene.canvas_width);
    put_u16(&mut out, 8, scene.canvas_height);
    put_u16(&mut out, 10, scene.components.len() as u16);
    for (index, component) in scene.components.iter().enumerate() {
        let offset = PRESENTATION_HEADER_SIZE + index * PRESENTATION_COMPONENT_SIZE;
        put_u16(&mut out, offset, component.id);
        out[offset + 2] = component.kind as u8;
        out[offset + 3] = component.alignment as u8;
        put_u16(&mut out, offset + 4, component.x);
        put_u16(&mut out, offset + 6, component.y);
        put_u16(&mut out, offset + 8, component.width);
        put_u16(&mut out, offset + 10, component.height);
        put_u16(&mut out, offset + 12, component.style_id);
        put_u16(&mut out, offset + 14, component.binding_id);
        put_u32(&mut out, offset + 16, component.content_id);
    }
    Ok(out)
}

pub fn decode_presentation_v1(bytes: &[u8]) -> Result<PresentationSceneV1View<'_>, PackageError> {
    if bytes.len() < PRESENTATION_HEADER_SIZE
        || &bytes[..4] != PRESENTATION_MAGIC
        || get_u16(bytes, 4)? != PRESENTATION_SCHEMA_VERSION
    {
        return Err(PackageError::InvalidPresentation);
    }
    let canvas_width = get_u16(bytes, 6)?;
    let canvas_height = get_u16(bytes, 8)?;
    let component_count = get_u16(bytes, 10)?;
    if canvas_width == 0
        || canvas_height == 0
        || component_count as usize > PRESENTATION_MAX_COMPONENTS
        || PRESENTATION_HEADER_SIZE
            .checked_add(component_count as usize * PRESENTATION_COMPONENT_SIZE)
            != Some(bytes.len())
    {
        return Err(PackageError::InvalidPresentation);
    }
    let view = PresentationSceneV1View {
        bytes,
        canvas_width,
        canvas_height,
        component_count,
    };
    let mut ids = std::collections::BTreeSet::new();
    for index in 0..component_count as usize {
        let component = view.component_at(index)?;
        if component.width == 0
            || component.height == 0
            || u32::from(component.x) + u32::from(component.width) > u32::from(canvas_width)
            || u32::from(component.y) + u32::from(component.height) > u32::from(canvas_height)
            || !ids.insert(component.id)
        {
            return Err(PackageError::InvalidPresentation);
        }
    }
    Ok(view)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionInput {
    pub section_type: [u8; 4],
    pub schema_version: u16,
    pub required: bool,
    pub id: u32,
    pub alignment: u16,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionView<'a> {
    pub section_type: [u8; 4],
    pub schema_version: u16,
    pub required: bool,
    pub id: u32,
    pub alignment: u16,
    pub bytes: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageView<'a> {
    pub required_capabilities: u32,
    pub sections: Vec<SectionView<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestV1 {
    pub source_engine: [u8; 4],
    pub target_backend: [u8; 4],
    pub compiler_version: [u16; 3],
    pub project_id: String,
    pub source_revision: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManifestV1View<'a> {
    pub source_engine: [u8; 4],
    pub target_backend: [u8; 4],
    pub compiler_version: [u16; 3],
    pub project_id: &'a str,
    pub source_revision: &'a str,
}

/// Encode the fixed-prefix v1 manifest. Identity and revision tokens are
/// printable ASCII and copied exactly from the source model.
pub fn encode_manifest_v1(manifest: &ManifestV1) -> Result<Vec<u8>, PackageError> {
    validate_manifest_token(manifest.project_id.as_bytes())?;
    validate_manifest_token(manifest.source_revision.as_bytes())?;
    let mut out = vec![0u8; MANIFEST_FIXED_SIZE];
    out[0..4].copy_from_slice(MANIFEST_MAGIC);
    put_u16(&mut out, 4, 1);
    out[6..10].copy_from_slice(&manifest.source_engine);
    out[10..14].copy_from_slice(&manifest.target_backend);
    put_u16(&mut out, 14, manifest.compiler_version[0]);
    put_u16(&mut out, 16, manifest.compiler_version[1]);
    put_u16(&mut out, 18, manifest.compiler_version[2]);
    put_u16(
        &mut out,
        20,
        u16::try_from(manifest.project_id.len()).map_err(|_| PackageError::InvalidManifest)?,
    );
    put_u16(
        &mut out,
        22,
        u16::try_from(manifest.source_revision.len()).map_err(|_| PackageError::InvalidManifest)?,
    );
    out.extend_from_slice(manifest.project_id.as_bytes());
    out.extend_from_slice(manifest.source_revision.as_bytes());
    Ok(out)
}

pub fn decode_manifest_v1(bytes: &[u8]) -> Result<ManifestV1View<'_>, PackageError> {
    if bytes.len() < MANIFEST_FIXED_SIZE
        || &bytes[0..4] != MANIFEST_MAGIC
        || get_u16(bytes, 4)? != 1
        || get_u16(bytes, 24)? != 0
    {
        return Err(PackageError::InvalidManifest);
    }
    let project_id_len = get_u16(bytes, 20)? as usize;
    let source_revision_len = get_u16(bytes, 22)? as usize;
    if project_id_len > MANIFEST_MAX_TOKEN_BYTES
        || source_revision_len > MANIFEST_MAX_TOKEN_BYTES
        || MANIFEST_FIXED_SIZE
            .checked_add(project_id_len)
            .and_then(|n| n.checked_add(source_revision_len))
            != Some(bytes.len())
    {
        return Err(PackageError::InvalidManifest);
    }
    let project_end = MANIFEST_FIXED_SIZE + project_id_len;
    let project_id = std::str::from_utf8(&bytes[MANIFEST_FIXED_SIZE..project_end])
        .map_err(|_| PackageError::InvalidManifest)?;
    let source_revision =
        std::str::from_utf8(&bytes[project_end..]).map_err(|_| PackageError::InvalidManifest)?;
    validate_manifest_token(project_id.as_bytes())?;
    validate_manifest_token(source_revision.as_bytes())?;
    Ok(ManifestV1View {
        source_engine: bytes[6..10].try_into().expect("fixed-width slice"),
        target_backend: bytes[10..14].try_into().expect("fixed-width slice"),
        compiler_version: [
            get_u16(bytes, 14)?,
            get_u16(bytes, 16)?,
            get_u16(bytes, 18)?,
        ],
        project_id,
        source_revision,
    })
}

fn validate_manifest_token(token: &[u8]) -> Result<(), PackageError> {
    if token.is_empty()
        || token.len() > MANIFEST_MAX_TOKEN_BYTES
        || token.iter().any(|byte| !(0x21..=0x7E).contains(byte))
    {
        return Err(PackageError::InvalidManifest);
    }
    Ok(())
}

impl PackageView<'_> {
    /// Reject required sections the runtime does not implement. Optional unknown
    /// sections are retained and can be ignored by the caller.
    pub fn validate_known_types(&self, known_types: &[[u8; 4]]) -> Result<(), PackageError> {
        for section in &self.sections {
            if section.required && !known_types.contains(&section.section_type) {
                return Err(PackageError::UnknownRequiredSection(section.section_type));
            }
        }
        Ok(())
    }
}

/// Encode a deterministic v1 package. Directory entries are sorted by
/// `(FourCC,id)`; section contents and all alignment padding are preserved.
pub fn encode(
    required_capabilities: u32,
    sections: &[SectionInput],
) -> Result<Vec<u8>, PackageError> {
    if sections.len() > MAX_SECTIONS {
        return Err(PackageError::TooManySections(sections.len()));
    }
    let manifests: Vec<_> = sections
        .iter()
        .filter(|s| s.section_type == MANIFEST_TYPE && s.id == MANIFEST_ID && s.required)
        .collect();
    if manifests.len() != 1 {
        return Err(PackageError::MissingManifest);
    }
    if manifests[0].schema_version != 1 {
        return Err(PackageError::InvalidManifest);
    }
    decode_manifest_v1(&manifests[0].bytes)?;

    let mut sorted = sections.to_vec();
    sorted.sort_by_key(|s| (s.section_type, s.id));
    for pair in sorted.windows(2) {
        if pair[0].section_type == pair[1].section_type && pair[0].id == pair[1].id {
            return Err(PackageError::DuplicateSection {
                section_type: pair[0].section_type,
                id: pair[0].id,
            });
        }
    }
    for section in &sorted {
        validate_alignment(section.alignment).map_err(|_| PackageError::InvalidSection {
            section_type: section.section_type,
            id: section.id,
        })?;
    }

    let directory_end = HEADER_SIZE
        .checked_add(
            sorted
                .len()
                .checked_mul(DIRECTORY_ENTRY_SIZE)
                .ok_or(PackageError::SizeOverflow)?,
        )
        .ok_or(PackageError::SizeOverflow)?;
    let mut offsets = Vec::with_capacity(sorted.len());
    let mut total = directory_end;
    for section in &sorted {
        total = align_up(total, section.alignment as usize)?;
        offsets.push(total);
        total = total
            .checked_add(section.bytes.len())
            .ok_or(PackageError::SizeOverflow)?;
    }
    let total_u32 = u32::try_from(total).map_err(|_| PackageError::SizeOverflow)?;
    let mut out = vec![0u8; total];
    out[0..4].copy_from_slice(MAGIC);
    put_u16(&mut out, 4, MAJOR_VERSION);
    put_u16(&mut out, 6, MINOR_VERSION);
    put_u32(&mut out, 8, required_capabilities);
    put_u32(&mut out, 12, total_u32);
    put_u32(&mut out, 16, HEADER_SIZE as u32);
    put_u16(&mut out, 20, sorted.len() as u16);
    put_u16(&mut out, 22, DIRECTORY_ENTRY_SIZE as u16);
    // Payload CRC at [24..28] and header CRC at [28..32] are filled below.

    for (index, section) in sorted.iter().enumerate() {
        let entry = HEADER_SIZE + index * DIRECTORY_ENTRY_SIZE;
        out[entry..entry + 4].copy_from_slice(&section.section_type);
        put_u16(&mut out, entry + 4, section.schema_version);
        put_u16(
            &mut out,
            entry + 6,
            if section.required { FLAG_REQUIRED } else { 0 },
        );
        put_u32(&mut out, entry + 8, section.id);
        put_u32(
            &mut out,
            entry + 12,
            u32::try_from(offsets[index]).map_err(|_| PackageError::SizeOverflow)?,
        );
        put_u32(
            &mut out,
            entry + 16,
            u32::try_from(section.bytes.len()).map_err(|_| PackageError::SizeOverflow)?,
        );
        put_u16(&mut out, entry + 20, section.alignment);
        // entry + 22 reserved u16 remains zero.
        put_u32(&mut out, entry + 24, crc32(&section.bytes));
        let end = offsets[index] + section.bytes.len();
        out[offsets[index]..end].copy_from_slice(&section.bytes);
    }
    let payload_crc = crc32(&out[HEADER_SIZE..]);
    put_u32(&mut out, 24, payload_crc);
    let header_crc = crc32(&out[..28]);
    put_u32(&mut out, 28, header_crc);
    Ok(out)
}

pub fn decode(bytes: &[u8], supported_capabilities: u32) -> Result<PackageView<'_>, PackageError> {
    if bytes.len() < HEADER_SIZE {
        return Err(PackageError::Truncated);
    }
    if &bytes[0..4] != MAGIC {
        return Err(PackageError::BadMagic);
    }
    if crc32(&bytes[..28]) != get_u32(bytes, 28)? {
        return Err(PackageError::ChecksumMismatch);
    }
    let major = get_u16(bytes, 4)?;
    let minor = get_u16(bytes, 6)?;
    if major != MAJOR_VERSION || minor > MINOR_VERSION {
        return Err(PackageError::UnsupportedVersion { major, minor });
    }
    let required_capabilities = get_u32(bytes, 8)?;
    if required_capabilities & !supported_capabilities != 0 {
        return Err(PackageError::UnsupportedCapabilities(
            required_capabilities & !supported_capabilities,
        ));
    }
    let total_size = get_u32(bytes, 12)? as usize;
    let directory_offset = get_u32(bytes, 16)? as usize;
    let section_count = get_u16(bytes, 20)? as usize;
    let entry_size = get_u16(bytes, 22)? as usize;
    let expected_crc = get_u32(bytes, 24)?;
    if total_size != bytes.len()
        || directory_offset != HEADER_SIZE
        || entry_size != DIRECTORY_ENTRY_SIZE
    {
        return Err(PackageError::InvalidHeader);
    }
    if section_count > MAX_SECTIONS {
        return Err(PackageError::TooManySections(section_count));
    }
    let directory_end = directory_offset
        .checked_add(
            section_count
                .checked_mul(entry_size)
                .ok_or(PackageError::SizeOverflow)?,
        )
        .ok_or(PackageError::SizeOverflow)?;
    if directory_end > total_size {
        return Err(PackageError::Truncated);
    }
    if crc32(&bytes[HEADER_SIZE..]) != expected_crc {
        return Err(PackageError::ChecksumMismatch);
    }

    let mut sections = Vec::with_capacity(section_count);
    let mut ranges = Vec::with_capacity(section_count);
    let mut previous_key: Option<([u8; 4], u32)> = None;
    let mut found_manifest = false;
    for index in 0..section_count {
        let entry = directory_offset + index * entry_size;
        let section_type: [u8; 4] = bytes[entry..entry + 4]
            .try_into()
            .expect("fixed-width slice");
        let schema_version = get_u16(bytes, entry + 4)?;
        let flags = get_u16(bytes, entry + 6)?;
        let id = get_u32(bytes, entry + 8)?;
        let offset = get_u32(bytes, entry + 12)? as usize;
        let length = get_u32(bytes, entry + 16)? as usize;
        let alignment = get_u16(bytes, entry + 20)?;
        let reserved = get_u16(bytes, entry + 22)?;
        let checksum = get_u32(bytes, entry + 24)?;
        let key = (section_type, id);
        if flags & !FLAG_REQUIRED != 0 || reserved != 0 || validate_alignment(alignment).is_err() {
            return Err(PackageError::InvalidSection { section_type, id });
        }
        if previous_key.is_some_and(|previous| previous >= key) {
            return Err(if previous_key == Some(key) {
                PackageError::DuplicateSection { section_type, id }
            } else {
                PackageError::UnsortedDirectory
            });
        }
        previous_key = Some(key);
        let end = offset
            .checked_add(length)
            .ok_or(PackageError::SizeOverflow)?;
        if offset < directory_end || !offset.is_multiple_of(alignment as usize) || end > total_size
        {
            return Err(PackageError::InvalidSection { section_type, id });
        }
        let payload = &bytes[offset..end];
        if crc32(payload) != checksum {
            return Err(PackageError::ChecksumMismatch);
        }
        if section_type == MANIFEST_TYPE && id == MANIFEST_ID && flags & FLAG_REQUIRED != 0 {
            if schema_version != 1 {
                return Err(PackageError::InvalidManifest);
            }
            decode_manifest_v1(payload)?;
            found_manifest = true;
        }
        ranges.push((offset, end));
        sections.push(SectionView {
            section_type,
            schema_version,
            required: flags & FLAG_REQUIRED != 0,
            id,
            alignment,
            bytes: payload,
        });
    }
    if !found_manifest {
        return Err(PackageError::MissingManifest);
    }
    ranges.sort_unstable();
    let mut cursor = directory_end;
    for (start, end) in ranges {
        if start < cursor {
            return Err(PackageError::Overlap);
        }
        if bytes[cursor..start].iter().any(|byte| *byte != 0) {
            return Err(PackageError::NonZeroPadding);
        }
        cursor = end;
    }
    if bytes[cursor..total_size].iter().any(|byte| *byte != 0) {
        return Err(PackageError::NonZeroPadding);
    }
    Ok(PackageView {
        required_capabilities,
        sections,
    })
}

fn validate_alignment(value: u16) -> Result<(), ()> {
    if value == 0 || value > 256 || !value.is_power_of_two() {
        Err(())
    } else {
        Ok(())
    }
}

fn align_up(value: usize, alignment: usize) -> Result<usize, PackageError> {
    value
        .checked_add(alignment - 1)
        .map(|v| v & !(alignment - 1))
        .ok_or(PackageError::SizeOverflow)
}

fn put_u16(out: &mut [u8], offset: usize, value: u16) {
    out[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
}
fn put_u32(out: &mut [u8], offset: usize, value: u32) {
    out[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}
fn get_u16(input: &[u8], offset: usize) -> Result<u16, PackageError> {
    Ok(u16::from_be_bytes(
        input
            .get(offset..offset + 2)
            .ok_or(PackageError::Truncated)?
            .try_into()
            .expect("fixed-width slice"),
    ))
}
fn get_u32(input: &[u8], offset: usize) -> Result<u32, PackageError> {
    Ok(u32::from_be_bytes(
        input
            .get(offset..offset + 4)
            .ok_or(PackageError::Truncated)?
            .try_into()
            .expect("fixed-width slice"),
    ))
}

pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in bytes {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let manifest = encode_manifest_v1(&ManifestV1 {
            source_engine: *b"RM23",
            target_backend: *b"SGDK",
            compiler_version: [0, 1, 0],
            project_id: "sha256:fixture-a".to_owned(),
            source_revision: "sha256:revision-abc".to_owned(),
        })
        .unwrap();
        encode(
            0b10,
            &[
                SectionInput {
                    section_type: *b"BTTL",
                    schema_version: 1,
                    required: true,
                    id: 4,
                    alignment: 4,
                    bytes: vec![0x10, 0x20, 0x30],
                },
                SectionInput {
                    section_type: MANIFEST_TYPE,
                    schema_version: 1,
                    required: true,
                    id: MANIFEST_ID,
                    alignment: 4,
                    bytes: manifest,
                },
                SectionInput {
                    section_type: *b"NOTE",
                    schema_version: 1,
                    required: false,
                    id: 1,
                    alignment: 1,
                    bytes: b"optional".to_vec(),
                },
                SectionInput {
                    section_type: *b"TST0",
                    schema_version: 1,
                    required: false,
                    id: 0,
                    alignment: 4,
                    bytes: vec![0x10, 0x20, 0x30],
                },
            ],
        )
        .unwrap()
    }

    #[test]
    fn deterministic_roundtrip_and_unknown_optional() {
        let package = sample();
        assert_eq!(package, sample());
        let view = decode(&package, 0b10).unwrap();
        assert_eq!(view.sections.len(), 4);
        assert_eq!(view.sections[0].section_type, *b"BTTL");
        assert_eq!(view.sections[1].section_type, MANIFEST_TYPE);
        assert!(view.sections[2].bytes == b"optional");
        view.validate_known_types(&[MANIFEST_TYPE, *b"BTTL"])
            .unwrap();
        let manifest = decode_manifest_v1(view.sections[1].bytes).unwrap();
        assert_eq!(manifest.source_engine, *b"RM23");
        assert_eq!(manifest.target_backend, *b"SGDK");
        assert_eq!(manifest.compiler_version, [0, 1, 0]);
        assert_eq!(manifest.project_id, "sha256:fixture-a");
        assert_eq!(manifest.source_revision, "sha256:revision-abc");
    }

    #[test]
    fn rejects_missing_manifest_and_unsupported_capability() {
        assert_eq!(
            encode(
                0,
                &[SectionInput {
                    section_type: *b"BTTL",
                    schema_version: 1,
                    required: true,
                    id: 1,
                    alignment: 4,
                    bytes: vec![]
                }]
            ),
            Err(PackageError::MissingManifest)
        );
        assert!(matches!(
            decode(&sample(), 0),
            Err(PackageError::UnsupportedCapabilities(2))
        ));
    }

    #[test]
    fn rejects_corruption_and_unknown_required_sections() {
        let mut corrupt = sample();
        *corrupt.last_mut().unwrap() ^= 1;
        assert_eq!(
            decode(&corrupt, u32::MAX),
            Err(PackageError::ChecksumMismatch)
        );

        let mut section_corrupt = sample();
        let section_offset = get_u32(&section_corrupt, HEADER_SIZE + 12).unwrap() as usize;
        section_corrupt[section_offset] ^= 1;
        let payload_crc = crc32(&section_corrupt[HEADER_SIZE..]);
        put_u32(&mut section_corrupt, 24, payload_crc);
        let header_crc = crc32(&section_corrupt[..28]);
        put_u32(&mut section_corrupt, 28, header_crc);
        assert_eq!(
            decode(&section_corrupt, u32::MAX),
            Err(PackageError::ChecksumMismatch)
        );

        let mut header_corrupt = sample();
        header_corrupt[8] ^= 1;
        assert_eq!(
            decode(&header_corrupt, u32::MAX),
            Err(PackageError::ChecksumMismatch)
        );
        let encoded = sample();
        let view = decode(&encoded, u32::MAX).unwrap();
        assert_eq!(
            view.validate_known_types(&[MANIFEST_TYPE]),
            Err(PackageError::UnknownRequiredSection(*b"BTTL"))
        );
    }

    #[test]
    fn rejects_trailing_bytes_and_future_major() {
        let mut trailing = sample();
        trailing.push(0);
        assert_eq!(
            decode(&trailing, u32::MAX),
            Err(PackageError::InvalidHeader)
        );
        let mut future = sample();
        put_u16(&mut future, 4, 2);
        let header_crc = crc32(&future[..28]);
        put_u32(&mut future, 28, header_crc);
        assert!(matches!(
            decode(&future, u32::MAX),
            Err(PackageError::UnsupportedVersion { major: 2, .. })
        ));
    }

    #[test]
    fn manifest_rejects_empty_non_ascii_and_oversized_tokens() {
        let base = ManifestV1 {
            source_engine: *b"RM23",
            target_backend: *b"SGDK",
            compiler_version: [0, 1, 0],
            project_id: "sha256:fixture-a".to_owned(),
            source_revision: "sha256:revision-abc".to_owned(),
        };
        let mut empty_id = base.clone();
        empty_id.project_id.clear();
        assert_eq!(
            encode_manifest_v1(&empty_id),
            Err(PackageError::InvalidManifest)
        );
        let mut non_ascii = base.clone();
        non_ascii.source_revision.push('é');
        assert_eq!(
            encode_manifest_v1(&non_ascii),
            Err(PackageError::InvalidManifest)
        );
        let mut oversized = base;
        oversized.project_id = "x".repeat(MANIFEST_MAX_TOKEN_BYTES + 1);
        assert_eq!(
            encode_manifest_v1(&oversized),
            Err(PackageError::InvalidManifest)
        );
    }

    #[test]
    fn presentation_v1_roundtrips_two_declarative_components() {
        let scene = PresentationSceneV1 {
            canvas_width: 320,
            canvas_height: 224,
            components: vec![
                PresentationComponentV1 {
                    id: 1,
                    kind: PresentationKind::Window,
                    alignment: PresentationAlignment::Start,
                    x: 0,
                    y: 0,
                    width: 320,
                    height: 48,
                    style_id: 1,
                    binding_id: 0,
                    content_id: 0,
                },
                PresentationComponentV1 {
                    id: 2,
                    kind: PresentationKind::Text,
                    alignment: PresentationAlignment::Start,
                    x: 8,
                    y: 8,
                    width: 176,
                    height: 16,
                    style_id: 2,
                    binding_id: 1,
                    content_id: 100,
                },
            ],
        };
        let bytes = encode_presentation_v1(&scene).unwrap();
        let view = decode_presentation_v1(&bytes).unwrap();
        assert_eq!(view.canvas_width, 320);
        assert_eq!(view.canvas_height, 224);
        assert_eq!(view.component_count, 2);
        assert_eq!(view.component_at(0).unwrap(), scene.components[0]);
        assert_eq!(view.component_at(1).unwrap(), scene.components[1]);
        assert_eq!(view.component_at(2), Err(PackageError::InvalidPresentation));
    }

    #[test]
    fn presentation_v1_rejects_duplicate_ids_out_of_bounds_and_bad_wire_data() {
        let component = PresentationComponentV1 {
            id: 1,
            kind: PresentationKind::Text,
            alignment: PresentationAlignment::Start,
            x: 8,
            y: 8,
            width: 32,
            height: 16,
            style_id: 0,
            binding_id: 0,
            content_id: 1,
        };
        let mut duplicate = PresentationSceneV1 {
            canvas_width: 64,
            canvas_height: 64,
            components: vec![component.clone(), component.clone()],
        };
        assert_eq!(
            encode_presentation_v1(&duplicate),
            Err(PackageError::InvalidPresentation)
        );
        duplicate.components[1].id = 2;
        duplicate.components[1].x = 48;
        assert_eq!(
            encode_presentation_v1(&duplicate),
            Err(PackageError::InvalidPresentation)
        );
        duplicate.components.pop();
        let mut bytes = encode_presentation_v1(&duplicate).unwrap();
        bytes[2] = 99;
        assert_eq!(
            decode_presentation_v1(&bytes),
            Err(PackageError::InvalidPresentation)
        );
    }
}
