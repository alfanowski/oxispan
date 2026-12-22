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

The native columns name the component each renderer uses.

### Structure

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `App` | The application | `UIWindow` | `ComponentActivity` | |
| `Tabs` | Top-level destinations | `UITabBarController` | `NavigationSuiteScaffold` | |
| `Stack` | Pages on top of each other | `UINavigationController` | `NavDisplay` | |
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
| `Field` | Editable text | `UITextField` | `OutlinedTextField`, `OutlinedSecureTextField` | |
| `Toggle` | On or off | `UISwitch` | `Switch` | |
| `Choice` | One option out of several | A pop-up button | `ExposedDropdownMenuBox` | |
| `DatePicker` | A date or a time | `UIDatePicker` | `DatePicker`, `TimePicker` | |
| `Slider` | A value within a range | `UISlider` | `Slider` | |
| `Editor` | Editable text of any length | `UITextView` | `OutlinedTextField` | |
| `Search` | A page's search query | `UISearchController` | `SearchTopAppBar` | |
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
| Toggle action | An action that stays on or off | `UIBarButtonItem`, `UIButton` | `ToggleButton`, `ToggleFloatingActionButton`, `CheckableDropdownMenuItem` | |
| `Menu` | Actions behind one control | `UIMenu` | `DropdownMenu` | |
| `Confirm` | A question before something is done | `UIAlertController` | `AlertDialog` | |

### States

| Component | Means | iOS | Android |
| --- | --- | --- | --- |
| `Loading` | On its way | `UIActivityIndicatorView` | `LoadingIndicator` | |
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
