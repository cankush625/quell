//! Core abstractions for **quell**, a probe-based L7 load balancer.
//!
//! The central piece is the [`Picker`] trait: a pluggable backend-selection
//! policy. Policies (round-robin, power-of-two-choices, EWMA, Prequal, ...)
//! implement it, and the proxy stays agnostic of which one is in use.
//!
//! Backends carry live, lock-free state (currently requests-in-flight) that
//! policies can read cheaply on the hot path. Use [`Backend::start_request`]
//! to obtain an [`InFlightGuard`] that keeps the counter accurate even when a
//! request future is dropped or panics.

mod backend;
mod picker;
pub mod policies;

pub use backend::{Backend, BackendId, InFlightGuard};
pub use picker::{Outcome, Picker, RequestCtx};
