use std::fmt;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Stable identifier of a backend within a backend set.
///
/// It is the backend's index in the slice handed to a [`crate::Picker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BackendId(pub usize);

impl fmt::Display for BackendId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "backend#{}", self.0)
    }
}

/// An upstream server plus its live, lock-free load state.
#[derive(Debug)]
pub struct Backend {
    id: BackendId,
    addr: SocketAddr,
    in_flight: AtomicU64,
}

impl Backend {
    /// Create a backend with zero requests in flight.
    pub fn new(id: BackendId, addr: SocketAddr) -> Self {
        Self {
            id,
            addr,
            in_flight: AtomicU64::new(0),
        }
    }

    /// The backend's identifier.
    pub fn id(&self) -> BackendId {
        self.id
    }

    /// The backend's socket address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Number of requests currently in flight to this backend, as observed
    /// by this proxy instance.
    pub fn in_flight(&self) -> u64 {
        self.in_flight.load(Ordering::Relaxed)
    }

    /// Mark a request as started. The returned guard decrements the counter
    /// when dropped, so the count stays correct on early returns, cancellation
    /// and panics.
    pub fn start_request(self: &Arc<Self>) -> InFlightGuard {
        self.in_flight.fetch_add(1, Ordering::Relaxed);
        InFlightGuard {
            backend: Arc::clone(self),
        }
    }
}

/// RAII guard representing one in-flight request to a [`Backend`].
#[derive(Debug)]
#[must_use = "dropping the guard immediately ends the in-flight request"]
pub struct InFlightGuard {
    backend: Arc<Backend>,
}

impl InFlightGuard {
    /// The backend this request is in flight to.
    pub fn backend(&self) -> &Arc<Backend> {
        &self.backend
    }
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.backend.in_flight.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backend() -> Arc<Backend> {
        Arc::new(Backend::new(
            BackendId(0),
            "127.0.0.1:8080".parse().unwrap(),
        ))
    }

    #[test]
    fn guard_tracks_in_flight() {
        let b = backend();
        assert_eq!(b.in_flight(), 0);
        let g1 = b.start_request();
        let g2 = b.start_request();
        assert_eq!(b.in_flight(), 2);
        drop(g1);
        assert_eq!(b.in_flight(), 1);
        drop(g2);
        assert_eq!(b.in_flight(), 0);
    }

    #[test]
    fn guard_decrements_on_panic() {
        let b = backend();
        let b2 = Arc::clone(&b);
        let res = std::panic::catch_unwind(move || {
            let _g = b2.start_request();
            panic!("request handler blew up");
        });
        assert!(res.is_err());
        assert_eq!(b.in_flight(), 0);
    }
}
