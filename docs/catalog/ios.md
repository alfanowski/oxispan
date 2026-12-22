# iOS

Every view and view controller in the public headers of 18 system frameworks, from the iOS
27.3 SDK: 124 classes. `tools/catalog` compares this table with the SDK.

| Ferrux | | Native |
| --- | --- | --- |
| `App` | Core | `UIWindow` |
| `Tabs` | Core | `UITabBar`, `UITabBarController` |
| `Stack` | Core | `UINavigationBar`, `UINavigationController` |
| `Page` | Core | `UIScrollView`, `UIToolbar` |
| `Sheet` | Core | `UIPopoverBackgroundView` |
| `Section` | Core | `UITableViewHeaderFooterView` |
| `List` | Core | `UITableView`, `UITableViewController` |
| `Row` | Core | `UITableViewCell`, `UIListContentView`, `UICollectionViewListCell` |
| `Text` | Core | `UILabel` |
| `Image` | Core | `UIImageView`, `PHLivePhotoView` |
| `Field` | Core | `UITextField` |
| `Toggle` | Core | `UISwitch` |
| `Choice` | Core | `UISegmentedControl`, `UIPickerView` |
| `DatePicker` | Core | `UIDatePicker` |
| `Slider` | Core | `UISlider` |
| `Action` | Core | `UIButton` |
| `Confirm` | Core | `UIAlertController` |
| `Loading` | Core | `UIActivityIndicatorView` |
| `Empty` | Core | `UIContentUnavailableView` |
| Browser | To write | `SFSafariViewController` |
| Calendar | To write | `UICalendarView` |
| Camera | To write | `UIImagePickerController` |
| Collaboration | To write | `UICloudSharingController` |
| Color picker | To write | `UIColorWell`, `UIColorPickerViewController` |
| Compose mail | To write | `MFMailComposeViewController` |
| Compose message | To write | `MFMessageComposeViewController` |
| Contact | To write | `CNContactViewController` |
| Contact picker | To write | `CNContactPickerViewController` |
| Dictionary | To write | `UIReferenceLibraryViewController` |
| Drawing | To write | `PKCanvasView` |
| Editor | To write | `UITextView`, `UITextFormattingViewController` |
| Event | To write | `EKEventViewController`, `EKEventEditViewController` |
| File picker | To write | `UIDocumentPickerViewController`, `UIDocumentBrowserViewController`, `UIDocumentViewController` |
| Font picker | To write | `UIFontPickerViewController` |
| Games | To write | `GKFriendRequestComposeViewController`, `GKGameCenterViewController`, `GKAchievementViewController`, `GKLeaderboardViewController`, `GKGameSessionSharingViewController`, `GKMatchmakerViewController`, `GKTurnBasedMatchmakerViewController` |
| Grid | To write | `UICollectionView`, `UICollectionViewController`, `UICollectionViewCell`, `UICollectionReusableView` |
| Identity | To write | `PKIdentityButton` |
| Link preview | To write | `LPLinkView` |
| Location button | To write | `CLLocationButton` |
| Map | To write | `MKMapView`, `MKAnnotationView`, `MKMarkerAnnotationView`, `MKPinAnnotationView`, `MKUserLocationView`, `MKOverlayView`, `MKOverlayPathView`, `MKCircleView`, `MKPolygonView`, `MKPolylineView`, `MKCompassButton`, `MKPitchControl`, `MKScaleView`, `MKUserTrackingButton`, `MKZoomControl` |
| Media picker | To write | `PHPickerViewController` |
| Music subscription | To write | `SKCloudServiceSetupViewController` |
| Pages | To write | `UIPageControl`, `UIPageViewController` |
| Paste | To write | `UIPasteControl` |
| Pay | To write | `PKPaymentButton`, `PKPaymentAuthorizationViewController`, `PKPayLaterView` |
| Place | To write | `MKMapItemDetailViewController` |
| Preview | To write | `QLPreviewController` |
| Progress | To write | `UIProgressView` |
| Refresh | To write | `UIRefreshControl` |
| Scanner | To write | `VNDocumentCameraViewController` |
| Search | To write | `UISearchBar`, `UISearchTextField`, `UISearchController`, `UISearchContainerViewController` |
| Shared album | To write | `PHSharedAlbumCreationViewController`, `PHSharedAlbumCustomizationViewController`, `PHSharedAlbumPostingViewController` |
| Sign in | To write | `ASAuthorizationAppleIDButton` |
| Split | To write | `UISplitViewController`, `UIArrangementViewController` |
| Stepper | To write | `UIStepper` |
| Street view | To write | `MKLookAroundViewController` |
| Video | To write | `AVPlayerViewController`, `AVPictureInPictureVideoCallViewController` |
| Video editor | To write | `UIVideoEditorController` |
| Wallet | To write | `PKAddPassButton`, `PKAddPassesViewController`, `PKAddPaymentPassViewController`, `PKAddSecureElementPassViewController`, `PKShareSecureElementPassViewController` |
| Web | To write | `WKWebView` |
| Layout or material, the renderer's own |  | `UIStackView`, `UIVisualEffectView`, `UIBackgroundExtensionView`, `UIControl`, `UIStandardTextCursorView` |
| Keyboards and extensions, not in an app's page |  | `UIInputView`, `UIInputViewController`, `UIDocumentPickerExtensionViewController`, `MFComposeAssistantViewController`, `UIEventAttributionView` |
| Replaced by Apple |  | `UIActionSheet`, `UIAlertView`, `UIWebView`, `UIDocumentMenuViewController` |

## Beyond the headers

Some components exist only in Swift, so the check cannot see them: the views of Swift Charts,
TipKit, StoreKit and PDFKit. Others are not classes of their own: a swipe action, a context
menu, a badge and the share sheet belong to the components above. They are part of the goal,
and are listed here when their word is designed.

Frameworks made for a single trade, such as health or home automation, are left to
[custom components](../spec/custom-components.md).
