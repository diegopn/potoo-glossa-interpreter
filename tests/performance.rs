use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use potoo_glossa_interpreter::{EditorLineKind, parse_for_editor};

struct CountingAllocator;

static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATED_BYTES.fetch_add(size, Ordering::Relaxed);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn editor_analysis_reuses_the_resolved_scope() {
    let mut source = String::from("ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\n");
    for index in 0..1_000 {
        source.push_str(&format!("ΑΚΕΡΑΙΕΣ: x{index}\n"));
    }
    source.push_str("ΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
    let program = parse_for_editor(&source).unwrap();
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    let result = program.editor_analysis(&source, 1_004).unwrap();
    let allocated = ALLOCATED_BYTES.load(Ordering::Relaxed);
    assert_eq!(result.kind, EditorLineKind::Output);
    eprintln!("editor analysis allocations: {allocated} bytes");
    assert!(allocated < 300_000, "editor allocated {allocated} bytes");
}
