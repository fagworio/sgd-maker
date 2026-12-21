//! Version 1 wire container shared by an AOT producer and a C/SGDK reader.
//!
//! The container deliberately knows nothing about RPG Maker semantics. Domain
//! sections (Semantic IR, presentation, target data, assets) define their own
//! schemas and are integrated by the exporter in a later step.

use std::fmt;

pub mod ui_compiler;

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
pub const INITIAL_PARTY_TYPE: [u8; 4] = *b"PTY1";
pub const INITIAL_PARTY_SCHEMA_VERSION: u16 = 1;
pub const PRESENTATION_TYPE: [u8; 4] = *b"PRES";
pub const PRESENTATION_STYLE_TYPE: [u8; 4] = *b"STYL";
pub const PRESENTATION_BINDING_TYPE: [u8; 4] = *b"BIND";
pub const PRESENTATION_STRING_TYPE: [u8; 4] = *b"STRS";
pub const PRESENTATION_MAGIC: &[u8; 4] = b"PUI1";
pub const PRESENTATION_SCHEMA_VERSION: u16 = 1;
pub const PRESENTATION_MAGIC_V2: &[u8; 4] = b"PUI2";
pub const PRESENTATION_SCHEMA_VERSION_V2: u16 = 2;
pub const PRESENTATION_HEADER_SIZE: usize = 12;
pub const PRESENTATION_COMPONENT_SIZE: usize = 20;
pub const PRESENTATION_MAX_COMPONENTS: usize = 64;
pub const PRESENTATION_MAX_TABLE_ENTRIES: usize = 4096;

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
    InvalidInitialParty,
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

pub fn encode_initial_party_v1(party: &InitialPartyV1) -> Result<Vec<u8>, PackageError> {
    let count =
        u16::try_from(party.actor_ids.len()).map_err(|_| PackageError::InvalidInitialParty)?;
    validate_initial_party(party.source, &party.actor_ids)?;
    let mut bytes = vec![0; 8 + party.actor_ids.len() * 4];
    bytes[..4].copy_from_slice(b"PTY1");
    bytes[4] = party.source as u8;
    put_u16(&mut bytes, 6, count);
    for (index, id) in party.actor_ids.iter().enumerate() {
        put_u32(&mut bytes, 8 + index * 4, *id);
    }
    Ok(bytes)
}

pub fn decode_initial_party_v1(bytes: &[u8]) -> Result<InitialPartyV1, PackageError> {
    if bytes.len() < 8 || &bytes[..4] != b"PTY1" || bytes[5] != 0 {
        return Err(PackageError::InvalidInitialParty);
    }
    let source = bytes[4].try_into()?;
    let count = get_u16(bytes, 6)? as usize;
    if 8usize.checked_add(
        count
            .checked_mul(4)
            .ok_or(PackageError::InvalidInitialParty)?,
    ) != Some(bytes.len())
    {
        return Err(PackageError::InvalidInitialParty);
    }
    let mut actor_ids = Vec::with_capacity(count);
    for index in 0..count {
        actor_ids.push(get_u32(bytes, 8 + index * 4)?);
    }
    validate_initial_party(source, &actor_ids)?;
    Ok(InitialPartyV1 { source, actor_ids })
}

fn validate_initial_party(
    source: InitialPartySourceV1,
    actor_ids: &[u32],
) -> Result<(), PackageError> {
    if actor_ids.contains(&0)
        || (source == InitialPartySourceV1::DefaultActorOne && actor_ids != [1])
    {
        return Err(PackageError::InvalidInitialParty);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PresentationKind {
    Window = 1,
    Text = 2,
    Sprite = 3,
    Gauge = 4,
    List = 5,
    Cursor = 6,
    Portrait = 7,
    Menu = 8,
    Dialogue = 9,
    Indicator = 10,
    Animation = 11,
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
            6 => Ok(Self::Cursor),
            7 => Ok(Self::Portrait),
            8 => Ok(Self::Menu),
            9 => Ok(Self::Dialogue),
            10 => Ok(Self::Indicator),
            11 => Ok(Self::Animation),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PresentationBindingSourceV1 {
    Actor = 1,
    Party = 2,
    Target = 3,
    Variable = 4,
    Switch = 5,
    Inventory = 6,
}

impl TryFrom<u8> for PresentationBindingSourceV1 {
    type Error = PackageError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Actor),
            2 => Ok(Self::Party),
            3 => Ok(Self::Target),
            4 => Ok(Self::Variable),
            5 => Ok(Self::Switch),
            6 => Ok(Self::Inventory),
            _ => Err(PackageError::InvalidPresentation),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PresentationBindingFieldV1 {
    Name = 1,
    CurrentHp = 2,
    MaxHp = 3,
    CurrentMp = 4,
    MaxMp = 5,
    Atb = 6,
    Level = 7,
    Gold = 8,
    Count = 9,
    Value = 10,
    Enabled = 11,
    Visible = 12,
}

impl TryFrom<u8> for PresentationBindingFieldV1 {
    type Error = PackageError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Name),
            2 => Ok(Self::CurrentHp),
            3 => Ok(Self::MaxHp),
            4 => Ok(Self::CurrentMp),
            5 => Ok(Self::MaxMp),
            6 => Ok(Self::Atb),
            7 => Ok(Self::Level),
            8 => Ok(Self::Gold),
            9 => Ok(Self::Count),
            10 => Ok(Self::Value),
            11 => Ok(Self::Enabled),
            12 => Ok(Self::Visible),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationStyleV1 {
    pub id: u16,
    pub foreground_rgba: u32,
    pub background_rgba: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationBindingV1 {
    pub id: u16,
    pub source: PresentationBindingSourceV1,
    pub field: PresentationBindingFieldV1,
    /// Actor/item/switch/variable ID; zero selects the current party or target.
    pub entity_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationStringV1 {
    pub id: u32,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum InitialPartySourceV1 {
    DatabaseSystem = 1,
    DefaultActorOne = 2,
}

impl TryFrom<u8> for InitialPartySourceV1 {
    type Error = PackageError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::DatabaseSystem),
            2 => Ok(Self::DefaultActorOne),
            _ => Err(PackageError::InvalidInitialParty),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitialPartyV1 {
    pub source: InitialPartySourceV1,
    pub actor_ids: Vec<u32>,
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
    encode_presentation_version(scene, 1)
}

pub fn encode_presentation_v2(scene: &PresentationSceneV1) -> Result<Vec<u8>, PackageError> {
    encode_presentation_version(scene, PRESENTATION_SCHEMA_VERSION_V2)
}

fn encode_presentation_version(
    scene: &PresentationSceneV1,
    schema_version: u16,
) -> Result<Vec<u8>, PackageError> {
    if scene.canvas_width == 0
        || scene.canvas_height == 0
        || scene.components.len() > PRESENTATION_MAX_COMPONENTS
        || scene.components.len() > u16::MAX as usize
        || (schema_version != 1 && schema_version != PRESENTATION_SCHEMA_VERSION_V2)
    {
        return Err(PackageError::InvalidPresentation);
    }
    let max_kind = if schema_version == 1 { 5 } else { 11 };
    let mut ids = std::collections::BTreeSet::new();
    for component in &scene.components {
        if component.width == 0
            || component.height == 0
            || component.kind as u8 > max_kind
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
    out[..4].copy_from_slice(if schema_version == 1 {
        PRESENTATION_MAGIC
    } else {
        PRESENTATION_MAGIC_V2
    });
    put_u16(&mut out, 4, schema_version);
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
    decode_presentation_version(bytes, 1)
}

pub fn decode_presentation_v2(bytes: &[u8]) -> Result<PresentationSceneV1View<'_>, PackageError> {
    decode_presentation_version(bytes, PRESENTATION_SCHEMA_VERSION_V2)
}

fn decode_presentation_version(
    bytes: &[u8],
    schema_version: u16,
) -> Result<PresentationSceneV1View<'_>, PackageError> {
    let expected_magic = if schema_version == 1 {
        PRESENTATION_MAGIC
    } else {
        PRESENTATION_MAGIC_V2
    };
    if bytes.len() < PRESENTATION_HEADER_SIZE
        || (schema_version != 1 && schema_version != PRESENTATION_SCHEMA_VERSION_V2)
        || &bytes[..4] != expected_magic
        || get_u16(bytes, 4)? != schema_version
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
            || component.kind as u8 > if schema_version == 1 { 5 } else { 11 }
            || u32::from(component.x) + u32::from(component.width) > u32::from(canvas_width)
            || u32::from(component.y) + u32::from(component.height) > u32::from(canvas_height)
            || !ids.insert(component.id)
        {
            return Err(PackageError::InvalidPresentation);
        }
    }
    Ok(view)
}

pub fn encode_presentation_styles_v1(
    styles: &[PresentationStyleV1],
) -> Result<Vec<u8>, PackageError> {
    if styles.len() > PRESENTATION_MAX_TABLE_ENTRIES || styles.len() > u16::MAX as usize {
        return Err(PackageError::InvalidPresentation);
    }
    let mut sorted = styles.to_vec();
    sorted.sort_by_key(|style| style.id);
    if sorted.iter().any(|style| style.id == 0)
        || sorted.windows(2).any(|pair| pair[0].id == pair[1].id)
    {
        return Err(PackageError::InvalidPresentation);
    }
    let mut out = vec![0u8; 8 + sorted.len() * 10];
    out[..4].copy_from_slice(b"STY1");
    put_u16(&mut out, 4, 1);
    put_u16(&mut out, 6, sorted.len() as u16);
    for (index, style) in sorted.iter().enumerate() {
        let offset = 8 + index * 10;
        put_u16(&mut out, offset, style.id);
        put_u32(&mut out, offset + 2, style.foreground_rgba);
        put_u32(&mut out, offset + 6, style.background_rgba);
    }
    Ok(out)
}

pub fn decode_presentation_styles_v1(
    bytes: &[u8],
) -> Result<std::collections::BTreeSet<u16>, PackageError> {
    if bytes.len() < 8 || &bytes[..4] != b"STY1" || get_u16(bytes, 4)? != 1 {
        return Err(PackageError::InvalidPresentation);
    }
    let count = get_u16(bytes, 6)? as usize;
    if count > PRESENTATION_MAX_TABLE_ENTRIES || bytes.len() != 8 + count * 10 {
        return Err(PackageError::InvalidPresentation);
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut previous = 0;
    for index in 0..count {
        let id = get_u16(bytes, 8 + index * 10)?;
        if id == 0 || id <= previous || !ids.insert(id) {
            return Err(PackageError::InvalidPresentation);
        }
        previous = id;
    }
    Ok(ids)
}

pub fn encode_presentation_bindings_v1(
    bindings: &[PresentationBindingV1],
) -> Result<Vec<u8>, PackageError> {
    if bindings.len() > PRESENTATION_MAX_TABLE_ENTRIES || bindings.len() > u16::MAX as usize {
        return Err(PackageError::InvalidPresentation);
    }
    let mut sorted = bindings.to_vec();
    sorted.sort_by_key(|binding| binding.id);
    if sorted
        .iter()
        .any(|binding| binding.id == 0 || !binding_is_valid(binding))
        || sorted.windows(2).any(|pair| pair[0].id == pair[1].id)
    {
        return Err(PackageError::InvalidPresentation);
    }
    let mut out = vec![0u8; 8 + sorted.len() * 8];
    out[..4].copy_from_slice(b"BND1");
    put_u16(&mut out, 4, 1);
    put_u16(&mut out, 6, sorted.len() as u16);
    for (index, binding) in sorted.iter().enumerate() {
        let offset = 8 + index * 8;
        put_u16(&mut out, offset, binding.id);
        out[offset + 2] = binding.source as u8;
        out[offset + 3] = binding.field as u8;
        put_u32(&mut out, offset + 4, binding.entity_id);
    }
    Ok(out)
}

pub fn decode_presentation_bindings_v1(
    bytes: &[u8],
) -> Result<std::collections::BTreeSet<u16>, PackageError> {
    if bytes.len() < 8 || &bytes[..4] != b"BND1" || get_u16(bytes, 4)? != 1 {
        return Err(PackageError::InvalidPresentation);
    }
    let count = get_u16(bytes, 6)? as usize;
    if count > PRESENTATION_MAX_TABLE_ENTRIES || bytes.len() != 8 + count * 8 {
        return Err(PackageError::InvalidPresentation);
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut previous = 0;
    for index in 0..count {
        let offset = 8 + index * 8;
        let binding = PresentationBindingV1 {
            id: get_u16(bytes, offset)?,
            source: bytes[offset + 2].try_into()?,
            field: bytes[offset + 3].try_into()?,
            entity_id: get_u32(bytes, offset + 4)?,
        };
        if binding.id == 0
            || binding.id <= previous
            || !binding_is_valid(&binding)
            || !ids.insert(binding.id)
        {
            return Err(PackageError::InvalidPresentation);
        }
        previous = binding.id;
    }
    Ok(ids)
}

fn binding_is_valid(binding: &PresentationBindingV1) -> bool {
    use PresentationBindingFieldV1 as Field;
    use PresentationBindingSourceV1 as Source;
    let valid_field = match binding.source {
        Source::Actor => matches!(
            binding.field,
            Field::Name
                | Field::CurrentHp
                | Field::MaxHp
                | Field::CurrentMp
                | Field::MaxMp
                | Field::Atb
                | Field::Level
                | Field::Enabled
                | Field::Visible
        ),
        Source::Party => matches!(
            binding.field,
            Field::Count | Field::Gold | Field::Enabled | Field::Visible
        ),
        Source::Target => matches!(
            binding.field,
            Field::Name
                | Field::CurrentHp
                | Field::MaxHp
                | Field::CurrentMp
                | Field::MaxMp
                | Field::Atb
                | Field::Enabled
                | Field::Visible
        ),
        Source::Variable | Source::Switch => {
            matches!(
                binding.field,
                Field::Value | Field::Enabled | Field::Visible
            )
        }
        Source::Inventory => matches!(
            binding.field,
            Field::Count | Field::Enabled | Field::Visible
        ),
    };
    let valid_entity = match binding.source {
        Source::Party | Source::Target => binding.entity_id == 0,
        Source::Actor | Source::Variable | Source::Switch | Source::Inventory => {
            binding.entity_id != 0
        }
    };
    valid_field && valid_entity
}

pub fn encode_presentation_strings_v1(
    strings: &[PresentationStringV1],
) -> Result<Vec<u8>, PackageError> {
    if strings.len() > PRESENTATION_MAX_TABLE_ENTRIES || strings.len() > u16::MAX as usize {
        return Err(PackageError::InvalidPresentation);
    }
    let mut sorted = strings.to_vec();
    sorted.sort_by_key(|string| string.id);
    if sorted
        .iter()
        .any(|string| string.id == 0 || string.value.len() > u16::MAX as usize)
        || sorted.windows(2).any(|pair| pair[0].id == pair[1].id)
    {
        return Err(PackageError::InvalidPresentation);
    }
    let payload_size = sorted
        .iter()
        .try_fold(8usize, |size, string| {
            size.checked_add(6)?.checked_add(string.value.len())
        })
        .ok_or(PackageError::SizeOverflow)?;
    u32::try_from(payload_size).map_err(|_| PackageError::SizeOverflow)?;
    let mut out = vec![0u8; 8];
    out[..4].copy_from_slice(b"STR1");
    put_u16(&mut out, 4, 1);
    put_u16(&mut out, 6, sorted.len() as u16);
    for string in sorted {
        out.extend_from_slice(&string.id.to_be_bytes());
        out.extend_from_slice(&(string.value.len() as u16).to_be_bytes());
        out.extend_from_slice(string.value.as_bytes());
    }
    Ok(out)
}

pub fn decode_presentation_strings_v1(
    bytes: &[u8],
) -> Result<std::collections::BTreeMap<u32, &str>, PackageError> {
    if bytes.len() < 8 || &bytes[..4] != b"STR1" || get_u16(bytes, 4)? != 1 {
        return Err(PackageError::InvalidPresentation);
    }
    let count = get_u16(bytes, 6)? as usize;
    if count > PRESENTATION_MAX_TABLE_ENTRIES {
        return Err(PackageError::InvalidPresentation);
    }
    let mut offset = 8;
    let mut strings = std::collections::BTreeMap::new();
    let mut previous = 0;
    for _ in 0..count {
        let id = get_u32(bytes, offset)?;
        let length = get_u16(bytes, offset + 4)? as usize;
        offset = offset.checked_add(6).ok_or(PackageError::SizeOverflow)?;
        let end = offset
            .checked_add(length)
            .ok_or(PackageError::SizeOverflow)?;
        let value = std::str::from_utf8(bytes.get(offset..end).ok_or(PackageError::Truncated)?)
            .map_err(|_| PackageError::InvalidPresentation)?;
        if id == 0 || id <= previous || strings.insert(id, value).is_some() {
            return Err(PackageError::InvalidPresentation);
        }
        previous = id;
        offset = end;
    }
    if offset != bytes.len() {
        return Err(PackageError::InvalidPresentation);
    }
    Ok(strings)
}

impl PackageView<'_> {
    /// Ensures every nonzero reference in required presentation scenes resolves
    /// in the matching required style, binding, or string table.
    pub fn validate_presentation_references(&self) -> Result<(), PackageError> {
        let scenes = self
            .sections
            .iter()
            .filter(|section| section.section_type == PRESENTATION_TYPE);
        let mut scenes = scenes.peekable();
        if scenes.peek().is_none() {
            return Ok(());
        }
        let styles = required_table(self, PRESENTATION_STYLE_TYPE)?
            .map(decode_presentation_styles_v1)
            .transpose()?
            .unwrap_or_default();
        let bindings = required_table(self, PRESENTATION_BINDING_TYPE)?
            .map(decode_presentation_bindings_v1)
            .transpose()?
            .unwrap_or_default();
        let strings = required_table(self, PRESENTATION_STRING_TYPE)?
            .map(decode_presentation_strings_v1)
            .transpose()?
            .unwrap_or_default();
        for section in scenes {
            if !section.required
                || (section.schema_version != 1
                    && section.schema_version != PRESENTATION_SCHEMA_VERSION_V2)
            {
                return Err(PackageError::InvalidPresentation);
            }
            let scene = if section.schema_version == 1 {
                decode_presentation_v1(section.bytes)?
            } else {
                decode_presentation_v2(section.bytes)?
            };
            for index in 0..scene.component_count as usize {
                let component = scene.component_at(index)?;
                if (component.style_id != 0 && !styles.contains(&component.style_id))
                    || (component.binding_id != 0 && !bindings.contains(&component.binding_id))
                    || (component.content_id != 0 && !strings.contains_key(&component.content_id))
                {
                    return Err(PackageError::InvalidPresentation);
                }
            }
        }
        Ok(())
    }
}

fn required_table<'a>(
    package: &'a PackageView<'a>,
    section_type: [u8; 4],
) -> Result<Option<&'a [u8]>, PackageError> {
    let mut matches = package
        .sections
        .iter()
        .filter(|section| section.section_type == section_type && section.id == 0);
    let Some(section) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() || !section.required || section.schema_version != 1 {
        return Err(PackageError::InvalidPresentation);
    }
    Ok(Some(section.bytes))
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

        let mut unknown_future_schema = package.clone();
        let optional_entry = HEADER_SIZE + 2 * DIRECTORY_ENTRY_SIZE;
        put_u16(&mut unknown_future_schema, optional_entry + 4, u16::MAX);
        let payload_crc = crc32(&unknown_future_schema[HEADER_SIZE..]);
        put_u32(&mut unknown_future_schema, 24, payload_crc);
        let header_crc = crc32(&unknown_future_schema[..28]);
        put_u32(&mut unknown_future_schema, 28, header_crc);
        let compatible = decode(&unknown_future_schema, 0b10).unwrap();
        assert_eq!(compatible.sections[2].schema_version, u16::MAX);
        assert!(!compatible.sections[2].required);
    }

    #[test]
    fn initial_party_v1_roundtrips_default_empty_and_configured_party() {
        for party in [
            InitialPartyV1 {
                source: InitialPartySourceV1::DefaultActorOne,
                actor_ids: vec![1],
            },
            InitialPartyV1 {
                source: InitialPartySourceV1::DatabaseSystem,
                actor_ids: Vec::new(),
            },
            InitialPartyV1 {
                source: InitialPartySourceV1::DatabaseSystem,
                actor_ids: vec![2, 7, 19],
            },
        ] {
            let bytes = encode_initial_party_v1(&party).unwrap();
            assert_eq!(decode_initial_party_v1(&bytes).unwrap(), party);
        }
    }

    #[test]
    fn initial_party_v1_rejects_invalid_source_ids_and_lengths() {
        let mut invalid_source = encode_initial_party_v1(&InitialPartyV1 {
            source: InitialPartySourceV1::DefaultActorOne,
            actor_ids: vec![1],
        })
        .unwrap();
        invalid_source[4] = 9;
        assert_eq!(
            decode_initial_party_v1(&invalid_source),
            Err(PackageError::InvalidInitialParty)
        );

        assert_eq!(
            encode_initial_party_v1(&InitialPartyV1 {
                source: InitialPartySourceV1::DatabaseSystem,
                actor_ids: vec![0],
            }),
            Err(PackageError::InvalidInitialParty)
        );
        assert_eq!(
            encode_initial_party_v1(&InitialPartyV1 {
                source: InitialPartySourceV1::DefaultActorOne,
                actor_ids: vec![2],
            }),
            Err(PackageError::InvalidInitialParty)
        );
        assert_eq!(
            decode_initial_party_v1(&[b'P', b'T', b'Y', b'1', 1, 0, 0, 2, 0, 0, 0, 1]),
            Err(PackageError::InvalidInitialParty)
        );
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
        let mut future_minor = sample();
        put_u16(&mut future_minor, 6, MINOR_VERSION + 1);
        let header_crc = crc32(&future_minor[..28]);
        put_u32(&mut future_minor, 28, header_crc);
        assert!(matches!(
            decode(&future_minor, u32::MAX),
            Err(PackageError::UnsupportedVersion {
                major: MAJOR_VERSION,
                minor
            }) if minor == MINOR_VERSION + 1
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
    fn presentation_v2_roundtrips_all_component_kinds_and_v1_rejects_them() {
        let kinds = [
            PresentationKind::Window,
            PresentationKind::Text,
            PresentationKind::Sprite,
            PresentationKind::Gauge,
            PresentationKind::List,
            PresentationKind::Cursor,
            PresentationKind::Portrait,
            PresentationKind::Menu,
            PresentationKind::Dialogue,
            PresentationKind::Indicator,
            PresentationKind::Animation,
        ];
        let scene = PresentationSceneV1 {
            canvas_width: 64,
            canvas_height: 64,
            components: kinds
                .into_iter()
                .enumerate()
                .map(|(index, kind)| PresentationComponentV1 {
                    id: index as u16 + 1,
                    kind,
                    alignment: PresentationAlignment::Center,
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                    style_id: 0,
                    binding_id: 0,
                    content_id: 0,
                })
                .collect(),
        };
        assert_eq!(
            encode_presentation_v1(&scene),
            Err(PackageError::InvalidPresentation)
        );
        let bytes = encode_presentation_v2(&scene).unwrap();
        assert!(matches!(
            decode_presentation_v1(&bytes),
            Err(PackageError::InvalidPresentation)
        ));
        let view = decode_presentation_v2(&bytes).unwrap();
        assert_eq!(view.component_count, 11);
        for (index, expected) in scene.components.iter().enumerate() {
            assert_eq!(&view.component_at(index).unwrap(), expected);
        }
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

    #[test]
    fn presentation_reference_tables_roundtrip_and_reject_invalid_bindings() {
        let styles = encode_presentation_styles_v1(&[
            PresentationStyleV1 {
                id: 2,
                foreground_rgba: 0xFFFFFFFF,
                background_rgba: 0x000000FF,
            },
            PresentationStyleV1 {
                id: 1,
                foreground_rgba: 0x80C0FFFF,
                background_rgba: 0x102030FF,
            },
        ])
        .unwrap();
        assert_eq!(
            decode_presentation_styles_v1(&styles).unwrap(),
            [1, 2].into()
        );

        let bindings = encode_presentation_bindings_v1(&[
            PresentationBindingV1 {
                id: 1,
                source: PresentationBindingSourceV1::Actor,
                field: PresentationBindingFieldV1::CurrentHp,
                entity_id: 7,
            },
            PresentationBindingV1 {
                id: 2,
                source: PresentationBindingSourceV1::Party,
                field: PresentationBindingFieldV1::Count,
                entity_id: 0,
            },
        ])
        .unwrap();
        assert_eq!(
            decode_presentation_bindings_v1(&bindings).unwrap(),
            [1, 2].into()
        );
        let invalid_binding = [PresentationBindingV1 {
            id: 1,
            source: PresentationBindingSourceV1::Actor,
            field: PresentationBindingFieldV1::Count,
            entity_id: 7,
        }];
        assert_eq!(
            encode_presentation_bindings_v1(&invalid_binding),
            Err(PackageError::InvalidPresentation)
        );

        let strings = encode_presentation_strings_v1(&[
            PresentationStringV1 {
                id: 20,
                value: "Inventory".to_owned(),
            },
            PresentationStringV1 {
                id: 10,
                value: "Status".to_owned(),
            },
        ])
        .unwrap();
        let decoded_strings = decode_presentation_strings_v1(&strings).unwrap();
        assert_eq!(decoded_strings.get(&10), Some(&"Status"));
        assert_eq!(decoded_strings.get(&20), Some(&"Inventory"));

        let mut invalid_utf8 = strings;
        invalid_utf8[14] = 0xFF;
        assert_eq!(
            decode_presentation_strings_v1(&invalid_utf8),
            Err(PackageError::InvalidPresentation)
        );
    }

    #[test]
    fn package_presentation_references_must_resolve() {
        let manifest = encode_manifest_v1(&ManifestV1 {
            source_engine: *b"RM23",
            target_backend: *b"SGDK",
            compiler_version: [0, 1, 0],
            project_id: "sha256:fixture".to_owned(),
            source_revision: "sha256:revision".to_owned(),
        })
        .unwrap();
        let scene = encode_presentation_v1(&PresentationSceneV1 {
            canvas_width: 32,
            canvas_height: 32,
            components: vec![PresentationComponentV1 {
                id: 1,
                kind: PresentationKind::Text,
                alignment: PresentationAlignment::Start,
                x: 0,
                y: 0,
                width: 32,
                height: 16,
                style_id: 1,
                binding_id: 1,
                content_id: 10,
            }],
        })
        .unwrap();
        let package = encode(
            0,
            &[
                SectionInput {
                    section_type: MANIFEST_TYPE,
                    schema_version: 1,
                    required: true,
                    id: MANIFEST_ID,
                    alignment: 4,
                    bytes: manifest,
                },
                SectionInput {
                    section_type: PRESENTATION_TYPE,
                    schema_version: 1,
                    required: true,
                    id: 0,
                    alignment: 4,
                    bytes: scene,
                },
                SectionInput {
                    section_type: PRESENTATION_STYLE_TYPE,
                    schema_version: 1,
                    required: true,
                    id: 0,
                    alignment: 4,
                    bytes: encode_presentation_styles_v1(&[PresentationStyleV1 {
                        id: 1,
                        foreground_rgba: u32::MAX,
                        background_rgba: 0,
                    }])
                    .unwrap(),
                },
                SectionInput {
                    section_type: PRESENTATION_BINDING_TYPE,
                    schema_version: 1,
                    required: true,
                    id: 0,
                    alignment: 4,
                    bytes: encode_presentation_bindings_v1(&[PresentationBindingV1 {
                        id: 1,
                        source: PresentationBindingSourceV1::Actor,
                        field: PresentationBindingFieldV1::Name,
                        entity_id: 1,
                    }])
                    .unwrap(),
                },
                SectionInput {
                    section_type: PRESENTATION_STRING_TYPE,
                    schema_version: 1,
                    required: true,
                    id: 0,
                    alignment: 4,
                    bytes: encode_presentation_strings_v1(&[PresentationStringV1 {
                        id: 10,
                        value: "Hero".to_owned(),
                    }])
                    .unwrap(),
                },
            ],
        )
        .unwrap();
        let decoded = decode(&package, 0).unwrap();
        decoded.validate_presentation_references().unwrap();

        let mut dangling = package.clone();
        let view = decode(&dangling, 0).unwrap();
        let scene_index = view
            .sections
            .iter()
            .position(|section| section.section_type == PRESENTATION_TYPE)
            .unwrap();
        let directory_entry = HEADER_SIZE + scene_index * DIRECTORY_ENTRY_SIZE;
        let scene_offset = get_u32(&dangling, directory_entry + 12).unwrap() as usize;
        put_u16(&mut dangling, scene_offset + 24, 2);
        let scene_length = get_u32(&dangling, directory_entry + 16).unwrap() as usize;
        let scene_crc = crc32(&dangling[scene_offset..scene_offset + scene_length]);
        put_u32(&mut dangling, directory_entry + 24, scene_crc);
        let payload_crc = crc32(&dangling[HEADER_SIZE..]);
        put_u32(&mut dangling, 24, payload_crc);
        let header_crc = crc32(&dangling[..28]);
        put_u32(&mut dangling, 28, header_crc);
        let decoded_dangling = decode(&dangling, 0).unwrap();
        assert_eq!(
            decoded_dangling.validate_presentation_references(),
            Err(PackageError::InvalidPresentation)
        );

        let mut unsupported_schema = package;
        let view = decode(&unsupported_schema, 0).unwrap();
        let scene_index = view
            .sections
            .iter()
            .position(|section| section.section_type == PRESENTATION_TYPE)
            .unwrap();
        let directory_entry = HEADER_SIZE + scene_index * DIRECTORY_ENTRY_SIZE;
        put_u16(&mut unsupported_schema, directory_entry + 4, 3);
        let payload_crc = crc32(&unsupported_schema[HEADER_SIZE..]);
        put_u32(&mut unsupported_schema, 24, payload_crc);
        let header_crc = crc32(&unsupported_schema[..28]);
        put_u32(&mut unsupported_schema, 28, header_crc);
        assert!(
            decode(&unsupported_schema, 0)
                .unwrap()
                .validate_presentation_references()
                .is_err()
        );
    }
}
