//! Small Windows parallel helpers.
//!
//! The Windows backend uses `rayon`, like the Unix backends, but exposes the
//! same tiny surface so call sites do not depend on rayon directly.

#[cfg(feature = "multithread")]
#[allow(dead_code)]
pub(crate) fn map<T, R, F>(items: Vec<T>, f: F) -> Vec<R>
where
    T: Send,
    R: Send,
    F: Fn(T) -> R + Sync + Send,
{
    use rayon::prelude::*;

    if items.len() < 4 {
        return items.into_iter().map(f).collect();
    }
    items.into_par_iter().map(f).collect()
}

#[cfg(not(feature = "multithread"))]
#[allow(dead_code)]
pub(crate) fn map<T, R, F>(items: Vec<T>, f: F) -> Vec<R>
where
    F: Fn(T) -> R,
{
    items.into_iter().map(f).collect()
}

#[cfg(feature = "multithread")]
#[allow(dead_code)]
pub(crate) fn join<A, B, FA, FB>(first: FA, second: FB) -> (A, B)
where
    A: Send,
    B: Send,
    FA: FnOnce() -> A + Send,
    FB: FnOnce() -> B + Send,
{
    rayon::join(first, second)
}

#[cfg(not(feature = "multithread"))]
#[allow(dead_code)]
pub(crate) fn join<A, B, FA, FB>(first: FA, second: FB) -> (A, B)
where
    FA: FnOnce() -> A,
    FB: FnOnce() -> B,
{
    (first(), second())
}

#[cfg(test)]
mod tests {
    use super::{join, map};

    #[test]
    fn map_preserves_order() {
        let values = (0..64).collect::<Vec<_>>();
        let doubled = map(values, |value| value * 2);
        assert_eq!(doubled, (0..64).map(|value| value * 2).collect::<Vec<_>>());
    }

    #[test]
    fn map_handles_empty_and_small_inputs() {
        assert!(map(Vec::<u8>::new(), u16::from).is_empty());
        assert_eq!(map(vec![1u8], u16::from), [1u16]);
        assert_eq!(map(vec![1u8, 2], u16::from), [1u16, 2]);
    }

    #[test]
    fn join_runs_both_closures() {
        let (first, second) = join(|| 20u32, || 22u32);
        assert_eq!(first + second, 42);
    }

    #[cfg(feature = "multithread")]
    #[test]
    fn map_uses_more_than_one_thread_when_available() {
        if rayon::current_num_threads() < 2 {
            return;
        }
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let results = map(vec![0u8; 8], {
            let barrier = std::sync::Arc::clone(&barrier);
            move |_| {
                barrier.wait();
                1u8
            }
        });
        assert_eq!(results, [1u8; 8]);
    }
}
