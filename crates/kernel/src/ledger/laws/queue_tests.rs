use super::*;

// Pinned pre-change queue algorithm: raw task sequence oracle, not another shipping path.
impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    fn queue_rules_legacy(
        &self,
        tasks: &mut Vec<RuleTask>,
        event_index: usize,
        event: &Event,
        movement: &Movement,
        depth: u16,
    ) -> Result<(), Fault> {
        let Amounts {
            outgoing: out,
            incoming,
        } = movement.quantities;
        let ends = movement
            .fact
            .places(&self.state.run)
            .unwrap_or((Place::Account(event.from), Place::Account(event.to)));
        let input = Occasion {
            at: OccasionAt::Other,
            event: event_index,
            anchor: event.anchor,
            gain: movement.gain,
            realized: None,
            amount: out,
            depth,
        };
        // Reversed stack order: leave, realize each slice, arrive, touch, spend,
        // invariants, then the flush barrier lets offspring post.
        for trigger in [
            Trigger::Always,
            Trigger::Spend,
            Trigger::Post,
            Trigger::In,
            Trigger::Gain,
            Trigger::Out,
        ] {
            if trigger == Trigger::Gain {
                for realized in movement.realizations.clone().rev() {
                    let slice = &self.state.run.realizations[realized];
                    self.queue_trigger_legacy(
                        tasks,
                        event,
                        ends,
                        Occasion {
                            gain: slice.gain,
                            amount: Amount::Known(slice.quantity),
                            realized: Some(realized),
                            ..input
                        },
                        trigger,
                    );
                }
            } else if trigger == Trigger::Spend {
                let start = tasks.len();
                for &(subject, amount) in &movement.spent {
                    for &binding in self
                        .book
                        .governance
                        .places
                        .get(&(trigger, subject))
                        .into_iter()
                        .flatten()
                    {
                        self.queue_binding_legacy(
                            tasks,
                            binding,
                            Occasion {
                                amount: Amount::Known(amount),
                                ..input
                            },
                            event,
                            trigger,
                        );
                    }
                }
                sort_tasks_legacy(&mut tasks[start..]);
            } else {
                let first = tasks.len();
                self.queue_trigger_legacy(
                    tasks,
                    event,
                    ends,
                    Occasion {
                        amount: if trigger == Trigger::In {
                            incoming
                        } else {
                            out
                        },
                        ..input
                    },
                    trigger,
                );
                if trigger == Trigger::Post && movement.fact.has_purpose(self.book, &self.state.run)
                {
                    let mut pieces = crate::recognition::Pieces::new();
                    crate::recognition::project(
                        self.book,
                        &self.state.run,
                        movement.fact,
                        &mut pieces,
                    )
                    .map_err(|code| Fault::new(code, "purpose recognition failed"))?;
                    crate::recognition::coalesce_occasions(&mut pieces)
                        .map_err(|code| Fault::new(code, "purpose recognition failed"))?;
                    for piece in pieces {
                        // A returned motion is another actual law occasion.
                        // Write-offs have no physical movement and enter through
                        // their separate fact, never this posting boundary.
                        let projected = Occasion {
                            amount: piece.occasion_amount(&self.state.run),
                            at: OccasionAt::Purpose(Focus {
                                purpose: piece.purpose,
                                object: piece.object,
                                owner: piece.owner,
                                covers: piece.covers(),
                            }),
                            ..input
                        };
                        for endpoint in [piece.purpose, piece.object] {
                            if endpoint == Sym(0) {
                                continue;
                            }
                            for &binding in self
                                .book
                                .governance
                                .places
                                .get(&(trigger, endpoint))
                                .into_iter()
                                .flatten()
                            {
                                self.queue_binding_legacy(
                                    tasks, binding, projected, event, trigger,
                                );
                            }
                        }
                    }
                    sort_tasks_legacy(&mut tasks[first..]);
                }
            }
        }
        Ok(())
    }
    fn queue_trigger_legacy(
        &self,
        tasks: &mut Vec<RuleTask>,
        event: &Event,
        (from, to): (Place, Place),
        input: Occasion,
        trigger: Trigger,
    ) {
        let book = self.book;
        let from = input.realized.map_or(from, |index| {
            Place::Account(self.state.run.realizations[index].from)
        });
        let endpoints = match trigger {
            Trigger::In => [Some(to), None],
            Trigger::Out | Trigger::Gain => [Some(from), None],
            _ => [Some(from), (to != from).then_some(to)],
        };
        for place in endpoints.into_iter().rev().flatten() {
            let start = tasks.len();
            let input = Occasion {
                at: OccasionAt::Motion(place),
                ..input
            };
            let mut queue = |binding: Binding| {
                if matches!(trigger, Trigger::In | Trigger::Out | Trigger::Post)
                    && from.within_subject(book, binding.subject, event.day)
                    && to.within_subject(book, binding.subject, event.day)
                {
                    return;
                }
                self.queue_binding_legacy(tasks, binding, input, event, trigger);
            };
            for &binding in book
                .governance
                .places
                .get(&(trigger, place.label()))
                .into_iter()
                .flatten()
            {
                queue(binding);
            }
            for &binding in book
                .governance
                .owners
                .get(&(trigger, place.owner(book)))
                .into_iter()
                .flatten()
            {
                queue(binding);
            }
            sort_tasks_legacy(&mut tasks[start..]);
            let mut write = start;
            for read in start..tasks.len() {
                let duplicate = write > start
                    && matches!((&tasks[write - 1], &tasks[read]),
                (RuleTask::Law(a), RuleTask::Law(b)) if a.binding.rule == b.binding.rule
                    && a.binding.subject == b.binding.subject
                    && a.input.watched() == b.input.watched());
                if !duplicate {
                    tasks.swap(write, read);
                    write += 1;
                }
            }
            tasks.truncate(write);
        }
    }
    fn queue_binding_legacy(
        &self,
        tasks: &mut Vec<RuleTask>,
        mut binding: Binding,
        input: Occasion,
        event: &Event,
        trigger: Trigger,
    ) {
        let window = input.covers(event).unwrap_or((event.day, event.day));
        if !binding.overlaps(window.0, window.1) {
            return;
        }
        if binding.subject == Sym(0) {
            let owner = input.owner(self.book, event, binding.subject);
            binding.subject = if input.focus().is_some()
                || self.book.rules[binding.rule]
                    .steps(self.book)
                    .iter()
                    .any(|step| matches!(step.kind, Instruction::Budget(_)))
            {
                owner
            } else {
                self.book.governance.household(owner, event.day)
            };
        }
        let mut frame = RuleFrame::new(binding, input, None);
        if trigger == Trigger::Post && self.book.rules[binding.rule].subject == Sym(0) {
            // The existing project-level flow extension observes one fact per
            // subject. Place invariants still have distinct watched occasions.
            if tasks.iter().any(|task| {
                matches!(task, RuleTask::Law(previous)
                if previous.binding.rule == binding.rule
                    && previous.binding.subject == binding.subject
                    && previous.input.event == input.event)
            }) {
                return;
            }
            frame.input.at = OccasionAt::Other;
        }
        if trigger == Trigger::Out {
            frame.phase = ReadPhase::InventoryBefore;
        }
        tasks.push(RuleTask::Law(frame));
    }
}

fn sort_tasks_legacy(tasks: &mut [RuleTask]) {
    tasks.sort_unstable_by_key(|task| match task {
        RuleTask::Law(frame) => std::cmp::Reverse((
            frame.binding.rule,
            frame.binding.subject,
            frame.input.watched(),
        )),
        RuleTask::Post { .. } | RuleTask::Flush => unreachable!("only law bindings are sorted"),
    });
}

fn task_snapshot(task: &RuleTask) -> String {
    match task {
        RuleTask::Flush => "flush".into(),
        RuleTask::Post { event, depth } => format!("post {event} {depth}"),
        RuleTask::Law(frame) => {
            let at = match frame.input.at {
                OccasionAt::Other => "other".into(),
                OccasionAt::Motion(place) => format!("motion {place:?}"),
                OccasionAt::Purpose(focus) => format!(
                    "purpose {:?}",
                    (focus.purpose, focus.object, focus.owner, focus.covers)
                ),
            };
            assert!(frame.resume.is_none());
            format!(
                "law {:?} {at} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {} {}",
                frame.binding,
                (frame.input.event, frame.input.anchor),
                (frame.input.gain, frame.input.realized),
                (frame.input.amount, frame.input.depth),
                frame
                    .occurrence
                    .as_ref()
                    .map(|occurrence| (occurrence.holding, occurrence.supplied.clone())),
                frame.asset_part,
                frame.terminal,
                frame.phase as u8,
                frame.resume.is_some(),
                frame.binding.from,
                frame.binding.until,
            )
        }
    }
}
fn snapshot(tasks: &[RuleTask]) -> Vec<String> {
    tasks.iter().map(task_snapshot).collect()
}
fn input(book: &Book, event: &Event, event_index: usize) -> Occasion {
    Occasion {
        at: OccasionAt::Other,
        event: event_index,
        anchor: event.anchor,
        gain: Some(Money::ZERO),
        realized: None,
        amount: Amount::Known(Quantity::new(Money::ONE, book.base)),
        depth: 2,
    }
}
fn prefix(book: &Book, event: &Event) -> Vec<RuleTask> {
    let binding = book
        .governance
        .owners
        .values()
        .flatten()
        .next()
        .copied()
        .unwrap();
    vec![
        RuleTask::Flush,
        RuleTask::Law(RuleFrame::new(binding, input(book, event, 2), None)),
        RuleTask::Post {
            event: 20,
            depth: 1,
        },
        RuleTask::Flush,
        RuleTask::Law(RuleFrame::new(binding, input(book, event, 19), None)),
    ]
}

#[test]
fn raw_trigger_tasks_match_prior_queue_across_owners_dates_and_covered_intervals() {
    let mut book = crate::compile(vec![Source::new(
        "queue.ax",
        "use std\nbase USD\nentity family : household\nentity me : person\n  member family\nentity jordan : person\n  member family\nentity outsider : person\nentity client\naccount checking : bank\n  owner me\n  law local\n    on flow\n    count 2 USD as scoped\naccount savings : bank\n  owner jordan\naccount external : bank\n  owner outsider\nlaw first\n  on flow\n  count 1 USD as global\nlaw second\n  on flow\n  count 3 USD as global\nlaw incoming\n  on in\n  count 4 USD as incoming\nlaw outgoing\n  on out\n  count 5 USD as outgoing\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    // Separate runs can both overlap a covered Event. Keep the FIRST eligible
    // binding, even when earlier inactive rows precede it in the owner index.
    for bindings in book.governance.owners.values_mut() {
        let original = std::mem::take(bindings);
        for binding in original {
            assert_ne!(binding.subject, Sym(0));
            for (from, until) in [
                ("2026-01-01", "2026-01-05"),
                ("2026-01-10", "2026-01-20"),
                ("2026-02-01", "2026-02-28"),
            ] {
                bindings.push(Binding {
                    from: from.parse().unwrap(),
                    until: until.parse().unwrap(),
                    ..binding
                });
            }
        }
        bindings.sort_unstable();
    }
    let endpoints: Vec<_> = ["checking", "savings", "external", "client"]
        .map(|name| Place::Account(book.names.get(name).unwrap()))
        .into();
    let mut cases = 0;
    for day in ["2026-01-03", "2026-01-08", "2026-01-15", "2026-02-10"] {
        for &from in &endpoints {
            for &to in &endpoints {
                for covered in [false, true] {
                    let mut event = Event::at(
                        day.parse().unwrap(),
                        from.label(),
                        Action::Transfer,
                        Location::default(),
                        Anchor([9; 16]),
                    );
                    event.to = to.label();
                    if covered {
                        event.covers =
                            Some(("2026-01-01".parse().unwrap(), "2026-01-31".parse().unwrap()));
                    }
                    let fold = Continuation::new(&book, event.day, event.day, &[]).fold;
                    for trigger in [
                        Trigger::Always,
                        Trigger::Post,
                        Trigger::In,
                        Trigger::Out,
                        Trigger::Spend,
                    ] {
                        let mut actual = prefix(&book, &event);
                        let mut expected = actual.clone();
                        fold.queue_trigger(
                            &mut actual,
                            &event,
                            (from, to),
                            input(&book, &event, 7),
                            trigger,
                        );
                        fold.queue_trigger_legacy(
                            &mut expected,
                            &event,
                            (from, to),
                            input(&book, &event, 7),
                            trigger,
                        );
                        assert_eq!(
                            snapshot(&actual),
                            snapshot(&expected),
                            "{day} {from:?} {to:?} {covered} {trigger:?}"
                        );
                    }
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 128);
}

#[test]
fn raw_full_queue_including_purpose_projection_matches_prior_queue() {
    let book = crate::compile(vec![Source::new(
        "purpose-queue.ax",
        "use std\nbase USD\nentity client\nentity merchant\naccount checking : bank\n  law scoped\n    on flow\n    count 2 USD as scoped\npurpose meals : spending\n  law purposed\n    on flow\n    count 3 USD as purpose\nlaw global\n  on flow\n  count 1 USD as global\n2026-01-02 checking <- client 10 USD\n2026-01-03 checking -> merchant 1 USD #meals\n",
    )]);
    let day = "2026-01-31".parse().unwrap();
    let mut fold = Continuation::new(&book, day, day, &[]).fold;
    fold.state.run = evaluate(&book, day);
    assert!(
        !fold.state.run.has_errors(),
        "{:?}",
        fold.state.run.diagnostics
    );
    for index in 0..fold.state.run.postings.len() {
        let post = &fold.state.run.postings[index];
        let event = book
            .events
            .iter()
            .find(|event| event.anchor == post.anchor)
            .unwrap();
        let movement = Movement::new(
            post.primary,
            post.primary,
            0,
            crate::recognition::Fact::Posted(PostId(index)),
        );
        let mut actual = prefix(&book, event);
        let mut expected = actual.clone();
        fold.queue_rules(&mut actual, 7, event, &movement, 2)
            .unwrap();
        fold.queue_rules_legacy(&mut expected, 7, event, &movement, 2)
            .unwrap();
        assert_eq!(snapshot(&actual), snapshot(&expected));
    }
}
