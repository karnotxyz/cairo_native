//! Keep native hash-cache telemetry off a shared writable cache line.
//! Updates remain atomic even when threads outnumber the stripes.
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

const STRIPES: usize = 128;
static NEXT: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static INDEX: usize = NEXT.fetch_add(1, Relaxed) % STRIPES;
}

#[repr(align(128))]
struct Stripe(AtomicU64);

pub(crate) struct Counter([Stripe; STRIPES]);

impl Counter {
    pub(crate) const fn new() -> Self {
        Self([const { Stripe(AtomicU64::new(0)) }; STRIPES])
    }

    #[inline]
    pub(crate) fn increment(&self) {
        INDEX.with(|&i| self.0[i].0.fetch_add(1, Relaxed));
    }

    pub(crate) fn total(&self) -> u64 {
        self.0
            .iter()
            .fold(0u64, |sum, s| sum.wrapping_add(s.0.load(Relaxed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_survive_worker_exit_and_stripe_reuse() {
        let counter = Counter::new();
        for _ in 0..17 {
            std::thread::scope(|s| {
                for _ in 0..8 {
                    s.spawn(|| {
                        for _ in 0..1000 {
                            counter.increment();
                        }
                    });
                }
            });
        }
        assert_eq!(counter.total(), 136000);
    }
}
