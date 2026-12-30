//! The wire vectors: the Rust reference printer and specimens.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use oxispan_protocol::{
    Answer, AnswerTag, Batch, Color, Contact, Coordinate, Credential, Date, DateTime, DecodeError,
    Event, EventTag, File, Kind, Moment, NodeId, Op, Place, Prop, PropKey, Purpose, Range, Refusal,
    Request, RequestTag, Role, Source, Span, Symbol, Time, Value, WIRE_VERSION,
};

const HEAD: &str = r#"# Oxispan wire vectors, version 1.
#
# Lines starting with # are ignored. Every other line is one of:
#   read   <hex> <meaning>   a batch the renderer reads
#   write  <hex> <meaning>   an event the renderer writes
#   refuse <hex> <error>     bytes that are no batch; <error> is the name of
#                            the DecodeError variant that says why
#
# <hex> is lowercase, two digits a byte, without spaces.
# A meaning is:
#   Name                     a vocabulary member or a unit variant
#   Name(field=value, ...)   a struct or variant with named fields
#   <digits>                 an unsigned decimal integer
#   true | false
#   x<16 hex digits>         a double, its IEEE-754 bits in lowercase hex
#   "..."                    UTF-8 text; \\, \", \n, \r and \t are escaped
#   none                     an absent option; otherwise the value itself
#   [a, b, ...]              a list
#
"#;

const SEQ: u64 = 1_000_000_007;
const ID: u32 = 600_000_001;
const REVISION: u64 = (1 << 63) + 3;
const HIGH_BIT_INDEX: u32 = 0x8000_0001;

fn text(label: &str) -> String {
    format!("{label} è \"quoted\"\nline")
}

fn day(year: u16, month: u8, day: u8) -> Date {
    Date::new(year, month, day).expect("a real day")
}

fn at(year: u16, month: u8, day_of_month: u8, hour: u8, minute: u8) -> DateTime {
    DateTime::new(
        day(year, month, day_of_month),
        Time::new(hour, minute).expect("a real time"),
    )
}

fn coordinate() -> Coordinate {
    Coordinate::new(45.125, 9.5).expect("a point on the earth")
}

fn color() -> Color {
    Color {
        red: 18,
        green: 52,
        blue: 86,
    }
}

fn file(label: &str) -> File {
    File {
        path: text(&format!("{label} path")),
        content_type: text(&format!("{label} type")),
        name: text(&format!("{label} name")),
    }
}

fn place() -> Place {
    Place {
        name: text("place name"),
        coordinate: coordinate(),
    }
}

fn contact() -> Contact {
    Contact {
        identifier: text("contact identifier"),
        name: text("contact name"),
        phone_numbers: vec![text("phone one"), text("phone two")],
        addresses: vec![text("address one"), text("address two")],
    }
}

fn credential() -> Credential {
    Credential {
        identifier: text("credential identifier"),
        name: Some(text("credential name")),
        email: None,
        token: Some(text("credential token")),
        code: Some(text("credential code")),
    }
}

fn nested_value(depth: usize) -> Value {
    let mut value = Value::Number(6.75);
    for _ in 0..depth {
        value = Value::List(vec![value]);
    }
    value
}

fn request_specimen(tag: RequestTag) -> Request {
    match tag {
        RequestTag::Share => Request::Share {
            text: Some(text("share text")),
            address: None,
            files: vec![file("shared")],
        },
        RequestTag::Browse => Request::Browse {
            address: text("https://browse.example"),
        },
        RequestTag::PickMedia => Request::PickMedia { limit: 13 },
        RequestTag::TakePhoto => Request::TakePhoto,
        RequestTag::PickFile => Request::PickFile { multiple: true },
        RequestTag::Scan => Request::Scan,
        RequestTag::ComposeMail => Request::ComposeMail {
            to: vec![text("mail recipient one"), text("mail recipient two")],
            subject: Some(text("mail subject")),
            body: None,
        },
        RequestTag::ComposeMessage => Request::ComposeMessage {
            to: vec![text("message recipient")],
            body: Some(text("message body")),
        },
        RequestTag::PickContact => Request::PickContact,
        RequestTag::ShowContact => Request::ShowContact { contact: contact() },
        RequestTag::AddEvent => Request::AddEvent {
            title: text("event title"),
            start: at(2026, 11, 23, 17, 42),
            end: at(2029, 8, 5, 21, 19),
            notes: Some(text("event notes")),
        },
        RequestTag::Preview => Request::Preview {
            files: vec![file("preview one"), file("preview two")],
        },
        RequestTag::SignIn => Request::SignIn {
            nonce: text("sign-in nonce"),
        },
        RequestTag::AddPass => Request::AddPass {
            file: file("wallet pass"),
        },
        RequestTag::Define => Request::Define {
            term: text("defined term"),
        },
        RequestTag::CurrentLocation => Request::CurrentLocation,
        RequestTag::EditVideo => Request::EditVideo {
            file: file("edited video"),
        },
        RequestTag::ShowPlace => Request::ShowPlace { place: place() },
        RequestTag::LookAround => Request::LookAround { place: place() },
    }
}

/// The other side of what a request or an answer may leave out, and its largest number.
fn other_requests() -> Vec<Request> {
    vec![
        Request::Share {
            text: None,
            address: Some(text("https://share.example")),
            files: Vec::new(),
        },
        Request::PickMedia { limit: u32::MAX },
        Request::PickFile { multiple: false },
        Request::ComposeMail {
            to: Vec::new(),
            subject: None,
            body: Some(text("mail body")),
        },
        Request::ComposeMessage {
            to: Vec::new(),
            body: None,
        },
        Request::AddEvent {
            title: text("event title"),
            start: at(2026, 12, 31, 23, 59),
            end: at(2027, 1, 1, 0, 0),
            notes: None,
        },
    ]
}

fn answer_specimens(tag: AnswerTag) -> Vec<Answer> {
    match tag {
        AnswerTag::Nothing => vec![Answer::Nothing],
        AnswerTag::Files => vec![
            Answer::Files(vec![file("first answer"), file("second answer")]),
            Answer::Files(Vec::new()),
        ],
        AnswerTag::Contact => vec![
            Answer::Contact(contact()),
            Answer::Contact(Contact {
                phone_numbers: Vec::new(),
                addresses: Vec::new(),
                ..contact()
            }),
        ],
        AnswerTag::Place => vec![Answer::Place(place())],
        AnswerTag::Credential => vec![
            Answer::Credential(credential()),
            Answer::Credential(Credential {
                identifier: text("credential identifier"),
                name: None,
                email: Some(text("someone@mail.example")),
                token: None,
                code: None,
            }),
        ],
        AnswerTag::Cancelled => vec![Answer::Cancelled],
        AnswerTag::Refused => Refusal::ALL
            .iter()
            .map(|refusal| Answer::Refused(*refusal))
            .collect(),
        AnswerTag::File => vec![Answer::File(file("one answer"))],
    }
}

fn event_specimens(tag: EventTag) -> Vec<Event> {
    let id = NodeId(7);
    match tag {
        EventTag::Activated => vec![Event::Activated { id }],
        EventTag::TextEdited => vec![Event::TextEdited {
            id,
            text: text("edited text"),
            revision: (1 << 63) + 5,
        }],
        EventTag::Toggled => [true, false].map(|on| Event::Toggled { id, on }).to_vec(),
        EventTag::Left => vec![Event::Left { id }],
        EventTag::Selected => vec![Event::Selected {
            id,
            index: 0x8000_0003,
        }],
        EventTag::Picked => vec![
            Event::Picked {
                id,
                moment: Moment::Date(day(2028, 2, 29)),
            },
            Event::Picked {
                id,
                moment: Moment::Time(Time::new(23, 59).expect("a real time")),
            },
        ],
        EventTag::Slid => vec![Event::Slid { id, amount: -0.5 }],
        EventTag::Refreshed => vec![Event::Refreshed { id }],
        EventTag::Spanned => vec![Event::Spanned {
            id,
            span: Span::new(0.25, 0.75).expect("a valid span"),
        }],
        EventTag::PeriodPicked => vec![Event::PeriodPicked {
            id,
            from: day(2026, 12, 31),
            to: day(2027, 1, 9),
        }],
        EventTag::Chosen => vec![
            Event::Chosen {
                id,
                indexes: vec![2, 300, 0x8000_0004],
            },
            Event::Chosen {
                id,
                indexes: Vec::new(),
            },
        ],
        EventTag::TokensEdited => vec![Event::TokensEdited {
            id,
            tokens: vec![text("token first"), text("token second")],
        }],
        EventTag::ColorPicked => vec![Event::ColorPicked { id, color: color() }],
        EventTag::FontPicked => vec![Event::FontPicked {
            id,
            family: text("font family"),
        }],
        EventTag::Pasted => vec![Event::Pasted {
            id,
            text: text("pasted text"),
        }],
        EventTag::Answered => AnswerTag::ALL
            .iter()
            .flat_map(|&tag| answer_specimens(tag))
            .map(|answer| Event::Answered { id, answer })
            .collect(),
        EventTag::Navigated => vec![Event::Navigated {
            id,
            address: text("https://navigated.example"),
        }],
        EventTag::Played => [true, false]
            .map(|playing| Event::Played { id, playing })
            .to_vec(),
        EventTag::Drawn => vec![Event::Drawn {
            id,
            drawing: vec![4, 5, 6, 8],
            revision: 9,
        }],
        EventTag::Reported => vec![Event::Reported {
            id,
            event: 3,
            values: vec![
                Value::Flag(true),
                Value::Number(3.5),
                Value::Text(text("reported text")),
                Value::Numbers(vec![4.5, -5.75]),
                Value::List(vec![Value::Number(9.25)]),
            ],
        }],
    }
}

fn prop_specimens(key: PropKey) -> Vec<Prop> {
    match key {
        PropKey::Title => vec![Prop::Title(text("title"))],
        PropKey::Detail => vec![Prop::Detail(text("detail"))],
        PropKey::Symbol => Symbol::ALL.iter().copied().map(Prop::Symbol).collect(),
        PropKey::Role => Role::ALL.iter().copied().map(Prop::Role).collect(),
        PropKey::Enabled => vec![Prop::Enabled(true), Prop::Enabled(false)],
        PropKey::Opens => vec![Prop::Opens(true), Prop::Opens(false)],
        PropKey::Purpose => Purpose::ALL.iter().copied().map(Prop::Purpose).collect(),
        PropKey::Text => vec![Prop::Text {
            value: text("text value"),
            revision: REVISION,
        }],
        PropKey::On => vec![Prop::On(true), Prop::On(false)],
        PropKey::Options => vec![Prop::Options(vec![text("option one"), text("option two")])],
        PropKey::Selected => vec![Prop::Selected(HIGH_BIT_INDEX)],
        PropKey::Moment => vec![
            Prop::Moment(Moment::Date(day(2028, 2, 29))),
            Prop::Moment(Moment::Time(Time::new(23, 59).expect("a real time"))),
        ],
        PropKey::Range => vec![
            Prop::Range(Range::new(-0.75, 2.5, Some(0.25)).expect("a valid range")),
            Prop::Range(Range::new(0.5, 4.75, None).expect("a valid range")),
        ],
        PropKey::Amount => vec![Prop::Amount(-0.5)],
        PropKey::Source => vec![
            Prop::Source(Source::Asset(text("asset name"))),
            Prop::Source(Source::Url(text("url address"))),
        ],
        PropKey::Badge => vec![Prop::Badge(u32::MAX)],
        PropKey::Refreshing => vec![Prop::Refreshing(true), Prop::Refreshing(false)],
        PropKey::Tip => vec![Prop::Tip(text("tip text"))],
        PropKey::Span => vec![Prop::Span(Span::new(0.25, 0.75).expect("a valid span"))],
        PropKey::Period => vec![Prop::Period {
            from: day(2026, 12, 31),
            to: day(2027, 1, 9),
        }],
        PropKey::Marked => vec![Prop::Marked(vec![day(2026, 10, 27), day(2028, 4, 15)])],
        PropKey::Color => vec![Prop::Color(color())],
        PropKey::Font => vec![Prop::Font(text("font family"))],
        PropKey::Chosen => vec![Prop::Chosen(vec![2, 300, 0x8000_0002])],
        PropKey::Tokens => vec![Prop::Tokens(vec![text("token one"), text("token two")])],
        PropKey::Address => vec![Prop::Address(text("https://address.example"))],
        PropKey::Hosts => vec![Prop::Hosts(vec![text("host one"), text("host two")])],
        PropKey::Persistent => vec![Prop::Persistent(true), Prop::Persistent(false)],
        PropKey::Playing => vec![Prop::Playing(true), Prop::Playing(false)],
        PropKey::Coordinate => vec![Prop::Coordinate(coordinate())],
        PropKey::Drawing => vec![Prop::Drawing {
            value: vec![4, 5, 6, 8],
            revision: 9,
        }],
        PropKey::Request => RequestTag::ALL
            .iter()
            .map(|&tag| Prop::Request(request_specimen(tag)))
            .chain(other_requests().into_iter().map(Prop::Request))
            .collect(),
        PropKey::Component => vec![Prop::Component(text("component name"))],
        PropKey::Data => vec![
            Prop::Data(Value::Flag(true)),
            Prop::Data(Value::Number(-0.5)),
            Prop::Data(Value::Text(text("data text"))),
            Prop::Data(Value::Numbers(vec![1.5, -2.25, 1e300])),
            Prop::Data(Value::List(vec![
                Value::Flag(true),
                Value::Number(3.5),
                Value::Text(text("list text")),
                Value::Numbers(vec![4.5, -5.75]),
                Value::List(vec![Value::Number(9.25)]),
            ])),
            Prop::Data(nested_value(16)),
        ],
    }
}

fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn call(name: &str, fields: &[(&str, String)]) -> String {
    if fields.is_empty() {
        return name.to_owned();
    }
    let fields = fields
        .iter()
        .map(|(field, value)| format!("{field}={value}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("{name}({fields})")
}

fn show_double(number: f64) -> String {
    format!("x{:016x}", number.to_bits())
}

fn show_option<T>(value: Option<&T>, show: impl Fn(&T) -> String) -> String {
    value.map_or_else(|| "none".to_owned(), show)
}

fn show_list<T>(items: &[T], show: impl Fn(&T) -> String) -> String {
    let items = items.iter().map(show).collect::<Vec<_>>().join(", ");
    format!("[{items}]")
}

fn show_date(date: Date) -> String {
    call(
        "Date",
        &[
            ("year", date.year().to_string()),
            ("month", date.month().to_string()),
            ("day", date.day().to_string()),
        ],
    )
}

fn show_time(time: Time) -> String {
    call(
        "Time",
        &[
            ("hour", time.hour().to_string()),
            ("minute", time.minute().to_string()),
        ],
    )
}

fn show_datetime(datetime: DateTime) -> String {
    call(
        "DateTime",
        &[
            ("date", show_date(datetime.date())),
            ("time", show_time(datetime.time())),
        ],
    )
}

fn show_moment(moment: Moment) -> String {
    match moment {
        Moment::Date(date) => show_date(date),
        Moment::Time(time) => show_time(time),
    }
}

fn show_coordinate(coordinate: Coordinate) -> String {
    call(
        "Coordinate",
        &[
            ("latitude", show_double(coordinate.latitude())),
            ("longitude", show_double(coordinate.longitude())),
        ],
    )
}

fn show_range(range: Range) -> String {
    call(
        "Range",
        &[
            ("min", show_double(range.min())),
            ("max", show_double(range.max())),
            (
                "step",
                show_option(range.step().as_ref(), |step| show_double(*step)),
            ),
        ],
    )
}

fn show_span(span: Span) -> String {
    call(
        "Span",
        &[
            ("from", show_double(span.from())),
            ("to", show_double(span.to())),
        ],
    )
}

fn show_color(color: Color) -> String {
    call(
        "Color",
        &[
            ("red", color.red.to_string()),
            ("green", color.green.to_string()),
            ("blue", color.blue.to_string()),
        ],
    )
}

fn show_bytes(bytes: &[u8]) -> String {
    show_list(bytes, u8::to_string)
}

fn show_source(source: &Source) -> String {
    match source {
        Source::Asset(name) => call("Asset", &[("name", quote(name))]),
        Source::Url(address) => call("Url", &[("address", quote(address))]),
    }
}

fn show_value(value: &Value) -> String {
    match value {
        Value::Flag(flag) => call("Flag", &[("flag", flag.to_string())]),
        Value::Number(number) => call("Number", &[("number", show_double(*number))]),
        Value::Text(text) => call("Text", &[("text", quote(text))]),
        Value::Numbers(numbers) => call(
            "Numbers",
            &[("numbers", show_list(numbers, |number| show_double(*number)))],
        ),
        Value::List(values) => call("List", &[("values", show_list(values, show_value))]),
    }
}

fn show_file(file: &File) -> String {
    call(
        "File",
        &[
            ("path", quote(&file.path)),
            ("content_type", quote(&file.content_type)),
            ("name", quote(&file.name)),
        ],
    )
}

fn show_contact(contact: &Contact) -> String {
    call(
        "Contact",
        &[
            ("identifier", quote(&contact.identifier)),
            ("name", quote(&contact.name)),
            (
                "phone_numbers",
                show_list(&contact.phone_numbers, |number| quote(number)),
            ),
            (
                "addresses",
                show_list(&contact.addresses, |address| quote(address)),
            ),
        ],
    )
}

fn show_place(place: &Place) -> String {
    call(
        "Place",
        &[
            ("name", quote(&place.name)),
            ("coordinate", show_coordinate(place.coordinate)),
        ],
    )
}

fn show_credential(credential: &Credential) -> String {
    let optional = |value: &Option<String>| show_option(value.as_ref(), |text| quote(text));
    call(
        "Credential",
        &[
            ("identifier", quote(&credential.identifier)),
            ("name", optional(&credential.name)),
            ("email", optional(&credential.email)),
            ("token", optional(&credential.token)),
            ("code", optional(&credential.code)),
        ],
    )
}

fn show_refusal(refusal: Refusal) -> String {
    match refusal {
        Refusal::Denied => "Denied".to_owned(),
        Refusal::Unavailable => "Unavailable".to_owned(),
        Refusal::Failed => "Failed".to_owned(),
    }
}

fn show_request(request: &Request) -> String {
    match request {
        Request::Share {
            text,
            address,
            files,
        } => call(
            "Share",
            &[
                ("text", show_option(text.as_ref(), |text| quote(text))),
                (
                    "address",
                    show_option(address.as_ref(), |address| quote(address)),
                ),
                ("files", show_list(files, show_file)),
            ],
        ),
        Request::Browse { address } => call("Browse", &[("address", quote(address))]),
        Request::PickMedia { limit } => call("PickMedia", &[("limit", limit.to_string())]),
        Request::TakePhoto => call("TakePhoto", &[]),
        Request::PickFile { multiple } => call("PickFile", &[("multiple", multiple.to_string())]),
        Request::Scan => call("Scan", &[]),
        Request::ComposeMail { to, subject, body } => call(
            "ComposeMail",
            &[
                ("to", show_list(to, |text| quote(text))),
                (
                    "subject",
                    show_option(subject.as_ref(), |subject| quote(subject)),
                ),
                ("body", show_option(body.as_ref(), |body| quote(body))),
            ],
        ),
        Request::ComposeMessage { to, body } => call(
            "ComposeMessage",
            &[
                ("to", show_list(to, |text| quote(text))),
                ("body", show_option(body.as_ref(), |body| quote(body))),
            ],
        ),
        Request::PickContact => call("PickContact", &[]),
        Request::ShowContact { contact } => {
            call("ShowContact", &[("contact", show_contact(contact))])
        }
        Request::AddEvent {
            title,
            start,
            end,
            notes,
        } => call(
            "AddEvent",
            &[
                ("title", quote(title)),
                ("start", show_datetime(*start)),
                ("end", show_datetime(*end)),
                ("notes", show_option(notes.as_ref(), |notes| quote(notes))),
            ],
        ),
        Request::Preview { files } => call("Preview", &[("files", show_list(files, show_file))]),
        Request::SignIn { nonce } => call("SignIn", &[("nonce", quote(nonce))]),
        Request::AddPass { file } => call("AddPass", &[("file", show_file(file))]),
        Request::Define { term } => call("Define", &[("term", quote(term))]),
        Request::CurrentLocation => call("CurrentLocation", &[]),
        Request::EditVideo { file } => call("EditVideo", &[("file", show_file(file))]),
        Request::ShowPlace { place } => call("ShowPlace", &[("place", show_place(place))]),
        Request::LookAround { place } => call("LookAround", &[("place", show_place(place))]),
    }
}

fn show_answer(answer: &Answer) -> String {
    match answer {
        Answer::Nothing => call("Nothing", &[]),
        Answer::Files(files) => call("Files", &[("files", show_list(files, show_file))]),
        Answer::Contact(contact) => call("Contact", &[("contact", show_contact(contact))]),
        Answer::Place(place) => call("Place", &[("place", show_place(place))]),
        Answer::Credential(credential) => {
            call("Credential", &[("credential", show_credential(credential))])
        }
        Answer::Cancelled => call("Cancelled", &[]),
        Answer::Refused(refusal) => call("Refused", &[("refusal", show_refusal(*refusal))]),
        Answer::File(file) => call("File", &[("file", show_file(file))]),
    }
}

fn show_prop(prop: &Prop) -> String {
    match prop {
        Prop::Title(text) => call("Title", &[("text", quote(text))]),
        Prop::Detail(text) => call("Detail", &[("text", quote(text))]),
        Prop::Symbol(symbol) => call("Symbol", &[("symbol", format!("{symbol:?}"))]),
        Prop::Role(role) => call("Role", &[("role", format!("{role:?}"))]),
        Prop::Enabled(enabled) => call("Enabled", &[("enabled", enabled.to_string())]),
        Prop::Opens(opens) => call("Opens", &[("opens", opens.to_string())]),
        Prop::Purpose(purpose) => call("Purpose", &[("purpose", format!("{purpose:?}"))]),
        Prop::Text { value, revision } => call(
            "Text",
            &[("value", quote(value)), ("revision", revision.to_string())],
        ),
        Prop::On(on) => call("On", &[("on", on.to_string())]),
        Prop::Options(options) => call(
            "Options",
            &[("options", show_list(options, |text| quote(text)))],
        ),
        Prop::Selected(index) => call("Selected", &[("index", index.to_string())]),
        Prop::Moment(moment) => call("Moment", &[("moment", show_moment(*moment))]),
        Prop::Range(range) => show_range(*range),
        Prop::Amount(amount) => call("Amount", &[("amount", show_double(*amount))]),
        Prop::Source(source) => call("Source", &[("source", show_source(source))]),
        Prop::Badge(count) => call("Badge", &[("count", count.to_string())]),
        Prop::Refreshing(refreshing) => {
            call("Refreshing", &[("refreshing", refreshing.to_string())])
        }
        Prop::Tip(text) => call("Tip", &[("text", quote(text))]),
        Prop::Span(span) => show_span(*span),
        Prop::Period { from, to } => call(
            "Period",
            &[("from", show_date(*from)), ("to", show_date(*to))],
        ),
        Prop::Marked(days) => call(
            "Marked",
            &[("days", show_list(days, |day| show_date(*day)))],
        ),
        Prop::Color(color) => show_color(*color),
        Prop::Font(family) => call("Font", &[("family", quote(family))]),
        Prop::Chosen(indexes) => call("Chosen", &[("indexes", show_list(indexes, u32::to_string))]),
        Prop::Tokens(tokens) => call(
            "Tokens",
            &[("tokens", show_list(tokens, |text| quote(text)))],
        ),
        Prop::Address(address) => call("Address", &[("address", quote(address))]),
        Prop::Hosts(hosts) => call("Hosts", &[("hosts", show_list(hosts, |host| quote(host)))]),
        Prop::Persistent(persistent) => {
            call("Persistent", &[("persistent", persistent.to_string())])
        }
        Prop::Playing(playing) => call("Playing", &[("playing", playing.to_string())]),
        Prop::Coordinate(coordinate) => show_coordinate(*coordinate),
        Prop::Drawing { value, revision } => call(
            "Drawing",
            &[
                ("value", show_bytes(value)),
                ("revision", revision.to_string()),
            ],
        ),
        Prop::Request(request) => call("Request", &[("request", show_request(request))]),
        Prop::Component(name) => call("Component", &[("name", quote(name))]),
        Prop::Data(value) => call("Data", &[("value", show_value(value))]),
    }
}

fn show_op(op: &Op) -> String {
    match op {
        Op::Create { id, kind } => call(
            "Create",
            &[("id", id.0.to_string()), ("kind", format!("{kind:?}"))],
        ),
        Op::Set { id, prop } => call(
            "Set",
            &[("id", id.0.to_string()), ("prop", show_prop(prop))],
        ),
        Op::Clear { id, key } => call(
            "Clear",
            &[("id", id.0.to_string()), ("key", format!("{key:?}"))],
        ),
        Op::Place {
            parent,
            child,
            after,
        } => call(
            "Place",
            &[
                ("parent", parent.0.to_string()),
                ("child", child.0.to_string()),
                (
                    "after",
                    show_option(after.as_ref(), |after| after.0.to_string()),
                ),
            ],
        ),
        Op::Remove { id } => call("Remove", &[("id", id.0.to_string())]),
    }
}

fn show_batch(batch: &Batch) -> String {
    call(
        "Batch",
        &[
            ("sequence", batch.sequence.to_string()),
            ("ops", show_list(&batch.ops, show_op)),
        ],
    )
}

fn show_event(event: &Event) -> String {
    let id = |id: NodeId| ("id", id.0.to_string());
    match event {
        Event::Activated { id: node } => call("Activated", &[id(*node)]),
        Event::TextEdited {
            id: node,
            text,
            revision,
        } => call(
            "TextEdited",
            &[
                id(*node),
                ("text", quote(text)),
                ("revision", revision.to_string()),
            ],
        ),
        Event::Toggled { id: node, on } => call("Toggled", &[id(*node), ("on", on.to_string())]),
        Event::Selected { id: node, index } => {
            call("Selected", &[id(*node), ("index", index.to_string())])
        }
        Event::Picked { id: node, moment } => {
            call("Picked", &[id(*node), ("moment", show_moment(*moment))])
        }
        Event::Slid { id: node, amount } => {
            call("Slid", &[id(*node), ("amount", show_double(*amount))])
        }
        Event::Left { id: node } => call("Left", &[id(*node)]),
        Event::Refreshed { id: node } => call("Refreshed", &[id(*node)]),
        Event::Spanned { id: node, span } => {
            call("Spanned", &[id(*node), ("span", show_span(*span))])
        }
        Event::PeriodPicked { id: node, from, to } => call(
            "PeriodPicked",
            &[
                id(*node),
                ("from", show_date(*from)),
                ("to", show_date(*to)),
            ],
        ),
        Event::Chosen { id: node, indexes } => call(
            "Chosen",
            &[id(*node), ("indexes", show_list(indexes, u32::to_string))],
        ),
        Event::TokensEdited { id: node, tokens } => call(
            "TokensEdited",
            &[id(*node), ("tokens", show_list(tokens, |text| quote(text)))],
        ),
        Event::ColorPicked { id: node, color } => {
            call("ColorPicked", &[id(*node), ("color", show_color(*color))])
        }
        Event::FontPicked { id: node, family } => {
            call("FontPicked", &[id(*node), ("family", quote(family))])
        }
        Event::Pasted { id: node, text } => call("Pasted", &[id(*node), ("text", quote(text))]),
        Event::Answered { id: node, answer } => {
            call("Answered", &[id(*node), ("answer", show_answer(answer))])
        }
        Event::Navigated { id: node, address } => {
            call("Navigated", &[id(*node), ("address", quote(address))])
        }
        Event::Played { id: node, playing } => {
            call("Played", &[id(*node), ("playing", playing.to_string())])
        }
        Event::Drawn {
            id: node,
            drawing,
            revision,
        } => call(
            "Drawn",
            &[
                id(*node),
                ("drawing", show_bytes(drawing)),
                ("revision", revision.to_string()),
            ],
        ),
        Event::Reported {
            id: node,
            event,
            values,
        } => call(
            "Reported",
            &[
                id(*node),
                ("event", event.to_string()),
                ("values", show_list(values, show_value)),
            ],
        ),
    }
}

/// The name of every way to refuse a message. One that is missing does not compile.
macro_rules! errors {
    ($($name:ident $({ $($rest:tt)* })? $(($any:tt))?,)+) => {
        const ERRORS: &[&str] = &[$(stringify!($name),)+];

        fn error_name(error: &DecodeError) -> &'static str {
            match error {
                $(DecodeError::$name $({ $($rest)* })? $(($any))? => stringify!($name),)+
            }
        }
    };
}

errors! {
    Version(_),
    Truncated,
    TrailingBytes(_),
    UnknownTag { .. },
    Overflow,
    Overlong,
    Text,
    Number,
    Moment,
    Coordinate,
    Value,
    Depth,
}

struct Raw(Vec<u8>);

impl Raw {
    fn new() -> Self {
        Self(vec![WIRE_VERSION])
    }

    fn byte(&mut self, byte: u8) -> &mut Self {
        self.0.push(byte);
        self
    }

    fn flag(&mut self, flag: bool) -> &mut Self {
        self.byte(u8::from(flag))
    }

    fn varint(&mut self, mut value: u64) -> &mut Self {
        while value >= 0x80 {
            self.byte(u8::try_from(value & 0x7f).expect("a low byte") | 0x80);
            value >>= 7;
        }
        self.byte(u8::try_from(value).expect("a low byte"))
    }

    fn number(&mut self, number: f64) -> &mut Self {
        self.0.extend_from_slice(&number.to_le_bytes());
        self
    }

    fn text(&mut self, text: &str) -> &mut Self {
        self.varint(text.len() as u64);
        self.0.extend_from_slice(text.as_bytes());
        self
    }

    fn date(&mut self, date: Date) -> &mut Self {
        self.varint(u64::from(date.year()))
            .byte(date.month())
            .byte(date.day())
    }

    fn time(&mut self, time: Time) -> &mut Self {
        self.byte(time.hour()).byte(time.minute())
    }

    fn datetime(&mut self, datetime: DateTime) -> &mut Self {
        self.date(datetime.date()).time(datetime.time())
    }

    fn batch_op(&mut self, key: PropKey) -> &mut Self {
        self.varint(1) // sequence
            .varint(1) // one op
            .byte(1) // Set
            .varint(1) // node id
            .byte(key.tag())
    }

    fn done(self) -> Vec<u8> {
        self.0
    }
}

fn header_refusals() -> Vec<(&'static str, Vec<u8>)> {
    let mut drawing = Raw::new();
    drawing.batch_op(PropKey::Drawing);
    drawing.0.extend([0x81, 0x80, 0x40]);
    let mut nan_event = Raw::new();
    nan_event
        .byte(EventTag::Slid.tag())
        .varint(7)
        .number(f64::NAN);
    let mut nan_batch = Raw::new();
    nan_batch.batch_op(PropKey::Amount).number(f64::NAN);
    let mut bad_day = Raw::new();
    bad_day
        .byte(EventTag::Picked.tag())
        .varint(7)
        .flag(false)
        .varint(2027)
        .byte(2)
        .byte(29);
    let mut coordinate = Raw::new();
    coordinate
        .batch_op(PropKey::Coordinate)
        .number(91.0)
        .number(0.0);
    let mut bad_time = Raw::new();
    bad_time
        .batch_op(PropKey::Moment)
        .flag(true)
        .byte(24)
        .byte(0);
    let mut bad_date = Raw::new();
    bad_date
        .batch_op(PropKey::Period)
        .varint(2027)
        .byte(2)
        .byte(29)
        .varint(2028)
        .byte(2)
        .byte(29);
    let mut overflow = Raw::new();
    overflow
        .varint(1)
        .varint(1)
        .byte(1)
        .varint(1)
        .byte(PropKey::Selected.tag())
        .varint(1 << 32);
    let mut bad_text = Raw::new();
    bad_text.batch_op(PropKey::Title).varint(1).byte(0xff);
    vec![
        ("Version", vec![9]),
        ("Truncated", vec![WIRE_VERSION]),
        ("TrailingBytes", vec![WIRE_VERSION, 0, 0, 0]),
        ("Overlong", vec![WIRE_VERSION, 0, 0x81, 0x00]),
        (
            "Overflow",
            vec![WIRE_VERSION, 0, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01],
        ),
        ("Overflow", overflow.done()),
        ("Text", vec![WIRE_VERSION, 14, 7, 1, 0xff]),
        ("Text", bad_text.done()),
        ("Number", nan_event.done()),
        ("Number", nan_batch.done()),
        ("Moment", vec![WIRE_VERSION, 5, 7, 1, 24, 0]),
        ("Moment", bad_day.done()),
        ("Moment", bad_time.done()),
        ("Moment", bad_date.done()),
        ("Coordinate", coordinate.done()),
        ("Truncated", drawing.done()),
    ]
}

fn tag_refusals() -> Vec<(&'static str, Vec<u8>)> {
    let mut cases = vec![
        ("UnknownTag", vec![WIRE_VERSION, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 0, 1, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 2, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 3, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 6, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 4, 2]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 50, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 30, 7, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 30, 7, 6, 200]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 91, 200]),
        // Whole but for a flag that is neither no nor yes. A share is written twice, whole whichever the flag is taken for.
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 91, 0, 2]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 50, 4, 2]),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 1, 1, 50, 0, 2, 0, 0]),
        (
            "UnknownTag",
            vec![WIRE_VERSION, 1, 1, 1, 1, 50, 0, 2, 0, 0, 0],
        ),
        // Both bytes of a drawing, and not its revision.
        ("Truncated", vec![WIRE_VERSION, 1, 1, 1, 1, 75, 2, 0, 1]),
    ];
    let mut zero_limit = Raw::new();
    zero_limit
        .batch_op(PropKey::Request)
        .byte(RequestTag::PickMedia.tag())
        .varint(0);
    cases.push(("Value", zero_limit.done()));
    cases
}

fn value_refusals() -> Vec<(&'static str, Vec<u8>)> {
    let range = |min: f64, max: f64, step: Option<f64>| {
        let mut raw = Raw::new();
        raw.batch_op(PropKey::Range)
            .number(min)
            .number(max)
            .flag(step.is_some());
        if let Some(step) = step {
            raw.number(step);
        }
        ("Value", raw.done())
    };
    let mut reversed_prop = Raw::new();
    reversed_prop
        .batch_op(PropKey::Span)
        .number(0.75)
        .number(0.25);
    let mut reversed_event = Raw::new();
    reversed_event
        .byte(EventTag::Spanned.tag())
        .varint(7)
        .number(0.75)
        .number(0.25);
    let (first, last) = (day(2026, 10, 27), day(2028, 4, 15));
    let mut backwards_prop = Raw::new();
    backwards_prop
        .batch_op(PropKey::Period)
        .date(last)
        .date(first);
    let mut backwards_event = Raw::new();
    backwards_event
        .byte(EventTag::PeriodPicked.tag())
        .varint(7)
        .date(last)
        .date(first);
    let mut add_event = Raw::new();
    let same = at(2026, 11, 23, 17, 42);
    add_event
        .batch_op(PropKey::Request)
        .byte(RequestTag::AddEvent.tag())
        .text("event")
        .datetime(same)
        .datetime(same)
        .flag(false);
    let mut bad_place = Raw::new();
    bad_place
        .byte(EventTag::Answered.tag())
        .varint(7)
        .byte(AnswerTag::Place.tag())
        .text("nowhere")
        .number(91.0)
        .number(0.0);
    let mut depth = Raw::new();
    depth
        .byte(EventTag::Reported.tag())
        .varint(7)
        .byte(0)
        .varint(1);
    for _ in 0..17 {
        depth.byte(4).varint(1);
    }
    depth.byte(0).flag(true);
    let mut batch_depth = Raw::new();
    batch_depth.batch_op(PropKey::Data);
    for _ in 0..17 {
        batch_depth.byte(4).varint(1);
    }
    batch_depth.byte(0).flag(true);
    vec![
        range(2.5, 2.5, None),
        range(3.5, 1.5, None),
        range(1.5, 2.5, Some(0.0)),
        ("Value", reversed_prop.done()),
        ("Value", reversed_event.done()),
        ("Value", backwards_prop.done()),
        ("Value", backwards_event.done()),
        ("Value", add_event.done()),
        ("Value", bad_place.done()),
        ("Depth", depth.done()),
        ("Depth", batch_depth.done()),
    ]
}

/// What a reader easily lets through: a flag that is neither, a day that no calendar has, a key that nothing clears.
fn edge_refusals() -> Vec<(&'static str, Vec<u8>)> {
    let set = |key: PropKey, value: &[u8]| {
        let mut raw = Raw::new();
        raw.batch_op(key).0.extend(value);
        raw.done()
    };
    let mut cases = vec![
        ("Overlong", vec![WIRE_VERSION, 0x80, 0x00, 0x00]),
        (
            "Overflow",
            set(PropKey::Badge, &[0x80, 0x80, 0x80, 0x80, 0x10]),
        ),
        ("UnknownTag", vec![WIRE_VERSION, 1, 1, 2, 1, 200]),
    ];
    for key in [
        PropKey::Opens,
        PropKey::On,
        PropKey::Refreshing,
        PropKey::Persistent,
        PropKey::Playing,
        PropKey::Source,
        PropKey::Moment,
    ] {
        cases.push(("UnknownTag", set(key, &[2])));
    }
    // The ends of a range are as wrong as the flag: the flag is read first.
    let mut range = [0; 17];
    range[16] = 2;
    cases.push(("UnknownTag", set(PropKey::Range, &range)));
    for (year, month, day) in [
        (2100, 2, 29),
        (2026, 0, 1),
        (2026, 13, 1),
        (2026, 4, 0),
        (2026, 4, 31),
    ] {
        let mut raw = Raw::new();
        raw.batch_op(PropKey::Moment)
            .flag(false)
            .varint(year)
            .byte(month)
            .byte(day);
        cases.push(("Moment", raw.done()));
    }
    cases.push(("Moment", set(PropKey::Moment, &[1, 23, 60])));
    // Seventeen lists, the innermost with nothing in it: too deep even so.
    let mut lists = [4, 1].repeat(16);
    lists.extend([4, 0]);
    cases.push(("Depth", set(PropKey::Data, &lists)));
    for key in PropKey::ALL.iter().filter(|key| !key.clearable()) {
        cases.push(("UnknownTag", vec![WIRE_VERSION, 1, 1, 2, 1, key.tag()]));
    }
    cases
}

fn refusal_cases() -> Vec<(&'static str, Vec<u8>)> {
    let mut cases = header_refusals();
    cases.extend(tag_refusals());
    cases.extend(value_refusals());
    cases.extend(edge_refusals());
    cases
}

fn hex_of(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").expect("writing to a String");
    }
    out
}

fn from_hex(hex: &str) -> Vec<u8> {
    assert_eq!(hex.len() % 2, 0, "hex has whole bytes");
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("two hex digits"))
        .collect()
}

fn push_read(out: &mut String, batch: &Batch) {
    let bytes = batch.encode();
    writeln!(out, "read {} {}", hex_of(&bytes), show_batch(batch)).expect("writing to a String");
}

fn push_write(out: &mut String, event: &Event) {
    let bytes = event.encode();
    writeln!(out, "write {} {}", hex_of(&bytes), show_event(event)).expect("writing to a String");
}

/// Writes the bytes a batch cannot be. An event is read by Rust alone, so what only an event cannot be is checked here
/// and stays out of the file.
fn push_refuse(out: &mut String, expected: &str, bytes: &[u8]) {
    let hex = hex_of(bytes);
    if Batch::decode(bytes).is_err_and(|error| error_name(&error) == expected) {
        writeln!(out, "refuse {hex} {expected}").expect("writing to a String");
        return;
    }
    let event = Event::decode(bytes).map_err(|error| error_name(&error));
    assert_eq!(event, Err(expected), "{hex}");
}

fn one_op(op: Op) -> Batch {
    Batch {
        sequence: SEQ,
        ops: vec![op],
    }
}

fn render() -> String {
    let mut out = String::from(HEAD);
    out.push_str("# kinds\n");
    for &kind in Kind::ALL {
        push_read(
            &mut out,
            &one_op(Op::Create {
                id: NodeId(ID),
                kind,
            }),
        );
    }
    out.push_str("# properties\n");
    for &key in PropKey::ALL {
        for prop in prop_specimens(key) {
            push_read(
                &mut out,
                &one_op(Op::Set {
                    id: NodeId(ID),
                    prop,
                }),
            );
        }
    }
    out.push_str("# clears\n");
    for &key in PropKey::ALL.iter().filter(|key| key.clearable()) {
        push_read(
            &mut out,
            &one_op(Op::Clear {
                id: NodeId(ID),
                key,
            }),
        );
    }
    out.push_str("# places\n");
    push_read(
        &mut out,
        &one_op(Op::Place {
            parent: NodeId(ID),
            child: NodeId(ID + 1),
            after: None,
        }),
    );
    push_read(
        &mut out,
        &one_op(Op::Place {
            parent: NodeId(ID),
            child: NodeId(ID + 1),
            after: Some(NodeId(ID + 2)),
        }),
    );
    push_read(
        &mut out,
        &one_op(Op::Remove {
            id: NodeId(u32::MAX),
        }),
    );
    out.push_str("# events\n");
    for &tag in EventTag::ALL {
        for event in event_specimens(tag) {
            push_write(&mut out, &event);
        }
    }
    out.push_str("# refusals\n");
    for (expected, bytes) in refusal_cases() {
        push_refuse(&mut out, expected, &bytes);
    }
    out
}

#[test]
fn wire_vectors_match_the_file() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors/wire.txt");
    let rendered = render();
    if std::env::var("BLESS").is_ok_and(|value| value == "1") {
        fs::create_dir_all(path.parent().expect("the vectors directory")).expect("create vectors");
        fs::write(&path, &rendered).expect("write wire.txt");
    }
    let file = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "{}: {error}; run BLESS=1 cargo test -p oxispan-protocol",
            path.display()
        )
    });
    assert_eq!(
        file, rendered,
        "run BLESS=1 cargo test -p oxispan-protocol to rewrite the vectors"
    );
    let mut refused = std::collections::BTreeSet::new();
    for (number, line) in file.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(3, ' ');
        let kind = parts.next().expect("a line kind");
        let hex = parts.next().expect("hex bytes");
        let meaning = parts.next().expect("a meaning");
        let bytes = from_hex(hex);
        let at = number + 1;
        match kind {
            "read" => {
                let batch =
                    Batch::decode(&bytes).unwrap_or_else(|error| panic!("line {at}: {error}"));
                assert_eq!(
                    batch.encode(),
                    bytes,
                    "line {at} re-encodes to the same bytes"
                );
                assert_eq!(show_batch(&batch), meaning, "line {at}");
            }
            "write" => {
                let event =
                    Event::decode(&bytes).unwrap_or_else(|error| panic!("line {at}: {error}"));
                assert_eq!(
                    event.encode(),
                    bytes,
                    "line {at} re-encodes to the same bytes"
                );
                assert_eq!(show_event(&event), meaning, "line {at}");
            }
            "refuse" => {
                let error = Batch::decode(&bytes).expect_err("a batch that is refused");
                assert_eq!(error_name(&error), meaning, "line {at}");
                refused.insert(meaning.to_owned());
            }
            other => panic!("line {at}: unknown line kind {other}"),
        }
    }
    for name in ERRORS {
        assert!(refused.contains(*name), "no refusal names {name}");
    }
}

fn vector_lines(kind: &str) -> Vec<Vec<u8>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors/wire.txt");
    fs::read_to_string(path)
        .expect("the vectors")
        .lines()
        .filter(|line| line.starts_with(&format!("{kind} ")))
        .map(|line| from_hex(line.split_whitespace().nth(1).expect("hex bytes")))
        .collect()
}

#[test]
fn moving_ids_there_and_back_gives_the_same_batch() {
    let batches: Vec<Batch> = vector_lines("read")
        .iter()
        .map(|bytes| Batch::decode(bytes).expect("a read vector is a batch"))
        .collect();
    assert_ne!(batches.len(), 0);
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    for batch in &batches {
        let down = batch.shifted(-1).expect("every read vector moves down one");
        assert_eq!(down.shifted(1), Ok(batch.clone()));
        let fixed = [0_i64, 1, -1, 7, -7, 1_000_000, -1_000_000];
        for by in fixed.into_iter().chain((0..32).map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            i64::from((state >> 32) as i32)
        })) {
            if let Ok(moved) = batch.shifted(by) {
                if by != 0 {
                    assert_ne!(moved, *batch, "moving by {by} changed some id");
                }
                assert_eq!(
                    moved.shifted(-by),
                    Ok(batch.clone()),
                    "moving by {by} and back"
                );
            }
        }
    }
    let mixed = Batch {
        sequence: 4,
        ops: vec![
            Op::Create {
                id: NodeId(6),
                kind: Kind::Page,
            },
            Op::Place {
                parent: NodeId::ROOT,
                child: NodeId(2),
                after: Some(NodeId(3)),
            },
            Op::Place {
                parent: NodeId(5),
                child: NodeId(7),
                after: None,
            },
            Op::Remove { id: NodeId(4) },
        ],
    };
    assert_eq!(
        mixed.shifted(10),
        Ok(Batch {
            sequence: 4,
            ops: vec![
                Op::Create {
                    id: NodeId(16),
                    kind: Kind::Page,
                },
                Op::Place {
                    parent: NodeId::ROOT,
                    child: NodeId(12),
                    after: Some(NodeId(13)),
                },
                Op::Place {
                    parent: NodeId(15),
                    child: NodeId(17),
                    after: None,
                },
                Op::Remove { id: NodeId(14) },
            ],
        })
    );
    let largest = Batch {
        sequence: 1,
        ops: vec![Op::Remove {
            id: NodeId(u32::MAX),
        }],
    };
    assert_eq!(largest.shifted(1), Err(oxispan_protocol::IdOverflow));
    let root = Batch {
        sequence: 1,
        ops: vec![Op::Remove { id: NodeId::ROOT }],
    };
    assert_eq!(root.shifted(i64::MAX), Ok(root));
}

#[test]
fn an_event_reaches_only_the_core_that_made_its_node() {
    let writes = vector_lines("write");
    assert_ne!(writes.len(), 0, "the event vectors are there");
    for bytes in writes {
        let event = Event::decode(&bytes).expect("a write vector is an event");
        let id = event.id().0;
        assert_eq!(event.brought_back(0), Some(event.clone()));
        assert_eq!(event.brought_back(id), None, "the root is no event");
        assert_eq!(
            event.brought_back(id + 1),
            None,
            "an earlier core's node reaches nobody"
        );
        let brought = event
            .brought_back(id - 1)
            .expect("the current core hears it");
        assert_eq!(brought.id(), NodeId(1));
        assert_eq!(bytes[2], 7, "every write vector names node 7");
        let mut expected = bytes;
        expected[2] = 1;
        assert_eq!(brought.encode(), expected);
    }
}
