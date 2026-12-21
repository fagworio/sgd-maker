#include "sgd_package.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int contains_bytes(const uint8_t *haystack, size_t haystack_size,
                          const char *needle, size_t needle_size) {
    size_t index;
    if (needle_size > haystack_size) return 0;
    for (index = 0; index <= haystack_size - needle_size; index++) {
        if (memcmp(haystack + index, needle, needle_size) == 0) return 1;
    }
    return 0;
}

static void test_initial_party_negative_cases(void) {
    uint8_t payload[12] = {'P', 'T', 'Y', '1', 1, 0, 0, 1, 0, 0, 0, 1};
    SgdpSection section = {
        .type = {'P', 'T', 'Y', '1'},
        .schema_version = 1,
        .flags = SGDP_FLAG_REQUIRED,
        .length = sizeof(payload),
        .alignment = 4,
        .bytes = payload,
    };
    SgdpInitialPartyV1 party;
    uint32_t actor_id;

    assert(sgdp_initial_party_v1_open(&section, &party) == SGDP_OK);
    assert(sgdp_initial_party_v1_actor_at(&party, 0, &actor_id) == SGDP_OK);
    assert(actor_id == 1);
    assert(sgdp_initial_party_v1_actor_at(&party, 1, &actor_id) == SGDP_ERR_INITIAL_PARTY);

    payload[4] = 9;
    assert(sgdp_initial_party_v1_open(&section, &party) == SGDP_ERR_INITIAL_PARTY);
    payload[4] = 1;
    payload[5] = 1;
    assert(sgdp_initial_party_v1_open(&section, &party) == SGDP_ERR_INITIAL_PARTY);
    payload[5] = 0;
    memset(payload + 8, 0, 4);
    assert(sgdp_initial_party_v1_open(&section, &party) == SGDP_ERR_INITIAL_PARTY);
    payload[11] = 2;
    payload[4] = 2;
    assert(sgdp_initial_party_v1_open(&section, &party) == SGDP_ERR_INITIAL_PARTY);
    payload[4] = 1;
    payload[6] = 0;
    payload[7] = 0;
    section.length = 8;
    assert(sgdp_initial_party_v1_open(&section, &party) == SGDP_OK);
    assert(party.actor_count == 0);
}

int main(int argc, char **argv) {
    FILE *file;
    long file_size;
    uint8_t *bytes;
    SgdpPackage package;
    SgdpSection section;
    SgdpManifestV1 manifest;
    SgdpInitialPartyV1 party;
    uint32_t first_actor_id;
    static const uint8_t known[][4] = {
        {'M','A','N','F'}, {'P','I','N','F'}, {'C','A','T','L'}, {'P','T','Y','1'}
    };
    assert(argc == 2);
    test_initial_party_negative_cases();
    file = fopen(argv[1], "rb");
    assert(file != NULL);
    assert(fseek(file, 0, SEEK_END) == 0);
    file_size = ftell(file);
    assert(file_size > 0);
    assert(fseek(file, 0, SEEK_SET) == 0);
    bytes = malloc((size_t)file_size);
    assert(bytes != NULL);
    assert(fread(bytes, 1, (size_t)file_size, file) == (size_t)file_size);
    assert(fclose(file) == 0);
    assert(sgdp_open(bytes, (size_t)file_size, 0, &package) == SGDP_OK);
    assert(package.section_count == 4);
    assert(sgdp_validate_required_types(&package, known, 4) == SGDP_OK);
    assert(sgdp_find(&package, (const uint8_t *)"MANF", 0, &section) == SGDP_OK);
    assert(sgdp_manifest_v1_read(&section, &manifest) == SGDP_OK);
    assert(memcmp(manifest.source_engine, "RM23", 4) == 0);
    assert(memcmp(manifest.target_backend, "SGDK", 4) == 0);
    assert(manifest.project_id_length == 71);
    assert(manifest.source_revision_length == 71);
    assert(memcmp(manifest.project_id, "sha256:", 7) == 0);
    assert(memcmp(manifest.source_revision, "sha256:", 7) == 0);
    assert(sgdp_find(&package, (const uint8_t *)"PINF", 0, &section) == SGDP_OK);
    assert(section.length > 0);
    assert(contains_bytes(section.bytes, section.length, "\"counts\"", 8));
    assert(sgdp_find(&package, (const uint8_t *)"CATL", 0, &section) == SGDP_OK);
    assert(contains_bytes(section.bytes, section.length, "Project Core read-only catalog snapshot 1.0", sizeof("Project Core read-only catalog snapshot 1.0") - 1));
    assert(contains_bytes(section.bytes, section.length, "battler_animations", sizeof("battler_animations") - 1));
    assert(sgdp_find(&package, (const uint8_t *)"PTY1", 0, &section) == SGDP_OK);
    assert(sgdp_initial_party_v1_open(&section, &party) == SGDP_OK);
    assert(party.source == 1 || party.source == 2);
    if (party.source == 2) assert(party.actor_count == 1);
    for (uint16_t i = 0; i < party.actor_count; ++i) {
        assert(sgdp_initial_party_v1_actor_at(&party, i, &first_actor_id) == SGDP_OK);
        assert(first_actor_id > 0);
    }
    if (party.source == 2) assert(first_actor_id == 1);
    free(bytes);
    puts("Project Core snapshot package accepted by C; provenance validated");
    return 0;
}
