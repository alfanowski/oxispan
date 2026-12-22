# iOS renderer

Not started. It belongs to the [first milestone](../../docs/roadmap.md).

A Swift package that turns the [protocol](../../docs/spec/protocol.md) into UIKit.

- **UIKit, not SwiftUI:** the protocol sends precise changes, and UIKit accepts them as
  they are. A diffable data source already works by identity, as the protocol does.
- **Lists** are `UICollectionView` with a diffable data source. A changed row is
  reconfigured, not reloaded.
- **A batch** is applied on the main thread, in one pass.
- **`Left`** is sent when the navigation transition completes, never when it starts.
- **Text** follows the revision rule. A field is never written to while it holds marked
  text.

`ferrux-headless` defines correct behaviour: given the same batches, the two trees must be
equal.
