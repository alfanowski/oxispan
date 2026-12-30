# iOS

Every view and view controller in the public headers of 18 system frameworks, from the iOS
27.3 SDK: 124 classes. `tools/catalog` compares this table with the SDK.

| Oxispan | | Native |
| --- | --- | --- |
| `App` | Written | `UIWindow` |
| `Tabs` | Written | `UITabBar`, `UITabBarController` |
| `Stack` | Written | `UINavigationBar`, `UINavigationController` |
| `Page` | Written | `UIScrollView`, `UIToolbar` |
| `Sheet` | Written | `UIPopoverBackgroundView` |
| `Section` | Written | `UITableViewHeaderFooterView` |
| `List` | Written | `UITableView`, `UITableViewController` |
| `Row` | Written | `UITableViewCell`, `UIListContentView`, `UICollectionViewListCell` |
| `Text` | Written | `UILabel` |
| `Image` | Written | `UIImageView`, `PHLivePhotoView` |
| `Field` | Written | `UITextField` |
| `Toggle` | Written | `UISwitch` |
| `Choice` | Written | `UISegmentedControl`, `UIPickerView` |
| `DatePicker` | Written | `UIDatePicker` |
| `Slider` | Written | `UISlider` |
| `Action` | Written | `UIButton` |
| `Confirm` | Written | `UIAlertController` |
| `Loading` | Written | `UIActivityIndicatorView` |
| `Empty` | Written | `UIContentUnavailableView` |
| Browser | Written | `SFSafariViewController` |
| Calendar | Written | `UICalendarView` |
| Camera | Written | `UIImagePickerController` |
| Collaboration | Not yet | `UICloudSharingController` |
| Color picker | Written | `UIColorWell`, `UIColorPickerViewController` |
| Compose mail | Written | `MFMailComposeViewController` |
| Compose message | Written | `MFMessageComposeViewController` |
| Contact | Written | `CNContactViewController` |
| Contact picker | Written | `CNContactPickerViewController` |
| Dictionary | Written | `UIReferenceLibraryViewController` |
| Drawing | Written | `PKCanvasView` |
| Editor | Written | `UITextView`, `UITextFormattingViewController` |
| Event | Written | `EKEventViewController`, `EKEventEditViewController` |
| File picker | Written | `UIDocumentPickerViewController`, `UIDocumentBrowserViewController`, `UIDocumentViewController` |
| Font picker | Written | `UIFontPickerViewController` |
| Games | Not yet | `GKFriendRequestComposeViewController`, `GKGameCenterViewController`, `GKAchievementViewController`, `GKLeaderboardViewController`, `GKGameSessionSharingViewController`, `GKMatchmakerViewController`, `GKTurnBasedMatchmakerViewController` |
| Grid | Written | `UICollectionView`, `UICollectionViewController`, `UICollectionViewCell`, `UICollectionReusableView` |
| Identity | Not yet | `PKIdentityButton` |
| Link preview | Written | `LPLinkView` |
| Location button | Written | `CLLocationButton` |
| Map | Written | `MKMapView`, `MKAnnotationView`, `MKMarkerAnnotationView`, `MKPinAnnotationView`, `MKUserLocationView`, `MKOverlayView`, `MKOverlayPathView`, `MKCircleView`, `MKPolygonView`, `MKPolylineView`, `MKCompassButton`, `MKPitchControl`, `MKScaleView`, `MKUserTrackingButton`, `MKZoomControl` |
| Media picker | Written | `PHPickerViewController` |
| Music subscription | Not yet | `SKCloudServiceSetupViewController` |
| Pages | Written | `UIPageControl`, `UIPageViewController` |
| Paste | Written | `UIPasteControl` |
| Pay | Not yet | `PKPaymentButton`, `PKPaymentAuthorizationViewController`, `PKPayLaterView` |
| Place | Written | `MKMapItemDetailViewController` |
| Preview | Written | `QLPreviewController` |
| Progress | Written | `UIProgressView` |
| Refresh | Written | `UIRefreshControl` |
| Scanner | Written | `VNDocumentCameraViewController` |
| Search | Written | `UISearchBar`, `UISearchTextField`, `UISearchController`, `UISearchContainerViewController` |
| Shared album | Not yet | `PHSharedAlbumCreationViewController`, `PHSharedAlbumCustomizationViewController`, `PHSharedAlbumPostingViewController` |
| Sign in | Written | `ASAuthorizationAppleIDButton` |
| Split | Written | `UISplitViewController`, `UIArrangementViewController` |
| Stepper | Written | `UIStepper` |
| Street view | Written | `MKLookAroundViewController` |
| Video | Written | `AVPlayerViewController`, `AVPictureInPictureVideoCallViewController` |
| Video editor | Written | `UIVideoEditorController` |
| Wallet | Written | `PKAddPassButton`, `PKAddPassesViewController`, `PKAddPaymentPassViewController`, `PKAddSecureElementPassViewController`, `PKShareSecureElementPassViewController` |
| Web | Written | `WKWebView` |
| Layout or material, the renderer's own |  | `UIStackView`, `UIVisualEffectView`, `UIBackgroundExtensionView`, `UIControl`, `UIStandardTextCursorView` |
| Keyboards and extensions, not in an app's page |  | `UIInputView`, `UIInputViewController`, `UIDocumentPickerExtensionViewController`, `MFComposeAssistantViewController`, `UIEventAttributionView` |
| Replaced by Apple |  | `UIActionSheet`, `UIAlertView`, `UIWebView`, `UIDocumentMenuViewController` |

## Beyond the headers

Some components exist only in Swift, so the check cannot see them: the views of Swift Charts,
TipKit, StoreKit and PDFKit. Others are not classes of their own: a swipe action, a context
menu, a badge and the share sheet belong to the components above. They are part of the goal,
and are listed here when their word is designed.

Frameworks made for a single trade, such as home automation, are left to
[custom components](../spec/custom-components.md).
