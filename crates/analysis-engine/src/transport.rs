use crate::{Column, Snapshot, snapshot::MAX_BINS};
use crossbeam_queue::ArrayQueue;
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;

const COLUMNS: usize = 64;

/// A producer page, the shared latest page and a reader page. One additional
/// page covers a reader mid-swap. All exchanges move ownership, never PCM.
type Latest = Arc<ArrayQueue<(u64, Snapshot)>>;

pub(crate) struct Publisher {
    latest: Latest,
    spare: Consumer<Snapshot>,
    ready: Producer<(u64, Column)>,
    pool: Consumer<Column>,
    missed: bool,
}

pub(crate) struct Reader {
    latest: Latest,
    current: Option<(u64, Snapshot)>,
    spare: Producer<Snapshot>,
    ready: Consumer<(u64, Column)>,
    pool: Producer<Column>,
}

pub(crate) fn pair() -> (Publisher, Reader) {
    let latest = Arc::new(ArrayQueue::new(1));
    let (mut tx, rx) = RingBuffer::new(3);
    for _ in 0..3 {
        tx.push(Snapshot::preallocated()).unwrap();
    }
    let (ready, out) = RingBuffer::new(COLUMNS);
    let (mut free, pool) = RingBuffer::new(COLUMNS);
    for _ in 0..COLUMNS {
        free.push(Column {
            db: Vec::with_capacity(MAX_BINS),
            ..Default::default()
        })
        .unwrap();
    }
    (
        Publisher {
            latest: latest.clone(),
            spare: rx,
            ready,
            pool,
            missed: false,
        },
        Reader {
            latest,
            current: None,
            spare: tx,
            ready: out,
            pool: free,
        },
    )
}

impl Publisher {
    pub fn publish(&mut self, revision: u64, page: &mut Snapshot) -> (bool, bool) {
        let column_drop = match self.pool.pop() {
            Ok(mut c) => {
                c.header = page.header;
                c.header.gap |= std::mem::take(&mut self.missed);
                c.db.clear();
                c.db.extend_from_slice(&page.raw_db);
                // Taking one from the pool guarantees at least one ready slot.
                self.ready.push((revision, c)).unwrap();
                false
            }
            Err(_) => {
                self.missed = true;
                true
            }
        };
        (column_drop, self.publish_view(revision, page))
    }

    /// Previews share the bounded latest page without adding an STFT column.
    pub fn publish_view(&mut self, revision: u64, page: &mut Snapshot) -> bool {
        let finished = std::mem::take(page);
        let replaced = self.latest.force_push((revision, finished));
        let snapshot_drop = replaced.is_some();
        *page = replaced
            .map(|(_, s)| s)
            .unwrap_or_else(|| self.spare.pop().unwrap());
        snapshot_drop
    }
}

impl Reader {
    pub fn latest(&mut self, revision: u64) -> Option<&Snapshot> {
        if let Some(next) = self.latest.pop()
            && let Some((_, old)) = self.current.replace(next)
        {
            self.spare.push(old).unwrap();
        }
        self.current
            .as_ref()
            .filter(|(id, _)| *id == revision)
            .map(|(_, s)| s)
    }

    pub fn drain(&mut self, revision: u64, mut visit: impl FnMut(&Column)) {
        for _ in 0..self.ready.slots() {
            let Ok((id, c)) = self.ready.pop() else {
                break;
            };
            if id == revision {
                visit(&c);
            }
            self.pool.push(c).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_reader_never_sees_a_partially_written_page() {
        let (mut publisher, mut reader) = pair();
        let writer = std::thread::spawn(move || {
            let mut page = Snapshot::preallocated();
            for seq in 0..20_000 {
                page.header.sequence = seq;
                page.raw_db.resize(513, 0.);
                page.raw_db.fill(seq as f32);
                publisher.publish(1, &mut page);
            }
        });
        let mut previous = 0;
        let mut last_column = None;
        while !writer.is_finished() {
            if let Some(s) = reader.latest(1) {
                assert!(s.header.sequence >= previous);
                previous = s.header.sequence;
                assert!(s.raw_db.iter().all(|&x| x == previous as f32));
            }
            reader.drain(1, |c| {
                if let Some(last) = last_column {
                    assert!(c.header.sequence > last);
                    assert_eq!(c.header.sequence != last + 1, c.header.gap);
                }
                last_column = Some(c.header.sequence);
                assert!(c.db.iter().all(|&x| x == c.header.sequence as f32));
            });
            std::thread::yield_now();
        }
        writer.join().unwrap();
        assert_eq!(reader.latest(1).unwrap().header.sequence, 19_999);
        assert!(reader.latest(2).is_none());
    }
}
