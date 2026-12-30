//! The hero and the mark: iron, and what falls into line around it.
//!
//! The word is a bar magnet with a pole at each end. The filings sit on a
//! jittered grid and point along its actual field; the stronger the field, the
//! hotter their colour. On opening they are scattered, then fall into line.

use std::fmt::Write;

use crate::svg::{Svg, round};
use crate::theme::Theme;
use crate::wordmark;

const WIDTH: f64 = 960.0;
const HEIGHT: f64 = 400.0;
/// Between filings, before the jitter.
const PITCH: f64 = 13.0;
/// Between the word and the nearest filing.
const CLEARING: f64 = 24.0;
/// Where a filing can point before it falls into line, in degrees off.
const ANGLES: [i32; 8] = [-85, -60, -40, -20, 25, 45, 65, 88];

/// Where a filing's field is coming from: a pole that pushes, and one that
/// pulls.
struct Magnet {
    north: [f64; 2],
    south: [f64; 2],
}

impl Magnet {
    /// The field at a point.
    fn at(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let pull = |[px, py]: [f64; 2]| {
            let (dx, dy) = (x - px, y - py);
            let squared = dx * dx + dy * dy;
            [dx / squared, dy / squared]
        };
        let (north, south) = (pull(self.north), pull(self.south));
        [north[0] - south[0], north[1] - south[1]]
    }
}

/// A small deterministic generator: every run draws the same filings.
struct Dice(u32);

impl Dice {
    /// The next value in 0..1.
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0 >> 8) / f64::from(1 << 24)
    }

    /// One of the starting angles.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is in 0..ANGLES"
    )]
    fn angle(&mut self) -> usize {
        (self.roll() * ANGLES.len() as f64) as usize
    }
}

/// The word in a field of filings.
pub(crate) fn hero(theme: &Theme) -> String {
    let word = [
        (WIDTH - wordmark::WIDTH) / 2.0,
        (HEIGHT - wordmark::HEIGHT) / 2.0 - 2.0,
    ];
    let middle = word[1] + wordmark::HEIGHT * 0.58;
    let magnet = Magnet {
        north: [word[0] - 6.0, middle],
        south: [word[0] + wordmark::WIDTH + 6.0, middle],
    };

    let mut svg = Svg::new(WIDTH, HEIGHT, "Oxispan");
    svg.raw(style(theme));
    svg.raw("<g fill=\"none\" stroke-linecap=\"round\" stroke-width=\"2.2\">");
    let mut dice = Dice(0x9E37_79B9);
    let mut filings = String::new();
    let mut y = PITCH / 2.0;
    let mut shifted = false;
    while y < HEIGHT {
        let mut x = if shifted { PITCH } else { PITCH / 2.0 };
        while x < WIDTH {
            let at = [
                x + (dice.roll() - 0.5) * PITCH * 0.75,
                y + (dice.roll() - 0.5) * PITCH * 0.75,
            ];
            let (angle, thinning) = (dice.angle(), dice.roll());
            if let Some(filing) = filing(&magnet, word, at, angle, thinning) {
                filings.push_str(&filing);
            }
            x += PITCH;
        }
        y += PITCH * 0.87;
        shifted = !shifted;
    }
    svg.raw(filings);
    svg.raw("</g>");
    svg.raw(format_args!(
        "<path transform=\"translate({} {})\" fill=\"{}\" d=\"{}\"/>",
        round(word[0]),
        round(word[1]),
        theme.ink,
        wordmark::PATH
    ));
    svg.finish()
}

fn filing(
    magnet: &Magnet,
    word: [f64; 2],
    [x, y]: [f64; 2],
    angle: usize,
    thinning: f64,
) -> Option<String> {
    // How far outside the word's box the point is, on each axis.
    let outside = |value: f64, start: f64, length: f64| (start - value).max(value - start - length);
    let (dx, dy) = (
        outside(x, word[0], wordmark::WIDTH).max(0.0),
        outside(y, word[1], wordmark::HEIGHT).max(0.0),
    );
    if dx * dx + dy * dy < CLEARING * CLEARING {
        return None;
    }
    let [fx, fy] = magnet.at([x, y]);
    let strength = (fx * fx + fy * fy).sqrt();
    // Thins out toward the edges of the drawing, and where the field is weak.
    let edge = (x.min(WIDTH - x) / 150.0)
        .min(y.min(HEIGHT - y) / 70.0)
        .min(1.0);
    if thinning > edge * (0.45 + strength * 110.0) {
        return None;
    }
    let heat = [0.0042, 0.0066, 0.0100, 0.0165]
        .iter()
        .filter(|threshold| strength > **threshold)
        .count();
    let half = 3.4 + (strength * 260.0).min(3.4);
    let (ux, uy) = (fx / strength * half, fy / strength * half);
    let distance = near(magnet.north, [x, y]).min(near(magnet.south, [x, y]));
    let wave = [60.0, 110.0, 170.0, 240.0]
        .iter()
        .filter(|limit| distance > **limit)
        .count();
    let mut out = String::new();
    writeln!(
        out,
        "<path class=\"h{heat} a{angle} w{wave}\" d=\"M{} {}l{} {}\"/>",
        round(x - ux),
        round(y - uy),
        round(ux * 2.0),
        round(uy * 2.0),
    )
    .expect("writing to a string cannot fail");
    Some(out)
}

fn near([px, py]: [f64; 2], [x, y]: [f64; 2]) -> f64 {
    ((x - px).powi(2) + (y - py).powi(2)).sqrt()
}

/// Aligned is the resting state: with no animation, or with reduced motion,
/// the drawing is simply finished.
fn style(theme: &Theme) -> String {
    let mut css = String::from("<style>path{transform-box:fill-box;transform-origin:center}");
    let heats = [
        theme.pick("#a9b3bf", "#46505d"),
        theme.blue,
        theme.plum,
        theme.copper,
        theme.straw,
    ];
    for (heat, colour) in heats.iter().enumerate() {
        write!(css, ".h{heat}{{stroke:{colour}}}").expect("writing to a string cannot fail");
    }
    css.push_str("@media (prefers-reduced-motion:no-preference){");
    css.push_str("@keyframes align{from{transform:rotate(var(--a))}}");
    css.push_str("[class]{animation:align 1.5s cubic-bezier(.3,1.35,.5,1) both}");
    for (index, angle) in ANGLES.iter().enumerate() {
        write!(css, ".a{index}{{--a:{angle}deg}}").expect("writing to a string cannot fail");
    }
    for wave in 0..5 {
        write!(css, ".w{wave}{{animation-delay:{}ms}}", 250 + wave * 130)
            .expect("writing to a string cannot fail");
    }
    css.push_str("}</style>");
    css
}

/// The mark: a bar of iron and the lines of its field, one side for each
/// platform.
pub(crate) fn mark(theme: &Theme) -> String {
    let mut svg = Svg::new(128.0, 128.0, "Oxispan");
    svg.raw("<g fill=\"none\" stroke-width=\"9\" stroke-linecap=\"round\">");
    for (reach, rise, colour) in [(54.0, 45.0, theme.blue), (34.0, 27.0, theme.copper)] {
        for side in [-1.0, 1.0] {
            let near = 64.0 + side * 13.5;
            let far = 64.0 + side * (13.5 + reach);
            let control = rise * 1.12;
            svg.path(
                &format!(
                    "M{near} {}C{far} {} {far} {} {near} {}",
                    64.0 - rise,
                    round(64.0 - control),
                    round(64.0 + control),
                    64.0 + rise
                ),
                &format!("stroke=\"{colour}\""),
            );
        }
    }
    svg.raw("</g>");
    svg.rect(
        [57.0, 8.0, 14.0, 112.0],
        3.0,
        &format!("fill=\"{}\"", theme.ink),
    );
    svg.finish()
}
