# Android

Every public composable of Material 3, of its adaptive navigation suite and of Compose
Foundation, from the AndroidX API files of December 2026: 219 of them. `tools/catalog` compares this
table with the published files.

| Ferrux | | Native |
| --- | --- | --- |
| `App` | Core | `MaterialTheme`, `MaterialExpressiveTheme`, `ProvideTextStyle`, `Surface` |
| `Tabs` | Core | `NavigationBar`, `NavigationBarItem`, `ShortNavigationBar`, `ShortNavigationBarItem`, `FloatingNavigationBarItem`, `NavigationRail`, `NavigationRailItem`, `WideNavigationRail`, `WideNavigationRailItem`, `ModalWideNavigationRail`, `NavigationDrawerItem`, `ModalNavigationDrawer`, `DismissibleNavigationDrawer`, `PermanentNavigationDrawer`, `ModalDrawerSheet`, `DismissibleDrawerSheet`, `PermanentDrawerSheet`, `NavigationSuite`, `NavigationSuiteItem`, `NavigationSuiteScaffold`, `NavigationSuiteScaffoldLayout` |
| `Page` | Core | `Scaffold`, `TopAppBar`, `CenterAlignedTopAppBar`, `MediumTopAppBar`, `MediumFlexibleTopAppBar`, `LargeTopAppBar`, `LargeFlexibleTopAppBar`, `TwoRowsTopAppBar`, `BottomAppBar`, `FlexibleBottomAppBar`, `AppBarColumn`, `AppBarRow`, `AppBarOverflowIndicator`, `HorizontalFloatingToolbar`, `VerticalFloatingToolbar` |
| `Sheet` | Core | `ModalBottomSheet`, `BottomSheet`, `BottomSheetScaffold`, `DragHandle`, `Scrim` |
| `Section` | Core | `HorizontalDivider`, `VerticalDivider`, `Divider` |
| `List` | Core | `LazyColumn` |
| `Row` | Core | `ListItem`, `SegmentedListItem`, `Card`, `ElevatedCard`, `OutlinedCard` |
| `Text` | Core | `Text`, `BasicText`, `ClickableText`, `SelectionContainer`, `DisableSelection` |
| `Image` | Core | `Image`, `Icon` |
| `Field` | Core | `TextField`, `OutlinedTextField`, `SecureTextField`, `OutlinedSecureTextField` |
| `Toggle` | Core | `Switch`, `Checkbox`, `TriStateCheckbox` |
| `Choice` | Core | `RadioButton`, `SegmentedButton`, `SingleChoiceSegmentedButtonRow`, `ExposedDropdownMenu`, `ExposedDropdownMenuBox` |
| `DatePicker` | Core | `DatePicker`, `DatePickerDialog`, `TimePicker`, `TimePickerDialog`, `VibrantTimePickerDialog`, `TimeInput`, `TimeScroll`, `ScrollField` |
| `Slider` | Core | `Slider`, `VerticalSlider` |
| `Action` | Core | `Button`, `ElevatedButton`, `FilledTonalButton`, `OutlinedButton`, `TextButton`, `IconButton`, `FilledIconButton`, `FilledTonalIconButton`, `OutlinedIconButton`, `FloatingActionButton`, `SmallFloatingActionButton`, `MediumFloatingActionButton`, `LargeFloatingActionButton`, `StandardFloatingActionButton`, `VibrantFloatingActionButton`, `ExtendedFloatingActionButton`, `SmallExtendedFloatingActionButton`, `MediumExtendedFloatingActionButton`, `LargeExtendedFloatingActionButton`, `AssistChip`, `ElevatedAssistChip`, `SuggestionChip`, `ElevatedSuggestionChip`, `ButtonGroup` |
| `Menu` | Core | `DropdownMenu`, `DropdownMenuItem`, `DropdownMenuGroup`, `DropdownMenuGroupLabel`, `DropdownMenuPopup`, `DropdownMenuItemChecked`, `DropdownMenuItemSelected`, `DropdownMenuItemTrailingLabel`, `CheckableDropdownMenuItem`, `SelectableDropdownMenuItem`, `FloatingActionButtonMenu`, `FloatingActionButtonMenuItem`, `ToggleFloatingActionButton`, `SplitButtonLayout`, `LeadingButton`, `TrailingButton`, `ElevatedLeadingButton`, `ElevatedTrailingButton`, `OutlinedLeadingButton`, `OutlinedTrailingButton`, `TonalLeadingButton`, `TonalTrailingButton` |
| `Confirm` | Core | `AlertDialog`, `BasicAlertDialog` |
| `Loading` | Core | `LoadingIndicator`, `ContainedLoadingIndicator` |
| Badge | To write | `Badge`, `BadgedBox` |
| Carousel | To write | `HorizontalCenteredHeroCarousel`, `HorizontalMultiBrowseCarousel`, `HorizontalUncontainedCarousel`, `LazyRow` |
| Custom component | Custom | `Canvas`, `AndroidExternalSurface`, `AndroidEmbeddedExternalSurface`, `LazyLayout`, `LazyLayoutPinnableItem` |
| Date range | To write | `DateRangePicker` |
| Editor | To write | `BasicTextField`, `BasicSecureTextField` |
| Filters | To write | `FilterChip`, `ElevatedFilterChip`, `MultiChoiceSegmentedButtonRow` |
| Grid | To write | `LazyVerticalGrid`, `LazyHorizontalGrid`, `LazyVerticalStaggeredGrid`, `LazyHorizontalStaggeredGrid` |
| Notice | To write | `Snackbar`, `SnackbarHost` |
| Pages | To write | `HorizontalPager`, `VerticalPager`, `PrimaryTabRow`, `PrimaryScrollableTabRow`, `SecondaryTabRow`, `SecondaryScrollableTabRow`, `TabRow`, `ScrollableTabRow`, `Tab`, `LeadingIconTab`, `PrimaryIndicator`, `SecondaryIndicator` |
| Progress | To write | `LinearProgressIndicator`, `LinearWavyProgressIndicator`, `CircularProgressIndicator`, `CircularWavyProgressIndicator` |
| Range slider | To write | `RangeSlider` |
| Refresh | To write | `PullToRefreshBox` |
| Search | To write | `SearchBar`, `DockedSearchBar`, `ExpandedDockedSearchBar`, `ExpandedDockedSearchBarWithGap`, `ExpandedFullScreenContainedSearchBar`, `ExpandedFullScreenSearchBar`, `AppBarWithSearch`, `SearchTopAppBar`, `TopSearchBar`, `InputField` |
| Split | To write | `VerticalDragHandle` |
| Swipe actions | To write | `SwipeToDismissBox` |
| Tip | To write | `TooltipBox`, `PlainTooltip`, `RichTooltip`, `BasicTooltipBox` |
| Toggle action | To write | `ToggleButton`, `ElevatedToggleButton`, `FilledTonalToggleButton`, `OutlinedToggleButton`, `IconToggleButton`, `FilledIconToggleButton`, `FilledTonalIconToggleButton`, `OutlinedIconToggleButton` |
| Tokens | To write | `InputChip` |
| A slot of another component |  | `ActiveIcon`, `CenteredTrack`, `Container`, `DatePickerHeadline`, `DatePickerTitle`, `DateRangePickerHeadline`, `DateRangePickerTitle`, `DecorationBox`, `Decoration`, `DisplayModeToggle`, `ScrollDisplayModeToggle`, `Indicator`, `IndicatorBox`, `Item`, `Label`, `OverflowIndicator`, `Thumb`, `Title`, `Track`, `TrailingIcon` |

## Beyond Compose

What Android keeps outside those libraries. This part is written by hand and is not checked.

| Ferrux | | Native |
| --- | --- | --- |
| Browser | To write | `CustomTabsIntent` |
| Camera | To write | `ActivityResultContracts.TakePicture` |
| Compose mail | To write | `Intent.ACTION_SENDTO (mailto)` |
| Compose message | To write | `Intent.ACTION_SENDTO (smsto)` |
| Contact | To write | `Intent.ACTION_VIEW (contact)` |
| Contact picker | To write | `ActivityResultContracts.PickContact` |
| Event | To write | `Intent.ACTION_INSERT (calendar)` |
| File picker | To write | `ActivityResultContracts.OpenDocument` |
| Map | To write | `com.google.maps.android.compose.GoogleMap` |
| Media picker | To write | `ActivityResultContracts.PickVisualMedia` |
| Pay | To write | `com.google.pay.button.PayButton` |
| Scanner | To write | `com.google.mlkit.vision.documentscanner.GmsDocumentScanner` |
| Share | To write | `Intent.ACTION_SEND` |
| Sign in | To write | `androidx.credentials.CredentialManager` |
| Split | To write | `androidx.compose.material3.adaptive.layout.ListDetailPaneScaffold` |
| Video | To write | `androidx.media3.ui.PlayerView` |
| Wallet | To write | `com.google.android.gms.pay.PayClient` |
| Web | To write | `android.webkit.WebView` |
