//! The components, one file each.

mod action;
mod choice;
mod confirm;
mod custom;
mod date_picker;
mod field;
mod image;
mod list;
mod menu;
mod page;
mod row;
mod section;
mod slider;
mod stack;
mod states;
mod tabs;
mod text;
mod toggle;

pub use action::{Action, action};
pub use choice::{Choice, choice};
pub use confirm::{Confirm, confirm};
pub use custom::{Custom, custom};
pub use date_picker::{DatePicker, date_picker, time_picker};
pub use field::{Field, field};
pub use image::{Image, image};
pub use list::{List, ListRows, list};
pub use menu::{Menu, menu};
pub use page::{Page, PageAction, PageContent, page};
pub use row::{Row, row};
pub use section::{Section, SectionContent, section};
pub use slider::{Slider, slider};
pub use stack::{Stack, stack};
pub use states::{Empty, Failed, Load, empty, failed};
pub use tabs::{Tabs, tabs};
pub use text::{Text, text};
pub use toggle::{Toggle, toggle};
