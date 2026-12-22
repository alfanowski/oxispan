//! A colour as something the user chose, never as something a page asks for.

/// An opaque sRGB colour.
///
/// It is data, like a date: what a colour picker holds. No component can be
/// told to use one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    /// How much red.
    pub red: u8,
    /// How much green.
    pub green: u8,
    /// How much blue.
    pub blue: u8,
}
