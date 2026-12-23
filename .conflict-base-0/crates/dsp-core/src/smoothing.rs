use crate::DB_FLOOR;

/// Attack and release in dB, timed by the hop duration. Holds fall at
/// 24 dB/s after expiry and never drop below the current trace.
pub struct SpectrumDisplay {
    smoothed: Vec<f32>,
    peaks: Vec<f32>,
    remaining_ms: Vec<f32>,
    initialized: bool,
    attack_ms: f32,
    release_ms: f32,
    hold_ms: f32,
}

fn weight(dt_ms: f32, tau_ms: f32) -> f32 {
    if tau_ms <= 0. {
        1.
    } else {
        -(-dt_ms / tau_ms).exp_m1()
    }
}

impl SpectrumDisplay {
    pub fn new(bins: usize, attack_ms: f32, release_ms: f32, hold_ms: f32) -> Self {
        Self {
            smoothed: vec![DB_FLOOR; bins],
            peaks: vec![DB_FLOOR; bins],
            remaining_ms: vec![0.; bins],
            initialized: false,
            attack_ms,
            release_ms,
            hold_ms,
        }
    }

    pub fn reset(&mut self) {
        self.initialized = false;
    }

    pub fn update(&mut self, raw: &[f32], dt_ms: f32) {
        if !self.initialized {
            self.smoothed.copy_from_slice(raw);
            self.peaks.copy_from_slice(raw);
            self.remaining_ms.fill(self.hold_ms);
            self.initialized = true;
            return;
        }
        let attack = weight(dt_ms, self.attack_ms);
        let release = weight(dt_ms, self.release_ms);
        for (i, &value) in raw.iter().enumerate() {
            let y = &mut self.smoothed[i];
            *y += (value - *y) * if value > *y { attack } else { release };
            let peak = &mut self.peaks[i];
            let remain = &mut self.remaining_ms[i];
            if value >= *peak || self.hold_ms == 0. {
                *peak = value;
                *remain = self.hold_ms;
            } else {
                let decay_ms = (dt_ms - *remain).max(0.);
                *remain = (*remain - dt_ms).max(0.);
                *peak = (*peak - decay_ms * 0.024).max(value).max(*y);
            }
        }
    }

    pub fn smoothed(&self) -> &[f32] {
        &self.smoothed
    }
    pub fn peaks(&self) -> &[f32] {
        &self.peaks
    }
}
