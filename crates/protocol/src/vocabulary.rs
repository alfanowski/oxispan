//! The closed sets of meanings a page can be made of.

/// Declares a closed set whose members are stable one-byte tags on the wire.
macro_rules! vocabulary {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$doc:meta])* $member:ident = $tag:literal,)+ }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum $name { $($(#[$doc])* $member = $tag,)+ }

        impl $name {
            /// Every member, in wire order.
            pub const ALL: &[Self] = &[$(Self::$member,)+];

            /// The member's stable tag on the wire.
            pub const fn tag(self) -> u8 {
                self as u8
            }

            /// The member with this tag, if there is one.
            pub const fn from_tag(tag: u8) -> Option<Self> {
                match tag {
                    $($tag => Some(Self::$member),)+
                    _ => None,
                }
            }
        }
    };
}

vocabulary! {
    /// What a node is.
    ///
    /// A kind is admitted only if iOS and Android each already have a
    /// component of their own for it (`docs/decisions/0001-semantic-vocabulary.md`).
    Kind {
        /// The application.
        App = 0,
        /// Its top-level destinations.
        Tabs = 1,
        /// A navigation stack; its children are pages, the last one on top.
        Stack = 2,
        /// One screen of content.
        Page = 3,
        /// A page presented over the others.
        Sheet = 4,
        /// Items that belong together, under an optional title.
        Section = 5,
        /// A keyed collection of rows.
        List = 6,
        /// One item of a list or a section.
        Row = 7,
        /// A paragraph.
        Text = 8,
        /// A picture.
        Image = 9,
        /// Editable text.
        Field = 10,
        /// A setting that is on or off.
        Toggle = 11,
        /// One option out of several.
        Choice = 12,
        /// A date or a time.
        DatePicker = 13,
        /// A value within a range.
        Slider = 14,
        /// Something the user can do.
        Action = 15,
        /// Actions grouped behind one control.
        Menu = 16,
        /// A question asked before something is done.
        Confirm = 17,
        /// Content that is on its way.
        Loading = 18,
        /// Content that arrived, and is nothing.
        Empty = 19,
        /// Content that could not be had.
        Failed = 20,
        /// What a component shows on the system that does not have it.
        Elsewhere = 21,
        /// A keyed collection whose items are recognised by their look, side
        /// by side.
        Grid = 22,
        /// A keyed collection to browse along one line.
        Carousel = 23,
        /// Pages next to each other in one place; its children are pages.
        Pages = 24,
        /// A page, what it opens beside it, and what stands in for nothing
        /// open.
        Split = 25,
        /// Editable text of any length.
        Editor = 26,
        /// What the user looks for in a page.
        Search = 27,
        /// A value changed one step at a time.
        Stepper = 28,
        /// A span within a range.
        RangeSlider = 29,
        /// A first and a last day.
        DateRange = 30,
        /// A month of days, some of them marked, one chosen.
        Calendar = 31,
        /// A colour the user chooses.
        ColorPicker = 32,
        /// A typeface the user chooses.
        FontPicker = 33,
        /// Any number of options out of several.
        Filters = 34,
        /// Short texts the user adds and takes away.
        Tokens = 35,
        /// How much of something is done.
        Progress = 36,
        /// Something that just happened, said in passing.
        Notice = 37,
        /// What the user copied elsewhere, handed over with a tap.
        Paste = 38,
        /// A web page.
        Web = 70,
        /// A video.
        Video = 71,
        /// Places on a map.
        Map = 72,
        /// A preview of a link.
        LinkPreview = 73,
        /// A drawing.
        Drawing = 74,
        /// One place on a map.
        Pin = 75,
        /// An action that asks the system for something.
        Ask = 60,
        /// A component the vocabulary does not have, drawn by native code of its
        /// own (`docs/spec/custom-components.md`).
        Custom = 100,
    }
}

vocabulary! {
    /// How much an action matters, and what it risks.
    Role {
        /// The one thing the page is for.
        Primary = 0,
        /// Anything else the user can do.
        Secondary = 1,
        /// Something that loses data.
        Destructive = 2,
    }
}

vocabulary! {
    /// What a field is for: it decides keyboard, autofill and masking.
    Purpose {
        /// Free text.
        Plain = 0,
        /// An email address.
        Email = 1,
        /// A password.
        Password = 2,
        /// A one-time code.
        OneTimeCode = 3,
        /// A number.
        Number = 4,
        /// A search query.
        Search = 5,
    }
}

vocabulary! {
    /// An idea with a well-known icon, drawn from each system's own set.
    Symbol {
        /// Create something.
        Add = 0,
        /// Change something.
        Edit = 1,
        /// Remove something.
        Delete = 2,
        /// Look for something.
        Search = 3,
        /// Hand something to another app.
        Share = 4,
        /// Preferences.
        Settings = 5,
        /// A person.
        Person = 6,
        /// Try again.
        Retry = 7,
        /// The starting place.
        Home = 8,
        /// Something written.
        Document = 9,
        /// Days and dates.
        Calendar = 10,
        /// Something the user marked as theirs.
        Favorite = 11,
        /// Something that asks for attention.
        Notifications = 12,
        /// Take a picture.
        Camera = 13,
        /// What did not fit.
        More = 14,
        /// Something is complete.
        Done = 15,
        /// Something to know.
        Info = 16,
        /// Bring something here.
        Download = 17,
        /// Somewhere else.
        Link = 18,
        /// A place.
        Location = 19,
    }
}

vocabulary! {
    /// Which property a [`Prop`](crate::Prop) sets.
    #[derive(PartialOrd, Ord)]
    PropKey {
        /// [`Prop::Title`](crate::Prop::Title).
        Title = 0,
        /// [`Prop::Detail`](crate::Prop::Detail).
        Detail = 1,
        /// [`Prop::Symbol`](crate::Prop::Symbol).
        Symbol = 2,
        /// [`Prop::Role`](crate::Prop::Role).
        Role = 3,
        /// [`Prop::Enabled`](crate::Prop::Enabled).
        Enabled = 4,
        /// [`Prop::Opens`](crate::Prop::Opens).
        Opens = 5,
        /// [`Prop::Purpose`](crate::Prop::Purpose).
        Purpose = 6,
        /// [`Prop::Text`](crate::Prop::Text).
        Text = 7,
        /// [`Prop::On`](crate::Prop::On).
        On = 8,
        /// [`Prop::Options`](crate::Prop::Options).
        Options = 9,
        /// [`Prop::Selected`](crate::Prop::Selected).
        Selected = 10,
        /// [`Prop::Moment`](crate::Prop::Moment).
        Moment = 11,
        /// [`Prop::Range`](crate::Prop::Range).
        Range = 12,
        /// [`Prop::Amount`](crate::Prop::Amount).
        Amount = 13,
        /// [`Prop::Source`](crate::Prop::Source).
        Source = 14,
        /// [`Prop::Badge`](crate::Prop::Badge).
        Badge = 15,
        /// [`Prop::Refreshing`](crate::Prop::Refreshing).
        Refreshing = 16,
        /// [`Prop::Tip`](crate::Prop::Tip).
        Tip = 17,
        /// [`Prop::Span`](crate::Prop::Span).
        Span = 18,
        /// [`Prop::Period`](crate::Prop::Period).
        Period = 19,
        /// [`Prop::Marked`](crate::Prop::Marked).
        Marked = 20,
        /// [`Prop::Color`](crate::Prop::Color).
        Color = 21,
        /// [`Prop::Font`](crate::Prop::Font).
        Font = 22,
        /// [`Prop::Chosen`](crate::Prop::Chosen).
        Chosen = 23,
        /// [`Prop::Tokens`](crate::Prop::Tokens).
        Tokens = 40,
        /// [`Prop::Address`](crate::Prop::Address).
        Address = 70,
        /// [`Prop::Hosts`](crate::Prop::Hosts).
        Hosts = 71,
        /// [`Prop::Persistent`](crate::Prop::Persistent).
        Persistent = 72,
        /// [`Prop::Playing`](crate::Prop::Playing).
        Playing = 73,
        /// [`Prop::Coordinate`](crate::Prop::Coordinate).
        Coordinate = 74,
        /// [`Prop::Drawing`](crate::Prop::Drawing).
        Drawing = 75,
        /// [`Prop::Request`](crate::Prop::Request).
        Request = 50,
        /// [`Prop::Component`](crate::Prop::Component).
        Component = 90,
        /// [`Prop::Data`](crate::Prop::Data).
        Data = 91,
    }
}

vocabulary! {
    /// The tag of an [`Event`](crate::Event) on the wire.
    EventTag {
        /// [`Event::Activated`](crate::Event::Activated).
        Activated = 0,
        /// [`Event::TextEdited`](crate::Event::TextEdited).
        TextEdited = 1,
        /// [`Event::Toggled`](crate::Event::Toggled).
        Toggled = 2,
        /// [`Event::Left`](crate::Event::Left).
        Left = 3,
        /// [`Event::Selected`](crate::Event::Selected).
        Selected = 4,
        /// [`Event::Picked`](crate::Event::Picked).
        Picked = 5,
        /// [`Event::Slid`](crate::Event::Slid).
        Slid = 6,
        /// [`Event::Refreshed`](crate::Event::Refreshed).
        Refreshed = 7,
        /// [`Event::Spanned`](crate::Event::Spanned).
        Spanned = 8,
        /// [`Event::PeriodPicked`](crate::Event::PeriodPicked).
        PeriodPicked = 9,
        /// [`Event::Chosen`](crate::Event::Chosen).
        Chosen = 10,
        /// [`Event::TokensEdited`](crate::Event::TokensEdited).
        TokensEdited = 11,
        /// [`Event::ColorPicked`](crate::Event::ColorPicked).
        ColorPicked = 12,
        /// [`Event::FontPicked`](crate::Event::FontPicked).
        FontPicked = 13,
        /// [`Event::Pasted`](crate::Event::Pasted).
        Pasted = 14,
        /// [`Event::Answered`](crate::Event::Answered).
        Answered = 30,
        /// [`Event::Navigated`](crate::Event::Navigated).
        Navigated = 45,
        /// [`Event::Played`](crate::Event::Played).
        Played = 46,
        /// [`Event::Drawn`](crate::Event::Drawn).
        Drawn = 47,
        /// [`Event::Reported`](crate::Event::Reported).
        Reported = 60,
    }
}

vocabulary! {
    /// The tag of a [`Request`](crate::Request) on the wire.
    RequestTag {
        /// [`Request::Share`](crate::Request::Share).
        Share = 0,
        /// [`Request::Browse`](crate::Request::Browse).
        Browse = 1,
        /// [`Request::PickMedia`](crate::Request::PickMedia).
        PickMedia = 2,
        /// [`Request::TakePhoto`](crate::Request::TakePhoto).
        TakePhoto = 3,
        /// [`Request::PickFile`](crate::Request::PickFile).
        PickFile = 4,
        /// [`Request::Scan`](crate::Request::Scan).
        Scan = 5,
        /// [`Request::ComposeMail`](crate::Request::ComposeMail).
        ComposeMail = 6,
        /// [`Request::ComposeMessage`](crate::Request::ComposeMessage).
        ComposeMessage = 7,
        /// [`Request::PickContact`](crate::Request::PickContact).
        PickContact = 8,
        /// [`Request::ShowContact`](crate::Request::ShowContact).
        ShowContact = 9,
        /// [`Request::AddEvent`](crate::Request::AddEvent).
        AddEvent = 10,
        /// [`Request::Preview`](crate::Request::Preview).
        Preview = 11,
        /// [`Request::SignIn`](crate::Request::SignIn).
        SignIn = 12,
        /// [`Request::AddPass`](crate::Request::AddPass).
        AddPass = 13,
        /// [`Request::Define`](crate::Request::Define).
        Define = 14,
        /// [`Request::CurrentLocation`](crate::Request::CurrentLocation).
        CurrentLocation = 15,
        /// [`Request::EditVideo`](crate::Request::EditVideo).
        EditVideo = 16,
        /// [`Request::ShowPlace`](crate::Request::ShowPlace).
        ShowPlace = 17,
        /// [`Request::LookAround`](crate::Request::LookAround).
        LookAround = 18,
    }
}

vocabulary! {
    /// The tag of an [`Answer`](crate::Answer) on the wire.
    AnswerTag {
        /// [`Answer::Nothing`](crate::Answer::Nothing).
        Nothing = 0,
        /// [`Answer::Files`](crate::Answer::Files).
        Files = 1,
        /// [`Answer::Contact`](crate::Answer::Contact).
        Contact = 2,
        /// [`Answer::Place`](crate::Answer::Place).
        Place = 3,
        /// [`Answer::Credential`](crate::Answer::Credential).
        Credential = 4,
        /// [`Answer::Cancelled`](crate::Answer::Cancelled).
        Cancelled = 5,
        /// [`Answer::Refused`](crate::Answer::Refused).
        Refused = 6,
        /// [`Answer::File`](crate::Answer::File).
        File = 7,
    }
}

vocabulary! {
    /// Why the system did not do what was asked.
    Refusal {
        /// The user said no, or the system forbids it.
        Denied = 0,
        /// This system or this app cannot show it.
        Unavailable = 1,
        /// It was shown, and did not finish.
        Failed = 2,
    }
}
