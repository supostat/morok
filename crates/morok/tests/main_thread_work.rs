mod support;

use std::cell::Cell;
use std::ops::RangeInclusive;
use std::process::ExitCode;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use morok::{Application, MainSender, Styles};
use objc2_foundation::{NSDate, NSRunLoop};
use support::Expectations;

const THREADS: usize = 3;
const MESSAGES_PER_THREAD: usize = 100;
/// How long the test waits at most for every message to arrive.
const ARRIVING: Duration = Duration::from_secs(5);
/// How long the main run loop turns between two looks at what arrived.
const ONE_TURN: Duration = Duration::from_millis(50);
const ONCE_DELAY: Duration = Duration::from_millis(300);
const REPEAT_INTERVAL: Duration = Duration::from_millis(100);
const ONE_SECOND: Duration = Duration::from_secs(1);
/// A repeating timer of 100 ms runs ten times in a second on an idle machine. Window tests run
/// beside builds, so the lower bound is loose; how precisely time is kept shows in the once
/// timer, which may not run early.
const REPEATS_IN_A_SECOND: RangeInclusive<usize> = 5..=11;
/// Long enough for a cancelled timer to have run, had it not been cancelled.
const AFTER_CANCELLING: Duration = Duration::from_millis(400);

fn main() -> ExitCode {
    let application = Application::new(Styles::of_kit()).expect("the renderer is created");
    let mut expectations = Expectations::default();

    messages_from_threads_arrive_in_order(&application, &mut expectations);
    a_once_timer_runs_once_and_not_early(&application, &mut expectations);
    a_repeating_timer_repeats_until_dropped(&application, &mut expectations);
    a_dropped_timer_never_runs(&application, &mut expectations);
    a_message_after_the_application_is_gone_arrives_at_no_one(application, &mut expectations);

    expectations.report("main thread work")
}

fn messages_from_threads_arrive_in_order(application: &Application, expectations: &mut Expectations) {
    let received = application.update(|runtime| runtime.signal(Vec::<(usize, usize)>::new()));
    let sender = application.main_sender(move |runtime, message: (usize, usize)| {
        runtime.update(received, |messages| messages.push(message));
    });
    let workers: Vec<_> = (0..THREADS)
        .map(|thread_number| {
            let sender = sender.clone();
            thread::spawn(move || {
                for index in 0..MESSAGES_PER_THREAD {
                    sender.send((thread_number, index));
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("a sending thread finishes");
    }

    let deadline = Instant::now() + ARRIVING;
    while application.update(|runtime| runtime.with(received, Vec::len)) < THREADS * MESSAGES_PER_THREAD
        && Instant::now() < deadline
    {
        application.run_for(ONE_TURN);
    }
    let messages = application.update(|runtime| runtime.get(received));
    expectations.expect(
        messages.len() == THREADS * MESSAGES_PER_THREAD,
        "every message the threads sent reaches the receiver",
        &format!("{} of {}", messages.len(), THREADS * MESSAGES_PER_THREAD),
    );
    for thread_number in 0..THREADS {
        let order: Vec<usize> = messages
            .iter()
            .filter(|(sender_thread, _)| *sender_thread == thread_number)
            .map(|(_, index)| *index)
            .collect();
        expectations.expect(
            order == (0..MESSAGES_PER_THREAD).collect::<Vec<_>>(),
            "the messages of one thread arrive in the order it sent them",
            &format!("thread {thread_number}: {order:?}"),
        );
    }
}

fn a_once_timer_runs_once_and_not_early(application: &Application, expectations: &mut Expectations) {
    let runs = Rc::new(Cell::new(0));
    let ran_after = Rc::new(Cell::new(Duration::ZERO));
    let started = Instant::now();
    let counting = Rc::clone(&runs);
    let timing = Rc::clone(&ran_after);
    let _timer = application.after(ONCE_DELAY, move || {
        counting.set(counting.get() + 1);
        timing.set(started.elapsed());
    });
    application.run_for(ONE_SECOND);
    expectations.expect(
        runs.get() == 1,
        "a once timer runs once",
        &format!("{} runs", runs.get()),
    );
    expectations.expect(
        ran_after.get() >= ONCE_DELAY,
        "a once timer does not run before its delay",
        &format!("ran after {:?}", ran_after.get()),
    );
}

fn a_repeating_timer_repeats_until_dropped(application: &Application, expectations: &mut Expectations) {
    let runs = Rc::new(Cell::new(0));
    let counting = Rc::clone(&runs);
    let timer = application.every(REPEAT_INTERVAL, move || counting.set(counting.get() + 1));
    application.run_for(ONE_SECOND);
    drop(timer);
    let runs_in_a_second = runs.get();
    expectations.expect(
        REPEATS_IN_A_SECOND.contains(&runs_in_a_second),
        "a repeating timer of 100 ms runs from 5 to 11 times in a second",
        &format!("{runs_in_a_second} runs"),
    );
    application.run_for(AFTER_CANCELLING);
    expectations.expect(
        runs.get() == runs_in_a_second,
        "a repeating timer stops once dropped",
        &format!("{} runs after it was dropped", runs.get() - runs_in_a_second),
    );
}

fn a_dropped_timer_never_runs(application: &Application, expectations: &mut Expectations) {
    let runs = Rc::new(Cell::new(0));
    let once = Rc::clone(&runs);
    drop(application.after(REPEAT_INTERVAL, move || once.set(once.get() + 1)));
    let repeating = Rc::clone(&runs);
    drop(application.every(REPEAT_INTERVAL, move || repeating.set(repeating.get() + 1)));
    application.run_for(AFTER_CANCELLING);
    expectations.expect(
        runs.get() == 0,
        "a timer dropped before its time never runs",
        &format!("{} runs", runs.get()),
    );
}

/// The application is dropped with its every handle; the test then turns the main run loop
/// itself. A message sent before shows that the receiver is reached at all.
fn a_message_after_the_application_is_gone_arrives_at_no_one(
    application: Application,
    expectations: &mut Expectations,
) {
    let calls = Rc::new(Cell::new(0));
    let counting = Rc::clone(&calls);
    let sender = application.main_sender(move |_, (): ()| counting.set(counting.get() + 1));
    send_from_another_thread(&sender);
    application.run_for(ONE_SECOND);
    expectations.expect(
        calls.get() == 1,
        "a message reaches the receiver while the application lives",
        &format!("{} calls", calls.get()),
    );

    drop(application);
    send_from_another_thread(&sender);
    NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(ONE_SECOND.as_secs_f64()));
    expectations.expect(
        calls.get() == 1,
        "a message sent after the application is gone arrives at no one",
        &format!("{} calls", calls.get()),
    );
}

fn send_from_another_thread(sender: &MainSender<()>) {
    let sender = sender.clone();
    thread::spawn(move || sender.send(()))
        .join()
        .expect("the sending thread finishes");
}
