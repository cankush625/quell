use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::{Backend, BackendId, Picker, RequestCtx};

/// Cycles through backends in order.
///
/// Lock-free: a single shared atomic cursor is incremented per pick, so
/// concurrent callers each get a distinct slot and load stays evenly spread.
/// When the backend set changes size, the rotation simply continues modulo
/// the new length.
#[derive(Debug, Default)]
pub struct RoundRobin {
    cursor: AtomicUsize,
}

impl RoundRobin {
    /// Create a round-robin picker starting at the first backend.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Picker for RoundRobin {
    fn name(&self) -> &'static str {
        "round_robin"
    }

    fn pick(&self, backends: &[Arc<Backend>], _ctx: &RequestCtx) -> Option<BackendId> {
        if backends.is_empty() {
            return None;
        }
        // `fetch_add` wraps on overflow; the one-off skew at usize::MAX is irrelevant.
        let slot = self.cursor.fetch_add(1, Ordering::Relaxed);
        Some(backends[slot % backends.len()].id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policies::test_util::backends;

    #[test]
    fn empty_set_returns_none() {
        assert_eq!(RoundRobin::new().pick(&[], &RequestCtx::default()), None);
    }

    #[test]
    fn cycles_in_order() {
        let rr = RoundRobin::new();
        let set = backends(3);
        let picks: Vec<_> = (0..7)
            .map(|_| rr.pick(&set, &RequestCtx::default()).unwrap().0)
            .collect();
        assert_eq!(picks, [0, 1, 2, 0, 1, 2, 0]);
    }

    #[test]
    fn spreads_evenly() {
        let rr = RoundRobin::new();
        let set = backends(4);
        let mut counts = [0usize; 4];
        for _ in 0..1_001 {
            counts[rr.pick(&set, &RequestCtx::default()).unwrap().0] += 1;
        }
        let (min, max) = (counts.iter().min().unwrap(), counts.iter().max().unwrap());
        assert!(max - min <= 1, "uneven spread: {counts:?}");
    }

    #[test]
    fn concurrent_picks_stay_in_range_and_even() {
        const THREADS: usize = 8;
        const PER_THREAD: usize = 10_000;
        const BACKENDS: usize = 5;

        let rr = RoundRobin::new();
        let set = backends(BACKENDS);
        let counts: Vec<[usize; BACKENDS]> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..THREADS)
                .map(|_| {
                    s.spawn(|| {
                        let mut local = [0usize; BACKENDS];
                        for _ in 0..PER_THREAD {
                            let id = rr.pick(&set, &RequestCtx::default()).unwrap();
                            assert!(id.0 < BACKENDS);
                            local[id.0] += 1;
                        }
                        local
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });

        // Every pick takes a unique cursor slot, so the global total is exactly even.
        let mut total = [0usize; BACKENDS];
        for local in counts {
            for (t, c) in total.iter_mut().zip(local) {
                *t += c;
            }
        }
        assert_eq!(total, [THREADS * PER_THREAD / BACKENDS; BACKENDS]);
    }

    #[test]
    fn adapts_when_set_shrinks() {
        let rr = RoundRobin::new();
        let big = backends(3);
        rr.pick(&big, &RequestCtx::default());
        rr.pick(&big, &RequestCtx::default());
        let small = backends(1);
        assert_eq!(rr.pick(&small, &RequestCtx::default()), Some(BackendId(0)));
    }
}
