use std::sync::Arc;
use std::time::Duration;

use crate::backend::{Backend, BackendId};

/// Per-request information available to a [`Picker`] when choosing a backend.
///
/// Intentionally small for now; it will grow (e.g. a hash key for
/// affinity-based policies, a deadline for hedging decisions).
#[derive(Debug, Default, Clone)]
#[non_exhaustive]
pub struct RequestCtx {}

/// How a request to a backend ended, fed back to the [`Picker`] that chose it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// The backend produced a response (any HTTP status).
    Response {
        /// Wall-clock time from dispatch to response headers.
        latency: Duration,
    },
    /// The request failed before a response was received
    /// (connect error, reset, timeout).
    Failure {
        /// Time spent before the failure was detected.
        elapsed: Duration,
    },
}

/// A backend-selection policy.
///
/// Implementations must be cheap and non-blocking: `pick` runs on the request
/// hot path. Policies needing background work (e.g. Prequal's probing) should
/// keep that work off the hot path and only read its results here.
pub trait Picker: Send + Sync + 'static {
    /// Human-readable policy name, used in logs, metrics and benchmark reports.
    fn name(&self) -> &'static str;

    /// Choose a backend for the request, or `None` if no backend is usable.
    ///
    /// `backends` is the current healthy backend set; a backend's
    /// [`BackendId`] equals its index in this slice.
    fn pick(&self, backends: &[Arc<Backend>], ctx: &RequestCtx) -> Option<BackendId>;

    /// Feedback hook called once the request routed to `backend` finishes.
    ///
    /// Stateless policies can ignore it; latency-aware ones (EWMA, Prequal)
    /// use it to update their estimates.
    fn on_complete(&self, backend: BackendId, outcome: Outcome) {
        let _ = (backend, outcome);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal policy proving the trait is object-safe and usable as
    /// `Arc<dyn Picker>`.
    struct First;

    impl Picker for First {
        fn name(&self) -> &'static str {
            "first"
        }

        fn pick(&self, backends: &[Arc<Backend>], _ctx: &RequestCtx) -> Option<BackendId> {
            backends.first().map(|b| b.id())
        }
    }

    #[test]
    fn picker_is_object_safe() {
        let picker: Arc<dyn Picker> = Arc::new(First);
        let backends = vec![Arc::new(Backend::new(
            BackendId(0),
            "127.0.0.1:9000".parse().unwrap(),
        ))];
        assert_eq!(
            picker.pick(&backends, &RequestCtx::default()),
            Some(BackendId(0))
        );
        assert_eq!(picker.pick(&[], &RequestCtx::default()), None);
        picker.on_complete(
            BackendId(0),
            Outcome::Response {
                latency: Duration::from_millis(3),
            },
        );
        assert_eq!(picker.name(), "first");
    }
}
