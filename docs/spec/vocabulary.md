# Vocabulary

A component is here because at least one system **already has its own**. If a renderer had to
be told how to draw it, it is not part of the vocabulary.

This page describes the components that the core implements, and the words for asking the
system. The [catalogue](../catalog/README.md) holds the 73 that make the goal, and where each
native
component goes.

## Components

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../figures/components-dark.svg">
  <img src="../figures/components-light.svg" alt="The 21 components in five families. All of them work in the core." width="100%">
</picture>

The native columns are the intended mapping, each confirmed or corrected as its component
is built.

### Structure

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `App` | The application | `UIWindow` | `ComponentActivity` | |
| `Tabs` | Top-level destinations | `UITabBarController` | `NavigationSuiteScaffold` | |
| `Stack` | Pages on top of each other | `UINavigationController` | `NavDisplay` | |
| `Page` | One screen of content | `UICollectionViewController` or the filling view | `Scaffold`, `LazyColumn`, `LazyVerticalGrid` | |
| `Pages` | Sibling pages in one place, with a page control | `UIPageViewController`, `UIPageControl` | `HorizontalPager`, `PrimaryScrollableTabRow` | |
| `Split` | A page, what it opens beside it, and what stands in for nothing open. When collapsed it behaves like `Stack` | `UISplitViewController` | `ListDetailPaneScaffold`, `NavDisplay` | |
| `Sheet` | A page presented over the others | `UISheetPresentationController` | `ModalBottomSheet` | |

### Content

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Section` | Items that belong together | A collection view section | `LazyColumn`, `LazyVerticalGrid` | |
| `List` | A keyed collection of rows | A diffable data source | `LazyColumn`, `LazyVerticalGrid` | |
| `Grid` | Keyed items side by side; a cell is a picture with a title, and may open | A compositional grid section | `LazyVerticalGrid` | |
| `Carousel` | The same cells along one line | An orthogonal compositional section | `HorizontalUncontainedCarousel` | |
| `Row` | One item | `UICollectionViewListCell` | `ListItem`, `anchoredDraggable` | |
| `Text` | A paragraph | `UILabel` | `Text` | |
| `Image` | A picture | `UIImageView` | `AsyncImage` | |

### Input

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Field` | Editable text | `UITextField` | `OutlinedTextField`, `OutlinedSecureTextField` | |
| `Toggle` | On or off | `UISwitch` | `Switch` | |
| `Choice` | One option out of several | A pop-up button | `ExposedDropdownMenuBox` | |
| `DatePicker` | A date or a time | `UIDatePicker` | `DatePicker`, `TimePicker` | |
| `Slider` | A value within a range | `UISlider` | `Slider` | |
| `Editor` | Editable text of any length | `UITextView` | `OutlinedTextField` | |
| `Search` | A page's search query | `UISearchController` | `TopAppBar`, `BasicTextField` | |
| `Stepper` | An integer changed one step at a time | `UIStepper` | — | |
| `RangeSlider` | A span within a range | — | `RangeSlider` | |
| `DateRange` | A first and a last day | — | `DateRangePicker` | |
| `Calendar` | A month of days, some marked, one chosen | `UICalendarView` | — | |
| `ColorPicker` | A colour the user chooses | `UIColorWell` | — | |
| `FontPicker` | A typeface the user chooses | `UIFontPickerViewController` | — | |
| `Filters` | Any number of options out of several | A pop-up button | `FilterChip` | |
| `Tokens` | Short texts added and taken away | `UISearchTextField` | `InputChip`, `OutlinedTextField` | |
| `Paste` | What the user copied, handed over with a tap | `UIPasteControl` | — | |

### Actions

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Action` | Something the user can do | `UIBarButtonItem`, `UIButton` | `Button`, `FloatingActionButton` | |
| Toggle action | An action that stays on or off | `UIBarButtonItem`, `UIButton` | `ToggleButton`, `CheckableDropdownMenuItem` | |
| `Menu` | Actions behind one control | `UIMenu` | `DropdownMenu` | |
| `Confirm` | A question before something is done | `UIAlertController` | `AlertDialog` | |

### Asking the system

Nineteen words are one shape: `ask(title, request, then)` returns an ordinary `Action` whose
child node asks the system for something; the system shows its own screen and one `Outcome`
comes back. A request is a `Request<A>`, the wire request and the type of its answer; the
answer's type follows from the request, and the action keeps `symbol`, `role`, `enabled` and
`confirm`. The confirmation is asked before the request. No state of the open screen lives in
the app. Each word is a short function; `share`, `compose_mail`, `compose_message` and
`add_event` have a builder. Required things are parameters: `add_event(title, start, end)`
takes its title and times, with `.notes(..)` optional; `preview(first, rest)` needs a first
file; `share` starts from one `ShareItem`.

| Word | Means | Answer | iOS | Android |
| --- | --- | --- | --- | --- |
| `share` | Hand text, an address or files to another app | nothing | `UIActivityViewController` | `ACTION_SEND`/`ACTION_SEND_MULTIPLE` in a chooser |
| `browse` | Open an address in the system browser | nothing | `SFSafariViewController` | Custom Tabs, `http` and `https` only |
| `pick_media` | Pick photos or videos, up to a limit | files | `PHPickerViewController` | The photo picker, limit respected |
| `take_photo` | Take one picture with the camera | file | `UIImagePickerController` | `TakePicture` |
| `pick_file` | Pick one or more files | files | `UIDocumentPickerViewController` | `OpenDocument`/`OpenMultipleDocuments` |
| `scan` | Scan pages with the camera | files | `VNDocumentCameraViewController` | ML Kit document scanner, in the optional `scan` module |
| `compose_mail` | Write an email | nothing | `MFMailComposeViewController` | `ACTION_SENDTO` with an encoded `mailto:` address |
| `compose_message` | Write a message | nothing | `MFMessageComposeViewController` | `ACTION_SENDTO` with encoded `smsto:` recipients |
| `pick_contact` | Pick one person from contacts | contact | `CNContactPickerViewController` | The API 37 Contact Picker, or a phone row picker on older systems |
| `show_contact` | Show one person's contact card | nothing | `CNContactViewController` | `ACTION_VIEW` of the contact card by lookup key |
| `add_event` | Add an event with a title, start, end and optional notes | nothing | `EKEventEditViewController` | Calendar insert intent on `CalendarContract.Events` |
| `preview` | Preview one or more files | nothing | `QLPreviewController` | `ACTION_VIEW` of one file |
| `sign_in` | Sign in with the system identity provider and the app's nonce | credential | `ASAuthorizationController`, with `ASAuthorizationAppleIDButton` | Credential Manager with Google's button flow, in the optional `sign-in` module |
| `add_pass` | Add a pass to the system wallet | nothing | `PKAddPassesViewController` | `ACTION_VIEW` of the pass's own type |
| `define` | Look a word up in the system dictionary | nothing | `UIReferenceLibraryViewController` | — |
| `current_location` | Ask where the user is now | place | `CLLocationManager` | — |
| `edit_video` | Edit a video | file | `UIVideoEditorController` | — |
| `show_place` | Show a place in the system map | nothing | `MKMapItemDetailViewController` | — |
| `look_around` | Look around a place | nothing | `MKLookAroundViewController` | — |

An answer is one of `Done(answer)`, `Cancelled` or `Refused(Denied | Unavailable | Failed)`.
Its payloads are a closed set: nothing, one file, files, contact, place and credential. A
success payload whose shape does not match the request is refused as `Failed`, never guessed.
A contact carries the identifier, name, phone numbers and postal addresses; a credential
carries the identifier, optional name, email, token and authorization code. On Android a
contact's identifier is its lookup key; the code is absent for Google sign-in, which gives an ID
token and identifies the account by its unique id, and the app's server still has to verify the
token.

`define`, `current_location`, `edit_video`, `show_place` and `look_around` are only on iOS, so
their requests still go through `ask`, which returns `OnlyOn<Action>` for them; the page must
say with `elsewhere` or `nowhere_else` what the other system shows. On Android a request with
no screen answers `Refused(Unavailable)`. On iOS `sign_in` uses Apple's own button wherever the
action appears, in the bar and in a section alike. On Android the screens that cannot report
whether the user finished answer `Done(Nothing)` once they open. Collaboration, shared albums,
games, identity and music subscription are left out: they need objects of the app's own. `pay`
is not offered: a payment needs a server round trip and a design of its own
([decision 8](../decisions/0008-asking-the-system.md)).

Files are copies in a directory of Ferrux's own (`temporaryDirectory/ferrux` on iOS,
`cacheDir/ferrux` on Android, served there by the library's `FileProvider`), carried as paths
with content type and original name, never as bytes in an event. On Android a file given to
`share`, `preview` or `add_pass` from outside that directory is copied into it before it is
shown, and the receiving app sees the original name through `FileProvider`'s display name
parameter. [The system specification](system.md) says who owns and deletes them, and which
usage descriptions must be in `Info.plist`.

### States

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Loading` | On its way | `UIActivityIndicatorView` | `LoadingIndicator` | |
| `Progress` | How much of something is done, from 0 to 1 | `UIProgressView` | `LinearProgressIndicator` | |
| `Notice` | Something that just happened, said in passing, with at most one action | A material snackbar made for Ferrux | `SnackbarHost`, `Snackbar` | |
| `Empty` | Here, and nothing | `UIContentUnavailableConfiguration` | Composed from `Text` and `Button` | |
| `Failed` | Could not be had | `UIContentUnavailableConfiguration` | Composed from `Text` and `Button` | |

Android has a convention for `Empty` and `Failed`, not a component. They are in because an app
without them is unfinished.

### Views

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Web` | A web page | `WKWebView` | `WebView` |
| `Video` | A video | `AVPlayerViewController` | `Player` |
| `Map` | Places on a map | `MKMapView` | `GoogleMap` |
| `LinkPreview` | A rich preview of a link | `LPLinkView` | — |
| `Drawing` | A drawing | `PKCanvasView` | — |

A `Map` holds keyed pins, each with a validated `Coordinate`, a title and a symbol; choosing one
reports it, every time it is chosen. A `Web` keeps the host of its address and any additional
hosts (`keep_inside`) inside; an outside link opens in the browser only when it is http(s) and
the user followed it. A redirect of the app's own address stays inside wherever it leads, and
the host where it ends joins the inside ones. `persistent` keeps its cookies and data across
pages. A `Video` reports
when the user starts or stops it; a `Drawing` reports a finished stroke as opaque bytes with its
revision.

`Web`, `Video`, `Map` and `Drawing` can sit in a section, or fill a page: a page that holds one
gives it all its room, edge to edge under the bars, without a collection view. On Android the
page's padding is given to the filling view: `Web` and `Video` stay inside it, and `Map` draws
under the bars with it as its content padding. A page-filling word is alone in its page: `fill`
puts it there and leaves no room for sections or another filling word. On the system that does
not have the word, its `Elsewhere` child stands for it. A link preview is an item of a section.

`LinkPreview` and `Drawing` exist only on iOS. They return `OnlyOn`, so a page says what the
other system shows with `elsewhere` or `nowhere_else`.

## What a component can say

Properties carry meaning too.

| Property | Says | Not |
| --- | --- | --- |
| `role` | `Primary`, `Secondary`, `Destructive` | A colour |
| `symbol` | `Add`, `Search`, `Share`… | An icon file |
| `source` | Where a picture comes from: an asset name or an address | An image format |
| `purpose` | `Email`, `Password`, `Search`… | A keyboard type |
| `enabled` | Whether it answers now | An opacity |
| `opens` | Whether it leads somewhere | A chevron |
| `badge` | How many things wait inside; zero shows nothing | A red circle |
| `refresh` | Whether a collection can be pulled to ask for it again, and whether that is under way | A pull control |
| `tip` | Help for whoever has not used it yet | A tooltip style |
| `actions` | What swiping a row offers, or its context menu in a grid or carousel, also as VoiceOver custom actions | Gesture buttons alone |
| `on` | Whether a toggle or toggle action is on | A tint |
| `range`, `step` | What a value goes between, and by how much | A size |
| `amount`, `span`, `period` | Where a value, span or range is | A position |
| `marked` | Days that have something in them, sorted and without repeats | A dot |
| `color`, `font` | What a picker holds | A page style |
| `chosen`, `tokens` | Which options, or which texts, the user chose | An appearance |

A row marked `—` is a word only one system has: its page says with `Elsewhere` what the
other shows. A toggle action is an `Action` with `on`; it is allowed wherever an action is,
and its question, if it has one, is asked before it turns.

A brand reaches the app through the renderer's configuration, once for the whole app:
an accent colour, icons and little else. Never through a page.

A badge of zero shows nothing, as if it were not there. A tab's badge is a value like any
other, so its count can change while the app runs.

A `row` may carry a picture with `source`; it is shown at the start of a list row and as
the picture of a grid or carousel cell. When a page has several refreshable collections,
one pull asks all of them and the page is refreshing while any of them is.

A `notice` can be dismissed by hand or by its action, and on iOS by the escape gesture. Its
time runs only while it is visible, the app is active and no screen reader or switch control
is running; an interruption starts the whole wait again.

## Rules the compiler enforces

- A `list` is not page content until `otherwise` says what replaces it when it is empty
  and when it fails; the same holds for a `grid` and a `carousel`.
- A `failed` state takes an action. A failure with nothing to do about it is a dead end.
- An `image` takes a description. For whoever cannot see it, that is the picture.
- A `Section` holds single items: rows, text, inputs, actions and views. A `Page` holds
  sections, lists, grids and carousels, or one of `Web`, `Video`, `Map` and `Drawing` filling
  it alone; it offers actions and menus, can present a sheet and can show a notice. Nothing
  else nests.
- A `row` may carry its own actions, given by swiping and to VoiceOver as custom actions.
  A destructive action with a `Confirm` asks first and leaves the row alone when the
  answer is no; the core decides whether the row stays.
- A `grid` or a `carousel` cell is a `row`: a picture with a title, and may open.
- A `notice` follows an `Option` signal on a page like a sheet does, and says `Left` when it
  goes away, by itself or by hand.

## When something is missing

Every "just a little space here" has two possible answers, and neither is a parameter:

1. It has a meaning the vocabulary lacks. Propose the word.
2. It has a look of its own. Write a [custom component](custom-components.md).
