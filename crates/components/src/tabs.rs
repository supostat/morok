use std::fmt::{Debug, Formatter, Result};
use std::marker::PhantomData;

use morok_core::accesskit::Role as AccessibleRole;
use morok_core::{AccessibleActions, ElementId};
use morok_reactive::Signal;
use morok_style::States;

use crate::no_options::NoOptions;
use crate::single_choice::SingleChoice;
use crate::styles::CLASSES;
use crate::view::{Mount, Property};
use crate::with_options::WithOptions;

/// Tabs side by side over a line, of which one is selected and underlined: the one whose value
/// the signal holds. A click, Space while a tab has focus and an assistive technology select a
/// tab; the arrow keys select the next or the previous one. The Tab key stops on the selected
/// tab alone. What a tab shows is the application's: it follows the signal. A strip mounts once
/// it has a tab: `Options` is [`NoOptions`] before the first and [`WithOptions`] after it.
pub struct Tabs<Value, Options = NoOptions> {
    selected: Signal<Value>,
    choices: Vec<(Value, Property<String>)>,
    label: Property<String>,
    is_disabled: Property<bool>,
    has_options: PhantomData<Options>,
}

impl<Value: Clone + PartialEq + 'static> Tabs<Value> {
    /// A strip with no tabs yet.
    pub fn new(selected: Signal<Value>) -> Self {
        Self {
            selected,
            choices: Vec::new(),
            label: Property::Fixed(String::new()),
            is_disabled: Property::Fixed(false),
            has_options: PhantomData,
        }
    }
}

impl<Value: Clone + PartialEq + 'static, Options> Tabs<Value, Options> {
    /// Adds a tab that selects `value`, after the ones added before.
    #[must_use]
    pub fn tab(self, value: Value, label: impl Into<Property<String>>) -> Tabs<Value, WithOptions> {
        let Self {
            selected,
            mut choices,
            label: strip_label,
            is_disabled,
            has_options: _,
        } = self;
        choices.push((value, label.into()));
        Tabs {
            selected,
            choices,
            label: strip_label,
            is_disabled,
            has_options: PhantomData,
        }
    }

    /// What an assistive technology calls the strip.
    #[must_use]
    pub fn label(mut self, label: impl Into<Property<String>>) -> Self {
        self.label = label.into();
        self
    }

    /// The tabs of a disabled strip take no focus and do not change the selection.
    #[must_use]
    pub fn disabled(mut self, is_disabled: impl Into<Property<bool>>) -> Self {
        self.is_disabled = is_disabled.into();
        self
    }
}

impl<Value: Clone + PartialEq + 'static> Tabs<Value, WithOptions> {
    /// Builds the strip: a row that holds a box with the text of each tab.
    pub fn mount(self, mount: &mut Mount<'_>) -> ElementId {
        let Self {
            selected,
            choices,
            label,
            is_disabled,
            has_options: _,
        } = self;
        let values = choices.iter().map(|(value, _)| value.clone()).collect();
        let choice = SingleChoice::new(mount.runtime(), selected, values, is_disabled.clone());
        mount
            .element()
            .class(CLASSES.tabs)
            .state(States::DISABLED, is_disabled.clone())
            .accessible_role(AccessibleRole::TabList)
            .accessible_name(label)
            .children(|mount| {
                let mut tab_elements = Vec::with_capacity(choices.len());
                for (position, (_, tab_label)) in choices.into_iter().enumerate() {
                    let is_chosen = choice.is_chosen(mount.runtime(), position);
                    let focusability = choice.focusability(mount.runtime(), position);
                    let tab = mount
                        .element()
                        .class(CLASSES.tab)
                        .state(States::CHECKED, is_chosen)
                        .state(States::DISABLED, is_disabled.clone())
                        .focusable(focusability)
                        .accessible_role(AccessibleRole::Tab)
                        .accessible_name(tab_label.clone())
                        .accessible_actions(AccessibleActions::CLICK)
                        .on_event(choice.handler(position))
                        .children(|mount| [mount.text(tab_label).id()])
                        .id();
                    tab_elements.push(tab);
                }
                choice.focus_follows_choice(mount, tab_elements.clone());
                tab_elements
            })
            .id()
    }
}

impl<Value: Debug, Options> Debug for Tabs<Value, Options> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("Tabs")
            .field("selected", &self.selected)
            .field("choices", &self.choices)
            .field("label", &self.label)
            .field("is_disabled", &self.is_disabled)
            .finish()
    }
}
