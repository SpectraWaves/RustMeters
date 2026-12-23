use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

use audio_capture::AudioSink;
use audio_core::{Format, PacketTime};

struct AllocationProbe;
thread_local! {
    static ALLOCATIONS: Cell<Option<usize>> = const { Cell::new(None) };
}

// SAFETY: all operations forward the exact allocation, pointer and layout to System.
// TLS uses constant initialization without allocation or synchronization.
unsafe impl GlobalAlloc for AllocationProbe {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|counter| counter.set(counter.get().map(|n| n + 1)));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: AllocationProbe = AllocationProbe;

#[test]
fn callback_conversion_timestamp_and_ring_do_not_allocate_even_on_overload() {
    let (mut sink, mut rx) = AudioSink::new(18, Format::new(48_000, 2).unwrap(), 128);
    let packet = [57i16; 192];
    let time = PacketTime {
        timestamp_ns: Some(10_000),
        ..PacketTime::default()
    };
    ALLOCATIONS.with(|counter| counter.set(Some(0)));
    for _ in 0..2048 {
        let _ = sink.try_push_frames(&packet, time);
        let _ = sink.try_push_frames(&packet, time);
        let _ = sink.try_push_frames(&packet, time);
        while rx.pop().is_ok() {}
    }
    let count = ALLOCATIONS.with(|counter| counter.take());
    assert_eq!(count, Some(0));
    assert!(sink.metrics().accepted > 0 && sink.metrics().dropped > 0);
    #[cfg(feature = "callback-timing")]
    assert!(sink.metrics().max_callback_ns > 0);
}
