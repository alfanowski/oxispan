package dev.ferrux

import androidx.annotation.DrawableRes
import dev.ferrux.custom.WireValue
import java.time.LocalDate
import java.time.LocalTime

// The numbers are those of crates/protocol/src/vocabulary.rs. Where they have no gaps, the order says them.

internal enum class Kind(private val tag: Int) {
    App(0), Tabs(1), Stack(2), Page(3), Sheet(4), Section(5), List(6), Row(7), Text(8), Image(9),
    Field(10), Toggle(11), Choice(12), DatePicker(13), Slider(14), Action(15), Menu(16), Confirm(17),
    Loading(18), Empty(19), Failed(20), Elsewhere(21), Custom(100),

    /** A component this renderer does not have: what is under its [Elsewhere] is shown instead. */
    Foreign(-1);

    companion object {
        private val byTag = entries.associateBy(Kind::tag)

        fun of(tag: Int): Kind = byTag[tag] ?: Foreign
    }
}

internal enum class Role { Primary, Secondary, Destructive }

internal enum class Purpose { Plain, Email, Password, OneTimeCode, Number, Search }

internal enum class Symbol(@param:DrawableRes val icon: Int) {
    Add(R.drawable.ferrux_add),
    Edit(R.drawable.ferrux_edit),
    Delete(R.drawable.ferrux_delete),
    Search(R.drawable.ferrux_search),
    Share(R.drawable.ferrux_share),
    Settings(R.drawable.ferrux_settings),
    Person(R.drawable.ferrux_person),
    Retry(R.drawable.ferrux_retry),
    Home(R.drawable.ferrux_home),
    Document(R.drawable.ferrux_document),
    Calendar(R.drawable.ferrux_calendar),
    Favorite(R.drawable.ferrux_favorite),
    Notifications(R.drawable.ferrux_notifications),
    Camera(R.drawable.ferrux_camera),
    More(R.drawable.ferrux_more),
    Done(R.drawable.ferrux_done),
    Info(R.drawable.ferrux_info),
    Download(R.drawable.ferrux_download),
    Link(R.drawable.ferrux_link),
    Location(R.drawable.ferrux_location),
}

/** What a date picker holds. Neither has a time zone, and neither can be a day or a time that does not exist. */
internal sealed interface Moment {
    data class Day(val date: LocalDate) : Moment
    data class Hour(val time: LocalTime) : Moment
}

internal sealed interface Source {
    data class Asset(val name: String) : Source
    data class Url(val address: String) : Source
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
    val on: Boolean = false,
    val options: List<String> = emptyList(),
    val selected: Int? = null,
    val moment: Moment? = null,
    val range: ClosedFloatingPointRange<Double> = 0.0..1.0,
    val step: Double? = null,
    val amount: Double = 0.0,
    val source: Source? = null,
    val component: String = "",
    val data: WireValue = WireValue.Many(emptyList()),
)
