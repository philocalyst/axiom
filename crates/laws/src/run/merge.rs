//! Putting the counts of the components back in the order the laws would have made them in.
//!
//! Each component leaves its counts in order, each with its [`Pos`]. The book's counts are all of them in one order, and
//! the order is the positions': every count has its own, so there is one order and no ties to break. Merging is done in
//! parallel by cutting the order into ranges. Splitters are drawn from the streams; the count of each stream before a
//! splitter is a binary search; so every range of the merged order is known, with the stretch of each stream that goes
//! into it, and where it begins in the output. The output is cut at those places into disjoint `&mut` chunks, a worker is
//! handed several, and each writes the chunks of its ranges and nothing else.

use axiom_core::par;

use crate::tally::{Count, Pos};

/// Ranges of the merged order to cut it into for each worker: enough that the worker with the longest ones is not much
/// behind the one with the shortest.
const PER_WORKER: usize = 4;

/// The stretches of the streams that go into a range of the merged order, and the chunk of the output it is written to.
type Job<'a> = (Vec<&'a [(Pos, Count)]>, &'a mut [Count]);

/// All the counts of `streams`, each of which is in order, in order.
pub(super) fn counts(workers: usize, streams: Vec<Vec<(Pos, Count)>>) -> Vec<Count> {
    let total: usize = streams.iter().map(Vec::len).sum();
    let Some(&(_, first)) = streams.iter().flatten().next() else { return Vec::new() };
    let ranges = workers.max(1) * PER_WORKER;
    // The splitters: positions picked evenly from each stream, and then evenly from all of those, so that a range holds
    // about the same number of counts whichever streams they come from.
    let mut picked: Vec<Pos> = streams.iter().flat_map(|stream| (1..ranges).filter_map(|r| stream.get(r * stream.len() / ranges)).map(|&(at, _)| at)).collect();
    picked.sort_unstable();
    let splitters: Vec<Pos> = (1..ranges).filter_map(|r| picked.get(r * picked.len() / ranges)).copied().collect();
    // `cuts[r][s]` is where range `r` begins in stream `s`.
    let before = |splitter: Option<&Pos>| -> Vec<usize> {
        streams.iter().map(|stream| splitter.map_or(stream.len(), |&splitter| stream.partition_point(|&(at, _)| at < splitter))).collect()
    };
    let cuts: Vec<Vec<usize>> = std::iter::once(vec![0; streams.len()]).chain(splitters.iter().map(|s| before(Some(s)))).chain([before(None)]).collect();
    let mut out = vec![first; total];
    let mut rest = out.as_mut_slice();
    let mut jobs: Vec<Vec<Job<'_>>> = (0..workers.max(1)).map(|_| Vec::new()).collect();
    for (r, pair) in cuts.windows(2).enumerate() {
        let pieces: Vec<&[(Pos, Count)]> = streams.iter().zip(pair[0].iter().zip(&pair[1])).map(|(stream, (&from, &to))| &stream[from..to]).collect();
        let (chunk, tail) = std::mem::take(&mut rest).split_at_mut(pieces.iter().map(|piece| piece.len()).sum());
        rest = tail;
        let worker = r % jobs.len();
        jobs[worker].push((pieces, chunk));
    }
    par::each(&mut jobs, |_, jobs| {
        for (pieces, chunk) in jobs {
            let mut range: Vec<(Pos, Count)> = pieces.iter().flat_map(|piece| piece.iter().copied()).collect();
            // The pieces are runs already in order: this sort finds them and merges them, where an unstable one would not.
            range.sort_by_key(|&(at, _)| at);
            for (slot, (_, count)) in chunk.iter_mut().zip(range) {
                *slot = count;
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use axiom_core::{Day, Qty};
    use axiom_engine::Place;

    use super::*;
    use crate::ir::{LawId, TallyId};

    fn count(amount: i64) -> Count {
        Count { law: LawId(0), subject: Place(0), owner: Place(0), row: None, gain: None, day: Day(0), year: 2026, tally: TallyId(0), amount: Qty(amount), closing: false }
    }

    /// Streams of counts at places drawn from a fixed stream of numbers, each stream in order, all places distinct.
    fn streams(lengths: &[usize]) -> Vec<Vec<(Pos, Count)>> {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let mut places: Vec<u64> = (0..lengths.iter().sum::<usize>() as u64).collect();
        for i in (1..places.len()).rev() {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            places.swap(i, (state >> 33) as usize % (i + 1));
        }
        let mut places = places.into_iter();
        lengths
            .iter()
            .map(|&len| {
                let mut stream: Vec<(Pos, Count)> = places.by_ref().take(len).map(|p| (Pos::new(p / 7, (p % 7) as u32, 3), count(p as i64))).collect();
                stream.sort_by_key(|&(at, _)| at);
                stream
            })
            .collect()
    }

    #[test]
    fn the_counts_come_out_in_the_order_of_their_places_on_any_number_of_workers() {
        for lengths in [&[][..], &[0, 0], &[1], &[5, 0, 9], &[400, 3, 1_000, 77], &[2_000]] {
            let streams = streams(lengths);
            let mut want: Vec<(Pos, Count)> = streams.iter().flatten().copied().collect();
            want.sort_by_key(|&(at, _)| at);
            let want: Vec<Count> = want.into_iter().map(|(_, count)| count).collect();
            for workers in [1, 2, 3, 8, 64] {
                assert_eq!(counts(workers, streams.clone()), want, "{lengths:?} on {workers} workers");
            }
        }
    }
}
