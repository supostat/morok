mod support;

use std::process::ExitCode;
use std::time::Duration;

use morok::core::accesskit::Role as AccessibleRole;
use morok::core::{ElementId, ElementTree, Point, Rect, Role, StaticSelection, TextPlace};
use morok::style::Class;
use morok_catalog::styles::CLASSES;
use morok_catalog::{Catalog, Page, STREAMED_ANSWER, WINDOW_SIZE, WINDOW_TITLE};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSEventModifierFlags, NSPasteboard, NSPasteboardItem, NSPasteboardType, NSPasteboardTypeString,
    NSPasteboardWriting, NSWindow,
};
use objc2_foundation::{NSArray, NSData};
use support::{EventSource, Expectations, KeyStroke, raise_without_activating, window_titled};

/// Long enough for the window to come on screen and for its first frames to be drawn.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for the frames a press, a drag or a key asks for.
const ONE_CHANGE: Duration = Duration::from_millis(700);
/// How long the test lets the answer grow between two looks at it.
const BETWEEN_LOOKS: Duration = Duration::from_millis(500);
/// The most looks the test takes before the answer is whole: the answer grows for about six
/// seconds.
const MOST_LOOKS: usize = 20;
/// How far, in CSS pixels, a box may stand from where it stood and still stand in place.
const SAME_PLACE: f32 = 0.5;

/// What the general pasteboard held before the test copied: every item, with the data of each
/// of its types. Dropping the value writes them back, whatever the test found.
struct KeptPasteboard {
    pasteboard: Retained<NSPasteboard>,
    items: Vec<Vec<(Retained<NSPasteboardType>, Retained<NSData>)>>,
}

impl KeptPasteboard {
    fn take() -> Self {
        let pasteboard = NSPasteboard::generalPasteboard();
        let items = pasteboard.pasteboardItems().map_or_else(Vec::new, |items| {
            items
                .to_vec()
                .into_iter()
                .map(|item| {
                    item.types()
                        .to_vec()
                        .into_iter()
                        .filter_map(|kind| {
                            let data = item.dataForType(&kind)?;
                            Some((kind, data))
                        })
                        .collect()
                })
                .collect()
        });
        Self { pasteboard, items }
    }
}

impl Drop for KeptPasteboard {
    fn drop(&mut self) {
        self.pasteboard.clearContents();
        let items: Vec<Retained<NSPasteboardItem>> = self
            .items
            .iter()
            .map(|types| {
                let item = NSPasteboardItem::new();
                for (kind, data) in types {
                    item.setData_forType(data, kind);
                }
                item
            })
            .collect();
        let writers: Vec<&ProtocolObject<dyn NSPasteboardWriting>> =
            items.iter().map(|item| ProtocolObject::from_ref(&**item)).collect();
        self.pasteboard.writeObjects(&NSArray::from_slice(&writers));
    }
}

/// The catalog on its page Answer as the test drives it.
struct Stage {
    catalog: Catalog,
    window: Retained<NSWindow>,
    expectations: Expectations,
}

impl Stage {
    fn settle(&self, duration: Duration) {
        self.catalog.application().run_for(duration);
    }

    fn tree<Outcome>(&self, read: impl FnOnce(&ElementTree) -> Outcome) -> Outcome {
        self.catalog.windows()[0].with_tree(|tree| read(tree))
    }

    fn events(&self) -> EventSource {
        EventSource::for_window(self.window.clone(), WINDOW_SIZE)
    }

    fn while_the_last_paragraph_grows_the_boxes_above_it_stay_where_they_were(&mut self) {
        let Some(first) = self.tree(Growth::of) else {
            self.expectations.expect(
                false,
                "the page shows the answer",
                "no element of the class answer-text",
            );
            return;
        };
        let mut last = first.clone();
        let mut moves = Vec::new();
        for _ in 0..MOST_LOOKS {
            if last.streamed == STREAMED_ANSWER {
                break;
            }
            self.settle(BETWEEN_LOOKS);
            let Some(look) = self.tree(Growth::of) else {
                break;
            };
            moves.extend(look.first_moved_box(&first));
            last = look;
        }
        self.expectations.expect(
            last.streamed == STREAMED_ANSWER && first.streamed.len() < STREAMED_ANSWER.len(),
            "the last paragraph grows a word at a time into the whole answer",
            &format!("it said «{}», then «{}»", first.streamed, last.streamed),
        );
        self.expectations.expect(
            last.last_paragraph.height > first.last_paragraph.height,
            "the last paragraph gets taller as it grows",
            &format!(
                "its height {}, then {}",
                first.last_paragraph.height, last.last_paragraph.height
            ),
        );
        self.expectations.expect(
            moves.is_empty(),
            "while the last paragraph grows, every box above it stays where it was",
            &format!(
                "in {} looks a box above it moved; the first: {:?}",
                moves.len(),
                moves.first()
            ),
        );
    }

    fn a_drag_across_two_paragraphs_and_command_c_copy_the_text_between_as_plain_text(&mut self) {
        let Some((first, second)) = self.tree(|tree| {
            let paragraphs = elements_of_class(tree, CLASSES.answer_paragraph);
            Some((*paragraphs.first()?, *paragraphs.get(1)?))
        }) else {
            self.expectations
                .expect(false, "the answer has two paragraphs", "fewer elements of the class");
            return;
        };
        let from = self.tree(|tree| middle(tree.surface_box(first)));
        let to = self.tree(|tree| middle(tree.surface_box(second)));
        let events = self.events();
        events.button_down(from);
        events.drag_to(Point {
            x: from.x,
            y: from.y.midpoint(to.y),
        });
        events.drag_to(to);
        events.button_up(to);
        self.settle(ONE_CHANGE);
        let selection = self.tree(ElementTree::static_selection);
        let expected = selection.and_then(|selection| self.tree(|tree| text_between(tree, selection, first, second)));
        self.expectations.expect(
            expected.is_some(),
            "the drag selects from the middle of the first paragraph to the middle of the second",
            &format!("the selection {selection:?}"),
        );
        let Some(expected) = expected else {
            return;
        };
        events.press(KeyStroke {
            modifiers: NSEventModifierFlags::Command,
            ..KeyStroke::letter('c')
        });
        self.settle(ONE_CHANGE);
        // SAFETY: the type is a constant of AppKit.
        let text_type = unsafe { NSPasteboardTypeString };
        let copied = NSPasteboard::generalPasteboard()
            .stringForType(text_type)
            .map(|copied| copied.to_string());
        self.expectations.expect(
            copied.as_deref() == Some(expected.as_str()),
            "Command-C puts the selected text on the general pasteboard as plain text, a paragraph to a line",
            &format!("expected {expected:?}, the pasteboard holds {copied:?}"),
        );
    }

    fn a_press_on_a_link_writes_the_status_line(&mut self) {
        let Some((link, words, at)) = self.tree(|tree| {
            let link = *elements_of_class(tree, CLASSES.answer_link).first()?;
            let words = tree.children(link).first().map(|text| tree.text(*text).to_owned())?;
            let fragment = tree.inline_fragments(link).next()?;
            Some((link, words, middle(fragment)))
        }) else {
            self.expectations
                .expect(false, "the answer has a link", "no element of the class answer-link");
            return;
        };
        let before = self.status();
        self.events().click(at);
        self.settle(ONE_CHANGE);
        let after = self.status();
        let is_link = self.tree(|tree| tree.accessible_role(link) == Some(AccessibleRole::Link));
        self.expectations.expect(
            is_link,
            "a link of the answer is a link to the system",
            "the element of the class answer-link has another role",
        );
        self.expectations.expect(
            after != before && after.as_deref().is_some_and(|after| after.contains(&words)),
            "a press on a link writes the status line, which names the link",
            &format!("the status line said {before:?}, then {after:?}"),
        );
    }

    fn status(&self) -> Option<String> {
        self.tree(|tree| {
            let status = *elements_of_class(tree, CLASSES.answer_status).first()?;
            Some(tree.text(status).to_owned())
        })
    }
}

/// The answer as one look sees it: the boxes of every element above its last paragraph, the box
/// of that paragraph and what it says.
#[derive(Clone, Debug)]
struct Growth {
    boxes_above: Vec<Rect>,
    last_paragraph: Rect,
    streamed: String,
}

impl Growth {
    fn of(tree: &ElementTree) -> Option<Self> {
        let answer = *elements_of_class(tree, CLASSES.answer_text).first()?;
        let (last_paragraph, above) = tree.children(answer).split_last()?;
        let streamed = *elements_of_class(tree, CLASSES.answer_streamed).first()?;
        Some(Self {
            boxes_above: above
                .iter()
                .flat_map(|child| subtree(tree, *child))
                .map(|element| tree.surface_box(element))
                .collect(),
            last_paragraph: tree.surface_box(*last_paragraph),
            streamed: tree.text(streamed).to_owned(),
        })
    }

    /// The first box above the last paragraph that stands elsewhere than it stood in an earlier
    /// look: where it stood, and where it stands now.
    fn first_moved_box(&self, earlier: &Self) -> Option<(Rect, Rect)> {
        self.boxes_above
            .iter()
            .zip(&earlier.boxes_above)
            .map(|(now, then)| (*then, *now))
            .find(|(then, now)| !is_same_place(*now, *then))
    }
}

fn is_same_place(now: Rect, then: Rect) -> bool {
    (now.x - then.x).abs() <= SAME_PLACE
        && (now.y - then.y).abs() <= SAME_PLACE
        && (now.width - then.width).abs() <= SAME_PLACE
        && (now.height - then.height).abs() <= SAME_PLACE
}

/// The plain text a copy of `selection` gives when it runs from inside the paragraph `first` to
/// inside the paragraph after it, `second`: the rest of the first from the anchor, a line
/// break, and the second up to the head. None when an end lies elsewhere, or at an end of its
/// paragraph.
fn text_between(tree: &ElementTree, selection: StaticSelection, first: ElementId, second: ElementId) -> Option<String> {
    let first_text = paragraph_text(tree, first);
    let second_text = paragraph_text(tree, second);
    let anchor = offset_in(tree, first, selection.anchor).filter(|anchor| (1..first_text.len()).contains(anchor))?;
    let head = offset_in(tree, second, selection.head).filter(|head| (1..second_text.len()).contains(head))?;
    Some(format!("{}\n{}", &first_text[anchor..], &second_text[..head]))
}

/// The words of a paragraph: the texts in it, in order. The answer sets them with no white space
/// that collapses, so they are the words a copy gives.
fn paragraph_text(tree: &ElementTree, paragraph: ElementId) -> String {
    texts_in(tree, paragraph)
        .into_iter()
        .map(|text| tree.text(text))
        .collect()
}

/// Where a place lies in the words of a paragraph, counted from their start; none when it lies
/// in a text of another.
fn offset_in(tree: &ElementTree, paragraph: ElementId, place: TextPlace) -> Option<usize> {
    let mut before = 0;
    for text in texts_in(tree, paragraph) {
        if text == place.text {
            return Some(before + place.offset);
        }
        before += tree.text(text).len();
    }
    None
}

fn texts_in(tree: &ElementTree, element: ElementId) -> Vec<ElementId> {
    subtree(tree, element)
        .into_iter()
        .filter(|element| tree.role(*element) == Role::Text)
        .collect()
}

fn elements_of_class(tree: &ElementTree, class: Class) -> Vec<ElementId> {
    subtree(tree, tree.root())
        .into_iter()
        .filter(|element| tree.classes(*element).contains(&class))
        .collect()
}

/// The element and the elements inside it, in document order.
fn subtree(tree: &ElementTree, element: ElementId) -> Vec<ElementId> {
    let mut found = Vec::new();
    let mut unvisited = vec![element];
    while let Some(element) = unvisited.pop() {
        found.push(element);
        unvisited.extend(tree.children(element).iter().rev());
    }
    found
}

fn middle(rect: Rect) -> Point {
    Point {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    }
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("a test that opens windows runs on the main thread");
    let kept_pasteboard = KeptPasteboard::take();
    let catalog = Catalog::launch(Page::Answer).expect("this Mac runs Metal 4");
    let Some(window) = window_titled(main_thread, WINDOW_TITLE) else {
        let mut expectations = Expectations::default();
        expectations.expect(false, "the catalog opens its window", WINDOW_TITLE);
        return expectations.report("wire rich text");
    };
    raise_without_activating(&window);
    let mut stage = Stage {
        catalog,
        window,
        expectations: Expectations::default(),
    };
    stage.settle(SETTLING);

    stage.while_the_last_paragraph_grows_the_boxes_above_it_stay_where_they_were();
    stage.a_drag_across_two_paragraphs_and_command_c_copy_the_text_between_as_plain_text();
    stage.a_press_on_a_link_writes_the_status_line();

    drop(kept_pasteboard);
    stage.expectations.report("wire rich text")
}
