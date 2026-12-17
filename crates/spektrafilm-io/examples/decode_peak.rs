//! The RAW decode's peak heap use, as the browser engine decodes it:
//! `cargo run --release -p spektrafilm-io --example decode_peak -- <file.raf>`.
#![expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    clippy::default_trait_access,
    clippy::print_stdout,
    clippy::unreadable_literal,
    clippy::unwrap_used,
    reason = "memory probe example casts sizes and expects a valid RAW path"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
// SAFETY: Counting forwards every allocation call to the system allocator.
unsafe impl GlobalAlloc for Counting {
    // SAFETY: forwards to System::alloc with the caller's layout.
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let n = LIVE.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(n, Relaxed);
        // SAFETY: forwarding to the system allocator with the caller's layout.
        unsafe { System.alloc(l) }
    }
    // SAFETY: p and l come from the matching System allocation.
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        // SAFETY: p was allocated by the system allocator with layout l.
        unsafe { System.dealloc(p, l) }
    }
    // SAFETY: p and l come from the matching System allocation.
    unsafe fn realloc(&self, p: *mut u8, l: Layout, s: usize) -> *mut u8 {
        if s > l.size() {
            let n = LIVE.fetch_add(s - l.size(), Relaxed) + s - l.size();
            PEAK.fetch_max(n, Relaxed);
        } else {
            LIVE.fetch_sub(l.size() - s, Relaxed);
        }
        // SAFETY: p was allocated with layout l and s is the new size.
        unsafe { System.realloc(p, l, s) }
    }
}
#[global_allocator]
static A: Counting = Counting;
fn mib(n: usize) -> f64 {
    n as f64 / 1048576.0
}
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    let started = std::time::Instant::now();
    let img = spektrafilm_io::load_raw_bytes(&bytes, Default::default()).unwrap();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    // FNV-1a over the pixels' bits: a change in the decode shows.
    let hash = img.data.iter().fold(0xcbf29ce484222325u64, |h, v| {
        (h ^ u64::from(v.to_bits())).wrapping_mul(0x100000001b3)
    });
    println!(
        "file {:.0} MiB; image {}x{} = {:.0} MiB; decode peak above file {:.0} MiB; live after {:.0} MiB; {ms:.0} ms; pixels {hash:016x}",
        mib(bytes.len()),
        img.width,
        img.height,
        mib(img.data.len() * 4),
        mib(PEAK.load(Relaxed) - base),
        mib(LIVE.load(Relaxed) - base)
    );
}
