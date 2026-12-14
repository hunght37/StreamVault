use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Immutable snapshot of a single BGRA video frame from `FrameRing`.
#[derive(Debug, Clone)]
pub struct FrameSnapshot {
    pub width: u32,
    pub height: u32,
    pub generation: u64,
    pub seq: u64,
    pub bgra: Arc<Vec<u8>>,
}

struct FrameSlot {
    width: u32,
    height: u32,
    generation: u64,
    seq: u64,
    bgra: Arc<Vec<u8>>,
}

impl FrameSlot {
    fn empty() -> Self {
        Self {
            width: 0,
            height: 0,
            generation: 0,
            seq: 0,
            bgra: Arc::new(Vec::new()),
        }
    }
}

/// 3-slot triple-buffered BGRA frame ring tagged with a monotonic `generation`.
///
/// Resizing bumps `generation` atomically so concurrent readers never observe
/// a stale-dimension frame under the new generation or torn pixels.
pub struct FrameRing {
    slots: [Mutex<FrameSlot>; 3],
    ready_slot: AtomicUsize,
    generation: AtomicU64,
    seq: AtomicU64,
    target_width: AtomicUsize,
    target_height: AtomicUsize,
}

impl FrameRing {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            slots: [
                Mutex::new(FrameSlot::empty()),
                Mutex::new(FrameSlot::empty()),
                Mutex::new(FrameSlot::empty()),
            ],
            ready_slot: AtomicUsize::new(0),
            generation: AtomicU64::new(1),
            seq: AtomicU64::new(0),
            target_width: AtomicUsize::new(width.max(1) as usize),
            target_height: AtomicUsize::new(height.max(1) as usize),
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub fn latest_seq(&self) -> u64 {
        self.seq.load(Ordering::Acquire)
    }

    pub fn target_dimensions(&self) -> (u32, u32) {
        (
            self.target_width.load(Ordering::Acquire) as u32,
            self.target_height.load(Ordering::Acquire) as u32,
        )
    }

    /// Bumps the monotonic `generation` when dimensions change so readers drop stale frames.
    pub fn resize(&self, width: u32, height: u32) -> u64 {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let prev_w = self.target_width.swap(w, Ordering::AcqRel);
        let prev_h = self.target_height.swap(h, Ordering::AcqRel);
        if prev_w != w || prev_h != h {
            self.generation.fetch_add(1, Ordering::AcqRel) + 1
        } else {
            self.generation.load(Ordering::Acquire)
        }
    }

    /// Writes a BGRA frame into a non-ready slot and atomically publishes it.
    /// Returns `Some((generation, seq))` if published, or `None` if resized mid-write.
    pub fn write_frame<F>(&self, width: u32, height: u32, fill: F) -> Option<(u64, u64)>
    where
        F: FnOnce(&mut Vec<u8>) -> bool,
    {
        let w = width.max(1);
        let h = height.max(1);
        let gen_before = self.generation.load(Ordering::Acquire);
        let (tw, th) = self.target_dimensions();
        if tw != w || th != h {
            return None;
        }

        let ready = self.ready_slot.load(Ordering::Acquire);
        let candidates = [(ready + 1) % 3, (ready + 2) % 3, ready];
        let mut chosen = None;
        for idx in candidates {
            if let Ok(guard) = self.slots[idx].try_lock() {
                chosen = Some((idx, guard));
                break;
            }
        }
        let (slot_idx, mut guard) = match chosen {
            Some(pair) => pair,
            None => {
                let idx = (ready + 1) % 3;
                let guard = self.slots[idx].lock().ok()?;
                (idx, guard)
            }
        };

        let expected_len = (w as usize).saturating_mul(h as usize).saturating_mul(4);
        let buf = Arc::make_mut(&mut guard.bgra);
        buf.resize(expected_len, 0);
        if !fill(buf) {
            return None;
        }

        // Verify generation didn't advance during the GL readback/fill.
        let gen_after = self.generation.load(Ordering::Acquire);
        if gen_after != gen_before || buf.len() != expected_len {
            return None;
        }

        let next_seq = self.seq.fetch_add(1, Ordering::AcqRel) + 1;
        guard.width = w;
        guard.height = h;
        guard.generation = gen_after;
        guard.seq = next_seq;
        drop(guard);

        self.ready_slot.store(slot_idx, Ordering::Release);
        Some((gen_after, next_seq))
    }

    /// Reads the latest published BGRA frame if it matches the current generation.
    pub fn read_latest(&self) -> Option<FrameSnapshot> {
        self.read_if_newer(0)
    }

    /// Reads the latest published BGRA frame if `seq > after_seq` and `generation` is current.
    pub fn read_if_newer(&self, after_seq: u64) -> Option<FrameSnapshot> {
        let current_gen = self.generation.load(Ordering::Acquire);
        let idx = self.ready_slot.load(Ordering::Acquire);
        let guard = self.slots[idx].lock().ok()?;
        if guard.generation != current_gen || guard.seq == 0 || guard.seq <= after_seq {
            return None;
        }
        let expected_len = (guard.width as usize)
            .saturating_mul(guard.height as usize)
            .saturating_mul(4);
        if guard.bgra.len() != expected_len || expected_len == 0 {
            return None;
        }
        Some(FrameSnapshot {
            width: guard.width,
            height: guard.height,
            generation: guard.generation,
            seq: guard.seq,
            bgra: Arc::clone(&guard.bgra),
        })
    }
}
