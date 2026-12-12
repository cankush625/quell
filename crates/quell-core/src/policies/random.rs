use std::sync::{Arc, Mutex};

use crate::{Backend, BackendId, Picker, RequestCtx};

/// Where a [`Random`] picker gets its randomness from.
#[derive(Debug)]
enum Source {
    /// fastrand's per-thread RNG: no shared state, no locking.
    ThreadLocal,
    /// A single seeded RNG shared by all callers, behind a lock.
    Seeded(Mutex<fastrand::Rng>),
}

/// Picks a backend uniformly at random.
///
/// The simplest useful baseline for benchmarks: it ignores load and latency
/// entirely, so any smarter policy should beat it.
///
/// Two modes:
/// - [`Random::new`] uses a fast thread-local RNG. Each thread has its own
///   generator, so concurrent picks never contend. Use this in production.
/// - [`Random::with_seed`] uses one seeded RNG behind a [`Mutex`], producing
///   a reproducible sequence of picks. Intended for tests and simulations.
///
/// Indices are drawn with `usize(..len)`, which avoids the modulo bias of
/// `random % len`.
///
/// # Determinism
///
/// A seed fixes the *sequence of numbers*, not which request receives which
/// number. With a single thread calling [`Picker::pick`], runs are fully
/// reproducible. With multiple threads, the assignment depends on thread
/// scheduling and will vary between runs.
#[derive(Debug)]
pub struct Random {
    source: Source,
}

impl Random {
    /// Creates a picker backed by fastrand's thread-local RNG.
    ///
    /// Lock-free and contention-free; the right choice outside of tests.
    pub fn new() -> Self {
        Self {
            source: Source::ThreadLocal,
        }
    }

    /// Creates a picker whose sequence of picks is determined by `seed`.
    ///
    /// Two pickers created with the same seed, picking from equally sized
    /// backend sets on a single thread, make identical choices. Every pick
    /// takes a lock, so prefer [`Random::new`] on hot paths.
    pub fn with_seed(seed: u64) -> Self {
        Self {
            source: Source::Seeded(Mutex::new(fastrand::Rng::with_seed(seed))),
        }
    }
}

impl Default for Random {
    fn default() -> Self {
        Self::new()
    }
}

impl Picker for Random {
    fn name(&self) -> &'static str {
        "random"
    }

    fn pick(&self, backends: &[Arc<Backend>], _ctx: &RequestCtx) -> Option<BackendId> {
        if backends.is_empty() {
            return None;
        }

        let len = backends.len();
        let idx = match &self.source {
            Source::ThreadLocal => fastrand::usize(..len),
            // An RNG can't be left half-updated, so a poisoned lock is still safe to use.
            Source::Seeded(rng) => rng.lock().unwrap_or_else(|e| e.into_inner()).usize(..len),
        };

        Some(backends[idx].id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policies::test_util::backends;

    fn picks(p: &Random, n_backends: usize, count: usize) -> Vec<usize> {
        let set = backends(n_backends);
        (0..count)
            .map(|_| p.pick(&set, &RequestCtx::default()).unwrap().0)
            .collect()
    }

    #[test]
    fn empty_set_returns_none() {
        assert_eq!(Random::new().pick(&[], &RequestCtx::default()), None);
        assert_eq!(Random::with_seed(1).pick(&[], &RequestCtx::default()), None);
    }

    #[test]
    fn same_seed_same_sequence() {
        let a = Random::with_seed(42);
        let b = Random::with_seed(42);
        let seq_a = picks(&a, 5, 100);
        let seq_b = picks(&b, 5, 100);
        assert_eq!(seq_a, seq_b);
    }

    #[test]
    fn different_seeds_differ() {
        let a = Random::with_seed(42);
        let b = Random::with_seed(56);
        let seq_a = picks(&a, 5, 100);
        let seq_b = picks(&b, 5, 100);
        assert_ne!(seq_a, seq_b);
    }

    #[test]
    fn picks_stay_in_range() {
        let seq = picks(&Random::new(), 3, 1000);
        // Assert every index is < 3
        assert!(seq.iter().all(|&i| i < 3));
    }

    #[test]
    fn roughly_uniform() {
        let seq = picks(&Random::with_seed(7), 4, 10000);
        let mut counts = [0usize; 4];
        for i in seq {
            counts[i] += 1;
        }
        // 10,000 picks ÷ 4 backends = 2,500 expected each. Allow ±10%, so 2,250 to 2,750
        for c in counts {
            assert!((2250..=2750).contains(&c), "uneven spread: {counts:?}");
        }
    }
}
