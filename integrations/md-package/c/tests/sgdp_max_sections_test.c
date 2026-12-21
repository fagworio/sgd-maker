#include "sgd_package.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    FILE *file;
    long length;
    uint8_t *bytes;
    SgdpPackage package;
    assert(argc == 2);
    file = fopen(argv[1], "rb");
    assert(file != NULL);
    assert(fseek(file, 0, SEEK_END) == 0);
    length = ftell(file);
    assert(length > 0);
    assert(fseek(file, 0, SEEK_SET) == 0);
    bytes = (uint8_t *)malloc((size_t)length);
    assert(bytes != NULL);
    assert(fread(bytes, 1, (size_t)length, file) == (size_t)length);
    assert(fclose(file) == 0);
    assert(sgdp_open(bytes, (size_t)length, 0, &package) == SGDP_OK);
    assert(package.section_count == SGDP_MAX_SECTIONS);
    free(bytes);
    puts("maximum-section SGDP package accepted by C");
    return 0;
}
