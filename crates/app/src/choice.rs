//! One line of a drop-down list: what is shown and what is stored.

use gpui_kit::SharedString;
use gpui_kit::component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_kit::component::select::SelectState;

#[derive(Clone)]
pub struct Choice {
    pub title: SharedString,
    pub value: String,
}

pub type Choices = SelectState<SearchableVec<Choice>>;

impl Choice {
    pub fn new(title: impl Into<SharedString>, value: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            value: value.into(),
        }
    }
}

impl SearchableListItem for Choice {
    type Value = String;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &String {
        &self.value
    }
}
