use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Lock-free stereo channel routing from an arbitrary 1..=32 channel source
/// into the stereo metering bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelRouting {
    /// Zero-based physical channel index routed to Left bus.
    pub left: u8,
    /// Zero-based physical channel index routed to Right bus.
    pub right: u8,
    /// When true, sum routed L+R into mono `(L + R) * 0.5`.
    pub mono: bool,
}

impl Default for ChannelRouting {
    fn default() -> Self {
        Self {
            left: 0,
            right: 1,
            mono: false,
        }
    }
}

impl ChannelRouting {
    #[inline]
    pub fn pack(self) -> u32 {
        u32::from(self.left) | (u32::from(self.right) << 8) | (u32::from(self.mono) << 16)
    }

    #[inline]
    pub fn unpack(bits: u32) -> Self {
        Self {
            left: (bits & 0xff) as u8,
            right: ((bits >> 8) & 0xff) as u8,
            mono: ((bits >> 16) & 1) != 0,
        }
    }

    /// Resolve physical channel indices safely against `source_channels` (>= 1).
    #[inline]
    pub fn indices(self, source_channels: usize) -> (usize, usize) {
        let max = source_channels.saturating_sub(1);
        let l = (self.left as usize).min(max);
        let r = if source_channels <= 1 {
            l
        } else {
            (self.right as usize).min(max)
        };
        (l, r)
    }

    #[inline]
    pub fn apply_stereo(self, l: f32, r: f32) -> (f32, f32) {
        let out_l = match self.left {
            0 => l,
            _ => r,
        };
        let out_r = match self.right {
            0 => l,
            _ => r,
        };
        if self.mono {
            let m = (out_l + out_r) * 0.5;
            (m, m)
        } else {
            (out_l, out_r)
        }
    }
}

/// Atomic routing handle shared between UI control thread and RT audio callbacks.
#[derive(Debug)]
pub struct AtomicRouting(AtomicU32);

impl Default for AtomicRouting {
    fn default() -> Self {
        Self::new(ChannelRouting::default())
    }
}

impl AtomicRouting {
    pub fn new(initial: ChannelRouting) -> Self {
        Self(AtomicU32::new(initial.pack()))
    }

    #[inline]
    pub fn load(&self) -> ChannelRouting {
        ChannelRouting::unpack(self.0.load(Relaxed))
    }

    #[inline]
    pub fn store(&self, routing: ChannelRouting) {
        self.0.store(routing.pack(), Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_unpack_and_clamp_indices() {
        let r = ChannelRouting {
            left: 3,
            right: 7,
            mono: true,
        };
        let atom = AtomicRouting::new(r);
        assert_eq!(atom.load(), r);
        assert_eq!(r.indices(8), (3, 7));
        assert_eq!(r.indices(2), (1, 1));
        assert_eq!(r.indices(1), (0, 0));
    }
}
