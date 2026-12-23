use crate::snapshot::POINTS;

const THRESHOLD: f32 = 0.01;

/// Arm below the negative threshold. Start at the next rising zero crossing
/// and require a positive excursion past the threshold before accepting it.
/// Retain the last completed sweep for 200 ms when the trigger goes away.
pub(crate) struct Scope {
    held: Vec<f32>,
    pending: Vec<f32>,
    samples: usize,
    armed: bool,
    confirmed: bool,
    holdoff: usize,
    age: usize,
    rate: usize,
}

impl Scope {
    pub fn new(rate: usize) -> Self {
        let samples = (rate / 50).min(POINTS);
        Self {
            held: Vec::with_capacity(samples),
            pending: Vec::with_capacity(samples),
            samples,
            rate,
            armed: false,
            confirmed: false,
            holdoff: 0,
            age: 0,
        }
    }

    pub fn reset(&mut self) {
        self.pending.clear();
        self.held.clear();
        self.armed = false;
        self.confirmed = false;
        self.holdoff = 0;
        self.age = 0;
    }

    pub fn push(&mut self, value: f32) {
        self.age = self.age.saturating_add(1);
        if self.holdoff > 0 {
            self.holdoff -= 1;
            return;
        }
        if self.pending.is_empty() {
            self.armed |= value <= -THRESHOLD;
            if !self.armed || value < 0. {
                return;
            }
            self.armed = false;
            self.confirmed = false;
        }
        if !self.confirmed && value < 0. {
            self.pending.clear();
            self.armed = true;
            return;
        }
        self.confirmed |= value >= THRESHOLD;
        self.pending.push(value);
        if self.pending.len() == self.samples {
            if self.confirmed {
                std::mem::swap(&mut self.held, &mut self.pending);
                self.age = 0;
                self.holdoff = self.rate / 200;
            }
            self.pending.clear();
        }
    }

    pub fn write(&self, dest: &mut Vec<f32>) -> bool {
        dest.clear();
        if self.age <= self.rate / 5 {
            dest.extend_from_slice(&self.held);
        }
        !dest.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::Scope;

    #[test]
    fn reject_chatter_then_observe_holdoff_and_timeout() {
        let mut scope = Scope::new(48000);
        let mut output = vec![];
        scope.push(-0.1);
        for _ in 0..1000 {
            scope.push(0.003);
            scope.push(-0.003);
        }
        assert!(!scope.write(&mut output));
        scope.push(-0.1);
        scope.push(0.);
        for _ in 1..960 {
            scope.push(0.1);
        }
        assert!(scope.write(&mut output));
        assert_eq!(output[0], 0.);
        // The one extra crossing is inside the holdoff interval.
        scope.push(-1.);
        for _ in 0..1000 {
            scope.push(1.);
        }
        assert!(scope.write(&mut output));
        assert_eq!(output[1], 0.1);
        for _ in 0..9600 {
            scope.push(0.);
        }
        assert!(!scope.write(&mut output));
    }
}
