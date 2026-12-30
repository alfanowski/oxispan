# Security

Oxispan is not ready for production, and no version is supported yet. A hole in it is still
worth knowing about now.

**Do not open a public issue.** [Report it privately](https://github.com/alfanowski/oxispan/security/advisories/new):
only the maintainer sees it.

## What matters most

- A message that makes decoding panic, hang or allocate without limit. The
  [wire format](../docs/spec/protocol.md) refuses any malformed input.
- A web page that a `Web` shows and that ends up trusted without being the app's own.
- A credential, or the path of a user's file, in a log.
- A file from another app that lands outside the directory made for it.
- Memory misused across the C boundary, in `crates/ffi`.
