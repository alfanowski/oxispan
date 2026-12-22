# Vocabulary

A component is here because at least one system **already has its own**. If a renderer had to
be told how to draw it, it is not part of the vocabulary.

This page describes the 21 components the core implements, and the words for asking the system.
The [catalogue](../catalog/README.md) holds the 73 that make the goal, and where each native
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

### Actions

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Action` | Something the user can do | `UIBarButtonItem`, `UIButton` | `Button`, `FloatingActionButton` | |
| `Menu` | Actions behind one control | `UIMenu` | `DropdownMenu` | |
| `Confirm` | A question before something is done | `UIAlertController` | `AlertDialog` | |

### Asking the system

Twenty words are one shape: `ask(title, request, then)` returns an ordinary `Action` whose child
node asks the system for something; the system shows its own screen and one `Outcome` comes
back. The answer's type follows from the request, and the action keeps `symbol`, `role`,
`enabled` and `confirm`. The confirmation is asked before the request. No state of the open
screen lives in the app.

| Word | Means | Answer | iOS |
| --- | --- | --- | --- |
| `share` | Hand text, an address or files to another app | nothing | `UIActivityViewController` |
| `browse` | Open an address in the system browser | nothing | `SFSafariViewController` |
| `pick_media` | Pick photos or videos, up to a limit | files | `PHPickerViewController` |
| `take_photo` | Take one picture with the camera | files | `UIImagePickerController` |
| `pick_file` | Pick one or more files | files | `UIDocumentPickerViewController` |
| `scan` | Scan pages with the camera | files | `VNDocumentCameraViewController` |
| `compose_mail` | Write an email | nothing | `MFMailComposeViewController` |
| `compose_message` | Write a message | nothing | `MFMessageComposeViewController` |
| `pick_contact` | Pick one person from contacts | contact | `CNContactPickerViewController` |
| `show_contact` | Show one person's contact card | nothing | `CNContactViewController` |
| `add_event` | Add an event in the system editor | nothing | `EKEventEditViewController` |
| `preview` | Preview files | nothing | `QLPreviewController` |
| `sign_in` | Sign in with the system identity provider | credential | `ASAuthorizationController`, with `ASAuthorizationAppleIDButton` |
| `pay` | Ask for payment through the system wallet | nothing | `PKPaymentAuthorizationViewController` |
| `add_pass` | Add a pass to the system wallet | nothing | `PKAddPassesViewController` |
| `define` | Look a word up in the system dictionary | nothing | `UIReferenceLibraryViewController` |
| `current_location` | Ask where the user is now | place | `CLLocationManager` |
| `edit_video` | Edit a video | files | `UIVideoEditorController` |
| `show_place` | Show a place in the system map | nothing | `MKMapItemDetailViewController` |
| `look_around` | Look around a place | nothing | `MKLookAroundViewController` |

An answer is one of `Done(answer)`, `Cancelled` or `Refused(Denied | Unavailable | Failed)`.
Its payloads are a closed set: nothing, files, contact, place and credential. A success payload
whose shape does not match the request is refused as `Failed`, never guessed.

`define`, `current_location`, `edit_video`, `show_place` and `look_around` are only on iOS, so
their constructors return `OnlyOn<Action>`; the page must say with `elsewhere` or `nowhere_else`
what the other system shows. Collaboration, shared albums, games, identity and music
subscription are left out: they need objects of the app's own.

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
