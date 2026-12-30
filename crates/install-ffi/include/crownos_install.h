#ifndef CROWNOS_INSTALL_H
#define CROWNOS_INSTALL_H
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
// Pass NUL-terminated UTF-8 strings and a separate writable output buffer.
// 0 = success, 1 = invalid input, 2 = catalog refused, 3 = buffer too short.
int crownos_catalog_select(const char *catalog_json, const char *signature_hex,
    const char *public_key_hex, const char *host, const char *architecture,
    const char *model, char *output, size_t capacity);
#ifdef __cplusplus
}
#endif
#endif
