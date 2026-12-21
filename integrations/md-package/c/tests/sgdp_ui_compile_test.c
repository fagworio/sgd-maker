#include "sgd_package.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint8_t *read_file(const char *path, size_t *size_out) {
    FILE *file = fopen(path, "rb");
    long length;
    uint8_t *bytes;
    assert(file != NULL);
    assert(fseek(file, 0, SEEK_END) == 0);
    length = ftell(file);
    assert(length > 0);
    assert(fseek(file, 0, SEEK_SET) == 0);
    bytes = (uint8_t *)malloc((size_t)length);
    assert(bytes != NULL);
    assert(fread(bytes, 1, (size_t)length, file) == (size_t)length);
    assert(fclose(file) == 0);
    *size_out = (size_t)length;
    return bytes;
}

int main(int argc, char **argv) {
    size_t size;
    uint8_t *bytes;
    SgdpPackage package;
    SgdpSection section;
    SgdpManifestV1 manifest;
    SgdpPresentationV1 scene;
    SgdpPresentationComponentV1 component;
    SgdpPresentationStringV1 text;

    assert(argc == 2);
    bytes = read_file(argv[1], &size);
    assert(sgdp_open(bytes, size, 0, &package) == SGDP_OK);
    assert(sgdp_validate_presentation_references(&package) == SGDP_OK);

    assert(sgdp_find(&package, (const uint8_t *)"MANF", 0, &section) == SGDP_OK);
    assert(sgdp_manifest_v1_read(&section, &manifest) == SGDP_OK);
    assert(manifest.compiler_version[0] == 0 && manifest.compiler_version[1] == 3
        && manifest.compiler_version[2] == 0);

    assert(sgdp_find(&package, (const uint8_t *)"PRES", 3, &section) == SGDP_OK);
    assert(section.schema_version == 1);
    assert(sgdp_presentation_v1_open(&section, &scene) == SGDP_OK);
    assert(scene.component_count == 1);
    assert(sgdp_presentation_v1_component_at(&scene, 0, &component) == SGDP_OK);
    assert(component.kind == 2 && component.binding_id == 1 && component.content_id == 100);

    assert(sgdp_find(&package, (const uint8_t *)"PRES", 8, &section) == SGDP_OK);
    assert(section.schema_version == 2);
    assert(sgdp_presentation_v2_open(&section, &scene) == SGDP_OK);
    assert(scene.component_count == 1);
    assert(sgdp_presentation_v1_component_at(&scene, 0, &component) == SGDP_OK);
    assert(component.kind == 6 && component.alignment == 1);
    assert(sgdp_presentation_string_v1_find(&package, 100, &text) == SGDP_OK);
    assert(text.length == 6 && memcmp(text.bytes, "Status", 6) == 0);

    free(bytes);
    puts("declarative UI compiler output accepted by C reader");
    return 0;
}
