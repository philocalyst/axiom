//! Parallel work without locks (DESIGN §3): scoped threads, a shared cursor, and results nobody else can touch.
//!
//! The kernel's parallelism is of one shape. What the workers read is a shared reference (`&T` with `T: Sync`), seen by
//! all of them at once and never changed while they run. What a worker writes is its own: a slot it claimed, a chunk of
//! an output the borrow checker has split for it, or a value it returns. Nothing is shared and mutated, so there is no
//! `Mutex`, no `RwLock`, no `Arc` and no channel anywhere, and nothing here is `unsafe`.
//!
//! Work is *claimed*, as a log writer reserves space: one `fetch_add` on an [`AtomicUsize`] hands each worker the
//! next unclaimed index, and no index is handed out twice, so the claimant owns that index's result outright. That makes
//! [`map`] dynamic: a worker that draws light items simply claims more of them. [`fill`] and [`each`] are static: the
//! output is cut into disjoint `&mut` chunks (`chunks_mut`, `split_at_mut`) before any thread starts, and each worker is
//! handed its own. Both give the answer a single thread gives, to the byte, because a result is placed where its index
//! says and never where its worker happened to finish.
//!
//! A job too small to repay starting threads runs on the calling thread, by the same code with one worker.

use std::ops::Range;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, ScopedJoinHandle};

/// Elements a worker should have at least, for work as light as copying a field (a few nanoseconds each). Starting and
/// joining eight scoped threads takes about 50µs, and a parallel sort does it half a dozen times; measured on sorting
/// positions, two workers beat one from about 64,000 rows and eight from about 500,000, which is where this puts them.
pub const LIGHT: usize = 32_768;

/// The threads the machine offers, read once.
pub fn available() -> usize {
    static AVAILABLE: OnceLock<usize> = OnceLock::new();
    *AVAILABLE.get_or_init(|| thread::available_parallelism().map_or(1, usize::from))
}

/// Workers worth starting for `len` light elements: at least [`LIGHT`] each, and no more than the machine has.
pub fn workers(len: usize) -> usize {
    workers_of(len, LIGHT)
}

/// Workers worth starting for `len` units of work when a worker should have at least `grain` of them to repay its
/// start: the grain is the caller's to measure, as [`LIGHT`] was for elements as light as a copied field.
pub fn workers_of(len: usize, grain: usize) -> usize {
    (len / grain.max(1)).clamp(1, available())
}

/// `workers`, or as many fewer as `len` light elements leave work for: the threads to start by a caller that is told how
/// many it may.
pub fn enough(workers: usize, len: usize) -> usize {
    workers.min(self::workers(len)).max(1)
}

/// `len` split into `parts` consecutive ranges of nearly equal size (the first `len % parts` are one longer).
pub fn split(len: usize, parts: usize) -> Vec<Range<usize>> {
    let parts = parts.max(1);
    let (size, extra) = (len / parts, len % parts);
    let mut start = 0;
    (0..parts)
        .map(|part| {
            let range = start..start + size + usize::from(part < extra);
            start = range.end;
            range
        })
        .collect()
}

/// `f` of every item, in the order of the items. The items are heavy (a law, a key, a day): there is a worker for each,
/// up to the machine's threads, and they claim items as they finish the last.
pub fn map<T: Sync, R: Send + Sync>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    map_on(available().min(items.len()), items, f)
}

/// [`map`] on exactly `workers` threads (one means the calling thread): for a caller whose answer must not depend on
/// how many there are, and says so in a test.
pub fn map_on<T: Sync, R: Send + Sync>(workers: usize, items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if workers <= 1 || items.len() <= 1 {
        return items.iter().map(f).collect();
    }
    let slots: Vec<OnceLock<R>> = items.iter().map(|_| OnceLock::new()).collect();
    let cursor = AtomicUsize::new(0);
    run(workers, || {
        loop {
            // Relaxed is enough: the cursor only has to hand each index to one worker. What a worker stored in a slot
            // reaches the caller by the join at the end of `run`, which orders everything the worker did before it.
            let index = cursor.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else { break };
            // This worker is the only one to have drawn `index`, so the slot is empty and this fills it.
            slots[index].get_or_init(|| f(item));
        }
    });
    slots.into_iter().map(|slot| slot.into_inner().expect("a slot below the end of the cursor was filled by its claimant")).collect()
}

/// `(a(), b())`, the two at the same time: `b` on a thread of its own, `a` on the calling thread.
pub fn join<A, B: Send>(a: impl FnOnce() -> A, b: impl FnOnce() -> B + Send) -> (A, B) {
    thread::scope(|scope| {
        let b = scope.spawn(b);
        let a = a();
        match b.join() {
            Ok(b) => (a, b),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

/// `f(i, &mut out[i])` for every element, the output cut into one chunk of consecutive elements for each worker.
/// The elements are light (see [`LIGHT`]): there are as many workers as `out` is long enough for.
pub fn fill<R: Send>(out: &mut [R], f: impl Fn(usize, &mut R) + Sync) {
    fill_on(workers(out.len()), out, f);
}

/// [`fill`] on exactly `workers` threads (one means the calling thread).
pub fn fill_on<R: Send>(workers: usize, out: &mut [R], f: impl Fn(usize, &mut R) + Sync) {
    let size = out.len().div_ceil(workers.max(1)).max(1);
    let mut chunks: Vec<(usize, &mut [R])> = out.chunks_mut(size).enumerate().map(|(chunk, elements)| (chunk * size, elements)).collect();
    each(&mut chunks, |_, (first, elements)| elements.iter_mut().enumerate().for_each(|(i, element)| f(*first + i, element)));
}

/// `f(i, &mut states[i])` for every state, each on a thread of its own (the first on the calling thread). The states
/// are what the caller handed out to its workers, usually chunks of an output it split with the borrow checker's help:
/// a state is borrowed by one worker alone, so what it holds can be written without anything shared.
pub fn each<S: Send>(states: &mut [S], f: impl Fn(usize, &mut S) + Sync) {
    let Some((first, rest)) = states.split_first_mut() else { return };
    let f = &f;
    thread::scope(|scope| {
        let helpers: Vec<_> = rest.iter_mut().enumerate().map(|(i, state)| scope.spawn(move || f(i + 1, state))).collect();
        f(0, first);
        wait(helpers);
    });
}

/// The elements `input` makes of every chunk, in chunk order, stably sorted by `key`, which is less than `radix`: the
/// keys' ranges come out in key order, and within a key the elements are as the chunks hold them.
///
/// A stable counting sort that needs no lock. Worker `w` counts what chunk `w` holds of each key; from the counts, the
/// one output is cut into a segment for every (key, chunk), in that order, and the segments of chunk `w` go to worker
/// `w` alone. A segment is a `&mut` slice the borrow checker made by splitting, so a worker can write nothing outside
/// its own. `radix` is the keys' number: the counts are `radix` for each chunk, so it is for small dense keys, a unit or
/// a place or a day, and not for ids.
pub fn counting_sort<D, I>(chunks: &[Range<usize>], radix: usize, input: impl Fn(Range<usize>) -> I + Sync, key: impl Fn(&D) -> usize + Sync) -> Vec<D>
where
    D: Copy + Default + Send + Sync,
    I: Iterator<Item = D>,
{
    let counts: Vec<Vec<usize>> = map_on(chunks.len(), chunks, |chunk| {
        let mut counts = vec![0; radix];
        input(chunk.clone()).for_each(|element| counts[key(&element)] += 1);
        counts
    });
    let mut out = vec![D::default(); counts.iter().flatten().sum()];
    let mut rest = out.as_mut_slice();
    let mut segments: Vec<Vec<&mut [D]>> = chunks.iter().map(|_| Vec::with_capacity(radix)).collect();
    for k in 0..radix {
        for (worker, counted) in counts.iter().enumerate() {
            let (segment, tail) = std::mem::take(&mut rest).split_at_mut(counted[k]);
            segments[worker].push(segment);
            rest = tail;
        }
    }
    let mut workers: Vec<(Range<usize>, Vec<&mut [D]>)> = chunks.iter().cloned().zip(segments).collect();
    each(&mut workers, |_, (chunk, segments)| {
        let mut written = vec![0; radix];
        for element in input(chunk.clone()) {
            let k = key(&element);
            segments[k][written[k]] = element;
            written[k] += 1;
        }
    });
    out
}

/// Runs `work` on `workers` threads, the first the calling thread, and returns when all have.
fn run(workers: usize, work: impl Fn() + Sync) {
    thread::scope(|scope| {
        let helpers: Vec<_> = (1..workers).map(|_| scope.spawn(&work)).collect();
        work();
        wait(helpers);
    });
}

/// Waits for the helpers, and if one panicked, panics with what it panicked with.
fn wait(helpers: Vec<ScopedJoinHandle<'_, ()>>) {
    for helper in helpers {
        if let Err(panic) = helper.join() {
            std::panic::resume_unwind(panic);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Work of very different weights, so that the order in which workers finish is not the order of the items.
    fn weigh(i: &u64) -> u64 {
        (0..(i * 7919 % 2_000)).fold(*i, |acc, k| acc.wrapping_mul(31).wrapping_add(k))
    }

    #[test]
    fn map_keeps_the_order_of_the_items_however_many_workers() {
        let items: Vec<u64> = (0..500).collect();
        let alone = map_on(1, &items, weigh);
        assert_eq!(alone, items.iter().map(weigh).collect::<Vec<_>>());
        for workers in [2, 3, 8, 64] {
            assert_eq!(map_on(workers, &items, weigh), alone, "{workers} workers");
        }
        assert_eq!(map(&items, weigh), alone);
        assert!(map_on(8, &[] as &[u64], weigh).is_empty());
    }

    #[test]
    fn every_item_is_claimed_once() {
        let hits: Vec<AtomicUsize> = (0..300).map(|_| AtomicUsize::new(0)).collect();
        let indices: Vec<usize> = (0..hits.len()).collect();
        map_on(7, &indices, |&i| hits[i].fetch_add(1, Ordering::Relaxed));
        assert!(hits.iter().all(|hit| hit.load(Ordering::Relaxed) == 1));
    }

    #[test]
    fn fill_writes_each_element_from_its_index_alone() {
        for len in [0, 1, 2, 7, 100, 1_001] {
            let mut alone = vec![0u64; len];
            fill_on(1, &mut alone, |i, x| *x = weigh(&(i as u64)));
            for workers in [2, 3, 8, 64] {
                let mut many = vec![0u64; len];
                fill_on(workers, &mut many, |i, x| *x = weigh(&(i as u64)));
                assert_eq!(many, alone, "{len} elements on {workers} workers");
            }
        }
    }

    #[test]
    fn each_gives_every_state_to_one_worker() {
        let mut states: Vec<Vec<usize>> = vec![Vec::new(); 6];
        each(&mut states, |i, state| state.push(i));
        assert_eq!(states, (0..6).map(|i| vec![i]).collect::<Vec<_>>());
        each(&mut Vec::<u8>::new(), |_, _| unreachable!("no states, no work"));
    }

    #[test]
    fn counting_sort_is_a_stable_sort_whatever_the_chunks() {
        let keys: Vec<u32> = (0..1_000u32).map(|i| i.wrapping_mul(2_654_435_761) >> 27).collect();
        let mut want: Vec<u32> = (0..keys.len() as u32).collect();
        want.sort_by_key(|&i| keys[i as usize]);
        for workers in [1, 2, 3, 11, 64] {
            let chunks = split(keys.len(), workers);
            let sorted = counting_sort(&chunks, 32, |chunk| chunk.map(|i| i as u32), |&i| keys[i as usize] as usize);
            assert_eq!(sorted, want, "{workers} chunks");
        }
        assert!(counting_sort(&split(0, 3), 4, |chunk| chunk.map(|i| i as u32), |&i| i as usize).is_empty());
    }

    #[test]
    fn splits_cover_the_length_once() {
        for (len, parts) in [(0, 3), (1, 3), (10, 3), (10, 10), (10, 64), (1_000_003, 11)] {
            let ranges = split(len, parts);
            assert_eq!(ranges.len(), parts);
            assert_eq!(ranges.first().map(|r| r.start), Some(0));
            assert!(ranges.windows(2).all(|pair| pair[0].end == pair[1].start));
            assert_eq!(ranges.last().map(|r| r.end), Some(len));
            let (shortest, longest) = ranges.iter().fold((usize::MAX, 0), |(lo, hi), r| (lo.min(r.len()), hi.max(r.len())));
            assert!(longest - shortest <= 1, "{len} in {parts}");
        }
        assert_eq!(workers(10), 1);
        assert!((1..=available()).contains(&workers(usize::MAX)));
        assert_eq!((workers_of(0, 100), workers_of(99, 100)), (1, 1));
        assert_eq!(workers_of(200, 100), 2.min(available()));
    }

    #[test]
    fn join_returns_both_and_lets_each_borrow_what_it_likes() {
        let (words, mut count) = (vec!["a", "bb", "ccc"], 0);
        let (lengths, total) = join(|| words.iter().map(|w| w.len()).collect::<Vec<_>>(), || words.iter().map(|w| w.len()).sum::<usize>());
        count += total;
        assert_eq!((lengths, count), (vec![1, 2, 3], 6));
    }

    #[test]
    #[should_panic(expected = "boom in b")]
    fn a_panic_in_the_second_of_a_join_reaches_the_caller() {
        join(|| 1, || -> u8 { panic!("boom in b") });
    }

    #[test]
    #[should_panic(expected = "boom at 57")]
    fn a_panic_in_a_worker_reaches_the_caller_with_its_message() {
        let items: Vec<u64> = (0..100).collect();
        map_on(4, &items, |&i| {
            assert!(i != 57, "boom at {i}");
            weigh(&i)
        });
    }

    #[test]
    #[should_panic(expected = "boom in chunk")]
    fn a_panic_in_a_chunk_reaches_the_caller_too() {
        let mut out = vec![0u8; 100];
        fill_on(4, &mut out, |i, _| assert!(i != 80, "boom in chunk {i}"));
    }
}
