//! An opaque drawing, bounded in size.

/// The bytes of a drawing, as the pencil canvas hands them over.
///
/// The format belongs to the system canvas: the core stores the value and
/// gives it back, and never looks inside.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drawing(Vec<u8>);

impl Drawing {
    /// The most bytes a drawing may hold.
    pub const MAX_BYTES: usize = 1 << 20;

    /// A drawing of `bytes`, or `None` if it is larger than [`Self::MAX_BYTES`].
    pub fn new(bytes: impl Into<Vec<u8>>) -> Option<Self> {
        let bytes = bytes.into();
        (bytes.len() <= Self::MAX_BYTES).then_some(Self(bytes))
    }

    /// An empty drawing.
    pub const fn empty() -> Self {
        Self(Vec::new())
    }

    /// The bytes of the drawing.
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// How many bytes it holds.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether it has no bytes.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// A drawing whose size the wire has already checked.
    pub(crate) const fn from_bounded(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}
