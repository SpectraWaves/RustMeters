use std::time::{Duration, Instant};
use winit::event_loop::ControlFlow;

/// All deadlines belong to the window thread. Audio cadence is independent.
#[derive(Default)]
pub struct Scheduler {
    pub next: Option<Instant>,
    pub hidden: bool,
}

impl Scheduler {
    pub fn after_draw(&mut self, start: Instant, fps: u32, live: bool, egui_delay: Duration) {
        let repaint = Instant::now().checked_add(egui_delay);
        self.next = if live {
            Some(start + Duration::from_secs_f64(1. / fps as f64))
        } else {
            repaint
        };
    }

    pub fn wait(&self, exit: Option<Instant>) -> ControlFlow {
        let next = if self.hidden { None } else { self.next };
        next.into_iter()
            .chain(exit)
            .min()
            .map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn static_is_idle_and_minimized_only_waits_for_exit() {
        let mut scheduler = Scheduler::default();
        let now = Instant::now();
        scheduler.after_draw(now, 60, false, Duration::MAX);
        assert_eq!(scheduler.wait(None), ControlFlow::Wait);
        scheduler.after_draw(now, 60, true, Duration::MAX);
        assert!(matches!(scheduler.wait(None),ControlFlow::WaitUntil(t) if t>now));
        scheduler.hidden = true;
        assert_eq!(scheduler.wait(None), ControlFlow::Wait);
        assert_eq!(scheduler.wait(Some(now)), ControlFlow::WaitUntil(now));
    }
}
