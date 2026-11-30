//! Telling a quick click of the wheel's mouse button from a hold.
//!
//! The platform's mouse hook holds the button's press back from apps and
//! reports it here. Let go before the threshold, it was a click, which the
//! hook then sends on to the app under the pointer. Still down at the
//! threshold, the wheel opens, and letting go chooses what's under the
//! pointer. Time comes in as `now`, so this is tested without a clock.

use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// The button is up, or down but left to the app.
    Idle,
    /// Held back since then, not yet for long enough.
    Pressed(Instant),
    /// Held for long enough: the wheel is open.
    Holding,
}

/// What letting go of the button turned out to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    /// Its press was left to the app, so the release is too.
    Untracked,
    /// A quick click: send it on to the app.
    Click,
    /// The end of a hold: the wheel chooses what's under the pointer.
    Choose,
}

/// What the timer does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poll {
    /// Nothing to wait for.
    Idle,
    /// Ask again at this time.
    Until(Instant),
    /// The button was held for long enough: open the wheel.
    Open,
}

#[derive(Debug)]
pub struct HoldDetector {
    threshold: Duration,
    state: State,
}

impl HoldDetector {
    pub fn new(threshold: Duration) -> Self {
        Self {
            threshold,
            state: State::Idle,
        }
    }

    /// Use `threshold` from the next press on. A press under way is
    /// forgotten, so its release goes to the app.
    pub fn set_threshold(&mut self, threshold: Duration) {
        self.threshold = threshold;
        self.state = State::Idle;
    }

    /// The button went down and was held back from apps.
    pub fn press(&mut self, now: Instant) {
        self.state = State::Pressed(now);
    }

    /// The button went down and was left to the app (triggers paused, a
    /// full-screen app in front, the wheel already open). Its release is
    /// the app's too.
    pub fn pass(&mut self) {
        self.state = State::Idle;
    }

    pub fn release(&mut self) -> Release {
        let release = match self.state {
            State::Idle => Release::Untracked,
            State::Pressed(_) => Release::Click,
            State::Holding => Release::Choose,
        };
        self.state = State::Idle;
        release
    }

    /// Whether the press has now lasted long enough to open the wheel, and
    /// if not, when to ask again.
    pub fn poll(&mut self, now: Instant) -> Poll {
        let State::Pressed(since) = self.state else {
            return Poll::Idle;
        };
        let due = since + self.threshold;
        if now < due {
            return Poll::Until(due);
        }
        self.state = State::Holding;
        Poll::Open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: Duration = Duration::from_millis(250);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_quick_release_is_a_click() {
        let start = Instant::now();
        let mut detector = HoldDetector::new(THRESHOLD);
        detector.press(start);
        assert_eq!(detector.poll(start + ms(100)), Poll::Until(start + THRESHOLD));
        assert_eq!(detector.release(), Release::Click);
        assert_eq!(detector.poll(start + ms(300)), Poll::Idle);
    }

    #[test]
    fn holding_past_the_threshold_opens_the_wheel_and_letting_go_chooses() {
        let start = Instant::now();
        let mut detector = HoldDetector::new(THRESHOLD);
        detector.press(start);
        assert_eq!(detector.poll(start + THRESHOLD), Poll::Open);
        // It opens once, however often the timer asks.
        assert_eq!(detector.poll(start + ms(400)), Poll::Idle);
        assert_eq!(detector.release(), Release::Choose);
    }

    #[test]
    fn a_timer_that_wakes_early_waits_again() {
        let start = Instant::now();
        let mut detector = HoldDetector::new(THRESHOLD);
        detector.press(start);
        assert_eq!(detector.poll(start + ms(249)), Poll::Until(start + THRESHOLD));
        assert_eq!(detector.poll(start + ms(251)), Poll::Open);
    }

    #[test]
    fn a_stale_timer_waits_for_the_newer_press() {
        let start = Instant::now();
        let mut detector = HoldDetector::new(THRESHOLD);
        detector.press(start);
        assert_eq!(detector.release(), Release::Click);
        detector.press(start + ms(200));
        // The first press's timer fires; the second press isn't due yet.
        assert_eq!(detector.poll(start + THRESHOLD), Poll::Until(start + ms(450)));
    }

    #[test]
    fn a_press_left_to_the_app_leaves_its_release_too() {
        let mut detector = HoldDetector::new(THRESHOLD);
        detector.pass();
        assert_eq!(detector.release(), Release::Untracked);
    }

    #[test]
    fn a_release_without_a_press_is_untracked() {
        let mut detector = HoldDetector::new(THRESHOLD);
        assert_eq!(detector.release(), Release::Untracked);
    }

    #[test]
    fn passing_a_press_while_the_wheel_is_open_forgets_the_hold() {
        // The release that ended a hold went missing; the next press, left
        // to the app, mustn't have its release held back.
        let start = Instant::now();
        let mut detector = HoldDetector::new(THRESHOLD);
        detector.press(start);
        assert_eq!(detector.poll(start + THRESHOLD), Poll::Open);
        detector.pass();
        assert_eq!(detector.release(), Release::Untracked);
    }

    #[test]
    fn a_new_threshold_forgets_the_press_under_way() {
        let start = Instant::now();
        let mut detector = HoldDetector::new(THRESHOLD);
        detector.press(start);
        detector.set_threshold(ms(500));
        assert_eq!(detector.poll(start + ms(600)), Poll::Idle);
        assert_eq!(detector.release(), Release::Untracked);
        detector.press(start + ms(1000));
        assert_eq!(detector.poll(start + ms(1400)), Poll::Until(start + ms(1500)));
    }
}
