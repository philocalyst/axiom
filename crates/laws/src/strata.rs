//! Which laws can be evaluated at the same time (DESIGN §2.7).
//!
//! A law that only counts reads no tally: what it counts is a filtered sum of the flows, whatever the other laws count.
//! Such laws depend on nothing and on each other not at all, so they make the first stratum and are evaluated apart.
//! A law that reads a tally (`require value(tally(wages), USD) <= cap`) is judged on what was counted by the flow it is
//! asked about, so it waits for the laws that count that tally: it is in the stratum above the highest of theirs. Laws
//! that read what each other count, or what they count themselves (a limit that counts its own tally and requires it
//! stay under a cap), have no first one to run before the rest: they are one *component*, evaluated together in the order
//! the flows come, and a component is as far up as what it reads from outside it.
//!
//! Only the laws asked in the course of the flows have strata: the laws that watch flows, gains, balances and spending,
//! and those that consume the basis of an asset. A law set for a day (`by`, `each`) or for the close of a year runs
//! after, over everything counted, in the order of what it reads ([`crate::compile`] checks it has one).
//!
//! The basis of assets is a third thing laws share besides tallies. All the laws that consume take from the same parts,
//! and what a part has left depends on who took first, so they are one component; and a sale is a gain only when the
//! laws have taken what they take, so a law that watches gains is above the laws that consume.

use std::collections::BTreeMap;

use crate::ir::{Law, LawId, Trigger};

/// What laws share besides tallies, numbered after them: the basis the laws that consume take from assets.
const BASIS: u32 = u32::MAX;

/// Whether the law is asked in the course of the flows.
fn asked_with_the_flows(law: &Law) -> bool {
    law.trigger.on_flows() || law.consumes().is_some()
}

fn reads(law: &Law) -> impl Iterator<Item = u32> + '_ {
    let basis = (law.consumes().is_some() || law.trigger == Trigger::Gain).then_some(BASIS);
    law.reads.iter().map(|tally| tally.0).chain(basis)
}

fn writes(law: &Law) -> impl Iterator<Item = u32> + '_ {
    law.writes.iter().map(|tally| tally.0).chain(law.consumes().map(|_| BASIS))
}

/// The strata of the laws asked in the course of the flows, lowest first. Each stratum is a list of components, and each
/// component the laws to evaluate together, by number.
pub(crate) fn strata(laws: &[Law]) -> Vec<Vec<Vec<LawId>>> {
    let asked: Vec<usize> = (0..laws.len()).filter(|&i| asked_with_the_flows(&laws[i])).collect();
    // `before[a]` holds the laws that must come after the law `a`: those that read what it writes.
    let before: Vec<Vec<usize>> = asked
        .iter()
        .map(|&a| (0..asked.len()).filter(|&b| writes(&laws[a]).any(|w| reads(&laws[asked[b]]).any(|r| r == w))).collect())
        .collect();
    let mut found = Components { before: &before, index: vec![None; asked.len()], low: vec![0; asked.len()], open: vec![false; asked.len()], stack: Vec::new(), next: 0, done: Vec::new() };
    (0..asked.len()).for_each(|law| {
        if found.index[law].is_none() {
            found.visit(law);
        }
    });
    // Tarjan finds a component after every component it leads to, so the reverse is an order in which each comes after
    // the ones it reads from; a component is one stratum above the highest of those.
    let mut component = vec![0; asked.len()];
    for (c, members) in found.done.iter().enumerate() {
        members.iter().for_each(|&law| component[law] = c);
    }
    let mut level = vec![0; found.done.len()];
    for (c, members) in found.done.iter().enumerate().rev() {
        for &law in members {
            for &after in &before[law] {
                if component[after] != c {
                    level[component[after]] = level[component[after]].max(level[c] + 1);
                }
            }
        }
    }
    let mut strata: BTreeMap<usize, Vec<Vec<LawId>>> = BTreeMap::new();
    for (c, members) in found.done.iter().enumerate() {
        let mut ids: Vec<LawId> = members.iter().map(|&law| LawId(asked[law] as u32)).collect();
        ids.sort();
        strata.entry(level[c]).or_default().push(ids);
    }
    strata
        .into_values()
        .map(|mut components| {
            components.sort();
            components
        })
        .collect()
}

/// Tarjan's strongly connected components of the laws that must come after one another.
struct Components<'g> {
    before: &'g [Vec<usize>],
    index: Vec<Option<usize>>,
    low: Vec<usize>,
    open: Vec<bool>,
    stack: Vec<usize>,
    next: usize,
    done: Vec<Vec<usize>>,
}

impl Components<'_> {
    fn visit(&mut self, law: usize) {
        self.index[law] = Some(self.next);
        self.low[law] = self.next;
        self.next += 1;
        self.stack.push(law);
        self.open[law] = true;
        let before = self.before;
        for &after in &before[law] {
            match self.index[after] {
                None => {
                    self.visit(after);
                    self.low[law] = self.low[law].min(self.low[after]);
                }
                Some(seen) if self.open[after] => self.low[law] = self.low[law].min(seen),
                Some(_) => {}
            }
        }
        if Some(self.low[law]) == self.index[law] {
            let mut members = Vec::new();
            while let Some(member) = self.stack.pop() {
                self.open[member] = false;
                members.push(member);
                if member == law {
                    break;
                }
            }
            self.done.push(members);
        }
    }
}

#[cfg(test)]
mod tests {
    use axiom_model::{Book, Source};
    use axiom_syntax::Severity;

    use crate::ir::{LawId, Origin};

    /// The strata of the project laws in `text` (not those of the standard library), as the names of the laws of each
    /// component of each stratum.
    fn shape(text: &str) -> Vec<Vec<Vec<String>>> {
        let text = format!("base USD\nuse std\n\n{text}");
        let book = Book::read(&[Source { path: "book.ax", text: &text }]);
        let (laws, diagnostics) = crate::compile(&book);
        assert!(diagnostics.iter().all(|d| d.severity != Severity::Error), "{diagnostics:?}");
        let project = |component: &Vec<LawId>| component.iter().all(|&law| laws.law(law).system == Origin::Project);
        let named = |component: &Vec<LawId>| component.iter().map(|&law| laws.law(law).name.clone()).collect();
        let strata = laws.strata.iter().map(|stratum| stratum.iter().filter(|c| project(c)).map(named).collect::<Vec<Vec<String>>>());
        strata.filter(|stratum| !stratum.is_empty()).collect()
    }

    fn names(strata: &[Vec<Vec<&str>>]) -> Vec<Vec<Vec<String>>> {
        strata.iter().map(|s| s.iter().map(|c| c.iter().map(|&name| name.to_owned()).collect()).collect()).collect()
    }

    #[test]
    fn laws_that_only_count_are_all_in_the_first_stratum_and_apart() {
        let strata = shape("law a\n  on in\n  count amount as x\nlaw b\n  on out\n  count amount as x\nlaw c\n  on in\n  count -amount as y\n");
        assert_eq!(strata, names(&[vec![vec!["a"], vec!["b"], vec!["c"]]]));
    }

    #[test]
    fn a_law_is_one_stratum_above_the_highest_law_that_counts_what_it_reads() {
        let strata = shape(
            "law a\n  on in\n  count amount as x\n\
             law b\n  on in\n  count value(tally(x), USD) as y\n\
             law c\n  on in\n  require value(tally(y), USD) <= 5 USD \"c\"\n\
             law d\n  on in\n  require value(tally(x), USD) <= 5 USD \"d\"\n",
        );
        assert_eq!(strata, names(&[vec![vec!["a"]], vec![vec!["b"], vec!["d"]], vec![vec!["c"]]]));
    }

    #[test]
    fn a_law_that_reads_its_own_tally_is_alone_and_laws_that_read_each_others_are_together() {
        let strata = shape(
            "law own\n  on in\n  count amount as x\n  require value(tally(x), USD) <= 5 USD \"own\"\n\
             law p\n  on in\n  count amount as p\n  require value(tally(q), USD) <= 5 USD \"p\"\n\
             law q\n  on in\n  count amount as q\n  require value(tally(p), USD) <= 5 USD \"q\"\n",
        );
        assert_eq!(strata, names(&[vec![vec!["own"], vec!["p", "q"]]]));
    }

    #[test]
    fn laws_set_for_a_day_are_not_asked_among_the_flows() {
        let strata = shape("law a\n  on in\n  count amount as x\nlaw closes\n  each year closing 04-15\n  count value(tally(x), USD) as y\nlaw on-the-day\n  by 2026-01-01\n  count 1 USD as z\n");
        assert_eq!(strata, names(&[vec![vec!["a"]]]));
    }
}
