use std::alloc::{GlobalAlloc, Layout, System};
use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use potoo_glossa_interpreter::{Host, execute, parse};

struct CountingAllocator;

static TRACK_ALLOCATIONS: AtomicBool = AtomicBool::new(false);
static ALLOCATION_COUNT: AtomicUsize = AtomicUsize::new(0);

// SAFETY: all allocation operations are forwarded unchanged to the system allocator.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        // SAFETY: the layout is forwarded to the allocator that owns this allocation.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        // SAFETY: the layout is forwarded to the allocator that owns this allocation.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the pointer and layout came from the system allocator through this wrapper.
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_allocation();
        // SAFETY: the pointer and layout came from the system allocator through this wrapper.
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn count_allocation() {
    if TRACK_ALLOCATIONS.load(Ordering::Relaxed) {
        ALLOCATION_COUNT.fetch_add(1, Ordering::Relaxed);
    }
}

struct NoopHost;

impl Host for NoopHost {
    fn read_values(&mut self, _: usize) -> io::Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn write_values(&mut self, _: &[potoo_glossa_interpreter::Value]) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn routine_calls_do_not_clone_all_global_constants() {
    let constants = (0..64)
        .map(|index| format!("Global{index} = {index}"))
        .collect::<Vec<_>>()
        .join("\n");
    let source = format!(
        "ΠΡΟΓΡΑΜΜΑ AllocationProbe\nΣΤΑΘΕΡΕΣ\n{constants}\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: i\nΑΡΧΗ\ni <- 0\nΟΣΟ i < 40 ΕΠΑΝΑΛΑΒΕ\n  ΚΑΛΕΣΕ Empty\n  i <- i + 1\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\n\nΔΙΑΔΙΚΑΣΙΑ Empty\nΣΤΑΘΕΡΕΣ\nLocalValue = 1\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: result\nΑΡΧΗ\nresult <- Global0 + LocalValue\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ\n"
    );
    let program = parse(&source).expect("allocation probe should parse");
    let mut host = NoopHost;

    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let result = execute(&program, &mut host);
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);

    result.expect("allocation probe should execute");
    let allocations = ALLOCATION_COUNT.load(Ordering::Relaxed);
    assert!(
        allocations < 500,
        "routine execution allocated {allocations} times for 40 calls with 64 global constants"
    );
}
