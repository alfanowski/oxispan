# Protocol

Version 1. Implemented in [`oxispan-protocol`](../../crates/protocol); the
reference renderer is [`oxispan-headless`](../../crates/headless).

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
- a `Clear` names a property that was set and that the core clears; `PropKey::clearable` lists them.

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
| `Selected id index` | An option was chosen, a tab opened, or a page swipe settled |
| `Picked id moment` | A date or a time was picked |
| `Slid id amount` | A slider was let go, or a stepper changed |
| `Left id` | The user left a page, a sheet, a collapsed split's detail, or a notice went away |
| `Refreshed id` | The user pulled a collection to ask for it again |
| `Spanned id from to` | A range slider was let go |
| `PeriodPicked id from to` | A first and a last day were picked |
| `Chosen id indexes` | The chosen filters changed |
| `TokensEdited id tokens` | A token was added or taken away |
| `ColorPicked id color` | A colour was picked |
| `FontPicked id family` | A typeface was picked |
| `Pasted id text` | The user handed over copied text |
| `Answered id answer` | A system screen opened by an `Ask` node finished |
| `Navigated id address` | A web view went to another address inside its hosts |
| `Played id playing` | A video started or stopped playing |
| `Drawn id drawing revision` | A stroke ended and the canvas changed |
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

## Collections

`List`, `Grid` and `Carousel` share one keyed reconciliation. Their children are `Row`
nodes, matched by key; only rows whose item changed are described again, and the fewest
`Place` operations keep the order. A `Grid` shows its cells side by side, with a column
count the renderer takes from the width and the text size; a `Carousel` shows the same
cells along one line and scrolls across it. A `Row` may say `Source`: its picture is shown
as the picture of a grid or carousel cell and at the start of a list row. When empty,
failed or loading, the collection holds the stand-in instead of its rows, and `Grid` and
`Carousel` keep its cells inside a grid or a line.

`Pages` holds one `Page` child per page. Each page carries its own title and actions, and
`Selected` is the page on the screen. A swipe reports `Selected` only once it has settled;
a cancelled swipe reports nothing.

`Split` starts on its first `Page` child, then holds either the page for the open value or
an `Empty` stand-in when nothing is open. Collapsed, it behaves like `Stack`: the first
page is the root and an open page is pushed over it. It sends `Left` for the open page when
the user goes back by hand, only after the transition completes, and the core answers by
removing it and placing the stand-in; a back gesture abandoned half way reports nothing.

`Progress` says its `Title` and its `Amount`, a fraction from 0 to 1 that the core keeps
within that range. A renderer shows it as a bar; the system's own progress bar reports its
percentage to assistive technology.

## Refresh

`Prop::Refreshing` is present on a collection only when it can be refreshed; its
`bool` says whether a refresh is under way. The renderer begins or ends its pull control
whenever the core sends that value, even if the pull itself was never reported. A pull
reports `Refreshed` for the collection. The core runs the ask and always answers with
`Refreshing` carrying the signal's current value, even when it did not change; a later
change sends another `Set`. A page with several refreshable collections asks all of them
on one pull and is refreshing while any of them is.

## Row actions

A row's own actions are its `Action` children, in order. When the row changes, an action
whose title, tip, enabled state and question are all fixed is written in place by
difference; a different closure only replaces the listener. An action with a live value, or one
that asks the system, is mounted again, as are actions added or removed. On iOS, swiping a row
shows its actions; on Android, a long press opens a Material menu, or a tap does when the row
leads nowhere. Both expose the actions as custom accessibility actions. An action's `Activated`
is sent after its `Confirm` is answered yes; a no leaves the row untouched. A destructive action
keeps the destructive role and tint, but never asks the system to remove the row by itself: the
core removes it, so an action that does not remove its row leaves the row on screen.

## Badges

`Badge` carries the count waiting inside a row or a tab. A renderer shows a count of one
or more and shows nothing for zero; clearing the property removes it. A changed count is
a single `Set`; a tab's badge may follow a signal and change while the app runs.

## Tips

`Tip` is what is worth knowing about an action, for whoever has not used it. It travels
as text and a renderer offers it as help: on iOS a tooltip interaction and an accessibility
hint, without taking ownership of the app's data store.

## Notices

A `Page` holds a `Notice` child while its `Option` signal has a value. The notice says its
event as `Title` and has at most one `Action` child, such as Undo. A renderer shows it in
passing, keeps it above the keyboard and announces it to VoiceOver; when its text changes
it announces the new text and restarts its time. Its time runs only while it is on screen and the
app is active; each system gives the longer time it recommends to whoever uses assistive
technology, and any interruption starts the whole time again. It can be dismissed by hand or by
its action, and on iOS by the escape gesture; on Android back belongs to navigation and a notice
does not take it. Its action dismisses it after reporting `Activated`. When a notice goes away, by
itself or by hand, it reports `Left`, and the core clears the signal.

## Asking the system

An `Ask` (`Kind` tag 60) is a child of the `Action` it belongs to. It carries a `Request`
(`PropKey` tag 50), a tagged request with its data. The renderer presents the system's own
screen and answers once with `Answered` (event tag 30) naming the `Ask` node.

| Request tag | Request | Data |
| --- | --- | --- |
| 0 | `Share` | optional text, optional address, files |
| 1 | `Browse` | address |
| 2 | `PickMedia` | limit, from 1 |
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
| 13 | `AddPass` | file |
| 14 | `Define` | term |
| 15 | `CurrentLocation` | — |
| 16 | `EditVideo` | file |
| 17 | `ShowPlace` | place |
| 18 | `LookAround` | place |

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
list of files, and names its copies in Oxispan's temporary directory; its bytes never cross this
wire. Messages carry no artificial length or count limits: the reader checks every length
against the bytes that are left, so a message is bounded by its own size.

A decode error is never guessed: an unknown tag, a clear of a property that always has a value,
a place off the earth, a media limit of zero, an event whose end is not after its start, a
range that is empty or reversed or has a step that is not positive, a span or two days in the
wrong order, a number that is not finite, a day or time that does not exist, a list more than
16 deep, a message cut short, a message with bytes after it, another version byte, an integer
larger than its type, or one written in more bytes than it needs (an overlong varint, `81 00`
for `1`) are all refused. `Event::decode` and `Batch::decode` are total over arbitrary bytes,
and whatever they accept encodes back to the same bytes.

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
| `Drawing` | A drawing as opaque bytes, and the last `Drawn` revision the core had seen |

A web navigation is decided in the renderer from `Hosts` and the host of `Address`, because the
core cannot answer while WebKit waits. The renderer parses the address it loads with the
system's own URL parser. Sub-frames stay inside. In the main frame, an http(s) address whose
host is inside stays inside; an outside host opens in the browser only when it is http(s) and
the user followed a link; everything else is cancelled. A link asking for a new window stays in
the main frame when it is inside and follows the same outside rule otherwise.

A redirect is asked again on its destination with the navigation type of the navigation it came
from. A redirect from a link the user followed to an outside host opens in the browser; a
redirect from a script, form, history or reload to an outside host is cancelled. Inside
redirects are allowed.

The navigation by which the app loads its own address may follow any http(s) redirect, and the
host where it ends joins the inside ones. That trust belongs to this one navigation, not to the
time it takes: whatever else starts meanwhile, a script of the page before included, is judged
like any other and ends it. What it reached is forgotten when it is left before it commits, or
when its view goes away. A navigation that the system cannot tell from another is not trusted.

When a page cannot load, or its web process ends, the renderer shows the system's unavailable
state with a way to try again; after `webViewWebContentProcessDidTerminate` it reloads, and that
state stays until a page is back. A navigation cut short, by that or by its view going off
screen, is asked again as what it was: a link stays a link and the app's own load stays its own.
Only a `GET` is asked again. A form that was posted is never posted twice: the page before it
comes back instead.

What the renderer pauses to save power is not reported as `Played`: only the user's play and
pause are.

A coordinate that is not on the Earth is refused when it is built and when it is read
(`Coordinate`). Like text, a drawing carries a revision: the renderer owns the canvas while a
stroke is under way and drops a write older than its last `Drawn`. The protocol sets no size
limit on a drawing; the reader bounds its length by the bytes that are left.

A map's places are `Pin` children, reconciled by key like a list's rows. Choosing one sends
`Activated` for the pin, every time it is chosen. The visible region is the renderer's: it fits
the places at first and then belongs to the user.

`Web`, `Video`, `Map` and `Drawing` may also be the only content of a `Page`: the page gives
them its whole room without a collection view.

On Android, "the user followed it" means the navigation carried a gesture
(`WebResourceRequest.hasGesture()`), and a redirect keeps the source of the navigation it came
from: a redirect's own request carries no gesture. A request that reaches
`shouldOverrideUrlLoading` is a `GET` (`WebResourceRequest.getMethod()`); a start without a
matching override (a form POST, a history step or a reload) is not known to be a `GET`, so it is
not asked again. A form POST never reaches `shouldOverrideUrlLoading`, so its main frame is judged
when the page starts too, without a gesture; an outside one is stopped and the page the user was
on stays. A navigation cut short is asked again if it is a known `GET`. In the place of any other,
the last page that finished as a known `GET` is loaded, if the current hosts still allow it, or
else the app's address. Every load issued again, except the app's own address, is checked against
the current hosts, with no browser opened for it. An error belongs to the pending navigation it
names and changes nothing for another address; with nothing pending, an error inside falls back.
A certificate error does not say which frame it is about, so with nothing pending it counts only
for the page on the screen. No page
callback changes the navigation while paused or detached, and under the stand-in the page goes
nowhere until the user tries again or goes back; an unreadable finish ends it without joining a host or
reporting an address, and an unreadable commit only takes its trust away so its finish settles
the view. A non-persistent `Web` gets a WebView profile of its own when the installed WebView
supports profiles (`androidx.webkit` `MULTI_PROFILE`), deleted when its node goes; where profiles
are missing, its data shares the app's WebView store and is not cleared, because clearing it would
clear persistent pages too. A `Web` whose renderer process ends, on the screen or away from it,
destroys its WebView and shows the stand-in with a way to try again; nothing loads before that, and back goes back in the web history while it has entries, then
leaves the page. A `Map` shows the module's localized stand-in saying the map is not available,
and logs why once, when Google Play services or the app's Maps API key is missing.

## Bytes

| Element | Encoding |
| --- | --- |
| Message | One version byte, then the content, then nothing |
| Integer, id, length | Unsigned LEB128, shortest spelling |
| Text | Length in bytes, then UTF-8 |
| Boolean | One byte, `0` or `1` |
| Amount | IEEE 754 double, little-endian; never infinite, never NaN |
| Date | Year, month, day; always Gregorian |
| Time | Hour, minute |
| Moment | `0`, date; or `1`, time |
| DateTime | Date, then time, with no other tag |
| Drawing | Length in bytes, then the bytes |
| Colour | Red, green, blue bytes, in sRGB |
| Text, index or day list | Count, then each item |
| Kind, property key, symbol, role, purpose, op, event, value | One byte, a tag that never changes meaning |
| Batch | Sequence, number of ops, ops |
| "No sibling" in `Place` | Id 0, since the root follows nobody |

The tags are the numbers in the source: [everything that has a
name](../../crates/protocol/src/vocabulary.rs), and [ops](../../crates/protocol/src/op.rs).

The committed vectors for the bytes everyone must read and write are in
[`crates/protocol/vectors/wire.txt`](../../crates/protocol/vectors/wire.txt),
written by [`crates/protocol/tests/vectors.rs`](../../crates/protocol/tests/vectors.rs):
`cargo test` compares, `BLESS=1 cargo test` rewrites.

Core and renderer ship in the same binary, so versions are never negotiated: a
mismatch is a build mistake and is refused.

## The boundary

Four functions are enough:

| Function | C | Kotlin | Does |
| --- | --- | --- | --- |
| start | `oxispan_start` | `Native.start` | Starts the core thread from the kept bytes, copied before it returns (null or empty starts fresh), and registers the callback that receives batches |
| dispatch | `oxispan_dispatch` | `Native.dispatch` | Hands over one event; returns at once |
| save | `oxispan_save` | `Native.save` | Asks the core for the kept bytes, waiting at most 1 s; the callback receives them on the calling thread before it returns, at most once, and is not called when the core is gone or late |
| stop | `oxispan_stop` | `Native.stop` | Stops the core thread, which then lets go of the callback |

The kept bytes are opaque to the renderer. They come only from Android's `onCreate` `Bundle` and
iOS's `session.stateRestorationActivity`, never from an intent's extras or `connectionOptions`.

[Decision 6](../decisions/0006-byte-boundary.md) explains why this and not generated bindings.
