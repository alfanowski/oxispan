// The functions `ferrux_ffi::export!` gives an app. See crates/ffi.

#ifndef FERRUX_H
#define FERRUX_H

#include <stddef.h>
#include <stdint.h>

typedef struct FerruxRuntime FerruxRuntime;

// Receives a batch on the core thread. The last call has no bytes.
typedef void (*FerruxShow)(void *_Nonnull context, const uint8_t *_Nullable bytes, size_t length);

// Receives the kept bytes on the calling thread, valid during the call.
typedef void (*FerruxTake)(void *_Nullable context, const uint8_t *_Nonnull bytes, size_t length);

// Starts the app. `kept` is copied before this returns; null or zero length starts fresh.
FerruxRuntime *_Nonnull ferrux_start(void *_Nonnull context, FerruxShow _Nonnull show,
    const uint8_t *_Nullable kept, size_t length);
void ferrux_dispatch(const FerruxRuntime *_Nonnull runtime, const uint8_t *_Nonnull bytes, size_t length);
// Asks for the kept bytes and calls `take` at most once, on the calling thread, before returning.
// `take` may be null. Never call from `show`: the core cannot wait for itself.
void ferrux_save(const FerruxRuntime *_Nonnull runtime, void *_Nullable context, FerruxTake _Nullable take);
void ferrux_stop(FerruxRuntime *_Nonnull runtime);

#endif
