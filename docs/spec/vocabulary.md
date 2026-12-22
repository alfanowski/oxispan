# Vocabulary

A component is here because at least one system **already has its own**. If a renderer had to
be told how to draw it, it is not part of the vocabulary.

This page describes the components that the core implements. The
[catalogue](../catalog/README.md) holds the 73 that make the goal, and where each native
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
| `Page` | One screen of content | `UICollectionViewController` or the filling view | `Scaffold`, `LazyColumn` | |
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

### States

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Loading` | On its way | `UIActivityIndicatorView` | `CircularProgressIndicator` | |
| `Empty` | Here, and nothing | `UIContentUnavailableConfiguration` | Composed from `Text` and `Button` | |
| `Failed` | Could not be had | `UIContentUnavailableConfiguration` | Composed from `Text` and `Button` | |

Android has a convention for `Empty` and `Failed`, not a component. They are in because an app
without them is unfinished.

### Views

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Web` | A web page | `WKWebView` | `WebView` |
| `Video` | A video | `AVPlayerViewController` | `PlayerView` |
| `Map` | Places on a map | `MKMapView` | `GoogleMap` |
| `LinkPreview` | A rich preview of a link | `LPLinkView` | — |
| `Drawing` | A drawing | `PKCanvasView` | — |

A `Map` holds keyed pins, each with a validated `Coordinate`, a title and a symbol; choosing one
reports it, every time it is chosen. A `Web` keeps the host of its address and any additional
hosts (`keep_inside`) inside; an outside link opens in the browser only when it is http(s) and
the user followed it. A redirect of the app's own address stays inside wherever it leads, and
the host where it ends joins the inside ones. `persistent` keeps its cookies and data across
pages. A `Video` reports
when the user starts or stops it; a `Drawing` reports a finished stroke, and one that would make
the drawing larger than the limit is undone and said so to the user.

`Web`, `Video`, `Map` and `Drawing` can sit in a section, or fill a page: a page that holds one
gives it all its room, edge to edge under the bars, without a collection view. A page-filling
word is alone in its page: `fill` puts it there and leaves no room for sections or another
filling word. On the system that does not have the word, its `Elsewhere` child stands for it. A
link preview is an item of a section.

`LinkPreview` and `Drawing` exist only on iOS. They return `OnlyOn`, so a page says what the
other system shows with `elsewhere` or `nowhere_else`.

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
- A `Section` holds single items: rows, text, inputs, actions and views. A `Page` holds sections
  and lists, or one of `Web`, `Video`, `Map` and `Drawing` filling it alone; it offers actions
  and menus, and can present a sheet. Nothing else nests.

## When something is missing

Every "just a little space here" has two possible answers, and neither is a parameter:

1. It has a meaning the vocabulary lacks. Propose the word.
2. It has a look of its own. Write a [custom component](custom-components.md).
