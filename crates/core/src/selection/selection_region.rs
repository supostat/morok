use morok_style::{Display, UserSelect};

use crate::element_arena::ElementArena;
use crate::element_id::ElementId;
use crate::role::Role;

/// The outermost element around `element`, itself included, whose text may be selected; none
/// when the text of `element` may not. `user-select` is inherited, so the elements on the way
/// up to it all allow selection.
pub(crate) fn selection_region(elements: &ElementArena, element: ElementId) -> Option<ElementId> {
    if !is_selectable(elements, element) {
        return None;
    }
    let mut region = element;
    while let Some(parent) = elements[region]
        .parent
        .filter(|parent| is_selectable(elements, *parent))
    {
        region = parent;
    }
    Some(region)
}

/// Replaces what `texts` holds with the `Text`s of a region whose text may be selected, in tree
/// order: a subtree that is not shown or whose text may not be selected is left out, and so
/// is the text of an element that edits it.
pub(crate) fn region_texts(elements: &ElementArena, region: ElementId, texts: &mut Vec<ElementId>) {
    texts.clear();
    collect_texts(elements, region, texts);
}

fn collect_texts(elements: &ElementArena, id: ElementId, texts: &mut Vec<ElementId>) {
    let element = &elements[id];
    if !is_selectable(elements, id) || element.style.layout.display == Display::None || element.editable.is_some() {
        return;
    }
    if element.role == Role::Text {
        texts.push(id);
        return;
    }
    for child in &element.children {
        collect_texts(elements, *child, texts);
    }
}

fn is_selectable(elements: &ElementArena, element: ElementId) -> bool {
    elements[element].style.text.user_select == UserSelect::Text
}
