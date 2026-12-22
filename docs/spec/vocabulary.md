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

The native columns are the intended mapping. No renderer exists yet, and each will be
confirmed or corrected when its component is built.

### Structure

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `App` | The application | `UIWindow` | `ComponentActivity` | |
| `Tabs` | Top-level destinations | `UITabBarController` | `NavigationBar` | |
| `Stack` | Pages on top of each other | `UINavigationController` | Navigation | |
| `Page` | One screen of content | `UICollectionViewController` | `Scaffold`, `LazyColumn` | |
| `Sheet` | A page presented over the others | `UISheetPresentationController` | `ModalBottomSheet` | |

### Content

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Section` | Items that belong together | A collection view section | Grouped lazy items | |
| `List` | A keyed collection of rows | A diffable data source | Keyed lazy items | |
| `Row` | One item | `UICollectionViewListCell` | `ListItem` | |
| `Text` | A paragraph | `UILabel` | `Text` | |
| `Image` | A picture | `UIImageView` | `Image` | |

### Input

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Field` | Editable text | `UITextField` | `TextField` | |
| `Toggle` | On or off | `UISwitch` | `Switch` | |
| `Choice` | One option out of several | A pop-up button | `ExposedDropdownMenuBox` | |
| `DatePicker` | A date or a time | `UIDatePicker` | `DatePicker`, `TimePicker` | |
| `Slider` | A value within a range | `UISlider` | `Slider` | |
| `Editor` | Editable text of any length | `UITextView` | `BasicTextField` | |
| `Search` | A page's search query | `UISearchController` | `SearchBar` | |
| `Stepper` | An integer changed one step at a time | `UIStepper` | — | |
| `RangeSlider` | A span within a range | — | `RangeSlider` | |
| `DateRange` | A first and a last day | — | `DateRangePicker` | |
| `Calendar` | A month of days, some marked, one chosen | `UICalendarView` | — | |
| `ColorPicker` | A colour the user chooses | `UIColorWell` | — | |
| `FontPicker` | A typeface the user chooses | `UIFontPickerViewController` | — | |
| `Filters` | Any number of options out of several | A pop-up button | `FilterChip` | |
| `Tokens` | Short texts added and taken away | `UISearchTextField` | `InputChip` | |
| `Paste` | What the user copied, handed over with a tap | `UIPasteControl` | — | |

### Actions

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Action` | Something the user can do | `UIBarButtonItem`, `UIButton` | `Button`, `FloatingActionButton` | |
| Toggle action | An action that stays on or off | `UIBarButtonItem`, `UIButton` | `ToggleButton` | |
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

| Word | Means | Answer | iOS |
| --- | --- | --- | --- |
| `share` | Hand text, an address or files to another app | nothing | `UIActivityViewController` |
| `browse` | Open an address in the system browser | nothing | `SFSafariViewController` |
| `pick_media` | Pick photos or videos, up to a limit | files | `PHPickerViewController` |
| `take_photo` | Take one picture with the camera | file | `UIImagePickerController` |
| `pick_file` | Pick one or more files | files | `UIDocumentPickerViewController` |
| `scan` | Scan pages with the camera | files | `VNDocumentCameraViewController` |
| `compose_mail` | Write an email | nothing | `MFMailComposeViewController` |
| `compose_message` | Write a message | nothing | `MFMessageComposeViewController` |
| `pick_contact` | Pick one person from contacts | contact | `CNContactPickerViewController` |
| `show_contact` | Show one person's contact card | nothing | `CNContactViewController` |
| `add_event` | Add an event with a title, start, end and optional notes | nothing | `EKEventEditViewController` |
| `preview` | Preview one or more files | nothing | `QLPreviewController` |
| `sign_in` | Sign in with the system identity provider and the app's nonce | credential | `ASAuthorizationController`, with `ASAuthorizationAppleIDButton` |
| `add_pass` | Add a pass to the system wallet | nothing | `PKAddPassesViewController` |
| `define` | Look a word up in the system dictionary | nothing | `UIReferenceLibraryViewController` |
| `current_location` | Ask where the user is now | place | `CLLocationManager` |
| `edit_video` | Edit a video | file | `UIVideoEditorController` |
| `show_place` | Show a place in the system map | nothing | `MKMapItemDetailViewController` |
| `look_around` | Look around a place | nothing | `MKLookAroundViewController` |

An answer is one of `Done(answer)`, `Cancelled` or `Refused(Denied | Unavailable | Failed)`.
Its payloads are a closed set: nothing, one file, files, contact, place and credential. A
success payload whose shape does not match the request is refused as `Failed`, never guessed.
A contact carries the identifier, name, phone numbers and postal addresses; a credential
carries the identifier, optional name, email, token and authorization code.

`define`, `current_location`, `edit_video`, `show_place` and `look_around` are only on iOS, so
their requests still go through `ask`, which returns `OnlyOn<Action>` for them; the page must
say with `elsewhere` or `nowhere_else` what the other system shows. `sign_in` uses Apple's own
button wherever the action appears, in the bar and in a section alike. Collaboration, shared
albums, games, identity and music subscription are left out: they need objects of the app's
own. `pay` is not offered: a payment needs a server round trip and a design of its own
([decision 8](../decisions/0008-asking-the-system.md)).

Files are copies in a directory of Ferrux's own inside the temporary directory, carried as
paths with content type and original name, never as bytes in an event. [The system
specification](system.md) says who owns and deletes them, and which usage descriptions must be
in `Info.plist`.

### States

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Loading` | On its way | `UIActivityIndicatorView` | `CircularProgressIndicator` | |
| `Empty` | Here, and nothing | `UIContentUnavailableConfiguration` | Composed from `Text` and `Button` | |
| `Failed` | Could not be had | `UIContentUnavailableConfiguration` | Composed from `Text` and `Button` | |

Android has a convention for `Empty` and `Failed`, not a component. They are in because an app
without them is unfinished.

## What a component can say

Properties carry meaning too.

| Property | Says | Not |
| --- | --- | --- |
| `role` | `Primary`, `Secondary`, `Destructive` | A colour |
| `symbol` | `Add`, `Search`, `Share`… | An icon file |
| `purpose` | `Email`, `Password`, `Search`… | A keyboard type |
| `enabled` | Whether it answers now | An opacity |
| `opens` | Whether it leads somewhere | A chevron |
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

## Rules the compiler enforces

- A `list` is not page content until `otherwise` says what replaces it when it is empty
  and when it fails.
- A `failed` state takes an action. A failure with nothing to do about it is a dead end.
- An `image` takes a description. For whoever cannot see it, that is the picture.
- A `Section` holds single items: rows, text, inputs, actions. A `Page` holds sections and
  lists, offers actions and menus, and can present a sheet. Nothing else nests.

## When something is missing

Every "just a little space here" has two possible answers, and neither is a parameter:

1. It has a meaning the vocabulary lacks. Propose the word.
2. It has a look of its own. Write a [custom component](custom-components.md).
