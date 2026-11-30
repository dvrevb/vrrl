//! Holding a mouse button opens the wheel. A quick click still reaches the
//! app under the pointer; holding opens the wheel at the pointer, and
//! letting go chooses what's under it.
//!
//! The platform's `MouseHook` reports the button on its own thread, and the
//! sink decides at once whether to hold each event back (`core::hold`).
//! Everything slower (opening the wheel, passing a click on) happens on a
//! timer thread, asleep until the button goes down.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::core::config::{ConfigState, HOLD_MILLISECONDS, Settings};
use crate::core::hold::{HoldDetector, Poll, Release};
use crate::core::model::MouseButton;
use crate::core::triggers::TriggerState;
use crate::platform::{HoldSink, Platform, lock};
use crate::{actions, wheel};

/// Managed when the platform has a mouse hook.
pub struct MouseHold {
    shared: Arc<Shared>,
}

struct Shared {
    detector: Mutex<HoldDetector>,
    pause_in_fullscreen: AtomicBool,
    jobs: Sender<Job>,
}

/// Work the hook's thread hands to the timer thread.
enum Job {
    /// A press was held back: time it.
    Time,
    /// Pass this quick click on to the app under the pointer.
    Click(MouseButton),
    /// A hold ended: the wheel chooses what's under the pointer.
    Choose,
}

/// Start the timer thread and watch the button the config chooses.
pub fn start(app: &AppHandle) {
    if app.state::<Platform>().mouse_hook.is_none() {
        return;
    }
    let settings = app.state::<ConfigState>().config().settings;
    let (jobs, queue) = mpsc::channel();
    let shared = Arc::new(Shared {
        detector: Mutex::new(HoldDetector::new(threshold(&settings))),
        pause_in_fullscreen: AtomicBool::new(settings.pause_in_fullscreen),
        jobs,
    });
    let timer = {
        let app = app.clone();
        let shared = shared.clone();
        move || run_timer(&app, &shared, &queue)
    };
    if let Err(e) = std::thread::Builder::new().name("mouse-hold".into()).spawn(timer) {
        log::error!("Couldn't start the mouse hold timer: {e}");
        return;
    }
    app.manage(MouseHold { shared });
    apply(app, &settings);
}

/// Watch the button `settings` choose, with their timing. Settings saving
/// calls this too.
pub fn apply(app: &AppHandle, settings: &Settings) {
    let platform = app.state::<Platform>();
    let (Some(hook), Some(hold)) = (&platform.mouse_hook, app.try_state::<MouseHold>()) else {
        return;
    };
    lock(&hold.shared.detector).set_threshold(threshold(settings));
    hold.shared
        .pause_in_fullscreen
        .store(settings.pause_in_fullscreen, Ordering::Relaxed);
    let button = settings.mouse_button;
    let sink = match button {
        Some(button) => sink(app, &hold.shared, button),
        None => Arc::new(|_| false),
    };
    match hook.watch(button, sink) {
        Ok(()) => {
            if let Some(button) = button {
                log::info!("Holding the {button:?} mouse button opens the wheel.");
            }
        }
        Err(e) => {
            log::warn!("Couldn't watch the mouse: {e:#}");
            actions::notify(app, "vrrl can't watch the mouse button", &format!("{e:#}"));
        }
    }
}

fn threshold(settings: &Settings) -> Duration {
    let ms = settings
        .hold_milliseconds
        .clamp(*HOLD_MILLISECONDS.start(), *HOLD_MILLISECONDS.end());
    Duration::from_millis(u64::from(ms))
}

/// What the hook asks about each press and release of `button`. Runs on
/// the hook's thread, so it only decides and hands the work on.
fn sink(app: &AppHandle, shared: &Arc<Shared>, button: MouseButton) -> HoldSink {
    let app = app.clone();
    let shared = shared.clone();
    Arc::new(move |pressed| {
        if pressed {
            let take = may_open(&app, &shared);
            let mut detector = lock(&shared.detector);
            if !take {
                detector.pass();
                return false;
            }
            detector.press(Instant::now());
            let _ = shared.jobs.send(Job::Time);
            return true;
        }
        let release = lock(&shared.detector).release();
        let job = match release {
            Release::Untracked => return false,
            Release::Click => Job::Click(button),
            Release::Choose => Job::Choose,
        };
        let _ = shared.jobs.send(job);
        true
    })
}

/// Whether a press may open the wheel. If not, it's left to the app.
fn may_open(app: &AppHandle, shared: &Shared) -> bool {
    if app.state::<TriggerState>().is_paused() || wheel::is_shown(app) {
        return false;
    }
    let platform = app.state::<Platform>();
    let fullscreen = || platform.mouse_hook.as_ref().is_some_and(|hook| hook.fullscreen_in_front());
    !(shared.pause_in_fullscreen.load(Ordering::Relaxed) && fullscreen())
}

/// Sleeps until the hook hands it something, then opens the wheel once the
/// press has lasted long enough, or passes a quick click on.
fn run_timer(app: &AppHandle, shared: &Shared, queue: &Receiver<Job>) {
    let mut due: Option<Instant> = None;
    loop {
        let job = match due {
            None => match queue.recv() {
                Ok(job) => Some(job),
                Err(_) => return,
            },
            Some(at) => match queue.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(job) => Some(job),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
        };
        match job {
            Some(Job::Click(button)) => click(app, button),
            Some(Job::Choose) => wheel::released(app),
            Some(Job::Time) | None => {}
        }
        let poll = lock(&shared.detector).poll(Instant::now());
        due = match poll {
            Poll::Idle => None,
            Poll::Until(at) => Some(at),
            Poll::Open => {
                open(app);
                None
            }
        };
    }
}

fn open(app: &AppHandle) {
    wheel::open(app);
    if let Some(hook) = &app.state::<Platform>().mouse_hook {
        hook.holding();
    }
}

fn click(app: &AppHandle, button: MouseButton) {
    if let Some(hook) = &app.state::<Platform>().mouse_hook
        && let Err(e) = hook.click(button)
    {
        log::warn!("Couldn't pass the {button:?} click on: {e:#}");
    }
}
