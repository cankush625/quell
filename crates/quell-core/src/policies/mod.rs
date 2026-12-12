//! Built-in [`Picker`](crate::Picker) implementations.

mod random;
mod round_robin;

pub use random::Random;
pub use round_robin::RoundRobin;

#[cfg(test)]
pub(crate) mod test_util {
    use std::sync::Arc;

    use crate::{Backend, BackendId};

    /// `n` backends on distinct localhost ports, with ids equal to their index.
    pub(crate) fn backends(n: usize) -> Vec<Arc<Backend>> {
        (0..n)
            .map(|i| {
                let addr = format!("127.0.0.1:{}", 9000 + i).parse().unwrap();
                Arc::new(Backend::new(BackendId(i), addr))
            })
            .collect()
    }
}
