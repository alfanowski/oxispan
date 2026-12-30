// The functions `oxispan_ffi::export!` gives an app. See crates/ffi.

#ifndef OXISPAN_H
#define OXISPAN_H

#include <stddef.h>
#include <stdint.h>

typedef struct OxispanRuntime OxispanRuntime;

// Receives a batch on the core thread. The last call has no bytes.
typedef void (*OxispanShow)(void *_Nonnull context, const uint8_t *_Nullable bytes, size_t length);

// Receives the kept bytes on the calling thread, valid during the call.
typedef void (*OxispanTake)(void *_Nullable context, const uint8_t *_Nonnull bytes, size_t length);

// Starts the app. `kept` is copied before this returns; null or zero length starts fresh.
OxispanRuntime *_Nonnull oxispan_start(void *_Nonnull context, OxispanShow _Nonnull show,
    const uint8_t *_Nullable kept, size_t length);
void oxispan_dispatch(const OxispanRuntime *_Nonnull runtime, const uint8_t *_Nonnull bytes, size_t length);
// Asks for the kept bytes and calls `take` at most once, on the calling thread, before returning.
// `take` may be null. Never call from `show`: the core cannot wait for itself.
void oxispan_save(const OxispanRuntime *_Nonnull runtime, void *_Nullable context, OxispanTake _Nullable take);
void oxispan_stop(OxispanRuntime *_Nonnull runtime);

#endif
