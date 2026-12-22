use ferrux_protocol::{Answer, File};

use super::{Outcome, Request, Sealed, status};

/// Take one picture with the camera.
#[derive(Clone, Debug)]
pub struct TakePhoto;

/// Opens the camera to take one picture.
#[must_use]
pub fn take_photo() -> TakePhoto {
    TakePhoto
}

impl Sealed for TakePhoto {}

impl Request for TakePhoto {
    type Answer = Vec<File>;

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::TakePhoto
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Files(files) => Some(Outcome::Done(files.clone())),
            other => status(other),
        }
    }
}
