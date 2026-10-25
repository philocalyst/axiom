//! A word is forced only when every capacity-respecting placement agrees.
//! Fix each candidate edge and find a covering matching for the other words.
//! Augmenting paths use bounded-by-input scratch, without enumerating placements.
use smallvec::{SmallVec, smallvec};

pub(crate) type Choices = SmallVec<[usize; 4]>;
#[derive(Debug, PartialEq)]
pub(crate) enum Error {
    NoCandidate(usize),
    NoPlacement,
}
/// Retain precisely the edges that occur in some complete placement. Removing
/// an infeasible edge cannot remove a placement, so the graph can be pruned in
/// place while later tests borrow it. The caller owns the only candidate graph.
pub(crate) fn place(candidates: &mut [Choices], capacities: &[usize]) -> Result<(), Error> {
    if let Some(word) = candidates.iter().position(Choices::is_empty) {
        return Err(Error::NoCandidate(word));
    }
    let mut matching = Matching {
        capacities,
        assigned: smallvec![None; candidates.len()],
        used: smallvec![0; capacities.len()],
        via: smallvec![None; capacities.len()],
        queue: SmallVec::new(),
    };
    if !matching.covers(candidates, None) {
        return Err(Error::NoPlacement);
    }
    for word in 0..candidates.len() {
        let mut edge = 0;
        while candidates[word].len() > 1 && edge < candidates[word].len() {
            let slot = candidates[word][edge];
            if matching.covers(candidates, Some((word, slot))) {
                edge += 1;
            } else {
                candidates[word].remove(edge);
            }
        }
    }
    Ok(())
}
struct Matching<'a> {
    capacities: &'a [usize],
    assigned: SmallVec<[Option<usize>; 8]>,
    used: SmallVec<[usize; 8]>,
    via: SmallVec<[Option<usize>; 8]>,
    queue: SmallVec<[usize; 8]>,
}
impl Matching<'_> {
    fn covers(&mut self, candidates: &[Choices], fixed: Option<(usize, usize)>) -> bool {
        if fixed.is_some_and(|(_, slot)| self.capacities[slot] == 0) {
            return false;
        }
        self.assigned.fill(None);
        self.used.fill(0);
        for root in 0..candidates.len() {
            if fixed.is_some_and(|(word, _)| word == root) {
                continue;
            }
            self.via.fill(None);
            self.queue.clear();
            self.queue.push(root);
            let mut head = 0;
            let mut free = None;
            while head < self.queue.len() && free.is_none() {
                let word = self.queue[head];
                head += 1;
                for &slot in &candidates[word] {
                    if self.via[slot].is_some() {
                        continue;
                    }
                    self.via[slot] = Some(word);
                    let capacity = self.capacities[slot]
                        - usize::from(fixed.is_some_and(|(_, occupied)| occupied == slot));
                    if self.used[slot] < capacity {
                        free = Some(slot);
                        break;
                    }
                    self.queue.extend(
                        self.assigned
                            .iter()
                            .enumerate()
                            .filter_map(|(word, &at)| (at == Some(slot)).then_some(word)),
                    );
                }
            }
            let Some(mut slot) = free else { return false };
            loop {
                let word = self.via[slot].unwrap();
                let previous = self.assigned[word].replace(slot);
                self.used[slot] += 1;
                let Some(previous) = previous else { break };
                self.used[previous] -= 1;
                slot = previous;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn enumerated(
        candidates: &[Choices],
        capacities: &[usize],
    ) -> Result<SmallVec<[Choices; 8]>, Error> {
        if let Some(word) = candidates.iter().position(Choices::is_empty) {
            return Err(Error::NoCandidate(word));
        }
        fn visit(
            c: &[Choices],
            cap: &mut [usize],
            written: &mut Vec<usize>,
            all: &mut Vec<Vec<usize>>,
        ) {
            let Some(choices) = c.get(written.len()) else {
                all.push(written.clone());
                return;
            };
            for &slot in choices {
                if cap[slot] == 0 {
                    continue;
                }
                cap[slot] -= 1;
                written.push(slot);
                visit(c, cap, written, all);
                written.pop();
                cap[slot] += 1;
            }
        }
        let mut all = Vec::new();
        visit(
            candidates,
            &mut capacities.to_vec(),
            &mut Vec::new(),
            &mut all,
        );
        if all.is_empty() {
            return Err(Error::NoPlacement);
        }
        Ok((0..candidates.len())
            .map(|word| {
                let mut choices: Choices = all.iter().map(|p| p[word]).collect();
                choices.sort_unstable();
                choices.dedup();
                choices
            })
            .collect())
    }
    #[test]
    fn forced_edges_match_an_independent_small_graph_oracle() {
        let mut state = 0x9e3779b97f4a7c15_u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as usize
        };
        for case in 0..5000 {
            let words = next() % 7;
            let slots = next() % 5;
            let capacities: SmallVec<[usize; 8]> = (0..slots).map(|_| next() % 4).collect();
            let candidates: SmallVec<[Choices; 8]> = (0..words)
                .map(|_| {
                    let bits = next();
                    (0..slots).filter(|slot| bits >> slot & 1 != 0).collect()
                })
                .collect();
            let context = format!("case {case}: {candidates:?}, {capacities:?}");
            let expected = enumerated(&candidates, &capacities);
            let mut actual = candidates;
            let result = place(&mut actual, &capacities).map(|()| actual);
            assert_eq!(result, expected, "{context}");
        }
    }
    #[test]
    fn matching_has_no_word_or_slot_bitmask_limit() {
        let mut candidates: Vec<Choices> = (0..40).map(|_| (0..32).collect()).collect();
        let expected = candidates.clone();
        place(&mut candidates, &[2; 32]).unwrap();
        assert_eq!(candidates, expected);
        let mut candidates = [smallvec![0], smallvec![0], smallvec![0, 1]];
        place(&mut candidates, &[2, 1]).unwrap();
        let expected: [Choices; 3] = [smallvec![0], smallvec![0], smallvec![1]];
        assert_eq!(candidates, expected);
    }
}
