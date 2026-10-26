//! One cached financial Run with optional owned execution metadata. Book,
//! selection and cancellation are borrowed only by a short-lived evaluator.
use super::*;
pub(crate) struct CachedExecution {
    run: Run,
    prepared: Option<Box<Prepared>>,
}
struct Prepared {
    memory: ExecutionMemory,
    prefix: Prefix,
}
#[derive(Clone, Copy)]
struct Prefix {
    open: Checkpoint,
    closed: Checkpoint,
    split: usize,
    through: Day,
    prepared_diagnostics: usize,
    revision: blake3::Hash,
}
pub(crate) struct Completed {
    state: ExecutionState,
    prefix: Prefix,
}
impl CachedExecution {
    pub(crate) fn minimal(run: Run) -> Self {
        Self {
            run,
            prepared: None,
        }
    }
    pub(crate) fn prepared(completed: Completed) -> Self {
        let Completed {
            state: ExecutionState { run, memory },
            prefix,
        } = completed;
        Self {
            run,
            prepared: Some(Box::new(Prepared { memory, prefix })),
        }
    }
    pub(crate) fn run(&self) -> &Run {
        &self.run
    }
    #[cfg(test)]
    pub(crate) fn retains_preparation(&self) -> bool {
        self.prepared.is_some()
    }
    pub(crate) fn continuation<'book, 'overlay>(
        &self,
        book: &'book Book,
        revision: &str,
        start: Day,
        at: Day,
        additional: impl EventProgram<'overlay>,
        closed: bool,
    ) -> Continuation<'book> {
        let Some(retained) = &self.prepared else {
            return Continuation::capture(Selection::all(book), start, at, additional, closed);
        };
        let sources = additional.control_sources();
        let selected = Selection::all(book);
        let (mut fresh, resolved) = prepare_reserved(
            book,
            selected,
            at,
            sources,
            ExecutionCapacity::Preparation,
            true,
            axiom_syntax::Never,
        );
        let diagnostics = fresh.state.run.diagnostics.len();
        let compatible = retained.prefix.revision == blake3::hash(revision.as_bytes())
            && start == retained.prefix.through
            && !selected
                .iter()
                .any(|event| event.day <= start && event.mode == Mode::Planned)
            && additional.after().is_none_or(|after| after >= start)
            && sources
                .iter()
                .all(|event| event.day > start && event.action != Action::Price)
            && retained
                .memory
                .controls
                .same_preparation(&fresh.state.memory.controls)
            && self.run.rates == fresh.state.run.rates
            && retained.memory.solutions.as_deref() == fresh.state.memory.solutions.as_deref()
            && retained.memory.unsolved == fresh.state.memory.unsolved
            && retained
                .memory
                .agenda
                .same_prefix(&fresh.state.memory.agenda, start)
            && self.run.diagnostics[..retained.prefix.prepared_diagnostics]
                == fresh.state.run.diagnostics;
        let split = selected.partition_point(|event| event.day <= start);
        let change_capacity = selected
            .len()
            .saturating_sub(split)
            .saturating_add(sources.len())
            .saturating_mul(2);
        if compatible {
            let mut state = ExecutionState {
                run: self.run.clone(),
                memory: retained.memory.clone(),
            };
            state.rewind(if closed {
                retained.prefix.closed
            } else {
                retained.prefix.open
            });
            if !state.memory.changes.is_empty() {
                state.freeze(axiom_syntax::Never);
            }
            state.run.at = at;
            state.memory.agenda.replace_plan(fresh.state.memory.agenda);
            state.memory.controls = fresh.state.memory.controls;
            state.memory.solutions = fresh.state.memory.solutions;
            state.branch_boundary();
            let mark = state.checkpoint();
            return Continuation {
                fold: Fold {
                    book,
                    selected,
                    control: axiom_syntax::Never,
                    state,
                },
                resolved,
                split: retained.prefix.split,
                mark,
                change_capacity,
                through: start,
                prepared_diagnostics: diagnostics,
            };
        }
        // The already-prepared cold fold is authoritative when any preparation
        // witness changes; no cached Run is installed into new metadata.
        if let Some(program) = &resolved {
            fresh.advance_open(program.iter_range(0..split), start, true, false, None);
        } else {
            fresh.advance_open(selected.iter_range(0..split), start, true, false, None);
        }
        if closed {
            fresh.close_through(start, true);
            fresh.sample_watches_through(start);
        }
        fresh.freeze();
        fresh.state.seal();
        let mark = fresh.state.checkpoint();
        Continuation {
            fold: fresh,
            resolved,
            split,
            mark,
            change_capacity,
            through: start,
            prepared_diagnostics: diagnostics,
        }
    }
}
impl std::fmt::Debug for CachedExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.run.fmt(f)
    }
}
impl Completed {
    pub(crate) fn controlled<C: axiom_syntax::Control + Copy>(
        book: &Book,
        at: Day,
        revision: &str,
        control: C,
    ) -> Result<Self, axiom_syntax::Cancelled> {
        let mut capture = Continuation::capture_controlled(
            Selection::all(book),
            at,
            at,
            &[],
            false,
            false,
            control,
        )?;
        capture.fold.close_through(at, true);
        capture.fold.sample_watches_through(at);
        control.checkpoint()?;
        let closed = capture.fold.checkpoint();
        capture.fold.monitor();
        capture.fold.report_overdue();
        control.checkpoint()?;
        capture.fold.freeze();
        control.checkpoint()?;
        capture.fold.state.trim_scratch();
        Ok(Self {
            state: capture.fold.state,
            prefix: Prefix {
                open: capture.mark,
                closed,
                split: capture.split,
                through: at,
                prepared_diagnostics: capture.prepared_diagnostics,
                revision: blake3::hash(revision.as_bytes()),
            },
        })
    }
}
#[cfg(test)]
mod tests;
