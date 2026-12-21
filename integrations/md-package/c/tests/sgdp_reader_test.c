#include "sgd_package.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint32_t read_u32be(const uint8_t *p) {
    return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16)
        | ((uint32_t)p[2] << 8) | p[3];
}

static void write_u32be(uint8_t *p, uint32_t value) {
    p[0] = (uint8_t)(value >> 24);
    p[1] = (uint8_t)(value >> 16);
    p[2] = (uint8_t)(value >> 8);
    p[3] = (uint8_t)value;
}

static void write_u16be(uint8_t *p, uint16_t value) {
    p[0] = (uint8_t)(value >> 8);
    p[1] = (uint8_t)value;
}

static void update_crcs(uint8_t *bytes, size_t size) {
    write_u32be(bytes + 24, sgdp_crc32(bytes + SGDP_HEADER_SIZE, size - SGDP_HEADER_SIZE));
    write_u32be(bytes + 28, sgdp_crc32(bytes, 28));
}

static uint8_t *read_file(const char *path, size_t *size_out) {
    FILE *file = fopen(path, "rb");
    long length;
    uint8_t *bytes;
    assert(file != NULL);
    assert(fseek(file, 0, SEEK_END) == 0);
    length = ftell(file);
    assert(length >= 0);
    assert(fseek(file, 0, SEEK_SET) == 0);
    bytes = (uint8_t *)malloc((size_t)length);
    assert(bytes != NULL);
    assert(fread(bytes, 1, (size_t)length, file) == (size_t)length);
    assert(fclose(file) == 0);
    *size_out = (size_t)length;
    return bytes;
}

int main(int argc, char **argv) {
    static const uint8_t known[][4] = {
        {'B','T','T','L'}, {'M','A','N','F'}, {'P','R','E','S'},
        {'S','T','Y','L'}, {'B','I','N','D'}, {'S','T','R','S'}
    };
    static const uint8_t manifest_only[][4] = {{'M','A','N','F'}};
    SgdpPackage package;
    SgdpSection section;
    SgdpManifestV1 manifest;
    SgdpPresentationV1 presentation;
    SgdpPresentationComponentV1 component;
    SgdpPresentationStyleV1 style;
    SgdpPresentationBindingV1 binding;
    SgdpPresentationStringV1 text;
    uint8_t *bytes;
    uint8_t *mutated;
    uint8_t *presentation_bytes;
    const uint8_t *valid_presentation_bytes;
    size_t size;
    size_t directory_end;
    uint32_t first_offset;
    uint32_t last_offset;
    uint32_t first_length;
    size_t optional_entry = 0;
    size_t presentation_entry = 0;
    size_t directory_index;
    assert(argc == 2);
    bytes = read_file(argv[1], &size);
    assert(sgdp_crc32((const uint8_t *)"123456789", 9) == UINT32_C(0xCBF43926));
    assert(sgdp_open(bytes, size, 0x2, &package) == SGDP_OK);
    assert(package.section_count == 9);
    assert(sgdp_validate_required_types(&package, known, 6) == SGDP_OK);
    assert(sgdp_validate_presentation_references(&package) == SGDP_OK);
    assert(sgdp_validate_required_types(&package, manifest_only, 1) == SGDP_ERR_UNKNOWN_REQUIRED);
    for (directory_index = 0; directory_index < package.section_count; ++directory_index) {
        size_t entry = SGDP_HEADER_SIZE + directory_index * SGDP_DIRECTORY_ENTRY_SIZE;
        if (memcmp(bytes + entry, "TST0", 4) == 0) optional_entry = entry;
        if (memcmp(bytes + entry, "PRES", 4) == 0 && read_u32be(bytes + entry + 8) == 0)
            presentation_entry = entry;
    }
    assert(optional_entry != 0 && presentation_entry != 0);
    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    write_u16be(mutated + optional_entry + 4, UINT16_MAX);
    update_crcs(mutated, size);
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_OK);
    assert(sgdp_find(&package, (const uint8_t *)"TST0", 0, &section) == SGDP_OK);
    assert(section.schema_version == UINT16_MAX);
    free(mutated);
    assert(sgdp_open(bytes, size, 0x2, &package) == SGDP_OK);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    write_u16be(mutated + presentation_entry + 4, 3);
    update_crcs(mutated, size);
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_OK);
    assert(sgdp_validate_presentation_references(&package) == SGDP_ERR_PRESENTATION);
    free(mutated);
    assert(sgdp_open(bytes, size, 0x2, &package) == SGDP_OK);
    assert(sgdp_find(&package, (const uint8_t *)"MANF", 0, &section) == SGDP_OK);
    assert(sgdp_manifest_v1_read(&section, &manifest) == SGDP_OK);
    assert(memcmp(manifest.source_engine, "RM23", 4) == 0);
    assert(memcmp(manifest.target_backend, "SGDK", 4) == 0);
    assert(manifest.compiler_version[0] == 0 && manifest.compiler_version[1] == 1
        && manifest.compiler_version[2] == 0);
    assert(manifest.project_id_length == strlen("sha256:fixture-a"));
    assert(memcmp(manifest.project_id, "sha256:fixture-a", manifest.project_id_length) == 0);
    assert(sgdp_find(&package, (const uint8_t *)"BTTL", 4, &section) == SGDP_OK);
    assert(section.schema_version == 1 && section.length == 3);
    assert(section.bytes[0] == 0x10 && section.bytes[2] == 0x30);
    assert(sgdp_find(&package, (const uint8_t *)"PRES", 0, &section) == SGDP_OK);
    assert(sgdp_presentation_v1_open(&section, &presentation) == SGDP_OK);
    assert(presentation.canvas_width == 320 && presentation.canvas_height == 224);
    assert(presentation.component_count == 2);
    assert(sgdp_presentation_v1_component_at(&presentation, 0, &component) == SGDP_OK);
    assert(component.kind == 1 && component.width == 320 && component.height == 48);
    assert(sgdp_presentation_v1_component_at(&presentation, 1, &component) == SGDP_OK);
    assert(component.kind == 2 && component.content_id == 100);
    assert(sgdp_presentation_style_v1_find(&package, 2, &style) == SGDP_OK);
    assert(style.foreground_rgba == UINT32_C(0xE8E8FFFF));
    assert(sgdp_presentation_binding_v1_find(&package, 1, &binding) == SGDP_OK);
    assert(binding.source == 1 && binding.field == 1 && binding.entity_id == 1);
    assert(sgdp_presentation_string_v1_find(&package, 100, &text) == SGDP_OK);
    assert(text.length == 6 && memcmp(text.bytes, "Status", 6) == 0);
    assert(sgdp_presentation_style_v1_find(&package, 99, &style) == SGDP_ERR_NOT_FOUND);
    assert(sgdp_find(&package, (const uint8_t *)"BIND", 0, &section) == SGDP_OK);
    bytes[section.offset + 11] = 9; /* Actor bindings cannot use the inventory count field. */
    assert(sgdp_presentation_binding_v1_find(&package, 1, &binding)
        == SGDP_ERR_PRESENTATION);
    bytes[section.offset + 11] = 1;
    assert(sgdp_presentation_v1_component_at(&presentation, 2, &component)
        == SGDP_ERR_PRESENTATION);
    presentation_bytes = (uint8_t *)malloc(section.length);
    assert(presentation_bytes != NULL);
    valid_presentation_bytes = section.bytes;
    memcpy(presentation_bytes, section.bytes, section.length);
    section.bytes = presentation_bytes;
    presentation_bytes[5] = 2;
    assert(sgdp_presentation_v1_open(&section, &presentation) == SGDP_ERR_PRESENTATION);
    memcpy(presentation_bytes, valid_presentation_bytes, section.length);
    presentation_bytes[16] = 1;
    presentation_bytes[17] = 64; /* x = 320; first component is already 320 wide. */
    assert(sgdp_presentation_v1_open(&section, &presentation) == SGDP_ERR_PRESENTATION);
    memcpy(presentation_bytes, valid_presentation_bytes, section.length);
    presentation_bytes[32] = presentation_bytes[12];
    presentation_bytes[33] = presentation_bytes[13]; /* Duplicate component id. */
    assert(sgdp_presentation_v1_open(&section, &presentation) == SGDP_ERR_PRESENTATION);
    memcpy(presentation_bytes, valid_presentation_bytes, section.length);
    presentation_bytes[14] = 6; /* V1 rejects component kinds introduced in V2. */
    assert(sgdp_presentation_v1_open(&section, &presentation) == SGDP_ERR_PRESENTATION);
    memcpy(presentation_bytes, valid_presentation_bytes, section.length);
    presentation_bytes[14] = 12; /* Unknown component kind. */
    assert(sgdp_presentation_v1_open(&section, &presentation) == SGDP_ERR_PRESENTATION);
    memcpy(presentation_bytes, valid_presentation_bytes, section.length);
    presentation_bytes[15] = 3; /* Unknown content alignment. */
    assert(sgdp_presentation_v1_open(&section, &presentation) == SGDP_ERR_PRESENTATION);
    section.bytes = valid_presentation_bytes;
    free(presentation_bytes);
    assert(sgdp_find(&package, (const uint8_t *)"PRES", 1, &section) == SGDP_OK);
    assert(sgdp_presentation_v2_open(&section, &presentation) == SGDP_OK);
    assert(presentation.component_count == 8);
    assert(sgdp_presentation_v1_component_at(&presentation, 0, &component) == SGDP_OK);
    assert(component.kind == 5 && component.content_id == 200);
    assert(sgdp_presentation_v1_component_at(&presentation, 1, &component) == SGDP_OK);
    assert(component.kind == 4 && component.binding_id == 3);
    assert(sgdp_presentation_v1_component_at(&presentation, 2, &component) == SGDP_OK);
    assert(component.kind == 6); /* Cursor. */
    assert(sgdp_presentation_v1_component_at(&presentation, 3, &component) == SGDP_OK);
    assert(component.kind == 7); /* Portrait. */
    assert(sgdp_presentation_v1_component_at(&presentation, 4, &component) == SGDP_OK);
    assert(component.kind == 8); /* Menu. */
    assert(sgdp_presentation_v1_component_at(&presentation, 5, &component) == SGDP_OK);
    assert(component.kind == 9); /* Dialogue. */
    assert(sgdp_presentation_v1_component_at(&presentation, 6, &component) == SGDP_OK);
    assert(component.kind == 10); /* Indicator. */
    assert(sgdp_presentation_v1_component_at(&presentation, 7, &component) == SGDP_OK);
    assert(component.kind == 11); /* Animation. */
    assert(sgdp_find(&package, (const uint8_t *)"PRES", 0, &section) == SGDP_OK);
    bytes[section.offset + 24] = 0;
    bytes[section.offset + 25] = 99; /* Unknown style reference. */
    assert(sgdp_validate_presentation_references(&package) == SGDP_ERR_PRESENTATION);
    bytes[section.offset + 24] = 0;
    bytes[section.offset + 25] = 1;
    assert(sgdp_validate_presentation_references(&package) == SGDP_OK);
    assert(sgdp_find(&package, (const uint8_t *)"STRS", 0, &section) == SGDP_OK);
    bytes[section.offset + 14] = 0xFF; /* Invalid UTF-8 in the first text record. */
    assert(sgdp_presentation_string_v1_find(&package, 100, &text) == SGDP_ERR_PRESENTATION);
    bytes[section.offset + 14] = 'S';
    assert(sgdp_find(&package, (const uint8_t *)"MISS", 0, &section) == SGDP_ERR_NOT_FOUND);
    assert(sgdp_open(bytes, size, 0, &package) == SGDP_ERR_CAPABILITY);

    mutated = (uint8_t *)malloc(size + 1);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    mutated[size] = 0;
    assert(sgdp_open(mutated, size + 1, 0x2, &package) == SGDP_ERR_HEADER);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    mutated[size - 1] ^= 1;
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_CHECKSUM);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    mutated[8] ^= 1; /* Header capability bits are protected by header CRC. */
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_CHECKSUM);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    first_offset = read_u32be(mutated + SGDP_HEADER_SIZE + 12);
    mutated[first_offset] ^= 1;
    update_crcs(mutated, size); /* Body checksum matches; section checksum must fail. */
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_CHECKSUM);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    directory_end = SGDP_HEADER_SIZE + 9u * SGDP_DIRECTORY_ENTRY_SIZE;
    /* Directory is sorted by FourCC: BTTL is entry 1 and TST0 is entry 8. */
    first_offset = read_u32be(mutated + SGDP_HEADER_SIZE + SGDP_DIRECTORY_ENTRY_SIZE + 12);
    first_length = read_u32be(mutated + SGDP_HEADER_SIZE + SGDP_DIRECTORY_ENTRY_SIZE + 16);
    /* TST0 has the same payload bytes as BTTL. Point it at BTTL; both section
       CRCs stay valid, so the reader must detect the range overlap itself. */
    last_offset = SGDP_HEADER_SIZE + 8u * SGDP_DIRECTORY_ENTRY_SIZE;
    write_u32be(mutated + last_offset + 12, first_offset);
    update_crcs(mutated, size);
    assert(directory_end <= size);
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_OVERLAP);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    /* BTTL and TST0 contain the same three bytes. Swap their locations while
       leaving the directory sorted by FourCC, so payload order differs. */
    last_offset = SGDP_HEADER_SIZE + 8u * SGDP_DIRECTORY_ENTRY_SIZE;
    first_offset = read_u32be(mutated + SGDP_HEADER_SIZE + SGDP_DIRECTORY_ENTRY_SIZE + 12);
    first_length = read_u32be(mutated + SGDP_HEADER_SIZE + SGDP_DIRECTORY_ENTRY_SIZE + 16);
    {
        uint32_t other_offset = read_u32be(mutated + last_offset + 12);
        uint32_t other_length = read_u32be(mutated + last_offset + 16);
        uint32_t first_crc = read_u32be(mutated + SGDP_HEADER_SIZE + SGDP_DIRECTORY_ENTRY_SIZE + 24);
        uint32_t other_crc = read_u32be(mutated + last_offset + 24);
        write_u32be(mutated + SGDP_HEADER_SIZE + SGDP_DIRECTORY_ENTRY_SIZE + 12, other_offset);
        write_u32be(mutated + SGDP_HEADER_SIZE + SGDP_DIRECTORY_ENTRY_SIZE + 16, other_length);
        write_u32be(mutated + SGDP_HEADER_SIZE + SGDP_DIRECTORY_ENTRY_SIZE + 24, other_crc);
        write_u32be(mutated + last_offset + 12, first_offset);
        write_u32be(mutated + last_offset + 16, first_length);
        write_u32be(mutated + last_offset + 24, first_crc);
    }
    update_crcs(mutated, size);
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_OK);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    /* A non-zero byte in the gap after BTTL must not be silently accepted. */
    mutated[first_offset + first_length] = 0x7f;
    update_crcs(mutated, size);
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_PADDING);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    /* Exercise offset + length bounds without allowing size_t wraparound. */
    write_u32be(mutated + last_offset + 12, UINT32_C(0xFFFFFFF0));
    update_crcs(mutated, size);
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_SECTION);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    mutated[5] = 2; /* Unsupported major version; body CRC is unaffected. */
    write_u32be(mutated + 28, sgdp_crc32(mutated, 28));
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_VERSION);
    mutated[5] = 1;
    mutated[6] = 0;
    mutated[7] = 1; /* Unsupported minor version 1; reader supports minor 0. */
    write_u32be(mutated + 28, sgdp_crc32(mutated, 28));
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_VERSION);
    free(mutated);

    free(bytes);
    puts("Rust-produced SGDP package accepted by C; malformed cases rejected");
    return 0;
}
