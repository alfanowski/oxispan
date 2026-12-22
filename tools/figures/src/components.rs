//! The vocabulary as a table of elements, numbered as on the wire.

use ferrux_protocol::Kind;

use crate::svg::Svg;
use crate::theme::Theme;

const TILE: [f64; 2] = [180.0, 92.0];
const GAP: f64 = 15.0;
const TOP: f64 = 46.0;

/// The families, each with its first member; a family ends where the next
/// begins.
const FAMILIES: [(&str, Kind); 5] = [
    ("Structure", Kind::App),
    ("Content", Kind::Section),
    ("Input", Kind::Field),
    ("Actions", Kind::Action),
    ("States", Kind::Loading),
];

/// The two letters of an element.
const fn element(kind: Kind) -> &'static str {
    match kind {
        Kind::App => "Ap",
        Kind::Tabs => "Tb",
        Kind::Stack => "St",
        Kind::Page => "Pg",
        Kind::Sheet => "Sh",
        Kind::Section => "Se",
        Kind::List => "Li",
        Kind::Row => "Ro",
        Kind::Text => "Tx",
        Kind::Image => "Im",
        Kind::Field => "Fi",
        Kind::Toggle => "Tg",
        Kind::Choice => "Ch",
        Kind::DatePicker => "Dp",
        Kind::Slider => "Sl",
        Kind::Action => "Ac",
        Kind::Menu => "Me",
        Kind::Confirm => "Co",
        Kind::Loading => "Lo",
        Kind::Empty => "Em",
        Kind::Failed => "Fa",
        Kind::Elsewhere | Kind::Custom => "",
    }
}

pub(crate) fn draw(theme: &Theme) -> String {
    let mut svg = Svg::new(
        960.0,
        580.0,
        "The 21 components in five families, all working in the core",
    );
    let colours = [
        theme.straw,
        theme.copper,
        theme.plum,
        theme.blue,
        theme.muted,
    ];
    for (column, ((family, _), colour)) in (0_u8..).zip(FAMILIES.iter().zip(colours)) {
        let x = f64::from(column) * (TILE[0] + GAP);
        svg.text([x, 22.0], 18, theme.ink, "font-weight=\"650\"", family);
        // `Elsewhere` is an answer and `Custom` a door: neither is an element.
        let members = Kind::ALL.iter().filter(|kind| {
            !matches!(kind, Kind::Elsewhere | Kind::Custom)
                && family_of(**kind) == usize::from(column)
        });
        for (row, kind) in (0_u8..).zip(members) {
            let y = TOP + f64::from(row) * (TILE[1] + GAP);
            tile(&mut svg, theme, [x, y], colour, *kind);
        }
    }
    svg.text(
        [3.0 * (TILE[0] + GAP), 453.0],
        15,
        theme.muted,
        "",
        "The number is the component's tag on the wire.",
    );
    svg.finish()
}

fn family_of(kind: Kind) -> usize {
    FAMILIES
        .iter()
        .rposition(|(_, first)| first.tag() <= kind.tag())
        .unwrap_or(0)
}

fn tile(svg: &mut Svg, theme: &Theme, [x, y]: [f64; 2], colour: &str, kind: Kind) {
    // Straw and the dark theme's lighter steps carry dark text.
    let ink = if theme.dark || colour == theme.straw {
        "#14181f"
    } else {
        "#ffffff"
    };
    svg.rect([x, y, TILE[0], TILE[1]], 6.0, &format!("fill=\"{colour}\""));
    svg.text(
        [x + 16.0, y + 47.0],
        38,
        ink,
        "font-weight=\"700\"",
        element(kind),
    )
    .text([x + 16.0, y + 76.0], 16, ink, "", format_args!("{kind:?}"))
    .text(
        [x + TILE[0] - 14.0, y + 28.0],
        15,
        ink,
        "text-anchor=\"end\"",
        kind.tag(),
    );
}
