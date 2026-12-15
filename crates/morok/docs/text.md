# Text

A text is an element of its own, `Mount::text`, and its words are what it holds. Text the user
edits lives in `TextField` and `TextArea` ([Components](components.md)); this chapter is about the
text an application shows: paragraphs of words set apart from one another, links, a selection
the user copies, and text that grows while it is read.

## A paragraph of inline elements

Two texts in one element are two boxes, one under the other. A text or a plain element with
`display: inline` lies instead on the lines of the block around it, and the inline children of a
block are one paragraph: they are shaped together and broken into lines across one another, each
in its own font, size, weight, style, color, spacing and decoration.

- An inline element holds texts and further inline elements. Its background, border and padding
  are drawn on each piece of a line it takes, and the pointer finds it, and `:hover` matches it,
  by those pieces: `ElementTree::inline_fragments` gives them.
- Only a text and a plain element can be inline. A child of a flex or grid container lays out as
  a block, so a paragraph is a block whose children are inline, and that block may itself be the
  item of a column.
- White space collapses across the texts of a paragraph as it does in CSS: a space at the end of
  one text and another at the start of the next are one space.
- A block among inline children — a list after the words of an item — stands under the words
  before it and over the words after it, and the words on each side are a paragraph of their own.

The classes of a paragraph as the catalog writes them:

```css
.words {
  display: inline;
}

.emphasis {
  display: inline;
  font-style: italic;
}

.code {
  display: inline;
  padding: 1px var(--space-1);
  font-family: var(--font-mono);
  background-color: var(--color-surface-sunken);
  border-radius: var(--radius-xs);
}

.link {
  display: inline;
  color: var(--color-accent);
  text-decoration: underline;
}

.link:hover {
  color: var(--color-accent-hover);
}
```

## Links

A link is an inline element with the role `Link`, a name and the click action, and a handler that
does what the link is for, on a click of the pointer and on the click of an assistive technology.
The same paragraph with inline declarations in place of classes:

```rust
use morok::components::view::{ElementEvent, Mount};
use morok::core::accesskit::Role;
use morok::core::{AccessibilityAction, AccessibleActions, ElementId, PointerEventKind, Propagation};
use morok::reactive::Signal;
use morok::style::{Declaration, Display, FontStyle, TextDecoration, UserSelect};

/// «Read the guide first, or open it.» on the lines of one paragraph that may be selected; the
/// link counts how often it was opened.
fn hint(mount: &mut Mount<'_>, opened: Signal<u32>) -> ElementId {
    let inline = || Declaration::Display(Display::Inline);
    mount
        .element()
        .inline(Declaration::UserSelect(UserSelect::Text))
        .children(|mount| {
            [
                mount.text("Read ").inline(inline()).id(),
                mount
                    .text("the guide")
                    .inline(inline())
                    .inline(Declaration::FontStyle(FontStyle::Italic))
                    .id(),
                mount.text(" first, or ").inline(inline()).id(),
                mount
                    .element()
                    .inline(inline())
                    .inline(Declaration::TextDecoration(TextDecoration::Underline))
                    .accessible_role(Role::Link)
                    .accessible_name("open it")
                    .accessible_actions(AccessibleActions::CLICK)
                    .on_event(move |runtime, event| {
                        let is_click = match event {
                            ElementEvent::Pointer(pointer) => matches!(pointer.kind, PointerEventKind::Clicked { .. }),
                            ElementEvent::Accessibility(action) => *action == AccessibilityAction::Click,
                            _ => false,
                        };
                        if !is_click {
                            return Propagation::Continue;
                        }
                        runtime.update(opened, |opened| *opened += 1);
                        Propagation::Stop
                    })
                    .children(|mount| [mount.text("open it").inline(inline()).id()])
                    .id(),
                mount.text(".").inline(inline()).id(),
            ]
        })
        .id()
}
```

## Selecting and copying

`user-select: text` lets the user select the texts of an element and of everything inside it;
`none`, the initial value, on an element inside takes its texts out. The selection belongs to the
region of the text it began in — the outermost element around that text whose texts may be
selected — and never leaves it.

- **The pointer.** A press puts the selection there, a drag carries its end along the texts and
  across the paragraphs of the region, two presses select a word and three a paragraph; a press
  with Shift moves the end.
- **The keys.** Shift with Left or Right moves the end by a character, Shift with Option by a
  word, Shift with Up or Down by a line; Command-A selects the whole region.
- **Copy.** Command-C, and the copy command the system sends, put the selection on the general
  pasteboard as plain text, a paragraph to a line.
- **The highlight** lies under the glyphs, in the `::selection` background of the text or of the
  nearest element around it that has one, else in the highlight of the kit. A selection that runs
  on past the end of a line highlights its line break too, as Chrome does.

A press on text the user edits, or focus that comes to it, clears the selection. A component that
drives the selection itself reaches it on the tree: `ElementTree::static_selection`,
`set_static_selection` and `clear_static_selection` take a `StaticSelection` from an anchor to a
head, each a `TextPlace` — a text and a byte of what it holds.

## Text that grows

A text bound to a signal follows it, as every property does
([Elements](elements.md#properties-a-value-or-a-signal)). When its words change, only its paragraph
is shaped and laid out again; the paragraphs around it keep what they had, and the boxes above it
stay where they were. That is how an answer streams in: a timer or a thread writes the next words
into the signal.

The page Answer of the catalog shows all of this: `crates/catalog/src/pages/answer_page.rs`, its
classes in `crates/catalog/styles/answer.css`, and `crates/catalog/tests/wire_rich_text.rs`, which
selects across its paragraphs, copies, presses a link and watches its last paragraph grow. The
scenario `stream-text` of the benchmarks grows that paragraph a word a frame against the budgets of
`crates/bench/budgets.toml`.
