use std::time::Duration;

use morok::Timer;
use morok::components::ScrollView;
use morok::components::view::{ElementEvent, Mount};
use morok::core::accesskit::Role;
use morok::core::{AccessibilityAction, AccessibleActions, ElementId, PointerEventKind, Propagation};
use morok::reactive::Signal;
use morok::style::Class;

use crate::page_work::PageWork;
use crate::styles::CLASSES;

/// The words the last paragraph of the answer grows into, one at a time.
pub const STREAMED_ANSWER: &str = "The last paragraph grows a word at a time, as an answer streams in from a model: \
                                   each word lays out this paragraph again, and the paragraphs, the quote, the list \
                                   and the table above it keep their boxes and their pictures.";
/// How long the answer waits before each word.
const WORD_INTERVAL: Duration = Duration::from_millis(150);
/// What the line above the answer says until a link is pressed.
const NO_LINK_PRESSED: &str = "Press a link of the answer";

const HEADING: &str = "How the kit sets a chat answer";
const INLINE_PARAGRAPH: [Span; 7] = [
    Span::Plain("An answer is set as "),
    Span::Strong("paragraphs of inline elements"),
    Span::Plain(": every "),
    Span::Code("Text"),
    Span::Plain(" keeps its own font, and "),
    Span::Emphasis("italic"),
    Span::Plain(
        " or bold words lie on the lines of the plain ones. A paragraph wraps at the width of the column and \
         grows as its text does.",
    ),
];
const LINK_PARAGRAPH: [Span; 5] = [
    Span::Plain("A "),
    Span::Link("link to the guide"),
    Span::Plain(
        " is an inline element with a handler: a press on it writes the line above the answer. A selection runs \
         across paragraphs, and ",
    ),
    Span::Code("Command-C"),
    Span::Plain(" copies it as plain text, a paragraph to a line."),
];
const CODE_BLOCK: &str = "let answer = mount.runtime().signal(String::new());\n\
                          mount.text(answer).class(CLASSES.answer_streamed);\n\
                          runtime.update(answer, |text| text.push_str(\" word\"));";
const QUOTE: [Span; 3] = [
    Span::Plain("Only the paragraph whose text changed is laid out again: "),
    Span::Emphasis("the boxes above it stay where they were"),
    Span::Plain("."),
];
const LIST: [Item; 3] = [
    Item {
        words: &[
            Span::Plain("Inline elements: "),
            Span::Strong("bold"),
            Span::Plain(", "),
            Span::Emphasis("italic"),
            Span::Plain(", "),
            Span::Code("code"),
            Span::Plain(" and "),
            Span::Link("links"),
            Span::Plain("."),
        ],
        items: &[],
    },
    Item {
        words: &[Span::Plain("Blocks between the paragraphs:")],
        items: &[
            &[Span::Plain("a code block in a monospace font")],
            &[Span::Plain("a quote with a line at its side")],
            &[Span::Plain("a table on a grid")],
        ],
    },
    Item {
        words: &[Span::Plain(
            "A selection that runs from one paragraph to the next and copies as plain text.",
        )],
        items: &[],
    },
];
/// The rows of the table, the head first: a stage of the frame, its budget, and what a word of
/// the answer costs it.
const TABLE: [[&str; 3]; 4] = [
    ["Stage", "Budget", "What a word costs it"],
    ["Layout", "1 ms", "the paragraph whose text changed"],
    ["Display list", "1 ms", "the runs of that paragraph"],
    ["Encoding", "1 ms", "the glyphs of the frame"],
];

/// A piece of a paragraph: words set as the paragraph is, or set apart from it.
#[derive(Clone, Copy, Debug)]
enum Span {
    Plain(&'static str),
    Strong(&'static str),
    Emphasis(&'static str),
    Code(&'static str),
    Link(&'static str),
}

/// An item of a list: its words, then the items of the list it holds.
#[derive(Clone, Copy, Debug)]
struct Item {
    words: &'static [Span],
    items: &'static [&'static [Span]],
}

/// The first `count` words of [`STREAMED_ANSWER`]; the whole answer for as many words as it
/// has, or more.
pub fn streamed_words(count: usize) -> &'static str {
    if count == 0 {
        return "";
    }
    STREAMED_ANSWER
        .match_indices(' ')
        .nth(count - 1)
        .map_or(STREAMED_ANSWER, |(end, _)| &STREAMED_ANSWER[..end])
}

/// A chat answer as an assistant sets it: a heading, paragraphs with bold, italic and code
/// words and links among plain ones, a code block, a quote, a list whose item holds a list, and
/// a table on a grid, under the line its links write to. The last paragraph grows a word at a
/// time until the answer is whole. The whole answer may be selected and copied.
pub(crate) fn mount(mount: &mut Mount<'_>, work: &PageWork) -> ElementId {
    let status = mount.runtime().signal(String::from(NO_LINK_PRESSED));
    let streamed = mount.runtime().signal(String::new());
    start_streaming(mount, work, streamed);
    let status_line = mount.text(status).class(CLASSES.answer_status).id();
    let text = ScrollView::new(move |mount| answer_text(mount, status, streamed))
        .label("Answer")
        .mount(mount);
    mount
        .element()
        .class(CLASSES.answer)
        .child(status_line)
        .child(text)
        .id()
}

fn answer_text(mount: &mut Mount<'_>, status: Signal<String>, streamed: Signal<String>) -> ElementId {
    let heading = mount.text(HEADING).class(CLASSES.answer_heading).id();
    let inline_paragraph = paragraph(mount, &INLINE_PARAGRAPH, status);
    let link_paragraph = paragraph(mount, &LINK_PARAGRAPH, status);
    let code = mount.text(CODE_BLOCK).id();
    let code_block = holding(mount, CLASSES.answer_code_block, &[code]);
    let quote_words = spans(mount, &QUOTE, status);
    let quote = holding(mount, CLASSES.answer_quote, &quote_words);
    let list = list(mount, &LIST, status);
    let table = table(mount);
    let streamed_words = mount.text(streamed).class(CLASSES.answer_streamed).id();
    let last_paragraph = holding(mount, CLASSES.answer_paragraph, &[streamed_words]);
    holding(
        mount,
        CLASSES.answer_text,
        &[
            heading,
            inline_paragraph,
            link_paragraph,
            code_block,
            quote,
            list,
            table,
            last_paragraph,
        ],
    )
}

fn paragraph(mount: &mut Mount<'_>, words: &[Span], status: Signal<String>) -> ElementId {
    let spans = spans(mount, words, status);
    holding(mount, CLASSES.answer_paragraph, &spans)
}

/// The inline elements of `words`, in order.
fn spans(mount: &mut Mount<'_>, words: &[Span], status: Signal<String>) -> Vec<ElementId> {
    words
        .iter()
        .map(|span| match *span {
            Span::Plain(words) => mount.text(words).class(CLASSES.answer_words).id(),
            Span::Strong(words) => mount.text(words).class(CLASSES.answer_strong).id(),
            Span::Emphasis(words) => mount.text(words).class(CLASSES.answer_emphasis).id(),
            Span::Code(words) => {
                let text = mount.text(words).class(CLASSES.answer_words).id();
                holding(mount, CLASSES.answer_code, &[text])
            }
            Span::Link(words) => link(mount, words, status),
        })
        .collect()
}

/// A link: a press on it, or the click of an assistive technology, names it on the status line.
fn link(mount: &mut Mount<'_>, words: &'static str, status: Signal<String>) -> ElementId {
    let text = mount.text(words).class(CLASSES.answer_words).id();
    mount
        .element()
        .class(CLASSES.answer_link)
        .accessible_role(Role::Link)
        .accessible_name(words)
        .accessible_actions(AccessibleActions::CLICK)
        .on_event(move |runtime, event| {
            if !opens_link(event) {
                return Propagation::Continue;
            }
            runtime.set(status, format!("Opened {words}"));
            Propagation::Stop
        })
        .child(text)
        .id()
}

fn opens_link(event: &ElementEvent<'_>) -> bool {
    match event {
        ElementEvent::Pointer(pointer) => matches!(pointer.kind, PointerEventKind::Clicked { .. }),
        ElementEvent::Accessibility(action) => *action == AccessibilityAction::Click,
        ElementEvent::Key(_) | ElementEvent::TextChanged(_) | ElementEvent::Drag(_) | ElementEvent::DragEnded(_) => {
            false
        }
    }
}

/// A list of items, each its words and then the list it holds, if it holds one.
fn list(mount: &mut Mount<'_>, items: &[Item], status: Signal<String>) -> ElementId {
    let items: Vec<ElementId> = items
        .iter()
        .map(|item| {
            let mut children = spans(mount, item.words, status);
            if !item.items.is_empty() {
                let nested = item
                    .items
                    .iter()
                    .copied()
                    .map(|words| Item { words, items: &[] })
                    .collect::<Vec<_>>();
                children.push(list(mount, &nested, status));
            }
            holding(mount, CLASSES.answer_item, &children)
        })
        .collect();
    holding(mount, CLASSES.answer_list, &items)
}

/// The table on a grid: a cell for every word of [`TABLE`], row by row.
fn table(mount: &mut Mount<'_>) -> ElementId {
    let cells: Vec<ElementId> = TABLE
        .iter()
        .enumerate()
        .flat_map(|(row, cells)| cells.iter().map(move |cell| (row == 0, *cell)))
        .map(|(is_head, words)| {
            let text = mount.text(words).id();
            let class = if is_head {
                CLASSES.answer_head
            } else {
                CLASSES.answer_cell
            };
            holding(mount, class, &[text])
        })
        .collect();
    holding(mount, CLASSES.answer_table, &cells)
}

/// An element of `class` that holds `children`, in order.
fn holding(mount: &mut Mount<'_>, class: Class, children: &[ElementId]) -> ElementId {
    let mut element = mount.element();
    element.class(class);
    for child in children {
        element.child(*child);
    }
    element.id()
}

/// Grows `streamed` into [`STREAMED_ANSWER`] a word at a time, until it is whole or the page
/// goes. A page mounted without an application does not grow it.
fn start_streaming(mount: &mut Mount<'_>, work: &PageWork, streamed: Signal<String>) {
    let streaming = mount.runtime().signal(None::<Timer>);
    let mut words = 0;
    let timer = work.every(WORD_INTERVAL, move |runtime| {
        words += 1;
        let prefix = streamed_words(words);
        runtime.update(streamed, |text| {
            text.clear();
            text.push_str(prefix);
        });
        if prefix.len() == STREAMED_ANSWER.len() {
            runtime.set(streaming, None);
        }
    });
    mount.runtime().set(streaming, timer);
}
