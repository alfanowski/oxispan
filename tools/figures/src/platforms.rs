//! One description, and what each system is meant to make of it.

use crate::svg::Svg;
use crate::theme::Theme;

const NOTES: [(&str, &str); 3] = [
    ("Shopping list", "32 words"),
    ("Packing", "50 words"),
    ("Books to read", "18 words"),
];
const PHONE: [f64; 2] = [292.0, 470.0];
const RIGHT: f64 = 960.0 - PHONE[0];

pub(crate) fn draw(theme: &Theme) -> String {
    let mut svg = Svg::new(
        960.0,
        480.0,
        "The same page of notes, drawn as iOS would and as Android would, with lines from each meaning to the component it becomes",
    );
    svg.raw(
        "<defs><clipPath id=\"screen\"><path d=\"M10 480V48a38 38 0 0 1 38-38H244a38 38 0 0 1 38 38V480Z\"/></clipPath>\
         <linearGradient id=\"fade\" x2=\"0\" y2=\"1\"><stop offset=\".82\" stop-color=\"#fff\"/><stop offset=\"1\" stop-color=\"#fff\" stop-opacity=\"0\"/></linearGradient>\
         <mask id=\"out\"><rect width=\"960\" height=\"480\" fill=\"url(#fade)\"/></mask></defs>",
    );
    svg.raw("<g mask=\"url(#out)\">");
    ios(&mut svg, theme);
    android(&mut svg, theme);
    svg.raw("</g>");

    // Each meaning keeps its colour from the word to the component.
    for (y, colour, name, code, left, right) in [
        (
            76.0,
            theme.plum,
            "Page",
            "page(\"Notes\")",
            [122.0, 112.0],
            [RIGHT + 20.0, 77.0],
        ),
        (
            200.0,
            theme.copper,
            "Row",
            "row(\"Packing\")",
            [268.0, 231.0],
            [RIGHT + 30.0, 224.0],
        ),
        (
            324.0,
            theme.blue,
            "Primary action",
            "action(\"Add\", add)",
            [271.0, 57.0],
            [RIGHT + 204.0, 398.0],
        ),
    ] {
        leader(&mut svg, theme, colour, [396.0, y], left);
        leader(&mut svg, theme, colour, [564.0, y], right);
        svg.rect(
            [396.0, y - 32.0, 168.0, 64.0],
            10.0,
            &format!("fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"", theme.page, colour),
        )
        .text([480.0, y - 5.0], 17, theme.ink, "text-anchor=\"middle\" font-weight=\"650\"", name)
        .text(
            [480.0, y + 18.0],
            14,
            theme.muted,
            "text-anchor=\"middle\" font-family=\"ui-monospace,SFMono-Regular,Menlo,Consolas,monospace\"",
            code.replace('"', "&quot;"),
        );
    }
    svg.text(
        [480.0, 424.0],
        15,
        theme.muted,
        "text-anchor=\"middle\"",
        "An illustration of the goal:",
    )
    .text(
        [480.0, 446.0],
        15,
        theme.muted,
        "text-anchor=\"middle\"",
        "the renderers are not written yet.",
    );
    svg.finish()
}

fn leader(svg: &mut Svg, theme: &Theme, colour: &str, [x, y]: [f64; 2], [tx, ty]: [f64; 2]) {
    let bend = f64::midpoint(x, tx);
    svg.path(
        &format!("M{x} {y}C{bend} {y} {bend} {ty} {tx} {ty}"),
        &format!("fill=\"none\" stroke=\"{colour}\" stroke-width=\"2.5\""),
    )
    .circle(
        [tx, ty],
        5.0,
        &format!(
            "fill=\"{colour}\" stroke=\"{}\" stroke-width=\"2\"",
            theme.page
        ),
    );
}

/// Opens a phone at `x`, filled with `screen`. The caller closes the group.
fn phone(svg: &mut Svg, theme: &Theme, x: f64, screen: &str) {
    svg.raw(format_args!("<g transform=\"translate({x} 0)\">"))
        .path(
            "M1 480V48A47 47 0 0 1 48 1H244a47 47 0 0 1 47 47V480Z",
            &format!(
                "fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"",
                theme.pick("#ffffff", "#05070a"),
                theme.line
            ),
        )
        .raw("<g clip-path=\"url(#screen)\">")
        .rect(
            [10.0, 10.0, 272.0, 470.0],
            0.0,
            &format!("fill=\"{screen}\""),
        );
}

fn ios(svg: &mut Svg, theme: &Theme) {
    let (ink, soft) = (
        theme.pick("#000000", "#ffffff"),
        theme.pick("#8a8a8e", "#98989f"),
    );
    let (card, line) = (
        theme.pick("#ffffff", "#1c1c1e"),
        theme.pick("#e3e3e6", "#38383a"),
    );
    phone(svg, theme, 0.0, theme.pick("#f2f2f7", "#000000"));
    svg.circle(
        [250.0, 57.0],
        19.0,
        &format!("fill=\"{card}\" stroke=\"{line}\""),
    )
    .path(
        "M250 49v16M242 57h16",
        &format!("stroke=\"{ink}\" stroke-width=\"2.2\" stroke-linecap=\"round\""),
    )
    .text([28.0, 122.0], 31, ink, "font-weight=\"700\"", "Notes")
    .rect(
        [24.0, 144.0, 244.0, 174.0],
        22.0,
        &format!("fill=\"{card}\""),
    );
    for (row, (title, detail)) in (0_u8..).zip(NOTES) {
        let y = 144.0 + f64::from(row) * 58.0;
        svg.text([42.0, y + 26.0], 16, ink, "", title)
            .text([42.0, y + 45.0], 13, soft, "", detail)
            .path(
                &format!("M246 {}l5 5l-5 5", y + 24.0),
                &format!("fill=\"none\" stroke=\"{soft}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\""),
            );
        if row > 0 {
            svg.path(&format!("M42 {y}H268"), &format!("stroke=\"{line}\""));
        }
    }
    svg.raw("</g></g>");
}

fn android(svg: &mut Svg, theme: &Theme) {
    let (ink, soft) = (
        theme.pick("#1d1b20", "#e6e0e9"),
        theme.pick("#49454f", "#cac4d0"),
    );
    phone(svg, theme, RIGHT, theme.pick("#fef7ff", "#141218"));
    svg.text(
        [30.0, 86.0],
        26,
        ink,
        "font-family=\"Roboto,'Segoe UI',Helvetica,Arial,sans-serif\"",
        "Notes",
    );
    svg.raw("<g font-family=\"Roboto,'Segoe UI',Helvetica,Arial,sans-serif\">");
    for (row, (title, detail)) in (0_u8..).zip(NOTES) {
        let y = 116.0 + f64::from(row) * 68.0;
        svg.text([44.0, y + 30.0], 16, ink, "", title)
            .text([44.0, y + 51.0], 14, soft, "", detail);
    }
    svg.raw("</g>");
    svg.rect(
        [206.0, 370.0, 56.0, 56.0],
        16.0,
        &format!("fill=\"{}\"", theme.pick("#eaddff", "#4f378b")),
    )
    .path(
        "M234 389v18M225 398h18",
        &format!(
            "stroke=\"{}\" stroke-width=\"2.4\" stroke-linecap=\"round\"",
            theme.pick("#21005d", "#eaddff")
        ),
    );
    svg.raw("</g></g>");
}
