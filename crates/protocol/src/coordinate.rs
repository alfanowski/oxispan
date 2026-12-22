//! A place on the Earth, with coordinates that exist.

/// A point on the Earth, in degrees.
///
/// A coordinate is built only from a latitude within `[-90, 90]` and a
/// longitude within `[-180, 180]`, both finite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coordinate {
    latitude: f64,
    longitude: f64,
}

impl Coordinate {
    /// The point at `latitude` and `longitude`, or `None` if there is no such
    /// point.
    pub fn new(latitude: f64, longitude: f64) -> Option<Self> {
        (latitude.is_finite()
            && longitude.is_finite()
            && (-90.0..=90.0).contains(&latitude)
            && (-180.0..=180.0).contains(&longitude))
        .then_some(Self {
            latitude,
            longitude,
        })
    }

    /// How far north or south, from `-90` to `90`.
    pub const fn latitude(self) -> f64 {
        self.latitude
    }

    /// How far east or west, from `-180` to `180`.
    pub const fn longitude(self) -> f64 {
        self.longitude
    }
}
