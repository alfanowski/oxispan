use ferrux_core::Signal;

use super::Action;
use crate::dynamic::Dynamic;

/// An action called `title` that stays on or off, equal to `on`.
///
/// It is an [`Action`] in every place one is allowed, with a selected state.
pub fn toggle_action(title: impl Into<Dynamic<String>>, on: &Signal<bool>) -> Action {
    Action::toggling(title, on)
}
