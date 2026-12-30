//! The cost of changing one row, as the list grows.

use std::fmt::Write;

use crate::measure::{Cost, costs};
use crate::svg::{Svg, round, thousands};
use crate::theme::Theme;

const LEFT: f64 = 96.0;
const RIGHT: f64 = 716.0;
const TOP: f64 = 92.0;
const BOTTOM: f64 = 372.0;

/// Both axes are logarithmic: rows from 10 to 10,000, bytes from 1 to a
/// million.
fn x(rows: usize) -> f64 {
    round(LEFT + ((rows as f64).log10() - 1.0) / 3.0 * (RIGHT - LEFT))
}

fn y(bytes: usize) -> f64 {
    round(BOTTOM - (bytes as f64).log10() / 6.0 * (BOTTOM - TOP))
}

/// A line: its name, its colour, and what it plots.
type Series<'a> = (&'a str, &'a str, fn(&Cost) -> usize);

pub(crate) fn draw(theme: &Theme) -> String {
    let costs = costs();
    let mut svg = Svg::new(
        960.0,
        440.0,
        "Bytes sent when one row changes: flat for Oxispan, growing with the list if the whole page is sent",
    );
    svg.text(
        [0.0, 26.0],
        22,
        theme.ink,
        "font-weight=\"650\"",
        "One row changes. What is sent?",
    )
    .text(
        [0.0, 52.0],
        16,
        theme.muted,
        "",
        "Bytes, by number of rows in the list. Both scales are logarithmic.",
    );

    for (bytes, label) in [
        (1, "1 B"),
        (100, "100 B"),
        (10_000, "10 kB"),
        (1_000_000, "1 MB"),
    ] {
        let at = y(bytes);
        svg.path(
            &format!("M{LEFT} {at}H{RIGHT}"),
            &format!("stroke=\"{}\"", theme.line),
        )
        .text(
            [LEFT - 14.0, at + 5.0],
            15,
            theme.muted,
            "text-anchor=\"end\"",
            label,
        );
    }
    for cost in &costs {
        svg.text(
            [x(cost.rows), BOTTOM + 28.0],
            15,
            theme.muted,
            "text-anchor=\"middle\"",
            thousands(cost.rows),
        );
    }
    svg.text(
        [f64::midpoint(LEFT, RIGHT), BOTTOM + 56.0],
        15,
        theme.muted,
        "text-anchor=\"middle\"",
        "Rows",
    );

    let series: [Series; 2] = [
        ("The whole page again", theme.copper, |cost| cost.page),
        ("Only the change", theme.blue, |cost| cost.change),
    ];
    for (name, colour, bytes) in series {
        let mut line = String::new();
        for cost in &costs {
            let command = if line.is_empty() { 'M' } else { 'L' };
            write!(line, "{command}{} {}", x(cost.rows), y(bytes(cost)))
                .expect("writing to a string cannot fail");
        }
        svg.path(
            &line,
            &format!(
                "fill=\"none\" stroke=\"{colour}\" stroke-width=\"3\" stroke-linejoin=\"round\""
            ),
        );
        for cost in &costs {
            svg.circle(
                [x(cost.rows), y(bytes(cost))],
                5.5,
                &format!(
                    "fill=\"{colour}\" stroke=\"{}\" stroke-width=\"2\"",
                    theme.page
                ),
            );
        }
        let last = &costs[costs.len() - 1];
        let at = y(bytes(last));
        svg.text(
            [RIGHT + 20.0, at],
            17,
            theme.ink,
            "font-weight=\"650\"",
            format_args!("{} bytes", thousands(bytes(last))),
        )
        .text([RIGHT + 20.0, at + 22.0], 15, theme.muted, "", name);
    }
    svg.finish()
}
