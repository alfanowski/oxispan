package dev.oxispan

import androidx.annotation.DrawableRes
import dev.oxispan.custom.WireValue
import java.time.LocalDate
import java.time.LocalTime

// The numbers are those of crates/protocol/src/vocabulary.rs. Where they have no gaps, the order says them.

internal enum class Kind(private val tag: Int) {
    App(0), Tabs(1), Stack(2), Page(3), Sheet(4), Section(5), List(6), Row(7), Text(8), Image(9),
    Field(10), Toggle(11), Choice(12), DatePicker(13), Slider(14), Action(15), Menu(16), Confirm(17),
    Loading(18), Empty(19), Failed(20), Elsewhere(21), Grid(22), Carousel(23), Pages(24), Split(25),
    Editor(26), Search(27), Stepper(28), RangeSlider(29), DateRange(30), Calendar(31),
    ColorPicker(32), FontPicker(33), Filters(34), Tokens(35), Progress(36), Notice(37), Paste(38),
    Web(70), Video(71), Map(72), LinkPreview(73), Drawing(74), Pin(75),
    Ask(60), Custom(100);

    /** Whether Android has a composable for this word. The words it lacks for good show what their `Elsewhere` holds. */
    val hasAndroidComponent: Boolean
        get() = when (this) {
            Stepper, Calendar, ColorPicker, FontPicker, Paste, LinkPreview, Drawing -> false
            else -> true
        }

    /** Whether the user types its text, and so its node owns a [Typing]. */
    val carriesText: Boolean
        get() = this == Field || this == Editor || this == Search

    companion object {
        private val byTag = entries.associateBy(Kind::tag)

        fun of(tag: Int): Kind = byTag[tag] ?: throw WireError("unknown kind $tag")
    }
}

/** What Android shows for a node: itself when it has the word, otherwise the child of its `Elsewhere`, or nothing. */
internal val Node.presented: Node?
    get() = if (kind.hasAndroidComponent) this else child(Kind.Elsewhere)?.children?.firstOrNull()?.presented

internal enum class Role { Primary, Secondary, Destructive }

internal enum class Purpose { Plain, Email, Password, OneTimeCode, Number, Search }

/** Which property an op sets or clears. Tags are those of crates/protocol/src/prop.rs. */
internal enum class PropKey(val tag: Int, val clearable: Boolean = false) {
    Title(0),
    Detail(1, clearable = true),
    Symbol(2, clearable = true),
    Role(3),
    Enabled(4),
    Opens(5, clearable = true),
    Purpose(6),
    Text(7),
    On(8),
    Options(9),
    Selected(10, clearable = true),
    Moment(11),
    Range(12),
    Amount(13, clearable = true),
    Source(14, clearable = true),
    Badge(15, clearable = true),
    Refreshing(16),
    Tip(17),
    Span(18, clearable = true),
    Period(19),
    Marked(20),
    Color(21),
    Font(22),
    Chosen(23),
    Tokens(40),
    Request(50),
    Address(70),
    Hosts(71),
    Persistent(72),
    Playing(73),
    Coordinate(74),
    Drawing(75),
    Component(90),
    Data(91);

    companion object {
        private val byTag = entries.associateBy(PropKey::tag)

        fun of(tag: Int): PropKey? = byTag[tag]
    }
}

/** What clearing [this] leaves on a node: exactly what a node that never had it says. */
internal fun PropKey.cleared(props: Props): Props = when (this) {
    PropKey.Detail -> props.copy(detail = null)
    PropKey.Symbol -> props.copy(symbol = null)
    PropKey.Opens -> props.copy(opens = false)
    PropKey.Selected -> props.copy(selected = null)
    PropKey.Amount -> props.copy(amount = 0.0)
    PropKey.Source -> props.copy(source = null)
    PropKey.Badge -> props.copy(badge = 0L)
    PropKey.Span -> props.copy(span = null)
    else -> error("${this.name} cannot be cleared")
}

enum class Symbol(@param:DrawableRes val icon: Int) {
    Add(R.drawable.oxispan_add),
    Edit(R.drawable.oxispan_edit),
    Delete(R.drawable.oxispan_delete),
    Search(R.drawable.oxispan_search),
    Share(R.drawable.oxispan_share),
    Settings(R.drawable.oxispan_settings),
    Person(R.drawable.oxispan_person),
    Retry(R.drawable.oxispan_retry),
    Home(R.drawable.oxispan_home),
    Document(R.drawable.oxispan_document),
    Calendar(R.drawable.oxispan_calendar),
    Favorite(R.drawable.oxispan_favorite),
    Notifications(R.drawable.oxispan_notifications),
    Camera(R.drawable.oxispan_camera),
    More(R.drawable.oxispan_more),
    Done(R.drawable.oxispan_done),
    Info(R.drawable.oxispan_info),
    Download(R.drawable.oxispan_download),
    Link(R.drawable.oxispan_link),
    Location(R.drawable.oxispan_location),
}

/** What a date picker holds. Neither has a time zone, and neither can be a day or a time that does not exist. */
internal sealed interface Moment {
    data class Day(val date: LocalDate) : Moment
    data class Hour(val time: LocalTime) : Moment
}

/** A point on the Earth, in degrees. */
data class Coordinate(val latitude: Double, val longitude: Double) {
    init {
        require(
            latitude.isFinite() && longitude.isFinite() &&
                latitude in -90.0..90.0 && longitude in -180.0..180.0,
        ) { "a place is off the earth" }
    }
}

/** A first and a last day, the first not after the last. */
internal data class Period(val from: LocalDate, val to: LocalDate) {
    init {
        require(!from.isAfter(to)) { "a period ends before it starts" }
    }
}

/** An opaque sRGB colour, as the wire carries it. */
internal data class Rgb(val red: Int, val green: Int, val blue: Int) {
    init {
        require(red in 0..255 && green in 0..255 && blue in 0..255) { "a colour is three bytes" }
    }
}

/** Where a picture or a video comes from. */
sealed interface Source {
    data class Asset(val name: String) : Source
    data class Url(val address: String) : Source
}

/** A drawing as opaque bytes, and the last edit the core had seen when it wrote it. */
internal class DrawingData(val bytes: ByteArray, val revision: ULong) {
    override fun equals(other: Any?): Boolean =
        this === other || other is DrawingData && revision == other.revision && bytes.contentEquals(other.bytes)

    override fun hashCode(): Int = 31 * bytes.contentHashCode() + revision.hashCode()
}

/** What a node says about itself. A field's text is not here: it belongs to [Typing]. */
internal data class Props(
    val title: String = "",
    val detail: String? = null,
    val symbol: Symbol? = null,
    val role: Role = Role.Secondary,
    val enabled: Boolean = true,
    val opens: Boolean = false,
    val purpose: Purpose = Purpose.Plain,
    val on: Boolean? = null,
    val options: List<String> = emptyList(),
    val selected: Long? = null,
    val moment: Moment? = null,
    val range: ClosedFloatingPointRange<Double> = 0.0..1.0,
    val step: Double? = null,
    val amount: Double = 0.0,
    val source: Source? = null,
    val badge: Long = 0,
    val refreshing: Boolean? = null,
    val tip: String? = null,
    val span: ClosedFloatingPointRange<Double>? = null,
    val period: Period? = null,
    val marked: List<LocalDate> = emptyList(),
    val color: Rgb? = null,
    val font: String = "",
    val chosen: List<Long> = emptyList(),
    val tokens: List<String> = emptyList(),
    val address: String? = null,
    val hosts: List<String> = emptyList(),
    val persistent: Boolean = false,
    val playing: Boolean = false,
    val coordinate: Coordinate? = null,
    val drawing: DrawingData? = null,
    val request: AskRequest? = null,
    val component: String = "",
    val data: WireValue = WireValue.Many(emptyList()),
)
