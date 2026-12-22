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
| `Answered id answer` | A system screen opened by an `Ask` node finished |
| `Reported id event values` | A [custom component](custom-components.md) has something to say |

An event reports something **finished**. A back swipe sends `Left` when the transition
completes; one that was abandoned sends nothing.

An event can cross a removal on the way. The core drops events for nodes that are gone, and asks
again whether an action is enabled before running it. An `Answered` event for a node that is gone
is dropped with its files deleted (see [System](system.md#files)).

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

## Asking the system

An `Ask` (`Kind` tag 60) is a child of the `Action` it belongs to. It carries a `Request`
(`PropKey` tag 50), a tagged request with its data. The renderer presents the system's own
screen and answers once with `Answered` (event tag 30) naming the `Ask` node.

| Request tag | Request | Data |
| --- | --- | --- |
| 0 | `Share` | optional text, optional address, files |
| 1 | `Browse` | address |
| 2 | `PickMedia` | limit, 1 to 32 |
| 3 | `TakePhoto` | — |
| 4 | `PickFile` | multiple flag |
| 5 | `Scan` | — |
| 6 | `ComposeMail` | recipients, optional subject, optional body |
| 7 | `ComposeMessage` | recipients, optional body |
| 8 | `PickContact` | — |
| 9 | `ShowContact` | contact |
| 10 | `AddEvent` | title, start, end, optional notes |
| 11 | `Preview` | files |
| 12 | `SignIn` | nonce |
| 13 | — | retired: `pay` removed, tag never reused |
| 14 | `AddPass` | file |
| 15 | `Define` | term |
| 16 | `CurrentLocation` | — |
| 17 | `EditVideo` | file |
| 18 | `ShowPlace` | place |
| 19 | `LookAround` | place |

| Answer tag | Answer | Data |
| --- | --- | --- |
| 0 | `Nothing` | — |
| 1 | `Files` | files |
| 2 | `Contact` | identifier, name, phone numbers, addresses |
| 3 | `Place` | name, latitude, longitude |
| 4 | `Credential` | identifier, optional name, optional email, optional token, optional code |
| 5 | `Cancelled` | — |
| 6 | `Refused` | refusal tag: 0 `Denied`, 1 `Unavailable`, 2 `Failed` |
| 7 | `File` | one file |

A file is three texts: path, content type, original name. A file answer is either one file or a
list of files, and names its copies in Ferrux's temporary directory; its bytes never cross this
wire. Messages carry no artificial length or count limits: the reader checks every length
against the bytes that are left, so a message is bounded by its own size. An unknown tag, a
place off the earth, a media limit of zero, an event whose end is not after its start, or a
number that is not finite is a decode error, never guessed. `Event::decode` and `Batch::decode`
are total over arbitrary bytes.

The full request and answer model is in
[`crates/protocol/src/ask.rs`](../../crates/protocol/src/ask.rs).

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
| Moment | `0`, date; or `1`, time |
| DateTime | Date, then time |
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
