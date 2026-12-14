use std::cell::RefCell;
use std::fmt::{Debug, Formatter, Result};

use morok_core::KeyChord;
use morok_reactive::Runtime;

use crate::kit_icon::KitIcon;
use crate::menu_item::MenuItem;
use crate::menu_item_kind::MenuItemKind;
use crate::view::{Action, Property, Surfaces};

/// A line of a menu the user chooses. It enters a list of [`MenuItem`]s with `.into()`, beside
/// the submenus and the separators, which are chosen by nobody.
pub struct MenuCommand {
    label: String,
    icon: Option<KitIcon>,
    shortcut: Option<KeyChord>,
    is_disabled: Property<bool>,
    is_destructive: bool,
    note: Option<String>,
    on_choose: Action,
}

impl MenuCommand {
    /// A command that does nothing when chosen.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            shortcut: None,
            is_disabled: Property::Fixed(false),
            is_destructive: false,
            note: None,
            on_choose: Box::new(|_| {}),
        }
    }

    /// Shows an icon of the kit before the label. The menu of the system shows none.
    #[must_use]
    pub fn icon(mut self, icon: KitIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows the chord beside the label: the shortcut the application registered for the
    /// same command. The command itself answers no chord.
    #[must_use]
    pub fn shortcut(mut self, chord: KeyChord) -> Self {
        self.shortcut = Some(chord);
        self
    }

    /// A disabled command is shown dimmed, and neither the pointer nor the keys stop on it.
    #[must_use]
    pub fn disabled(mut self, is_disabled: impl Into<Property<bool>>) -> Self {
        self.is_disabled = is_disabled.into();
        self
    }

    /// Marks a command that destroys something; a menu the kit draws shows it in the color
    /// of danger.
    #[must_use]
    pub fn destructive(mut self) -> Self {
        self.is_destructive = true;
        self
    }

    /// Says what choosing the command leads to: a menu the kit draws shows `text` under the
    /// label, in the color of secondary text, wrapping. The menu of the system shows the label
    /// alone, and the label stays the name of the line for an assistive technology.
    #[must_use]
    pub fn note(mut self, text: impl Into<String>) -> Self {
        self.note = Some(text.into());
        self
    }

    /// Names what choosing the command does.
    #[must_use]
    pub fn on_choose(mut self, handler: impl FnMut(&mut Runtime<Surfaces>) + 'static) -> Self {
        self.on_choose = Box::new(handler);
        self
    }
}

impl From<MenuCommand> for MenuItem {
    fn from(command: MenuCommand) -> Self {
        Self {
            label: command.label,
            icon: command.icon,
            shortcut: command.shortcut,
            is_disabled: command.is_disabled,
            is_destructive: command.is_destructive,
            note: command.note,
            kind: MenuItemKind::Command {
                on_choose: RefCell::new(command.on_choose),
            },
        }
    }
}

impl Debug for MenuCommand {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("MenuCommand")
            .field("label", &self.label)
            .field("icon", &self.icon)
            .field("shortcut", &self.shortcut)
            .field("is_disabled", &self.is_disabled)
            .field("is_destructive", &self.is_destructive)
            .field("note", &self.note)
            .finish_non_exhaustive()
    }
}
