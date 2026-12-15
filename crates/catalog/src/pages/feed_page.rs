use std::iter;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use morok::MainSender;
use morok::components::view::Mount;
use morok::components::{Button, RowStack, SplitPane, SplitView};
use morok::core::ElementId;
use morok::reactive::Signal;

use crate::page_work::{PageWork, keep_while_shown};
use crate::styles::CLASSES;
use crate::thread_stop::ThreadStop;

/// The messages of the feed, the last of them the answer that streams in.
pub const MESSAGES: usize = 2_000;
/// The threads beside the feed before the user starts one.
pub const THREADS: usize = 500;
/// The message the button over the feed scrolls to.
pub const ASKED_MESSAGE: usize = 1_000;
/// How many words the answer streams in.
const ANSWER_WORDS: usize = 400;
/// How long the thread that streams the answer waits before each word.
const WORD_INTERVAL: Duration = Duration::from_millis(30);
/// About how many words a line of a message holds at the width the feed opens at.
const WORDS_PER_LINE: usize = 12;
/// The most lines a message runs to at that width.
const LONGEST_MESSAGE_LINES: usize = 300;
/// One message in so many runs long; the others take a line or two.
const LONG_MESSAGE_EVERY: usize = 10;
/// A prime that spreads the lengths of the long messages over their range.
const LENGTH_SPREAD: usize = 7_919;
/// The words of the preview of a thread: fewer than a line of the narrowest pane holds.
const PREVIEW_WORDS: usize = 4;
/// The heights the lists count a row at before it is built: a message of two lines, a thread
/// of one.
const MESSAGE_ESTIMATE: f32 = 72.0;
const THREAD_ESTIMATE: f32 = 36.0;
const THREAD_PANE_WIDTH: f32 = 280.0;
const THREAD_PANE_LIMITS: RangeInclusive<f32> = 220.0..=420.0;
const WORDS: [&str; 24] = [
    "the", "layout", "of", "every", "row", "follows", "its", "text", "and", "a", "list", "keeps", "what", "you",
    "read", "in", "place", "while", "answers", "stream", "on", "below", "wrapping", "again",
];

/// A message of the feed.
#[derive(Clone, Debug)]
struct Message {
    /// Tells the message apart, counted from 1.
    number: usize,
    text: MessageText,
}

/// What a message says: written words, made only when its row is built, or the words of the
/// answer as they stream in.
#[derive(Clone, Debug)]
enum MessageText {
    Written { words: usize },
    Streamed(Signal<String>),
}

/// A thread of the list beside the feed, counted from 1; the threads the user starts count on.
#[derive(Clone, Copy, Debug)]
struct Thread {
    number: usize,
}

/// A chat as an assistant shows it: the threads beside the feed of the open one. The feed holds
/// two thousand messages, from a line to three hundred lines each, and follows its end while a
/// thread of the page streams an answer into the last of them; «Message 1000» scrolls to that
/// message. «New thread» starts a thread at the top of the list. Both lists build the rows near
/// their view alone, and hold the row in view in place as rows change their height or come.
pub(crate) fn mount(mount: &mut Mount<'_>, work: &PageWork) -> ElementId {
    let thread_pane_width = mount.runtime().signal(THREAD_PANE_WIDTH);
    let work = work.clone();
    mount
        .element()
        .class(CLASSES.chat)
        .children(|mount| {
            [SplitView::new()
                .pane(SplitPane::sized(thread_pane_width, THREAD_PANE_LIMITS, threads_pane))
                .flexible(move |mount| feed_pane(mount, &work))
                .label("Chat")
                .mount(mount)]
        })
        .id()
}

/// The threads, the newest first, under the button that starts one.
fn threads_pane(mount: &mut Mount<'_>) -> ElementId {
    let threads = mount
        .runtime()
        .signal((1..=THREADS).map(|number| Thread { number }).collect::<Vec<_>>());
    pane(
        mount,
        |mount| {
            Button::new("New thread")
                .on_press(move |runtime| {
                    runtime.update(threads, |threads| {
                        let number = threads.len() + 1;
                        threads.insert(0, Thread { number });
                    });
                })
                .mount(mount)
        },
        |mount| {
            RowStack::new(
                threads,
                |thread: &Thread| thread.number,
                THREAD_ESTIMATE,
                |mount, thread| thread_row(mount, *thread),
            )
            .label("Threads")
            .mount(mount)
        },
    )
}

/// The messages of the open thread under the button that scrolls to «Message 1000».
fn feed_pane(mount: &mut Mount<'_>, work: &PageWork) -> ElementId {
    let answer = mount.runtime().signal(String::new());
    let asked = mount.runtime().signal(None::<usize>);
    start_answering(mount, work, answer);
    let messages = (1..MESSAGES)
        .map(written_message)
        .chain(iter::once(Message {
            number: MESSAGES,
            text: MessageText::Streamed(answer),
        }))
        .collect::<Vec<_>>();
    pane(
        mount,
        |mount| {
            Button::new(format!("Message {ASKED_MESSAGE}"))
                .on_press(move |runtime| runtime.set(asked, Some(ASKED_MESSAGE)))
                .mount(mount)
        },
        |mount| {
            RowStack::new(
                messages,
                |message: &Message| message.number,
                MESSAGE_ESTIMATE,
                message_row,
            )
            .follows_end()
            .scroll_to(asked)
            .label("Messages")
            .mount(mount)
        },
    )
}

/// A pane of the chat: a bar with the button `button` builds over the list `list` builds.
fn pane(
    mount: &mut Mount<'_>,
    button: impl FnOnce(&mut Mount<'_>) -> ElementId,
    list: impl FnOnce(&mut Mount<'_>) -> ElementId,
) -> ElementId {
    mount
        .element()
        .class(CLASSES.chat_pane)
        .children(|mount| {
            [
                mount
                    .element()
                    .class(CLASSES.chat_bar)
                    .children(|mount| [button(mount)])
                    .id(),
                list(mount),
            ]
        })
        .id()
}

/// A message that runs to a line or two, or, one in ten, to as many as three hundred.
fn written_message(number: usize) -> Message {
    let lines = if number.is_multiple_of(LONG_MESSAGE_EVERY) {
        1 + number * LENGTH_SPREAD % LONGEST_MESSAGE_LINES
    } else {
        1 + number % 2
    };
    Message {
        number,
        text: MessageText::Written {
            words: lines * WORDS_PER_LINE - WORDS_PER_LINE / 2,
        },
    }
}

/// A message: who wrote it over what it says.
fn message_row(mount: &mut Mount<'_>, message: &Message) -> ElementId {
    mount
        .element()
        .class(CLASSES.message)
        .children(|mount| {
            [
                mount
                    .text(format!("Message {}", message.number))
                    .class(CLASSES.message_author)
                    .id(),
                match message.text {
                    MessageText::Written { words } => mount.text(written_words(message.number, words)),
                    MessageText::Streamed(answer) => mount.text(answer),
                }
                .class(CLASSES.message_text)
                .id(),
            ]
        })
        .id()
}

/// A thread: its title, over the start of its last message for every other thread.
fn thread_row(mount: &mut Mount<'_>, thread: Thread) -> ElementId {
    let shows_preview = !thread.number.is_multiple_of(2);
    mount
        .element()
        .class(CLASSES.thread_row)
        .children(|mount| {
            let title = mount
                .text(format!("Thread {}", thread.number))
                .class(CLASSES.thread_title)
                .id();
            let preview = shows_preview.then(|| {
                mount
                    .text(written_words(thread.number, PREVIEW_WORDS))
                    .class(CLASSES.thread_preview)
                    .id()
            });
            iter::once(title).chain(preview)
        })
        .id()
}

/// `count` words as a sentence, the same for the same `seed`.
fn written_words(seed: usize, count: usize) -> String {
    let mut text = (0..count).map(|index| word(seed, index)).collect::<Vec<_>>().join(" ");
    text.push('.');
    text
}

/// The word at `index` of the text of `seed`.
fn word(seed: usize, index: usize) -> &'static str {
    WORDS[(seed + index * index) % WORDS.len()]
}

/// Streams the answer into `answer` word by word from a thread of its own, until it is whole or
/// the page goes.
fn start_answering(mount: &mut Mount<'_>, work: &PageWork, answer: Signal<String>) {
    let stop = ThreadStop::default();
    let page_went = stop.flag();
    let sender = work
        .sender(move |runtime, word: &'static str| {
            if !page_went.load(Ordering::Relaxed) {
                runtime.update(answer, |answer| {
                    if !answer.is_empty() {
                        answer.push(' ');
                    }
                    answer.push_str(word);
                });
            }
        })
        .expect("a page streams its answer only in a window of a catalog that lives");
    let stopped = stop.flag();
    thread::Builder::new()
        .name(String::from("catalog answer"))
        .spawn(move || stream_answer(&sender, &stopped))
        .expect("the system starts the thread that streams the answer");
    keep_while_shown(mount, stop);
}

fn stream_answer(sender: &MainSender<&'static str>, stopped: &AtomicBool) {
    for index in 0..ANSWER_WORDS {
        thread::sleep(WORD_INTERVAL);
        if stopped.load(Ordering::Relaxed) {
            return;
        }
        sender.send(word(MESSAGES, index));
    }
}
