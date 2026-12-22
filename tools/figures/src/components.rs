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

/// The two letters of an element, and whether the core has it.
const fn element(kind: Kind) -> (&'static str, bool) {
    match kind {
        Kind::App => ("Ap", true),
        Kind::Tabs => ("Tb", false),
        Kind::Stack => ("St", true),
        Kind::Page => ("Pg", true),
        Kind::Sheet => ("Sh", false),
        Kind::Section => ("Se", true),
        Kind::List => ("Li", true),
        Kind::Row => ("Ro", true),
        Kind::Text => ("Tx", false),
        Kind::Image => ("Im", false),
        Kind::Field => ("Fi", true),
        Kind::Toggle => ("Tg", true),
        Kind::Choice => ("Ch", false),
        Kind::DatePicker => ("Dp", false),
        Kind::Slider => ("Sl", false),
        Kind::Action => ("Ac", true),
        Kind::Menu => ("Me", false),
        Kind::Confirm => ("Co", false),
        Kind::Loading => ("Lo", true),
        Kind::Empty => ("Em", true),
        Kind::Failed => ("Fa", true),
    }
}

pub(crate) fn draw(theme: &Theme) -> String {
    let mut svg = Svg::new(
        960.0,
        580.0,
        "The 21 components in five families; the 12 that work in the core are filled",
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
        let members = Kind::ALL
            .iter()
            .filter(|kind| family_of(**kind) == usize::from(column));
        for (row, kind) in (0_u8..).zip(members) {
            let y = TOP + f64::from(row) * (TILE[1] + GAP);
            tile(&mut svg, theme, [x, y], colour, *kind);
        }
    }
    let x = 3.0 * (TILE[0] + GAP);
    svg.rect(
        [x, 438.0, 18.0, 18.0],
        4.0,
        &format!("fill=\"{}\"", theme.blue),
    )
    .text([x + 30.0, 453.0], 16, theme.ink, "", "Works in the core")
    .rect(
        [x + 1.0, 471.0, 16.0, 16.0],
        4.0,
        &format!(
            "fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-dasharray=\"4 3\"",
            theme.muted
        ),
    )
    .text([x + 30.0, 485.0], 16, theme.ink, "", "Designed")
    .text(
        [x, 518.0],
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
    let (symbol, works) = element(kind);
    let (ink, soft) = if works {
        // Straw and the dark theme's lighter steps carry dark text.
        let ink = if theme.dark || colour == theme.straw {
            "#14181f"
        } else {
            "#ffffff"
        };
        svg.rect([x, y, TILE[0], TILE[1]], 6.0, &format!("fill=\"{colour}\""));
        (ink, ink)
    } else {
        svg.rect(
            [x + 1.0, y + 1.0, TILE[0] - 2.0, TILE[1] - 2.0],
            6.0,
            &format!(
                "fill=\"none\" stroke=\"{colour}\" stroke-width=\"2\" stroke-dasharray=\"5 4\""
            ),
        );
        (theme.ink, theme.muted)
    };
    svg.text([x + 16.0, y + 47.0], 38, ink, "font-weight=\"700\"", symbol)
        .text([x + 16.0, y + 76.0], 16, ink, "", format_args!("{kind:?}"))
        .text(
            [x + TILE[0] - 14.0, y + 28.0],
            15,
            soft,
            "text-anchor=\"end\"",
            kind.tag(),
        );
}
