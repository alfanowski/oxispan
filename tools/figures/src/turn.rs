//! One tap, from the finger to the next frame.

use crate::measure::tap;
use crate::svg::Svg;
use crate::theme::Theme;

const MAIN: f64 = 120.0;
const CORE: f64 = 292.0;

pub(crate) fn draw(theme: &Theme) -> String {
    let tap = tap();
    let mut svg = Svg::new(
        960.0,
        420.0,
        "A tap goes from the main thread to the core as an event, and comes back as a batch of changes, while the main thread keeps drawing frames",
    );

    threads(&mut svg, theme);

    let line = |colour: &str| {
        format!("fill=\"none\" stroke=\"{colour}\" stroke-width=\"4\" stroke-linecap=\"round\"")
    };
    svg.path(
        &format!(
            "M184 {MAIN}C184 {} 232 {} 232 {CORE}",
            MAIN + 100.0,
            CORE - 100.0
        ),
        &line(theme.copper),
    )
    .path(&format!("M232 {CORE}H702"), &line(theme.plum))
    .path(
        &format!(
            "M702 {CORE}C702 {} 776 {} 776 {MAIN}",
            CORE - 100.0,
            MAIN + 100.0
        ),
        &line(theme.blue),
    );

    for (at, colour, title, detail) in [
        (232.0, theme.copper, "Handler", "adds a note"),
        (389.0, theme.plum, "Signal", "knows who read it"),
        (546.0, theme.plum, "Effect", "compares the rows"),
        (702.0, theme.blue, "Batch", "only what changed"),
    ] {
        dot(&mut svg, theme, [at, CORE], colour);
        svg.text(
            [at, CORE + 36.0],
            17,
            theme.ink,
            "text-anchor=\"middle\" font-weight=\"650\"",
            title,
        )
        .text(
            [at, CORE + 60.0],
            15,
            theme.muted,
            "text-anchor=\"middle\"",
            detail,
        );
    }
    dot(&mut svg, theme, [184.0, MAIN], theme.copper);
    dot(&mut svg, theme, [776.0, MAIN], theme.blue);
    svg.text(
        [184.0, MAIN - 22.0],
        17,
        theme.ink,
        "text-anchor=\"middle\" font-weight=\"650\"",
        "Tap on Add",
    )
    .text(
        [776.0, MAIN - 22.0],
        17,
        theme.ink,
        "text-anchor=\"middle\" font-weight=\"650\"",
        "New row on screen",
    )
    .text(
        [228.0, 220.0],
        16,
        theme.ink,
        "",
        format_args!("Event, {} bytes", tap.event_bytes),
    )
    .text(
        [704.0, 220.0],
        16,
        theme.ink,
        "text-anchor=\"end\"",
        format_args!("{} changes, {} bytes", tap.ops, tap.batch_bytes),
    );
    svg.finish()
}

/// The two threads. Frames go on, whatever the core is doing.
fn threads(svg: &mut Svg, theme: &Theme) {
    svg.rect(
        [0.0, 0.0, 960.0, 190.0],
        14.0,
        &format!("fill=\"{}\"", theme.surface),
    )
    .text(
        [24.0, 36.0],
        18,
        theme.ink,
        "font-weight=\"650\"",
        "Main thread",
    )
    .text([24.0, 60.0], 15, theme.muted, "", "UIKit or Compose")
    .rect(
        [1.0, 239.0, 958.0, 180.0],
        14.0,
        &format!("fill=\"none\" stroke=\"{}\" stroke-width=\"2\"", theme.line),
    )
    .text(
        [24.0, 396.0],
        18,
        theme.ink,
        "font-weight=\"650\"",
        "Core thread",
    )
    .text([134.0, 396.0], 15, theme.muted, "", "Rust");

    svg.path(
        &format!("M24 {MAIN}H936"),
        &format!("stroke=\"{}\" stroke-width=\"2\"", theme.line),
    );
    for frame in 0..25_u8 {
        let x = 36.0 + f64::from(frame) * 37.0;
        svg.path(
            &format!("M{x} {}v12", MAIN - 6.0),
            &format!(
                "stroke=\"{}\" stroke-width=\"2\" stroke-linecap=\"round\"",
                theme.muted
            ),
        );
    }
    svg.text(
        [936.0, 60.0],
        15,
        theme.muted,
        "text-anchor=\"end\"",
        "Every tick is a frame. None of them waits.",
    );
}

fn dot(svg: &mut Svg, theme: &Theme, at: [f64; 2], colour: &str) {
    svg.circle(
        at,
        9.0,
        &format!(
            "fill=\"{colour}\" stroke=\"{}\" stroke-width=\"3\"",
            theme.page
        ),
    );
}
