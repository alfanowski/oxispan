# Protocol

Version 1. Implemented in [`ferrux-protocol`](../../crates/protocol); the
reference renderer is [`ferrux-headless`](../../crates/headless).

The core sends **batches**, the renderer sends **events**. Both are bytes.

## Batches

A batch is everything that changed in one turn of the core.

| Op | Effect |
| --- | --- |
| `Create id kind` | A new node, attached to nothing |
| `Set id property` | The node says this now, in place of what it said for the same key |
| `Clear id key` | The node no longer says anything for this key |
| `Place parent child after` | The child goes right after that sibling, or first when there is none; if it was attached elsewhere, it moves |
| `Remove id` | The node and everything under it are gone |

The core guarantees that:

- batches are numbered from 1, without gaps;
- every node is created before it is named, and never named after it is removed;
- ids are never reused, and id 0 is the root, which always exists;
- a `Clear` names a property that was set.

A renderer must:

- apply a batch whole, between two frames;
- treat a broken guarantee as a bug to report, not as something to repair.

### Why siblings, not indexes

While a list is being reordered, an index means something different at every step.
"After node 12" does not. Reordering uses the fewest `Place` operations possible: the
longest run of rows already in order stays, the others move.

## Events

| Event | When |
| --- | --- |
| `Activated id` | A row or an action was activated |
| `TextEdited id text revision` | A field's text changed under the user's hands |
| `Toggled id on` | A toggle was switched |
| `Selected id index` | An option was chosen, or a tab opened |
| `Picked id moment` | A date or a time was picked |
| `Slid id amount` | A slider was let go, or a stepper changed |
| `Left id` | The user left a page or a sheet |
| `Spanned id from to` | A range slider was let go |
| `PeriodPicked id from to` | A first and a last day were picked |
| `Chosen id indexes` | The chosen filters changed |
| `TokensEdited id tokens` | A token was added or taken away |
| `ColorPicked id color` | A colour was picked |
| `FontPicked id family` | A typeface was picked |
| `Pasted id text` | The user handed over copied text |
| `Navigated id address` | A web view went to another address inside its hosts |
| `Played id playing` | A video started or stopped playing |
| `Drawn id drawing revision` | A stroke ended and the canvas changed |
| `Reported id event values` | A [custom component](custom-components.md) has something to say |

An event reports something **finished**. A back swipe sends `Left` when the transition
completes; one that is abandoned sends nothing.

An event can cross a removal on the way. The core drops events for nodes that are gone,
and asks again whether an action is enabled before running it.

A question asked by `Confirm` stays on the renderer's side. The action's `Activated`, or
`Toggled` for a toggle action, is sent only after a yes.

A toggle action is an `Action` with `On`; it reports `Toggled`, not `Activated`. A calendar
reports `Picked` with a date only, and its marked days are sorted and without repeats.

## Custom components

A `Custom` node says two things more than the others: `Component`, the name in its contract, and
`Data`, one value that crosses whole when any part of it changes. Its events come back as
`Reported`, numbered from 0 in the order of the contract.

A value says what it is, so a renderer can read it without knowing the contract:

| Value | Tag | Holds |
| --- | --- | --- |
| Flag | 0 | A boolean |
| Number | 1 | An amount |
| Text | 2 | A text |
| Numbers | 3 | Length, then amounts, packed |
| List | 4 | Length, then values, each with its tag |

A record is a list of its fields, in order. An optional value is a list of none or one. Lists go
at most 16 deep: beyond that, the message is refused.

## Text

The renderer owns the text while it is being typed. `Field`, `Editor` and `Search` all
follow this rule; cancelling a search reports an empty text.

1. Each field counts its own edits. `TextEdited` carries the count as `revision`.
2. When the core writes to a field, it adds the last revision it had seen.
3. The renderer drops a write whose revision is older than its own count.

So a late write never undoes a keystroke. The core never echoes back what the user
typed, because even an identical write can move the cursor or break autocorrection.

## Leaving a page

When the user goes back by hand, the page has already left the screen when the core
hears of it. The core answers with the usual `Remove`, and the renderer drops its node
without a second transition.

## Views

The words the system draws have these tags: `Web` 70, `Video` 71, `Map` 72,
`LinkPreview` 73, `Drawing` 74 and `Pin` 75, the children of a map.

| Property | Says |
| --- | --- |
| `Address` | Where a web view or link preview goes |
| `Hosts` | The additional hosts a web view keeps inside, beside the host of `Address` |
| `Persistent` | Whether a web view keeps its cookies and data across pages (`persistent`) |
| `Playing` | Whether a video is playing |
| `Coordinate` | Where a pin stands: latitude within `[-90, 90]`, longitude within `[-180, 180]`, both finite |
| `Drawing` | A bounded drawing and the last `Drawn` revision the core had seen |

A web navigation is decided in the renderer from `Hosts` and the host of `Address`, because the
core cannot answer while WebKit waits. The renderer parses the address it loads with the
system's own URL parser. Sub-frames stay inside. In the main frame, an http(s) address whose
host is inside stays inside; an outside host opens in the browser only when it is http(s) and
the user followed a link; everything else is cancelled. A link asking for a new window stays in
the main frame when it is inside and follows the same outside rule otherwise.

A redirect is asked again on its destination with the navigation type of the navigation it came
from. A redirect from a link the user followed to an outside host opens in the browser; a
redirect from a script, form, history or reload to an outside host is cancelled. While the
app's own address is loading, its main frame may follow any http(s) redirect wherever it leads,
and the host where it ends joins the inside ones; afterwards that host stays inside like the
others. Inside redirects are allowed.

When a page cannot load, or its web process ends, the renderer shows the system's unavailable
state with a way to try again; after `webViewWebContentProcessDidTerminate` it reloads. What the
renderer pauses to save power is not reported as `Played`: only the user's play and pause are.

A coordinate that is not on the Earth is refused when it is built and when it is read
(`Coordinate`). A drawing is at most `Drawing::MAX_BYTES` (1 MiB), and a longer one is
refused (`TooLarge`). Like text, a drawing carries a revision: the renderer owns the canvas
while a stroke is under way and drops a write older than its last `Drawn`. A stroke that would
take the drawing past the limit is undone and the user is told; the core never receives one
that is too large.

A map's places are `Pin` children, reconciled by key like a list's rows. Choosing one sends
`Activated` for the pin, every time it is chosen. The visible region is the renderer's: it fits
the places at first and then belongs to the user.

`Web`, `Video`, `Map` and `Drawing` may also be the only content of a `Page`: the page gives
them its whole room without a collection view.

## Bytes

| Element | Encoding |
| --- | --- |
| Message | One version byte, then the content, then nothing |
| Integer, id, length | Unsigned LEB128 |
| Text | Length in bytes, then UTF-8 |
| Boolean | One byte, `0` or `1` |
| Amount | IEEE 754 double, little-endian; never infinite, never NaN |
| Date | `0`, year, month, day; always Gregorian |
| Time | `1`, hour, minute |
| Drawing | Length in bytes, then the bytes |
| Colour | Red, green, blue bytes, in sRGB |
| Text, index or day list | Count, then each item |
| Kind, property key, symbol, role, purpose, op, event, value | One byte, a tag that never changes meaning |
| Batch | Sequence, number of ops, ops |
| "No sibling" in `Place` | Id 0, since the root follows nobody |

The tags are the numbers in the source: [kinds, roles, purposes and
symbols](../../crates/protocol/src/vocabulary.rs), [property
keys](../../crates/protocol/src/prop.rs),
[ops](../../crates/protocol/src/op.rs) and
[events](../../crates/protocol/src/event.rs).

Core and renderer ship in the same binary, so versions are never negotiated: a
mismatch is a build mistake and is refused.

## The boundary

Three functions are enough:

| Function | C | Kotlin | Does |
| --- | --- | --- | --- |
| start | `ferrux_start` | `Native.start` | Starts the core thread and registers the callback that receives batches |
| dispatch | `ferrux_dispatch` | `Native.dispatch` | Hands over one event; returns at once |
| stop | `ferrux_stop` | `Native.stop` | Stops the core thread, which then lets go of the callback |

[Decision 6](../decisions/0006-byte-boundary.md) explains why this and not generated bindings.
