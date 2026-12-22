//! The colours: the ones steel takes as it is heated, over graphite.

/// One appearance of a figure.
pub(crate) struct Theme {
    pub(crate) name: &'static str,
    pub(crate) dark: bool,
    /// The page behind the figure.
    pub(crate) page: &'static str,
    /// Main text and solid shapes.
    pub(crate) ink: &'static str,
    /// Secondary text.
    pub(crate) muted: &'static str,
    /// Hairlines.
    pub(crate) line: &'static str,
    /// A quiet surface.
    pub(crate) surface: &'static str,
    pub(crate) straw: &'static str,
    pub(crate) copper: &'static str,
    pub(crate) plum: &'static str,
    pub(crate) blue: &'static str,
}

impl Theme {
    pub(crate) const LIGHT: Self = Self {
        name: "light",
        dark: false,
        page: "#ffffff",
        ink: "#20252d",
        muted: "#59636e",
        line: "#d1d9e0",
        surface: "#f3f5f8",
        straw: "#d99a1c",
        copper: "#c2512b",
        plum: "#8a3f8f",
        blue: "#2f62c9",
    };

    pub(crate) const DARK: Self = Self {
        name: "dark",
        dark: true,
        page: "#0d1117",
        ink: "#eef1f5",
        muted: "#9198a1",
        line: "#3d444d",
        surface: "#161c24",
        straw: "#efb94a",
        copper: "#e0714a",
        plum: "#b56cbb",
        blue: "#5b8cf0",
    };

    /// Picks by appearance.
    pub(crate) const fn pick<'a>(&self, light: &'a str, dark: &'a str) -> &'a str {
        if self.dark { dark } else { light }
    }
}
