# Android

Every public composable of Material 3, of its adaptive navigation suite and of Compose
Foundation, from the AndroidX API files of December 2026: 219 of them. `tools/catalog` compares this
table with the published files.

| Oxispan | | Native |
| --- | --- | --- |
| `App` | Written | `MaterialTheme`, `MaterialExpressiveTheme`, `ProvideTextStyle`, `Surface` |
| `Tabs` | Written | `NavigationBar`, `NavigationBarItem`, `ShortNavigationBar`, `ShortNavigationBarItem`, `FloatingNavigationBarItem`, `NavigationRail`, `NavigationRailItem`, `WideNavigationRail`, `WideNavigationRailItem`, `ModalWideNavigationRail`, `NavigationDrawerItem`, `ModalNavigationDrawer`, `DismissibleNavigationDrawer`, `PermanentNavigationDrawer`, `ModalDrawerSheet`, `DismissibleDrawerSheet`, `PermanentDrawerSheet`, `NavigationSuite`, `NavigationSuiteItem`, `NavigationSuiteScaffold`, `NavigationSuiteScaffoldLayout` |
| `Page` | Written | `Scaffold`, `TopAppBar`, `CenterAlignedTopAppBar`, `MediumTopAppBar`, `MediumFlexibleTopAppBar`, `LargeTopAppBar`, `LargeFlexibleTopAppBar`, `TwoRowsTopAppBar`, `BottomAppBar`, `FlexibleBottomAppBar`, `AppBarColumn`, `AppBarRow`, `AppBarOverflowIndicator`, `HorizontalFloatingToolbar`, `VerticalFloatingToolbar` |
| `Sheet` | Written | `ModalBottomSheet`, `BottomSheet`, `BottomSheetScaffold`, `DragHandle`, `Scrim` |
| `Section` | Written | `HorizontalDivider`, `VerticalDivider`, `Divider` |
| `List` | Written | `LazyColumn` |
| `Row` | Written | `ListItem`, `SegmentedListItem`, `Card`, `ElevatedCard`, `OutlinedCard` |
| `Text` | Written | `Text`, `BasicText`, `ClickableText`, `SelectionContainer`, `DisableSelection` |
| `Image` | Written | `Image`, `Icon` |
| `Field` | Written | `TextField`, `OutlinedTextField`, `SecureTextField`, `OutlinedSecureTextField` |
| `Toggle` | Written | `Switch`, `Checkbox`, `TriStateCheckbox` |
| `Choice` | Written | `RadioButton`, `SegmentedButton`, `SingleChoiceSegmentedButtonRow`, `ExposedDropdownMenu`, `ExposedDropdownMenuBox` |
| `DatePicker` | Written | `DatePicker`, `DatePickerDialog`, `TimePicker`, `TimePickerDialog`, `VibrantTimePickerDialog`, `TimeInput`, `TimeScroll`, `ScrollField` |
| `Slider` | Written | `Slider`, `VerticalSlider` |
| `Action` | Written | `Button`, `ElevatedButton`, `FilledTonalButton`, `OutlinedButton`, `TextButton`, `IconButton`, `FilledIconButton`, `FilledTonalIconButton`, `OutlinedIconButton`, `FloatingActionButton`, `SmallFloatingActionButton`, `MediumFloatingActionButton`, `LargeFloatingActionButton`, `StandardFloatingActionButton`, `VibrantFloatingActionButton`, `ExtendedFloatingActionButton`, `SmallExtendedFloatingActionButton`, `MediumExtendedFloatingActionButton`, `LargeExtendedFloatingActionButton`, `AssistChip`, `ElevatedAssistChip`, `SuggestionChip`, `ElevatedSuggestionChip`, `ButtonGroup` |
| `Menu` | Written | `DropdownMenu`, `DropdownMenuItem`, `DropdownMenuGroup`, `DropdownMenuGroupLabel`, `DropdownMenuPopup`, `DropdownMenuItemChecked`, `DropdownMenuItemSelected`, `DropdownMenuItemTrailingLabel`, `CheckableDropdownMenuItem`, `SelectableDropdownMenuItem`, `FloatingActionButtonMenu`, `FloatingActionButtonMenuItem`, `ToggleFloatingActionButton`, `SplitButtonLayout`, `LeadingButton`, `TrailingButton`, `ElevatedLeadingButton`, `ElevatedTrailingButton`, `OutlinedLeadingButton`, `OutlinedTrailingButton`, `TonalLeadingButton`, `TonalTrailingButton` |
| `Confirm` | Written | `AlertDialog`, `BasicAlertDialog` |
| `Loading` | Written | `LoadingIndicator`, `ContainedLoadingIndicator` |
| Badge | Written | `Badge`, `BadgedBox` |
| Carousel | Written | `HorizontalCenteredHeroCarousel`, `HorizontalMultiBrowseCarousel`, `HorizontalUncontainedCarousel`, `LazyRow` |
| Custom component | Custom | `Canvas`, `AndroidExternalSurface`, `AndroidEmbeddedExternalSurface`, `LazyLayout`, `LazyLayoutPinnableItem` |
| Date range | Written | `DateRangePicker` |
| Editor | Written | `BasicTextField`, `BasicSecureTextField` |
| Filters | Written | `FilterChip`, `ElevatedFilterChip`, `MultiChoiceSegmentedButtonRow` |
| Grid | Written | `LazyVerticalGrid`, `LazyHorizontalGrid`, `LazyVerticalStaggeredGrid`, `LazyHorizontalStaggeredGrid` |
| Notice | Written | `Snackbar`, `SnackbarHost` |
| Pages | Written | `HorizontalPager`, `VerticalPager`, `PrimaryTabRow`, `PrimaryScrollableTabRow`, `SecondaryTabRow`, `SecondaryScrollableTabRow`, `TabRow`, `ScrollableTabRow`, `Tab`, `LeadingIconTab`, `PrimaryIndicator`, `SecondaryIndicator` |
| Progress | Written | `LinearProgressIndicator`, `LinearWavyProgressIndicator`, `CircularProgressIndicator`, `CircularWavyProgressIndicator` |
| Range slider | Written | `RangeSlider` |
| Refresh | Written | `PullToRefreshBox` |
| Search | Written | `SearchBar`, `DockedSearchBar`, `ExpandedDockedSearchBar`, `ExpandedDockedSearchBarWithGap`, `ExpandedFullScreenContainedSearchBar`, `ExpandedFullScreenSearchBar`, `AppBarWithSearch`, `SearchTopAppBar`, `TopSearchBar`, `InputField` |
| Split | Written | `VerticalDragHandle` |
| Swipe actions | Written | `SwipeToDismissBox` |
| Tip | Written | `TooltipBox`, `PlainTooltip`, `RichTooltip`, `BasicTooltipBox` |
| Toggle action | Written | `ToggleButton`, `ElevatedToggleButton`, `FilledTonalToggleButton`, `OutlinedToggleButton`, `IconToggleButton`, `FilledIconToggleButton`, `FilledTonalIconToggleButton`, `OutlinedIconToggleButton` |
| Tokens | Written | `InputChip` |
| A slot of another component |  | `ActiveIcon`, `CenteredTrack`, `Container`, `DatePickerHeadline`, `DatePickerTitle`, `DateRangePickerHeadline`, `DateRangePickerTitle`, `DecorationBox`, `Decoration`, `DisplayModeToggle`, `ScrollDisplayModeToggle`, `Indicator`, `IndicatorBox`, `Item`, `Label`, `OverflowIndicator`, `Thumb`, `Title`, `Track`, `TrailingIcon` |

## Beyond Compose

What Android keeps outside those libraries. This part is written by hand and is not checked.

| Oxispan | | Native |
| --- | --- | --- |
| Browser | Written | `CustomTabsIntent` |
| Camera | Written | `ActivityResultContracts.TakePicture` |
| Compose mail | Written | `Intent.ACTION_SENDTO (mailto)` |
| Compose message | Written | `Intent.ACTION_SENDTO (smsto)` |
| Contact | Written | `Intent.ACTION_VIEW (contact)` |
| Contact picker | Written | `ActivityResultContracts.PickContact` |
| Event | Written | `Intent.ACTION_INSERT (calendar)` |
| File picker | Written | `ActivityResultContracts.OpenDocument` |
| Map | Written | `com.google.maps.android.compose.GoogleMap` |
| Media picker | Written | `ActivityResultContracts.PickVisualMedia` |
| Pay | Not yet | `com.google.pay.button.PayButton` |
| Scanner | Written | `com.google.mlkit.vision.documentscanner.GmsDocumentScanner` |
| Share | Written | `Intent.ACTION_SEND` |
| Sign in | Written | `androidx.credentials.CredentialManager` |
| Split | Written | `androidx.compose.material3.adaptive.layout.ListDetailPaneScaffold` |
| Video | Written | `androidx.media3.ui.PlayerView` |
| Wallet | Written | `com.google.android.gms.pay.PayClient` |
| Web | Written | `android.webkit.WebView` |
