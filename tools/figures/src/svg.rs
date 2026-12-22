//! Just enough SVG.

use std::fmt::{Display, Write};

const FONT: &str =
    "ui-sans-serif,-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif";

/// A drawing in progress.
pub(crate) struct Svg(String);

impl Svg {
    /// A drawing described, for those who cannot see it, by `label`.
    pub(crate) fn new(width: f64, height: f64, label: &str) -> Self {
        Self(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" \
             width=\"{width}\" height=\"{height}\" role=\"img\" aria-label=\"{label}\" \
             font-family=\"{FONT}\">\n"
        ))
    }

    /// Adds markup as it is.
    pub(crate) fn raw(&mut self, markup: impl Display) -> &mut Self {
        writeln!(self.0, "{markup}").expect("writing to a string cannot fail");
        self
    }

    /// A rounded rectangle; `style` is any further attributes.
    pub(crate) fn rect(&mut self, [x, y, w, h]: [f64; 4], radius: f64, style: &str) -> &mut Self {
        self.raw(format_args!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{radius}\" {style}/>"
        ))
    }

    pub(crate) fn circle(&mut self, [x, y]: [f64; 2], radius: f64, style: &str) -> &mut Self {
        self.raw(format_args!(
            "<circle cx=\"{x}\" cy=\"{y}\" r=\"{radius}\" {style}/>"
        ))
    }

    pub(crate) fn path(&mut self, data: &str, style: &str) -> &mut Self {
        self.raw(format_args!("<path d=\"{data}\" {style}/>"))
    }

    /// Text whose baseline starts, or is anchored, at a point.
    pub(crate) fn text(
        &mut self,
        [x, y]: [f64; 2],
        size: u32,
        fill: &str,
        style: &str,
        text: impl Display,
    ) -> &mut Self {
        self.raw(format_args!(
            "<text x=\"{x}\" y=\"{y}\" font-size=\"{size}\" fill=\"{fill}\" {style}>{text}</text>"
        ))
    }

    pub(crate) fn finish(mut self) -> String {
        self.0.push_str("</svg>\n");
        self.0
    }
}

/// A number with at most one decimal, so that files stay small and stable.
pub(crate) fn round(value: f64) -> f64 {
    let rounded = (value * 10.0).round() / 10.0;
    // No "-0".
    rounded + 0.0
}

/// 12345 as "12,345".
pub(crate) fn thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
