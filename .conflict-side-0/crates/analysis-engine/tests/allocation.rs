use analysis_engine::{AnalysisConfig, Analyzer};
use audio_core::Frame;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct CountingAllocator;
thread_local! { static COUNT: Cell<usize> = const { Cell::new(0) }; }

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

// SAFETY: forward every request and layout unmodified to the system allocator.
// Thread-local Cell has a constant initializer and no destructor.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.set(COUNT.get() + 1);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[test]
fn no_heap_allocations_in_steady_dsp_including_lra_and_true_peak() {
    for extended in [false, true] {
        let mut dsp = Analyzer::new(AnalysisConfig {
            extended,
            ..Default::default()
        })
        .unwrap();
        let mut frame = Frame {
            sample_rate: 48000,
            channels: 2,
            ..Default::default()
        };
        let mut hops = 0;
        for i in 0..(48000 * 4) {
            frame.index = i;
            frame.left = (i as f32 * 0.1).sin();
            frame.right = -0.4 * frame.left;
            if i == 8192 {
                COUNT.set(0);
            }
            if let Some(snapshot) = dsp.push(frame).unwrap() {
                std::hint::black_box(snapshot);
                hops += 1;
            }
        }
        let allocations = COUNT.get();
        assert!(hops > 175);
        assert_eq!(allocations, 0, "extended={extended}");
    }
}
