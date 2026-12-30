//! The vocabulary as a periodic table: every word in its family, and apart, at
//! the foot, the ones still to be made.

use crate::svg::{Svg, round};
use crate::theme::Theme;

const COLUMNS: usize = 10;
const TILE: [f64; 2] = [88.8, 74.0];
const GAP: f64 = 8.0;
/// Where the families stand, and the row apart below them.
const FLOOR: f64 = 684.0;
const APART: f64 = 726.0;

/// Where a word has a native component of its own.
#[derive(Clone, Copy, PartialEq)]
enum On {
    Both,
    Ios,
    Android,
}
use On::{Android, Both, Ios};

/// An element: its two letters, its word, and the systems that have it.
type Word = (&'static str, &'static str, On);

/// A family and its columns, filled from the top.
type Family = (&'static str, &'static [&'static [Word]]);

const FAMILIES: [Family; 7] = [
    (
        "Structure",
        &[&[
            ("Ap", "App", Both),
            ("Tb", "Tabs", Both),
            ("St", "Stack", Both),
            ("Sp", "Split", Both),
            ("Pp", "Pages", Both),
            ("Pg", "Page", Both),
            ("Sh", "Sheet", Both),
        ]],
    ),
    (
        "Content",
        &[&[
            ("Se", "Section", Both),
            ("Li", "List", Both),
            ("Gr", "Grid", Both),
            ("Ca", "Carousel", Both),
            ("Ro", "Row", Both),
            ("Tx", "Text", Both),
            ("Im", "Image", Both),
            ("Bd", "Badge", Both),
        ]],
    ),
    (
        "Input",
        &[
            &[
                ("Fi", "Field", Both),
                ("Ed", "Editor", Both),
                ("Sc", "Search", Both),
                ("Tg", "Toggle", Both),
                ("Ch", "Choice", Both),
                ("Ft", "Filters", Both),
                ("Tk", "Tokens", Both),
                ("Pt", "Paste", Ios),
            ],
            &[
                ("Dp", "DatePicker", Both),
                ("Dr", "DateRange", Android),
                ("Cl", "Calendar", Ios),
                ("Sl", "Slider", Both),
                ("Rs", "RangeSlider", Android),
                ("Sr", "Stepper", Ios),
                ("Cp", "ColorPicker", Ios),
                ("Fp", "FontPicker", Ios),
            ],
        ],
    ),
    (
        "Actions",
        &[&[
            ("Ac", "Action", Both),
            ("Ta", "Toggle action", Both),
            ("Sw", "Swipe action", Both),
            ("Me", "Menu", Both),
            ("Co", "Confirm", Both),
            ("Ti", "Tip", Both),
        ]],
    ),
    (
        "States",
        &[&[
            ("Lo", "Loading", Both),
            ("Pr", "Progress", Both),
            ("Re", "Refresh", Both),
            ("No", "Notice", Both),
            ("Em", "Empty", Both),
            ("Fa", "Failed", Both),
        ]],
    ),
    (
        "Views",
        &[&[
            ("We", "Web", Both),
            ("Vi", "Video", Both),
            ("Ma", "Map", Both),
            ("Lp", "LinkPreview", Ios),
            ("Dw", "Drawing", Ios),
        ]],
    ),
    (
        "The system",
        &[
            &[
                ("Si", "sign_in", Both),
                ("Ev", "add_event", Both),
                ("Ps", "add_pass", Both),
                ("Pc", "pick_contact", Both),
                ("Ct", "show_contact", Both),
                ("Lc", "location", Ios),
            ],
            &[
                ("Sa", "share", Both),
                ("Br", "browse", Both),
                ("Mp", "pick_media", Both),
                ("Tp", "take_photo", Both),
                ("Pf", "pick_file", Both),
                ("Sn", "scan", Both),
            ],
            &[
                ("Cm", "mail", Both),
                ("Ms", "message", Both),
                ("Pv", "preview", Both),
                ("Df", "define", Ios),
                ("Ve", "edit_video", Ios),
                ("Pl", "show_place", Ios),
                ("La", "look_around", Ios),
            ],
        ],
    ),
];

/// The words of the catalogue that nobody has written.
const MISSING: [(&str, &str); 6] = [
    ("Py", "Pay"),
    ("Cb", "Collaboration"),
    ("Al", "Shared album"),
    ("Mu", "Music"),
    ("Gm", "Games"),
    ("Id", "Identity"),
];

fn words() -> impl Iterator<Item = &'static Word> {
    FAMILIES
        .iter()
        .flat_map(|(_, columns)| *columns)
        .copied()
        .flatten()
}

pub(crate) fn draw(theme: &Theme) -> String {
    let count = words().count();
    let mut svg = Svg::new(
        960.0,
        806.0,
        &format!(
            "The {count} words of the vocabulary in {} families, like a periodic table. \
             {} more are still to be written, and one is for components of your own.",
            FAMILIES.len(),
            MISSING.len()
        ),
    );
    let mut number = 0;
    let mut column = 0;
    for (family, columns) in FAMILIES {
        let tallest = columns.iter().map(|words| words.len()).max().unwrap_or(0);
        svg.text(
            [left(column), top(tallest, 0) - 14.0],
            16,
            theme.ink,
            "font-weight=\"650\"",
            family,
        );
        for words in columns {
            let colour = heat(theme, column);
            for (row, word) in words.iter().enumerate() {
                number += 1;
                element(
                    &mut svg,
                    [left(column), top(words.len(), row)],
                    colour,
                    number,
                    *word,
                );
            }
            column += 1;
        }
    }
    apart(&mut svg, theme);
    svg.finish()
}

/// The words to be written, in outline, and the one that is for the app to write.
fn apart(svg: &mut Svg, theme: &Theme) {
    let outline = format!("fill=\"none\" stroke=\"{}\"", theme.line);
    svg.text(
        [0.0, APART + 32.0],
        16,
        theme.ink,
        "font-weight=\"650\"",
        "Not yet",
    )
    .text([0.0, APART + 52.0], 12, theme.muted, "", "Six of the 73");
    for (index, (letters, name)) in MISSING.iter().enumerate() {
        let x = left(index + 2);
        svg.rect(
            [x + 0.5, APART + 0.5, TILE[0] - 1.0, TILE[1] - 1.0],
            6.0,
            &format!("{outline} stroke-dasharray=\"4 4\""),
        );
        label(svg, [x, APART], theme.muted, letters, name);
    }
    let x = left(COLUMNS - 1);
    svg.rect(
        [x, APART, TILE[0], TILE[1]],
        6.0,
        &format!("fill=\"{}\"", theme.ink),
    );
    label(svg, [x, APART], theme.page, "Yo", "Your own");
}

fn element(svg: &mut Svg, [x, y]: [f64; 2], colour: Rgb, number: usize, (letters, name, on): Word) {
    let ink = colour.ink();
    svg.rect([x, y, TILE[0], TILE[1]], 6.0, &format!("fill=\"{colour}\""));
    label(svg, [x, y], ink, letters, name);
    let above = y + 17.0;
    svg.text(
        [round(x + TILE[0] - 9.0), above],
        11,
        ink,
        "text-anchor=\"end\"",
        number,
    );
    let system = match on {
        Both => return,
        Ios => "iOS only",
        Android => "Android only",
    };
    svg.text([round(x + 9.0), above], 9, ink, "", system);
}

fn label(svg: &mut Svg, [x, y]: [f64; 2], ink: &str, letters: &str, name: &str) {
    let x = round(x + 9.0);
    svg.text([x, y + 44.0], 28, ink, "font-weight=\"700\"", letters)
        .text([x, y + 63.0], 12, ink, "", name);
}

fn left(column: usize) -> f64 {
    round(column as f64 * (TILE[0] + GAP))
}

/// Every column stands on the same floor, so the tall ones make the outline.
fn top(words: usize, row: usize) -> f64 {
    FLOOR - (words - row) as f64 * (TILE[1] + GAP) + GAP
}

/// A colour to mix and to write on.
#[derive(Clone, Copy)]
struct Rgb([f64; 3]);

impl Rgb {
    fn parse(hex: &str) -> Self {
        let value =
            u32::from_str_radix(&hex[1..], 16).expect("the theme's colours are hexadecimal");
        Self([16, 8, 0].map(|shift| f64::from((value >> shift) & 0xff)))
    }

    fn mix(self, other: Self, amount: f64) -> Self {
        Self(std::array::from_fn(|index| {
            self.0[index] + (other.0[index] - self.0[index]) * amount
        }))
    }

    /// The relative luminance of WCAG.
    fn luminance(self) -> f64 {
        let [red, green, blue] = self.0.map(|channel| {
            let channel = channel / 255.0;
            if channel <= 0.040_45 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    fn contrast(self, other: Self) -> f64 {
        let (one, two) = (self.luminance(), other.luminance());
        (one.max(two) + 0.05) / (one.min(two) + 0.05)
    }

    /// Whichever of the two inks is easier to read on it.
    fn ink(self) -> &'static str {
        const DARK: &str = "#14181f";
        const LIGHT: &str = "#ffffff";
        if self.contrast(Self::parse(DARK)) > self.contrast(Self::parse(LIGHT)) {
            DARK
        } else {
            LIGHT
        }
    }
}

impl std::fmt::Display for Rgb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a channel is between 0 and 255"
        )]
        let [red, green, blue] = self.0.map(|channel| channel.round() as u8);
        write!(f, "#{red:02x}{green:02x}{blue:02x}")
    }
}

/// The colour of a column: steel as it is heated, from straw to blue.
fn heat(theme: &Theme, column: usize) -> Rgb {
    let stops = [theme.straw, theme.copper, theme.plum, theme.blue].map(Rgb::parse);
    let place = column as f64 / (COLUMNS - 1) as f64 * (stops.len() - 1) as f64;
    let after = stops
        .len()
        .min(column * (stops.len() - 1) / (COLUMNS - 1) + 2)
        - 1;
    stops[after - 1].mix(stops[after], place - (after - 1) as f64)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use oxispan_protocol::Kind;

    use super::*;

    #[test]
    fn every_component_of_the_protocol_is_an_element() {
        // What stands in for another word, a part of one, and what carries the
        // requests and the app's own drawings.
        let unseen = [Kind::Elsewhere, Kind::Pin, Kind::Ask, Kind::Custom];
        let names: HashSet<_> = words().map(|(_, name, _)| (*name).to_owned()).collect();
        for kind in Kind::ALL.iter().filter(|kind| !unseen.contains(kind)) {
            assert!(names.contains(&format!("{kind:?}")), "{kind:?} is missing");
        }
    }

    #[test]
    fn no_two_elements_share_their_letters() {
        let missing = MISSING.iter().map(|(letters, _)| *letters);
        let all: Vec<_> = words()
            .map(|(letters, ..)| *letters)
            .chain(missing)
            .collect();
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len());
        assert_eq!(all.len(), 73);
    }

    #[test]
    fn every_name_can_be_read_on_its_colour() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            for column in 0..COLUMNS {
                let colour = heat(&theme, column);
                let contrast = colour.contrast(Rgb::parse(colour.ink()));
                assert!(
                    contrast >= 4.5,
                    "column {column}, {}: {contrast}",
                    theme.name
                );
            }
        }
    }
}
