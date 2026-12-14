use morok_core::KeyChord;

use crate::kit_icon::KitIcon;
use crate::menu_item_kind::MenuItemKind;
use crate::view::Property;

/// A line of a menu: a command the user chooses, a line that opens a submenu, or a separator.
/// A command is built as a [`MenuCommand`](crate::MenuCommand) and enters the list with
/// `.into()`.
#[derive(Debug)]
pub struct MenuItem {
    pub(crate) label: String,
    pub(crate) icon: Option<KitIcon>,
    pub(crate) shortcut: Option<KeyChord>,
    pub(crate) is_disabled: Property<bool>,
    pub(crate) is_destructive: bool,
    pub(crate) note: Option<String>,
    pub(crate) kind: MenuItemKind,
}

impl MenuItem {
    /// A line that opens a menu of `items` beside it.
    pub fn submenu(label: impl Into<String>, items: Vec<Self>) -> Self {
        Self::of_kind(label.into(), MenuItemKind::Submenu { items: items.into() })
    }

    /// A thin line between groups of items.
    pub fn separator() -> Self {
        Self::of_kind(String::new(), MenuItemKind::Separator)
    }

    fn of_kind(label: String, kind: MenuItemKind) -> Self {
        Self {
            label,
            icon: None,
            shortcut: None,
            is_disabled: Property::Fixed(false),
            is_destructive: false,
            note: None,
            kind,
        }
    }

    /// Shows an icon of the kit before the label. The menu of the system shows none.
    #[must_use]
    pub fn icon(mut self, icon: KitIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A disabled item is shown dimmed, and neither the pointer nor the keys stop on it.
    #[must_use]
    pub fn disabled(mut self, is_disabled: impl Into<Property<bool>>) -> Self {
        self.is_disabled = is_disabled.into();
        self
    }
}
