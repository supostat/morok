use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::{Debug, Formatter, Result};
use std::hash::Hash;
use std::rc::Rc;

use morok_core::accesskit::Role as AccessibleRole;
use morok_core::{ElementId, ElementTree, Focusability, ScrollAnchor};
use morok_reactive::{Runtime, Signal, Source};
use morok_style::{Declaration, Side};

use crate::built_row::BuiltRow;
use crate::length_in_pixels::pixel_length;
use crate::row_goal::RowGoal;
use crate::row_heights::RowHeights;
use crate::row_window::RowWindow;
use crate::scroll_frame::ScrollFrame;
use crate::view::{Mount, Property, ScrollArea, Surfaces};

type RowKey<Item, Key> = dyn Fn(&Item) -> Key;
type RowBuilder<Item> = dyn Fn(&mut Mount<'_>, &Item) -> ElementId;
type BuiltRows<Key> = Rc<RefCell<HashMap<Key, BuiltRow>>>;

/// Rows of any height in a view whose content scrolls, as many as there may be: a feed of
/// messages, a list of threads. Only the rows in and near the view have elements, laid out in
/// the flow, so a row takes the height its content gives it at the width of the view; the rows
/// before and after them stand as padding, each as high as it was when it was last built, or as
/// the mean of the rows built so far when it never was.
///
/// The row the user reads stays where it is when rows above it change their height, are added
/// or go, and a list that follows its end stays at its end while its last row grows.
pub struct RowStack<Item, Key> {
    items: Property<Vec<Item>>,
    key: Rc<RowKey<Item, Key>>,
    estimated_height: f32,
    row: Rc<RowBuilder<Item>>,
    follows_end: bool,
    scroll_to: Option<Signal<Option<Key>>>,
    label: Property<String>,
}

impl<Item, Key> RowStack<Item, Key>
where
    Item: Clone + 'static,
    Key: Clone + Eq + Hash + 'static,
{
    /// A row for every item of `items`, in their order, told apart by `key`, each built by
    /// `row` once when it comes into or near the view and removed when it leaves. Until a row
    /// is built, and while no row has been, it counts `estimated_height` pixels high.
    ///
    /// # Panics
    ///
    /// When two items have the same key.
    pub fn new(
        items: impl Into<Property<Vec<Item>>>,
        key: impl Fn(&Item) -> Key + 'static,
        estimated_height: f32,
        row: impl Fn(&mut Mount<'_>, &Item) -> ElementId + 'static,
    ) -> Self {
        Self {
            items: items.into(),
            key: Rc::new(key),
            estimated_height,
            row: Rc::new(row),
            follows_end: false,
            scroll_to: None,
            label: Property::Fixed(String::new()),
        }
    }

    /// Makes the list open at its end and stay there while its rows change, for as long as the
    /// user leaves it at its end.
    #[must_use]
    pub fn follows_end(mut self) -> Self {
        self.follows_end = true;
        self
    }

    /// Scrolls the list so that the row of the key written to `row` stands at the top of the
    /// view in the next frame, as far as the rows below it reach. The list writes `None` back
    /// once it took the key; a key no item has in that frame scrolls nothing, then or later.
    #[must_use]
    pub fn scroll_to(mut self, row: Signal<Option<Key>>) -> Self {
        self.scroll_to = Some(row);
        self
    }

    /// What an assistive technology calls the list.
    #[must_use]
    pub fn label(mut self, label: impl Into<Property<String>>) -> Self {
        self.label = label.into();
        self
    }

    /// Builds the list: a view whose content holds the rows near the view between two paddings.
    pub fn mount(self, mount: &mut Mount<'_>) -> ElementId {
        let Self {
            items,
            key,
            estimated_height,
            row,
            follows_end,
            scroll_to,
            label,
        } = self;
        let rows = mount.element().id();
        let frame = ScrollFrame::mount(mount, rows);
        let viewport = frame.viewport;
        mount
            .build(viewport)
            .focusable(Focusability::Focusable)
            .accessible_role(AccessibleRole::ScrollView)
            .accessible_name(label);
        mount
            .tree()
            .set_scroll_anchor(viewport, Some(ScrollAnchor { rows, follows_end }));
        let area = mount.follow_scroll(viewport);
        let runtime = mount.runtime();
        let items: Source<Vec<Item>> = match items {
            Property::Fixed(items) => runtime.signal(items).into(),
            Property::Bound(items) => items,
        };
        let stack = StackRows {
            viewport,
            rows,
            area,
            goal: runtime.signal(None),
            row_built: runtime.signal(()),
            built_rows: Rc::default(),
        };
        if let Some(scroll_to) = scroll_to {
            stack.take_asked_rows(mount, scroll_to);
        }
        let shown_items = stack.place_window(mount, items, Rc::clone(&key), estimated_height, follows_end);
        let key_of_row = Rc::clone(&key);
        mount.build(rows).for_each(
            shown_items,
            move |item| key(item),
            move |mount, item| {
                let element = row(mount, item);
                stack.mount_row(mount, key_of_row(item), element)
            },
        );
        frame.view
    }
}

impl<Item, Key> Debug for RowStack<Item, Key> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("RowStack")
            .field("estimated_height", &self.estimated_height)
            .field("follows_end", &self.follows_end)
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

/// What the effects of a mounted list and the rows it builds share.
#[derive(Clone)]
struct StackRows<Key> {
    viewport: ElementId,
    rows: ElementId,
    area: Signal<ScrollArea>,
    /// The row an application asked for, while the view stands where it stood when it asked.
    goal: Signal<Option<RowGoal<Key>>>,
    /// Written when a row is built, so that the window learns of its size.
    row_built: Signal<()>,
    built_rows: BuiltRows<Key>,
}

impl<Key: Clone + Eq + Hash + 'static> StackRows<Key> {
    /// Takes each key the application writes to `scroll_to` as the row to stand at the top of
    /// the view, and writes `None` back.
    fn take_asked_rows(&self, mount: &mut Mount<'_>, scroll_to: Signal<Option<Key>>) {
        let Self { area, goal, .. } = *self;
        mount.effect(move |runtime, _| {
            let Some(key) = runtime.get(scroll_to) else {
                return;
            };
            let asked_at = runtime.untracked(|runtime| runtime.get(area));
            runtime.set(goal, Some(RowGoal { key, asked_at }));
            runtime.set(scroll_to, None);
        });
    }

    /// Keeps the window of rows around where the view will stand after the next layout, and
    /// the paddings that stand for the rows out of it: the items of the window are what the
    /// returned signal holds.
    fn place_window<Item: Clone + 'static>(
        &self,
        mount: &mut Mount<'_>,
        items: Source<Vec<Item>>,
        key: Rc<RowKey<Item, Key>>,
        estimated_height: f32,
        follows_end: bool,
    ) -> Signal<Vec<Item>> {
        let runtime = mount.runtime();
        let keys = runtime.memo(move |runtime| {
            runtime.with(items, |items| items.iter().map(|item| key(item)).collect::<Rc<[Key]>>())
        });
        let shown_items = runtime.signal(Vec::new());
        let stack = self.clone();
        let mut heights = RowHeights::new(estimated_height);
        let mut synced_keys: Option<Rc<[Key]>> = None;
        let mut shown_window = None;
        let mut paddings = None;
        mount.effect(move |runtime, tree| {
            runtime.get(stack.row_built);
            let keys = runtime.get(keys);
            let keys_changed = synced_keys.as_ref().is_none_or(|synced| !Rc::ptr_eq(synced, &keys));
            if keys_changed {
                heights.set_keys(keys.iter().cloned());
                synced_keys = Some(keys);
            }
            stack.measure_rows(runtime, tree, &mut heights);
            let window = stack.window(runtime, tree, &heights, follows_end);
            let top = layout_length(heights.top_of(window.first));
            let bottom = layout_length(heights.total() - heights.top_of(window.end));
            let laid_out = (top.to_bits(), bottom.to_bits());
            if paddings != Some(laid_out) {
                tree.set_inline(stack.rows, Declaration::Padding(Side::Top, pixel_length(top)));
                tree.set_inline(stack.rows, Declaration::Padding(Side::Bottom, pixel_length(bottom)));
                paddings = Some(laid_out);
            }
            if keys_changed || shown_window != Some(window) {
                let shown = runtime.with(items, |items| items[window.first..window.end].to_vec());
                runtime.set(shown_items, shown);
                shown_window = Some(window);
            }
        });
        shown_items
    }

    /// Follows the size of the row of `key` the list just built as `element`, and scrolls the
    /// view to it when it is the row asked for.
    fn mount_row(&self, mount: &mut Mount<'_>, key: Key, element: ElementId) -> ElementId {
        let size = mount.follow_size(element);
        self.built_rows
            .borrow_mut()
            .insert(key.clone(), BuiltRow { element, size });
        mount.runtime().set(self.row_built, ());
        let Self {
            viewport, area, goal, ..
        } = *self;
        mount.effect(move |runtime, tree| {
            let is_goal = runtime
                .get(goal)
                .is_some_and(|goal| goal.key == key && goal.asked_at == runtime.untracked(|runtime| runtime.get(area)));
            if is_goal {
                tree.scroll_to_element(viewport, element);
            }
        });
        element
    }

    /// Gives `heights` the height the last layout gave every row that has an element, and
    /// follows the size of each from then on. A row built since that layout has none yet.
    fn measure_rows(&self, runtime: &mut Runtime<Surfaces>, tree: &ElementTree, heights: &mut RowHeights<Key>) {
        let mut built_rows = self.built_rows.borrow_mut();
        built_rows.retain(|_, row| tree.contains(row.element));
        for (key, row) in built_rows.iter() {
            let size = runtime.get(row.size);
            if tree.is_rendered(row.element) {
                heights.measure(key, size.height);
            }
        }
    }

    /// The rows to build: around the row asked for while the view stands where it stood when
    /// it was asked for, the last ones while a list that follows its end has no view yet,
    /// otherwise around where the view will stand.
    fn window(
        &self,
        runtime: &mut Runtime<Surfaces>,
        tree: &ElementTree,
        heights: &RowHeights<Key>,
        follows_end: bool,
    ) -> RowWindow {
        let area = runtime.get(self.area);
        let asked = runtime.get(self.goal).filter(|asked| asked.asked_at == area);
        let asked_position = asked.as_ref().and_then(|asked| heights.position_of(&asked.key));
        if asked.is_some() && asked_position.is_none() {
            runtime.set(self.goal, None);
        }
        if let Some(position) = asked_position {
            RowWindow::around(heights, heights.top_of(position), area.viewport.height)
        } else if follows_end && area.viewport.height <= 0.0 {
            RowWindow::at_end(heights)
        } else {
            RowWindow::around(
                heights,
                self.next_offset(tree, heights, area, follows_end),
                area.viewport.height,
            )
        }
    }

    /// Where the view will stand among `heights` after the next layout: at the end of the rows
    /// for a list that follows its end and stands there, otherwise as far below the top of the
    /// row the last layout put at the top of the view as it stood then, the distance the tree
    /// holds the row at. With no such row, the offset the view has.
    fn next_offset(&self, tree: &ElementTree, heights: &RowHeights<Key>, area: ScrollArea, follows_end: bool) -> f64 {
        let offset = area.offset.y;
        if follows_end && offset >= tree.scroll_limit(self.viewport).y {
            return (heights.total() - f64::from(area.viewport.height)).max(0.0);
        }
        let content_top = f64::from(tree.border_box(self.rows).y);
        self.built_rows
            .borrow()
            .iter()
            .filter(|(_, row)| tree.is_rendered(row.element))
            .map(|(key, row)| (key, tree.border_box(row.element)))
            .map(|(key, laid_out)| {
                let top = f64::from(laid_out.y) - content_top;
                (key, top, top + f64::from(laid_out.height))
            })
            .filter(|(_, top, bottom)| bottom > top && *bottom > offset)
            .min_by(|(_, top, _), (_, other_top, _)| top.total_cmp(other_top))
            .and_then(|(key, top, _)| {
                heights
                    .position_of(key)
                    .map(|position| heights.top_of(position) + offset - top)
            })
            .unwrap_or(offset)
    }
}

/// A length of the rows as layout takes it.
#[expect(clippy::cast_possible_truncation, reason = "layout lengths are single precision")]
fn layout_length(length: f64) -> f32 {
    length as f32
}
