//! An option of a list.

use codearena_core::exercises::model::Difficulty;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::SharedString;

use crate::components::difficulty_badge::label;

#[derive(Clone)]
pub struct Choice<T> {
    label: SharedString,
    value: T,
}

impl<T: Clone + PartialEq> SearchableListItem for Choice<T> {
    type Value = T;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &T {
        &self.value
    }
}

pub fn choice<T>(label: impl Into<SharedString>, value: T) -> Choice<T> {
    Choice {
        label: label.into(),
        value,
    }
}

pub fn difficulties() -> Vec<Choice<Difficulty>> {
    let all = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];
    all.map(|difficulty| choice(label(difficulty), difficulty))
        .to_vec()
}
