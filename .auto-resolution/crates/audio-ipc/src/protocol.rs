use std::io;

use audio_core::{Format, Frame};

// All multibyte values are little endian. No Rust struct layout crosses a process boundary.
// Header: magic, protocol version, frame count. Each frame carries its own timing and
// epoch so arbitrary host block boundaries and discontinuities survive batching.
pub const VERSION: u16 = 1;
pub const MAX_FRAMES: usize = 256;
pub const HEADER: usize = 8;
pub const FRAME: usize = 40;
pub const MAX_BYTES: usize = HEADER + MAX_FRAMES * FRAME;
const MAGIC: &[u8; 4] = b"RAMF";
const GAP: u8 = 1;
const SILENT: u8 = 2;
const TIME: u8 = 4;

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

fn validate(frame: &Frame, previous: Option<Frame>) -> io::Result<()> {
    Format::new(frame.sample_rate, frame.channels.into())
        .map_err(|_| invalid("Unsupported PCM format"))?;
    if !frame.left.is_finite()
        || !frame.right.is_finite()
        || (frame.channels == 1 && frame.left != frame.right)
        || (frame.silent && (frame.left != 0.0 || frame.right != 0.0))
    {
        return Err(invalid("Invalid PCM payload"));
    }
    if let Some(last) = previous
        && last.epoch == frame.epoch
        && (frame.sample_rate != last.sample_rate || frame.channels != last.channels)
    {
        return Err(invalid("Format changed without new source epoch"));
    }
    Ok(())
}

pub fn encode(
    frames: &[Frame],
    out: &mut [u8; MAX_BYTES],
    mut previous: Option<Frame>,
) -> io::Result<usize> {
    if !(1..=MAX_FRAMES).contains(&frames.len()) {
        return Err(invalid("Frame count outside packet bounds"));
    }
    out[..4].copy_from_slice(MAGIC);
    out[4..6].copy_from_slice(&VERSION.to_le_bytes());
    out[6..HEADER].copy_from_slice(&(frames.len() as u16).to_le_bytes());
    for (f, record) in frames.iter().zip(out[HEADER..].as_chunks_mut::<FRAME>().0) {
        validate(f, previous)?;
        previous = Some(*f);
        record[..8].copy_from_slice(&f.epoch.to_le_bytes());
        record[8..16].copy_from_slice(&f.index.to_le_bytes());
        record[16..24].copy_from_slice(&f.timestamp_ns.unwrap_or_default().to_le_bytes());
        record[24..28].copy_from_slice(&f.sample_rate.to_le_bytes());
        record[28] = f.channels;
        record[29] = (u8::from(f.gap) * GAP)
            | (u8::from(f.silent) * SILENT)
            | (u8::from(f.timestamp_ns.is_some()) * TIME);
        record[30..32].fill(0);
        record[32..36].copy_from_slice(&f.left.to_le_bytes());
        record[36..].copy_from_slice(&f.right.to_le_bytes());
    }
    Ok(HEADER + FRAME * frames.len())
}

pub fn count(header: &[u8; HEADER]) -> io::Result<usize> {
    if header[..4] != *MAGIC || header[4..6] != VERSION.to_le_bytes() {
        return Err(invalid("Unknown PCM stream protocol"));
    }
    let frames = u16::from_le_bytes([header[6], header[7]]) as usize;
    if !(1..=MAX_FRAMES).contains(&frames) {
        return Err(invalid("Frame count outside packet bounds"));
    }
    Ok(frames)
}

pub fn decode(record: &[u8; FRAME], previous: Option<Frame>) -> io::Result<Frame> {
    let flags = record[29];
    let timestamp = u64::from_le_bytes(record[16..24].try_into().unwrap());
    if flags & !(GAP | SILENT | TIME) != 0
        || record[30..32] != [0, 0]
        || (flags & TIME == 0 && timestamp != 0)
    {
        return Err(invalid("Invalid PCM frame flags"));
    }
    let mut frame = Frame {
        epoch: u64::from_le_bytes(record[..8].try_into().unwrap()),
        index: u64::from_le_bytes(record[8..16].try_into().unwrap()),
        timestamp_ns: (flags & TIME != 0).then_some(timestamp),
        sample_rate: u32::from_le_bytes(record[24..28].try_into().unwrap()),
        channels: record[28],
        gap: flags & GAP != 0,
        silent: flags & SILENT != 0,
        left: f32::from_le_bytes(record[32..36].try_into().unwrap()),
        right: f32::from_le_bytes(record[36..40].try_into().unwrap()),
    };
    validate(&frame, previous)?;
    if let Some(last) = previous {
        frame.gap |= !frame.follows(&last);
    }
    Ok(frame)
}
