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
    static const uint8_t known[][4] = {{'B','T','T','L'}, {'M','A','N','F'}};
    static const uint8_t manifest_only[][4] = {{'M','A','N','F'}};
    SgdpPackage package;
    SgdpSection section;
    SgdpManifestV1 manifest;
    uint8_t *bytes;
    uint8_t *mutated;
    size_t size;
    size_t directory_end;
    uint32_t first_offset;
    uint32_t third_offset;
    assert(argc == 2);
    bytes = read_file(argv[1], &size);
    assert(sgdp_crc32((const uint8_t *)"123456789", 9) == UINT32_C(0xCBF43926));
    assert(sgdp_open(bytes, size, 0x2, &package) == SGDP_OK);
    assert(package.section_count == 4);
    assert(sgdp_validate_required_types(&package, known, 2) == SGDP_OK);
    assert(sgdp_validate_required_types(&package, manifest_only, 1) == SGDP_ERR_UNKNOWN_REQUIRED);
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
    directory_end = SGDP_HEADER_SIZE + 4u * SGDP_DIRECTORY_ENTRY_SIZE;
    first_offset = read_u32be(mutated + SGDP_HEADER_SIZE + 12);
    /* TST0 has the same payload bytes as BTTL. Point it at BTTL; both section
       CRCs stay valid, so the reader must detect the range overlap itself. */
    third_offset = SGDP_HEADER_SIZE + 3u * SGDP_DIRECTORY_ENTRY_SIZE;
    write_u32be(mutated + third_offset + 12, first_offset);
    update_crcs(mutated, size);
    assert(directory_end <= size);
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_OVERLAP);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    /* A non-zero byte in the gap after BTTL must not be silently accepted. */
    mutated[directory_end + 3] = 0x7f;
    update_crcs(mutated, size);
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_PADDING);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    /* Exercise offset + length bounds without allowing size_t wraparound. */
    write_u32be(mutated + third_offset + 12, UINT32_C(0xFFFFFFF0));
    update_crcs(mutated, size);
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_SECTION);
    free(mutated);

    mutated = (uint8_t *)malloc(size);
    assert(mutated != NULL);
    memcpy(mutated, bytes, size);
    mutated[5] = 2; /* Unsupported major version; body CRC is unaffected. */
    write_u32be(mutated + 28, sgdp_crc32(mutated, 28));
    assert(sgdp_open(mutated, size, 0x2, &package) == SGDP_ERR_VERSION);
    free(mutated);

    free(bytes);
    puts("Rust-produced SGDP package accepted by C; malformed cases rejected");
    return 0;
}
