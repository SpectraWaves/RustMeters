/// Timestamp and flags for an input packet, prior to ring publication.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PacketTime {
    pub timestamp_ns: Option<u64>,
    pub gap: bool,
    pub silent: bool,
}

impl PacketTime {
    pub fn at_frame(self, offset: usize, rate: u32) -> Option<u64> {
        let delta = (offset as u64)
            .checked_mul(1_000_000_000)?
            .checked_div(rate.into())?;
        self.timestamp_ns?.checked_add(delta)
    }
}
