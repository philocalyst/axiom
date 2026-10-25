//! Dependencies between legal programs, compiled as a sparse graph. Only laws
//! on the same occasion are ordered together; physical time orders the rest.
use crate::{Book, Code, Diagnostic, Instruction, Sym, Trigger};
use std::{cmp::Reverse, collections::BinaryHeap};

fn occasion(trigger: Trigger) -> u8 {
    match trigger {
        Trigger::In => 0,
        Trigger::Out => 1,
        Trigger::Gain => 2,
        Trigger::Spend => 3,
        Trigger::Always => 4,
        Trigger::Post => 5,
        _ => 6,
    }
}
pub(crate) fn sort(book: &mut Book, linked: &[crate::expr::ExprId]) {
    // Resolve literal line arguments even when no law has counted into that
    // line yet. Reading an empty tally is zero, not an unknown expression name.
    for program in linked.iter().filter_map(|id| {
        book.expressions[id.0 as usize]
            .view(&book.code, &book.sources, &book.libraries)
            .program()
            .ok()
    }) {
        for line in program.tally_reads() {
            book.names.intern(line);
        }
    }
    let count = book.rules.len();
    if count < 2 {
        return;
    }
    let mut writers: Vec<(u8, Sym, usize)> = book
        .rules
        .iter()
        .enumerate()
        .flat_map(|(at, rule)| {
            rule.steps(book)
                .iter()
                .map(|step| &step.kind)
                .filter_map(move |effect| match effect {
                    Instruction::Count { name, .. } => Some((occasion(rule.trigger), *name, at)),
                    _ => None,
                })
        })
        .collect();
    writers.sort_unstable();
    writers.dedup();
    let mut edges = Vec::new();
    for (reader, rule) in book.rules.iter().enumerate() {
        for program in rule
            .steps(book)
            .iter()
            .flat_map(|step| {
                step.kind.expressions().chain(
                    match step.kind {
                        Instruction::Budget(index) => Some(&book.budgets[index as usize]),
                        _ => None,
                    }
                    .into_iter()
                    .flat_map(|budget| budget.expressions()),
                )
            })
            .filter_map(|id| book.expression(id).program().ok())
        {
            for line in program
                .tally_reads()
                .filter_map(|line| book.names.get(line))
            {
                let key = (occasion(rule.trigger), line);
                let from = writers.partition_point(|&(phase, name, _)| (phase, name) < key);
                let until = writers.partition_point(|&(phase, name, _)| (phase, name) <= key);
                edges.extend(
                    writers[from..until]
                        .iter()
                        .filter(|&&(_, _, writer)| writer != reader)
                        .map(|&(_, _, writer)| (writer, reader)),
                );
            }
        }
    }
    edges.sort_unstable();
    edges.dedup();
    // Sorted edges already form sparse rows. No vector or hash set per law.
    let mut offsets = vec![0; count + 1];
    let mut waiting = vec![0; count];
    for &(writer, reader) in &edges {
        offsets[writer + 1] += 1;
        waiting[reader] += 1;
    }
    for index in 1..offsets.len() {
        offsets[index] += offsets[index - 1];
    }
    let mut ready: BinaryHeap<_> = (0..count)
        .filter(|&at| waiting[at] == 0)
        .map(Reverse)
        .collect();
    let mut order = Vec::with_capacity(count);
    while let Some(Reverse(at)) = ready.pop() {
        order.push(at);
        for &(_, reader) in &edges[offsets[at]..offsets[at + 1]] {
            waiting[reader] -= 1;
            if waiting[reader] == 0 {
                ready.push(Reverse(reader));
            }
        }
    }
    if order.len() != count {
        diagnose_cycles(book, &edges, &offsets, &waiting);
        order.extend((0..count).filter(|&at| waiting[at] != 0));
    }
    let mut written: Vec<_> = std::mem::take(&mut book.rules)
        .into_iter()
        .map(Some)
        .collect();
    book.rules = order
        .into_iter()
        .map(|at| {
            written[at]
                .take()
                .expect("a topological permutation visits each law once")
        })
        .collect();
}
fn diagnose_cycles(
    book: &mut Book,
    edges: &[(usize, usize)],
    offsets: &[usize],
    waiting: &[usize],
) {
    let mut color = vec![0_u8; waiting.len()];
    let mut parent = vec![usize::MAX; waiting.len()];
    let mut reported = vec![false; waiting.len()];
    let mut stack = Vec::new();
    for start in 0..waiting.len() {
        if waiting[start] == 0 || color[start] != 0 {
            continue;
        }
        color[start] = 1;
        stack.push((start, offsets[start]));
        while let Some((at, cursor)) = stack.last_mut() {
            if *cursor == offsets[*at + 1] {
                color[*at] = 2;
                stack.pop();
                continue;
            }
            let next = edges[*cursor].1;
            *cursor += 1;
            if waiting[next] == 0 {
                continue;
            }
            match color[next] {
                0 => {
                    parent[next] = *at;
                    color[next] = 1;
                    stack.push((next, offsets[next]));
                }
                1 => {
                    let mut cycle = vec![next];
                    let mut last = *at;
                    while last != next {
                        cycle.push(last);
                        last = parent[last];
                    }
                    if cycle.iter().all(|&at| reported[at]) {
                        continue;
                    }
                    let names: Vec<_> = cycle
                        .iter()
                        .map(|&at| book.text(book.rules[at].name))
                        .collect();
                    let mut diagnostic = Diagnostic::error(
                        Code::Cycle,
                        book.rules[next].location,
                        format!(
                            "law tally dependencies form a cycle: {}",
                            names.join(" -> ")
                        ),
                    );
                    for &at in &cycle {
                        reported[at] = true;
                        diagnostic.related.push(book.rules[at].location);
                    }
                    book.diagnostics.push(diagnostic);
                }
                _ => {}
            }
        }
    }
}

/// Keep the primary instruction arena in the same canonical order as its rules.
/// Only the permutation is temporary; instruction values are moved in place.
pub(crate) fn steps(
    book: &mut Book,
    control: &dyn axiom_syntax::Control,
) -> Result<(), axiom_syntax::Cancelled> {
    control.checkpoint()?;
    if book
        .rules
        .windows(2)
        .any(|rules| rules[0].steps.end != rules[1].steps.start)
    {
        let mut destinations = vec![usize::MAX; book.steps.len()];
        let mut next = 0;
        for rule in &mut book.rules {
            control.checkpoint()?;
            let first = next;
            for old in rule.steps.clone() {
                control.checkpoint()?;
                assert_eq!(
                    destinations[old],
                    usize::MAX,
                    "primary rule ranges are disjoint"
                );
                destinations[old] = next;
                next += 1;
            }
            rule.steps = first..next;
        }
        assert_eq!(
            next,
            destinations.len(),
            "primary rule ranges cover the arena"
        );
        for old in 0..destinations.len() {
            control.checkpoint()?;
            while destinations[old] != old {
                control.checkpoint()?;
                let new = destinations[old];
                book.steps.swap(old, new);
                destinations.swap(old, new);
            }
        }
    }
    book.steps.shrink_to_fit();
    Ok(())
}
