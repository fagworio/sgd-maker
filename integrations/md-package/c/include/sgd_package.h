#ifndef SGD_PACKAGE_H
#define SGD_PACKAGE_H

#include <stddef.h>
#include <stdint.h>

#define SGDP_HEADER_SIZE 32u
#define SGDP_DIRECTORY_ENTRY_SIZE 28u
#define SGDP_MAX_SECTIONS 256u
#define SGDP_FLAG_REQUIRED 1u

typedef enum {
    SGDP_OK = 0,
    SGDP_ERR_TRUNCATED,
    SGDP_ERR_MAGIC,
    SGDP_ERR_VERSION,
    SGDP_ERR_CAPABILITY,
    SGDP_ERR_HEADER,
    SGDP_ERR_SECTION_COUNT,
    SGDP_ERR_MANIFEST,
    SGDP_ERR_SECTION,
    SGDP_ERR_ORDER,
    SGDP_ERR_OVERLAP,
    SGDP_ERR_PADDING,
    SGDP_ERR_CHECKSUM,
    SGDP_ERR_UNKNOWN_REQUIRED,
    SGDP_ERR_NOT_FOUND,
    SGDP_ERR_PRESENTATION,
    SGDP_ERR_INITIAL_PARTY
} SgdpStatus;

typedef struct {
    uint32_t required_capabilities;
    uint16_t section_count;
    const uint8_t *bytes;
    size_t size;
} SgdpPackage;

typedef struct {
    uint8_t type[4];
    uint16_t schema_version;
    uint16_t flags;
    uint32_t id;
    uint32_t offset;
    uint32_t length;
    uint16_t alignment;
    const uint8_t *bytes;
} SgdpSection;

typedef struct {
    uint8_t source_engine[4];
    uint8_t target_backend[4];
    uint16_t compiler_version[3];
    const uint8_t *project_id;
    uint16_t project_id_length;
    const uint8_t *source_revision;
    uint16_t source_revision_length;
} SgdpManifestV1;

typedef struct {
    const uint8_t *bytes;
    uint16_t actor_count;
    uint8_t source;
} SgdpInitialPartyV1;

typedef struct {
    const uint8_t *bytes;
    size_t length;
    uint16_t canvas_width;
    uint16_t canvas_height;
    uint16_t component_count;
} SgdpPresentationV1;

typedef struct {
    uint16_t id;
    uint8_t kind;
    uint8_t alignment;
    uint16_t x;
    uint16_t y;
    uint16_t width;
    uint16_t height;
    uint16_t style_id;
    uint16_t binding_id;
    uint32_t content_id;
} SgdpPresentationComponentV1;

typedef struct {
    uint16_t id;
    uint32_t foreground_rgba;
    uint32_t background_rgba;
} SgdpPresentationStyleV1;

typedef struct {
    uint16_t id;
    uint8_t source;
    uint8_t field;
    uint32_t entity_id;
} SgdpPresentationBindingV1;

typedef struct {
    uint32_t id;
    const uint8_t *bytes;
    uint16_t length;
} SgdpPresentationStringV1;

SgdpStatus sgdp_open(const uint8_t *bytes, size_t size,
                     uint32_t supported_capabilities, SgdpPackage *out);
SgdpStatus sgdp_section_at(const SgdpPackage *package, uint16_t index,
                           SgdpSection *out);
SgdpStatus sgdp_find(const SgdpPackage *package, const uint8_t type[4],
                     uint32_t id, SgdpSection *out);
SgdpStatus sgdp_validate_required_types(const SgdpPackage *package,
                                        const uint8_t (*known_types)[4],
                                        size_t known_count);
SgdpStatus sgdp_manifest_v1_read(const SgdpSection *section, SgdpManifestV1 *out);
SgdpStatus sgdp_initial_party_v1_open(const SgdpSection *section, SgdpInitialPartyV1 *out);
SgdpStatus sgdp_initial_party_v1_actor_at(
    const SgdpInitialPartyV1 *party, uint16_t index, uint32_t *actor_id);
SgdpStatus sgdp_presentation_v1_open(const SgdpSection *section,
                                      SgdpPresentationV1 *out);
SgdpStatus sgdp_presentation_v2_open(const SgdpSection *section,
                                      SgdpPresentationV1 *out);
SgdpStatus sgdp_presentation_v1_component_at(
    const SgdpPresentationV1 *presentation, uint16_t index,
    SgdpPresentationComponentV1 *out);
SgdpStatus sgdp_presentation_style_v1_find(
    const SgdpPackage *package, uint16_t id, SgdpPresentationStyleV1 *out);
SgdpStatus sgdp_presentation_binding_v1_find(
    const SgdpPackage *package, uint16_t id, SgdpPresentationBindingV1 *out);
SgdpStatus sgdp_presentation_string_v1_find(
    const SgdpPackage *package, uint32_t id, SgdpPresentationStringV1 *out);
SgdpStatus sgdp_validate_presentation_references(const SgdpPackage *package);
uint32_t sgdp_crc32(const uint8_t *bytes, size_t size);

#endif
