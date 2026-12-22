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
