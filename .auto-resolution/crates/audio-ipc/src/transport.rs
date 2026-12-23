use std::io::{self, Read, Write};

use audio_core::Frame;

use crate::protocol::{self, FRAME, HEADER, MAX_BYTES, MAX_FRAMES};

/// One bounded packet per call. Use from a non-RT worker as Write may block.
pub struct StreamWriter<W> {
    writer: W,
    bytes: [u8; MAX_BYTES],
    previous: Option<Frame>,
}

impl<W: Write> StreamWriter<W> {
    pub fn new(writer: W) -> Self {
        Self {
            writer,
            bytes: [0; MAX_BYTES],
            previous: None,
        }
    }

    pub fn send(&mut self, frames: &[Frame]) -> io::Result<()> {
        let length = protocol::encode(frames, &mut self.bytes, self.previous)?;
        self.writer.write_all(&self.bytes[..length])?;
        self.previous = frames.last().copied();
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<W> {
        self.writer.flush()?;
        Ok(self.writer)
    }
}

/// Read bounded packets from a local stream. A truncated or malformed packet
/// terminates the session with an error. No partial packet is ever exposed.
pub struct StreamReader<R> {
    reader: R,
    bytes: [u8; MAX_FRAMES * FRAME],
    frames: [Frame; MAX_FRAMES],
    previous: Option<Frame>,
}

impl<R: Read> StreamReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            bytes: [0; MAX_FRAMES * FRAME],
            frames: [Frame::default(); MAX_FRAMES],
            previous: None,
        }
    }

    pub fn receive(&mut self) -> io::Result<Option<&[Frame]>> {
        let mut header = [0; HEADER];
        loop {
            match self.reader.read(&mut header[..1]) {
                Ok(0) => return Ok(None),
                Ok(_) => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        self.reader.read_exact(&mut header[1..])?;
        let count = protocol::count(&header)?;
        self.reader.read_exact(&mut self.bytes[..count * FRAME])?;
        let mut previous = self.previous;
        for (frame, bytes) in self.frames[..count]
            .iter_mut()
            .zip(self.bytes.as_chunks::<FRAME>().0)
        {
            *frame = protocol::decode(bytes, previous)?;
            previous = Some(*frame);
        }
        self.previous = previous;
        Ok(Some(&self.frames[..count]))
    }
}
