# Vocabulary

A component is admitted only if iOS and Android **each already have their own**. If a
renderer had to be told how to draw it, it is not part of the vocabulary.

## Components

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../figures/components-dark.svg">
  <img src="../figures/components-light.svg" alt="The 21 components in five families. The 12 that work in the core are filled." width="100%">
</picture>

The native columns are the intended mapping. No renderer exists yet, and each will be
confirmed or corrected when its component is built.

### Structure

| Component | Means | iOS | Android | |
| --- | --- | --- | --- | --- |
| `App` | The application | `UIWindow` | `ComponentActivity` | Core |
| `Tabs` | Top-level destinations | `UITabBarController` | `NavigationBar` | Designed |
| `Stack` | Pages on top of each other | `UINavigationController` | Navigation | Core |
| `Page` | One screen of content | `UICollectionViewController` | `Scaffold`, `LazyColumn` | Core |
| `Sheet` | A page presented over the others | `UISheetPresentationController` | `ModalBottomSheet` | Designed |

### Content

| Component | Means | iOS | Android | |
| --- | --- | --- | --- | --- |
| `Section` | Items that belong together | A collection view section | Grouped lazy items | Core |
| `List` | A keyed collection of rows | A diffable data source | Keyed lazy items | Core |
| `Row` | One item | `UICollectionViewListCell` | `ListItem` | Core |
| `Text` | A paragraph | `UILabel` | `Text` | Designed |
| `Image` | A picture | `UIImageView` | `Image` | Designed |

### Input

| Component | Means | iOS | Android | |
| --- | --- | --- | --- | --- |
| `Field` | Editable text | `UITextField` | `TextField` | Core |
| `Toggle` | On or off | `UISwitch` | `Switch` | Core |
| `Choice` | One option out of several | A pop-up button | `ExposedDropdownMenuBox` | Designed |
| `DatePicker` | A date or a time | `UIDatePicker` | `DatePicker`, `TimePicker` | Designed |
| `Slider` | A value within a range | `UISlider` | `Slider` | Designed |

### Actions

| Component | Means | iOS | Android | |
| --- | --- | --- | --- | --- |
| `Action` | Something the user can do | `UIBarButtonItem`, `UIButton` | `Button`, `FloatingActionButton` | Core |
| `Menu` | Actions behind one control | `UIMenu` | `DropdownMenu` | Designed |
| `Confirm` | A question before something is done | `UIAlertController` | `AlertDialog` | Designed |

### States

| Component | Means | iOS | Android | |
| --- | --- | --- | --- | --- |
| `Loading` | On its way | `UIActivityIndicatorView` | `CircularProgressIndicator` | Core |
| `Empty` | Here, and nothing | `UIContentUnavailableConfiguration` | Composed from `Text` and `Button` | Core |
| `Failed` | Could not be had | `UIContentUnavailableConfiguration` | Composed from `Text` and `Button` | Core |

"Core" means the Rust side is implemented and tested. `Empty` and `Failed` are the one
exception to the admission rule: Android has a convention for them, not a component.
They are in because an app without them is unfinished.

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
- A `Section` holds rows, fields, toggles and actions; a `Page` holds sections, lists and
  actions. Nothing else nests.

## When something is missing

Every "just a little space here" has two possible answers, and neither is a parameter:

1. It has a meaning the vocabulary lacks. Propose the word.
2. It has a look of its own. Write a [custom component](custom-components.md).
