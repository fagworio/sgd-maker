#include "sgd_package.h"

#include <string.h>

static uint16_t read_u16be(const uint8_t *p) {
    return (uint16_t)(((uint16_t)p[0] << 8) | p[1]);
}

static uint32_t read_u32be(const uint8_t *p) {
    return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16)
        | ((uint32_t)p[2] << 8) | (uint32_t)p[3];
}

uint32_t sgdp_crc32(const uint8_t *bytes, size_t size) {
    uint32_t crc = UINT32_C(0xFFFFFFFF);
    size_t i;
    unsigned bit;
    for (i = 0; i < size; ++i) {
        crc ^= (uint32_t)bytes[i];
        for (bit = 0; bit < 8; ++bit) {
            const uint32_t mask = UINT32_C(0) - (crc & UINT32_C(1));
            crc = (crc >> 1) ^ (UINT32_C(0xEDB88320) & mask);
        }
    }
    return ~crc;
}

static int is_zero(const uint8_t *bytes, size_t begin, size_t end) {
    size_t i;
    for (i = begin; i < end; ++i) if (bytes[i] != 0) return 0;
    return 1;
}

static int section_key_compare(const uint8_t *a, const uint8_t *b) {
    int type_cmp = memcmp(a, b, 4);
    uint32_t a_id;
    uint32_t b_id;
    if (type_cmp != 0) return type_cmp;
    a_id = read_u32be(a + 8);
    b_id = read_u32be(b + 8);
    return a_id < b_id ? -1 : (a_id > b_id ? 1 : 0);
}

SgdpStatus sgdp_open(const uint8_t *bytes, size_t size,
                     uint32_t supported_capabilities, SgdpPackage *out) {
    uint16_t count;
    uint16_t entry_size;
    uint32_t total_size;
    uint32_t directory_offset;
    uint32_t required_caps;
    size_t directory_end;
    uint16_t i;
    int manifest_found = 0;
    if (bytes == NULL || out == NULL || size < SGDP_HEADER_SIZE) return SGDP_ERR_TRUNCATED;
    if (memcmp(bytes, "SGDP", 4) != 0) return SGDP_ERR_MAGIC;
    if (sgdp_crc32(bytes, 28) != read_u32be(bytes + 28)) return SGDP_ERR_CHECKSUM;
    if (read_u16be(bytes + 4) != 1 || read_u16be(bytes + 6) > 0) return SGDP_ERR_VERSION;
    required_caps = read_u32be(bytes + 8);
    if ((required_caps & ~supported_capabilities) != 0) return SGDP_ERR_CAPABILITY;
    total_size = read_u32be(bytes + 12);
    directory_offset = read_u32be(bytes + 16);
    count = read_u16be(bytes + 20);
    entry_size = read_u16be(bytes + 22);
    if (total_size != size || directory_offset != SGDP_HEADER_SIZE
        || entry_size != SGDP_DIRECTORY_ENTRY_SIZE) {
        return SGDP_ERR_HEADER;
    }
    if (count > SGDP_MAX_SECTIONS) return SGDP_ERR_SECTION_COUNT;
    directory_end = (size_t)directory_offset + (size_t)count * (size_t)entry_size;
    if (directory_end > size) return SGDP_ERR_TRUNCATED;
    if (sgdp_crc32(bytes + SGDP_HEADER_SIZE, size - SGDP_HEADER_SIZE) != read_u32be(bytes + 24)) {
        return SGDP_ERR_CHECKSUM;
    }

    for (i = 0; i < count; ++i) {
        const uint8_t *entry = bytes + directory_offset + (size_t)i * entry_size;
        uint16_t flags = read_u16be(entry + 6);
        uint32_t id = read_u32be(entry + 8);
        uint32_t offset = read_u32be(entry + 12);
        uint32_t length = read_u32be(entry + 16);
        uint16_t alignment = read_u16be(entry + 20);
        if ((flags & (uint16_t)~SGDP_FLAG_REQUIRED) != 0 || read_u16be(entry + 22) != 0
            || alignment == 0 || alignment > 256 || (alignment & (alignment - 1)) != 0) {
            return SGDP_ERR_SECTION;
        }
        if (i > 0) {
            const uint8_t *previous = entry - entry_size;
            if (section_key_compare(previous, entry) >= 0) return SGDP_ERR_ORDER;
        }
        if ((size_t)offset < directory_end || offset % alignment != 0
            || (size_t)offset > size || (size_t)length > size - (size_t)offset) {
            return SGDP_ERR_SECTION;
        }
        if (sgdp_crc32(bytes + offset, length) != read_u32be(entry + 24)) return SGDP_ERR_CHECKSUM;
        if (memcmp(entry, "MANF", 4) == 0 && id == 0 && (flags & SGDP_FLAG_REQUIRED) != 0) {
            manifest_found = 1;
        }
    }
    if (!manifest_found) return SGDP_ERR_MANIFEST;

    /* Walk payload ranges in offset order without a section-count-sized stack buffer.
     * When this reader is integrated on the 68000, scratch stack space is a
     * significant constraint. The directory is capped at 256 entries, so this
     * O(n^2) selection is limited to 65,536 comparisons. */
    {
        size_t cursor = directory_end;
        uint32_t previous_offset = 0;
        uint16_t previous_index = 0;
        int have_previous = 0;
        uint16_t rank;
        for (rank = 0; rank < count; ++rank) {
            uint16_t index;
            uint16_t selected = 0;
            uint32_t selected_offset = 0;
            int selected_found = 0;
            for (index = 0; index < count; ++index) {
                const uint8_t *entry = bytes + directory_offset + (size_t)index * entry_size;
                uint32_t offset = read_u32be(entry + 12);
                if (have_previous
                    && (offset < previous_offset
                        || (offset == previous_offset && index <= previous_index))) continue;
                if (!selected_found || offset < selected_offset
                    || (offset == selected_offset && index < selected)) {
                    selected = index;
                    selected_offset = offset;
                    selected_found = 1;
                }
            }
            if (!selected_found) return SGDP_ERR_SECTION;
            {
                const uint8_t *entry = bytes + directory_offset + (size_t)selected * entry_size;
                size_t start = read_u32be(entry + 12);
                size_t end = start + (size_t)read_u32be(entry + 16);
                if (start < cursor) return SGDP_ERR_OVERLAP;
                if (!is_zero(bytes, cursor, start)) return SGDP_ERR_PADDING;
                cursor = end;
            }
            previous_offset = selected_offset;
            previous_index = selected;
            have_previous = 1;
        }
        if (!is_zero(bytes, cursor, size)) return SGDP_ERR_PADDING;
    }

    out->required_capabilities = required_caps;
    out->section_count = count;
    out->bytes = bytes;
    out->size = size;
    {
        SgdpSection manifest_section;
        SgdpManifestV1 manifest;
        SgdpStatus status = sgdp_find(out, (const uint8_t *)"MANF", 0, &manifest_section);
        if (status != SGDP_OK) return SGDP_ERR_MANIFEST;
        status = sgdp_manifest_v1_read(&manifest_section, &manifest);
        if (status != SGDP_OK) return status;
    }
    return SGDP_OK;
}

SgdpStatus sgdp_section_at(const SgdpPackage *package, uint16_t index, SgdpSection *out) {
    const uint8_t *entry;
    size_t entry_offset;
    size_t data_offset;
    size_t data_length;
    if (package == NULL || out == NULL || package->bytes == NULL) return SGDP_ERR_HEADER;
    if (package->section_count > SGDP_MAX_SECTIONS
        || package->size < SGDP_HEADER_SIZE
        || (size_t)package->section_count
            > (package->size - SGDP_HEADER_SIZE) / SGDP_DIRECTORY_ENTRY_SIZE) {
        return SGDP_ERR_HEADER;
    }
    if (index >= package->section_count) return SGDP_ERR_NOT_FOUND;
    entry_offset = SGDP_HEADER_SIZE + (size_t)index * SGDP_DIRECTORY_ENTRY_SIZE;
    if (entry_offset > package->size
        || SGDP_DIRECTORY_ENTRY_SIZE > package->size - entry_offset) return SGDP_ERR_TRUNCATED;
    entry = package->bytes + entry_offset;
    memcpy(out->type, entry, 4);
    out->schema_version = read_u16be(entry + 4);
    out->flags = read_u16be(entry + 6);
    out->id = read_u32be(entry + 8);
    out->offset = read_u32be(entry + 12);
    out->length = read_u32be(entry + 16);
    out->alignment = read_u16be(entry + 20);
    data_offset = out->offset;
    data_length = out->length;
    if (data_offset > package->size || data_length > package->size - data_offset) return SGDP_ERR_SECTION;
    out->bytes = package->bytes + data_offset;
    return SGDP_OK;
}

SgdpStatus sgdp_find(const SgdpPackage *package, const uint8_t type[4],
                     uint32_t id, SgdpSection *out) {
    uint16_t i;
    if (package == NULL || type == NULL || out == NULL) return SGDP_ERR_HEADER;
    for (i = 0; i < package->section_count; ++i) {
        SgdpSection section;
        SgdpStatus status = sgdp_section_at(package, i, &section);
        if (status != SGDP_OK) return status;
        if (memcmp(section.type, type, 4) == 0 && section.id == id) {
            *out = section;
            return SGDP_OK;
        }
    }
    return SGDP_ERR_NOT_FOUND;
}

SgdpStatus sgdp_validate_required_types(const SgdpPackage *package,
                                        const uint8_t (*known_types)[4],
                                        size_t known_count) {
    uint16_t i;
    if (package == NULL || known_types == NULL) return SGDP_ERR_HEADER;
    for (i = 0; i < package->section_count; ++i) {
        SgdpSection section;
        size_t j;
        int known = 0;
        SgdpStatus status = sgdp_section_at(package, i, &section);
        if (status != SGDP_OK) return status;
        if ((section.flags & SGDP_FLAG_REQUIRED) == 0) continue;
        for (j = 0; j < known_count; ++j) {
            if (memcmp(section.type, known_types[j], 4) == 0) { known = 1; break; }
        }
        if (!known) return SGDP_ERR_UNKNOWN_REQUIRED;
    }
    return SGDP_OK;
}

SgdpStatus sgdp_manifest_v1_read(const SgdpSection *section, SgdpManifestV1 *out) {
    uint16_t project_id_length;
    uint16_t revision_length;
    size_t expected_size;
    size_t i;
    if (section == NULL || out == NULL || section->bytes == NULL
        || memcmp(section->type, "MANF", 4) != 0 || section->id != 0
        || (section->flags & SGDP_FLAG_REQUIRED) == 0 || section->schema_version != 1
        || section->length < 26 || memcmp(section->bytes, "SGMF", 4) != 0
        || read_u16be(section->bytes + 4) != 1 || read_u16be(section->bytes + 24) != 0) {
        return SGDP_ERR_MANIFEST;
    }
    project_id_length = read_u16be(section->bytes + 20);
    revision_length = read_u16be(section->bytes + 22);
    if (project_id_length == 0 || revision_length == 0
        || project_id_length > 1024 || revision_length > 1024) return SGDP_ERR_MANIFEST;
    expected_size = 26u + (size_t)project_id_length + (size_t)revision_length;
    if (expected_size != section->length) return SGDP_ERR_MANIFEST;
    for (i = 0; i < (size_t)project_id_length + revision_length; ++i) {
        uint8_t value = section->bytes[26 + i];
        if (value < 0x21 || value > 0x7E) return SGDP_ERR_MANIFEST;
    }
    memcpy(out->source_engine, section->bytes + 6, 4);
    memcpy(out->target_backend, section->bytes + 10, 4);
    out->compiler_version[0] = read_u16be(section->bytes + 14);
    out->compiler_version[1] = read_u16be(section->bytes + 16);
    out->compiler_version[2] = read_u16be(section->bytes + 18);
    out->project_id = section->bytes + 26;
    out->project_id_length = project_id_length;
    out->source_revision = out->project_id + project_id_length;
    out->source_revision_length = revision_length;
    return SGDP_OK;
}

SgdpStatus sgdp_initial_party_v1_open(const SgdpSection *section, SgdpInitialPartyV1 *out) {
    uint16_t count;
    uint16_t index;
    uint8_t source;
    if (section == NULL || out == NULL || section->bytes == NULL
        || memcmp(section->type, "PTY1", 4) != 0
        || (section->flags & SGDP_FLAG_REQUIRED) == 0 || section->schema_version != 1
        || section->length < 8 || memcmp(section->bytes, "PTY1", 4) != 0
        || section->bytes[5] != 0) return SGDP_ERR_INITIAL_PARTY;
    source = section->bytes[4];
    count = read_u16be(section->bytes + 6);
    if ((source != 1 && source != 2)
        || (size_t)count != (section->length - 8u) / 4u
        || section->length != 8u + (size_t)count * 4u
        || (source == 2 && count != 1)) return SGDP_ERR_INITIAL_PARTY;
    for (index = 0; index < count; ++index) {
        if (read_u32be(section->bytes + 8u + (size_t)index * 4u) == 0)
            return SGDP_ERR_INITIAL_PARTY;
    }
    if (source == 2 && read_u32be(section->bytes + 8) != 1) return SGDP_ERR_INITIAL_PARTY;
    out->bytes = section->bytes;
    out->actor_count = count;
    out->source = source;
    return SGDP_OK;
}

SgdpStatus sgdp_initial_party_v1_actor_at(
    const SgdpInitialPartyV1 *party, uint16_t index, uint32_t *actor_id) {
    if (party == NULL || actor_id == NULL || party->bytes == NULL
        || index >= party->actor_count) return SGDP_ERR_INITIAL_PARTY;
    *actor_id = read_u32be(party->bytes + 8u + (size_t)index * 4u);
    return *actor_id == 0 ? SGDP_ERR_INITIAL_PARTY : SGDP_OK;
}

SgdpStatus sgdp_presentation_v1_component_at(
    const SgdpPresentationV1 *presentation, uint16_t index,
    SgdpPresentationComponentV1 *out) {
    size_t offset;
    const uint8_t *bytes;
    if (presentation == NULL || out == NULL || presentation->bytes == NULL
        || index >= presentation->component_count) return SGDP_ERR_PRESENTATION;
    offset = 12u + (size_t)index * 20u;
    if (offset > presentation->length || presentation->length - offset < 20u)
        return SGDP_ERR_PRESENTATION;
    bytes = presentation->bytes + offset;
    out->id = read_u16be(bytes);
    out->kind = bytes[2];
    out->alignment = bytes[3];
    out->x = read_u16be(bytes + 4);
    out->y = read_u16be(bytes + 6);
    out->width = read_u16be(bytes + 8);
    out->height = read_u16be(bytes + 10);
    out->style_id = read_u16be(bytes + 12);
    out->binding_id = read_u16be(bytes + 14);
    out->content_id = read_u32be(bytes + 16);
    return SGDP_OK;
}

static SgdpStatus presentation_open_version(const SgdpSection *section,
                                             SgdpPresentationV1 *out,
                                             uint16_t schema_version,
                                             uint8_t max_kind) {
    uint16_t index;
    const char *magic = schema_version == 1 ? "PUI1" : "PUI2";
    if (section == NULL || out == NULL || section->bytes == NULL
        || memcmp(section->type, "PRES", 4) != 0
        || (section->flags & SGDP_FLAG_REQUIRED) == 0
        || section->schema_version != schema_version || section->length < 12u
        || memcmp(section->bytes, magic, 4) != 0
        || read_u16be(section->bytes + 4) != schema_version) return SGDP_ERR_PRESENTATION;
    out->bytes = section->bytes;
    out->length = section->length;
    out->canvas_width = read_u16be(section->bytes + 6);
    out->canvas_height = read_u16be(section->bytes + 8);
    out->component_count = read_u16be(section->bytes + 10);
    if (out->canvas_width == 0 || out->canvas_height == 0
        || out->component_count > 64u
        || 12u + (size_t)out->component_count * 20u != out->length)
        return SGDP_ERR_PRESENTATION;
    for (index = 0; index < out->component_count; ++index) {
        SgdpPresentationComponentV1 component;
        uint16_t previous;
        if (sgdp_presentation_v1_component_at(out, index, &component) != SGDP_OK
            || component.kind < 1 || component.kind > max_kind
            || component.alignment > 2 || component.width == 0 || component.height == 0
            || (uint32_t)component.x + component.width > out->canvas_width
            || (uint32_t)component.y + component.height > out->canvas_height)
            return SGDP_ERR_PRESENTATION;
        for (previous = 0; previous < index; ++previous) {
            SgdpPresentationComponentV1 prior;
            if (sgdp_presentation_v1_component_at(out, previous, &prior) != SGDP_OK
                || prior.id == component.id) return SGDP_ERR_PRESENTATION;
        }
    }
    return SGDP_OK;
}

SgdpStatus sgdp_presentation_v1_open(const SgdpSection *section,
                                      SgdpPresentationV1 *out) {
    return presentation_open_version(section, out, 1, 5);
}

SgdpStatus sgdp_presentation_v2_open(const SgdpSection *section,
                                      SgdpPresentationV1 *out) {
    return presentation_open_version(section, out, 2, 11);
}

static int presentation_binding_valid(uint8_t source, uint8_t field,
                                      uint32_t entity_id) {
    int valid_field = 0;
    if (source == 1 || source == 3) { /* Actor or current target. */
        valid_field = (field >= 1 && field <= 7) || field == 11 || field == 12;
    } else if (source == 2) { /* Party. */
        valid_field = field == 9 || field == 8 || field == 11 || field == 12;
    } else if (source == 4 || source == 5) { /* Variable or switch. */
        valid_field = field == 10 || field == 11 || field == 12;
    } else if (source == 6) { /* Inventory. */
        valid_field = field == 9 || field == 11 || field == 12;
    }
    if (!valid_field || source < 1 || source > 6) return 0;
    if (source == 2 || source == 3) return entity_id == 0;
    return entity_id != 0;
}

static int presentation_utf8_valid(const uint8_t *bytes, size_t length) {
    size_t i = 0;
    while (i < length) {
        uint8_t a = bytes[i++];
        if (a <= 0x7F) continue;
        if (a >= 0xC2 && a <= 0xDF) {
            if (i >= length || (bytes[i] & 0xC0) != 0x80) return 0;
            i++;
        } else if (a >= 0xE0 && a <= 0xEF) {
            uint8_t b;
            uint8_t c;
            if (length - i < 2) return 0;
            b = bytes[i++];
            c = bytes[i++];
            if ((c & 0xC0) != 0x80 || (b & 0xC0) != 0x80
                || (a == 0xE0 && b < 0xA0) || (a == 0xED && b >= 0xA0)) return 0;
        } else if (a >= 0xF0 && a <= 0xF4) {
            uint8_t b;
            uint8_t c;
            uint8_t d;
            if (length - i < 3) return 0;
            b = bytes[i++];
            c = bytes[i++];
            d = bytes[i++];
            if ((b & 0xC0) != 0x80 || (c & 0xC0) != 0x80 || (d & 0xC0) != 0x80
                || (a == 0xF0 && b < 0x90) || (a == 0xF4 && b >= 0x90)) return 0;
        } else {
            return 0;
        }
    }
    return 1;
}

SgdpStatus sgdp_presentation_style_v1_find(
    const SgdpPackage *package, uint16_t id, SgdpPresentationStyleV1 *out) {
    SgdpSection section;
    uint16_t count;
    uint16_t i;
    uint16_t previous = 0;
    int found = 0;
    SgdpStatus status;
    if (package == NULL || out == NULL || id == 0) return SGDP_ERR_PRESENTATION;
    status = sgdp_find(package, (const uint8_t *)"STYL", 0, &section);
    if (status != SGDP_OK) return status;
    if ((section.flags & SGDP_FLAG_REQUIRED) == 0 || section.schema_version != 1
        || section.length < 8 || memcmp(section.bytes, "STY1", 4) != 0
        || read_u16be(section.bytes + 4) != 1) return SGDP_ERR_PRESENTATION;
    count = read_u16be(section.bytes + 6);
    if (count > 4096 || section.length != 8u + (size_t)count * 10u)
        return SGDP_ERR_PRESENTATION;
    for (i = 0; i < count; ++i) {
        size_t offset = 8u + (size_t)i * 10u;
        uint16_t current = read_u16be(section.bytes + offset);
        if (current == 0 || current <= previous) return SGDP_ERR_PRESENTATION;
        previous = current;
        if (current == id) {
            out->id = current;
            out->foreground_rgba = read_u32be(section.bytes + offset + 2);
            out->background_rgba = read_u32be(section.bytes + offset + 6);
            found = 1;
        }
    }
    return found ? SGDP_OK : SGDP_ERR_NOT_FOUND;
}

SgdpStatus sgdp_presentation_binding_v1_find(
    const SgdpPackage *package, uint16_t id, SgdpPresentationBindingV1 *out) {
    SgdpSection section;
    uint16_t count;
    uint16_t i;
    uint16_t previous = 0;
    int found = 0;
    SgdpStatus status;
    if (package == NULL || out == NULL || id == 0) return SGDP_ERR_PRESENTATION;
    status = sgdp_find(package, (const uint8_t *)"BIND", 0, &section);
    if (status != SGDP_OK) return status;
    if ((section.flags & SGDP_FLAG_REQUIRED) == 0 || section.schema_version != 1
        || section.length < 8 || memcmp(section.bytes, "BND1", 4) != 0
        || read_u16be(section.bytes + 4) != 1) return SGDP_ERR_PRESENTATION;
    count = read_u16be(section.bytes + 6);
    if (count > 4096 || section.length != 8u + (size_t)count * 8u)
        return SGDP_ERR_PRESENTATION;
    for (i = 0; i < count; ++i) {
        size_t offset = 8u + (size_t)i * 8u;
        uint16_t current = read_u16be(section.bytes + offset);
        uint8_t source = section.bytes[offset + 2];
        uint8_t field = section.bytes[offset + 3];
        uint32_t entity_id = read_u32be(section.bytes + offset + 4);
        if (current == 0 || current <= previous
            || !presentation_binding_valid(source, field, entity_id))
            return SGDP_ERR_PRESENTATION;
        previous = current;
        if (current == id) {
            out->id = current;
            out->source = source;
            out->field = field;
            out->entity_id = entity_id;
            found = 1;
        }
    }
    return found ? SGDP_OK : SGDP_ERR_NOT_FOUND;
}

SgdpStatus sgdp_presentation_string_v1_find(
    const SgdpPackage *package, uint32_t id, SgdpPresentationStringV1 *out) {
    SgdpSection section;
    uint16_t count;
    uint16_t i;
    uint32_t previous = 0;
    size_t offset = 8;
    int found = 0;
    SgdpStatus status;
    if (package == NULL || out == NULL || id == 0) return SGDP_ERR_PRESENTATION;
    status = sgdp_find(package, (const uint8_t *)"STRS", 0, &section);
    if (status != SGDP_OK) return status;
    if ((section.flags & SGDP_FLAG_REQUIRED) == 0 || section.schema_version != 1
        || section.length < 8 || memcmp(section.bytes, "STR1", 4) != 0
        || read_u16be(section.bytes + 4) != 1) return SGDP_ERR_PRESENTATION;
    count = read_u16be(section.bytes + 6);
    if (count > 4096) return SGDP_ERR_PRESENTATION;
    for (i = 0; i < count; ++i) {
        uint32_t current;
        uint16_t length;
        if (offset > section.length || section.length - offset < 6)
            return SGDP_ERR_PRESENTATION;
        current = read_u32be(section.bytes + offset);
        length = read_u16be(section.bytes + offset + 4);
        offset += 6;
        if (current == 0 || current <= previous || length > section.length - offset
            || !presentation_utf8_valid(section.bytes + offset, length))
            return SGDP_ERR_PRESENTATION;
        previous = current;
        if (current == id) {
            out->id = current;
            out->bytes = section.bytes + offset;
            out->length = length;
            found = 1;
        }
        offset += length;
    }
    if (offset != section.length) return SGDP_ERR_PRESENTATION;
    return found ? SGDP_OK : SGDP_ERR_NOT_FOUND;
}

SgdpStatus sgdp_validate_presentation_references(const SgdpPackage *package) {
    uint16_t section_index;
    if (package == NULL) return SGDP_ERR_PRESENTATION;
    for (section_index = 0; section_index < package->section_count; ++section_index) {
        SgdpSection section;
        SgdpPresentationV1 scene;
        SgdpStatus status = sgdp_section_at(package, section_index, &section);
        uint16_t component_index;
        if (status != SGDP_OK) return status;
        if (memcmp(section.type, "PRES", 4) != 0) continue;
        status = section.schema_version == 1
            ? sgdp_presentation_v1_open(&section, &scene)
            : (section.schema_version == 2
                ? sgdp_presentation_v2_open(&section, &scene)
                : SGDP_ERR_PRESENTATION);
        if (status != SGDP_OK) return status;
        for (component_index = 0; component_index < scene.component_count; ++component_index) {
            SgdpPresentationComponentV1 component;
            status = sgdp_presentation_v1_component_at(&scene, component_index, &component);
            if (status != SGDP_OK) return status;
            if (component.style_id != 0) {
                SgdpPresentationStyleV1 style;
                if (sgdp_presentation_style_v1_find(package, component.style_id, &style) != SGDP_OK)
                    return SGDP_ERR_PRESENTATION;
            }
            if (component.binding_id != 0) {
                SgdpPresentationBindingV1 binding;
                if (sgdp_presentation_binding_v1_find(package, component.binding_id, &binding) != SGDP_OK)
                    return SGDP_ERR_PRESENTATION;
            }
            if (component.content_id != 0) {
                SgdpPresentationStringV1 string;
                if (sgdp_presentation_string_v1_find(package, component.content_id, &string) != SGDP_OK)
                    return SGDP_ERR_PRESENTATION;
            }
        }
    }
    return SGDP_OK;
}
