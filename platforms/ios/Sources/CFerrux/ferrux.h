// The functions `ferrux_ffi::export!` gives an app. See crates/ffi.

#ifndef FERRUX_H
#define FERRUX_H

#include <stddef.h>
#include <stdint.h>

typedef struct FerruxRuntime FerruxRuntime;

// Receives a batch on the core thread. The last call has no bytes.
typedef void (*FerruxShow)(void *_Nonnull context, const uint8_t *_Nullable bytes, size_t length);

FerruxRuntime *_Nonnull ferrux_start(void *_Nonnull context, FerruxShow _Nonnull show);
void ferrux_dispatch(const FerruxRuntime *_Nonnull runtime, const uint8_t *_Nonnull bytes, size_t length);
void ferrux_stop(FerruxRuntime *_Nonnull runtime);

#endif
