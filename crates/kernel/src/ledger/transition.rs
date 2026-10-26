//! One physical transition over independently known ends. Inventory relief and
//! delivery consume the same parcel operations for complete and partial motions.
use super::*;

fn allocate(allocator: &mut Option<Shares>, quantity: Money) -> Result<Option<Money>, Fault> {
    allocator
        .as_mut()
        .map(|shares| shares.take(quantity).map_err(Fault::from))
        .transpose()
}

impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    pub(super) fn move_inventory(
        &mut self,
        event: &Event,
        amounts: Amounts,
        cost: Money,
        posting: usize,
        spender: Sym,
    ) -> Result<Option<Movement>, Fault> {
        if self.book.is_asset(event.from) || self.book.is_asset(event.to) {
            return Err(Fault::new(
                Code::WrongKind,
                "physical assets use a capital purpose `of ASSET`; their names are not cash accounts",
            ));
        }
        if self.book.is_a(event.from, "gauge") || self.book.is_a(event.to, "gauge") {
            return Err(Fault::new(
                Code::UnitMismatch,
                "a gauge accepts observations, not flows",
            ));
        }
        let out = amounts.outgoing.known();
        let incoming = amounts.incoming.known();
        for amount in [amounts.outgoing, amounts.incoming] {
            if self
                .book
                .commodities
                .get(&amount.unit())
                .is_some_and(|unit| unit.measure)
            {
                return Err(Fault::new(
                    Code::UnitMismatch,
                    "measures record work or use; they cannot be transferred",
                ));
            }
        }
        let exchange = event.action == Action::Exchange;
        let (from_place, to_place) = self.financial_places(event);
        let from_owned = from_place.owned(self.book);
        let to_owned = to_place.owned(self.book);
        if from_place == to_place
            && let Some((out, incoming)) = amounts.complete()
            && out == incoming
        {
            // Value stayed in place, but its authored cause and purpose still post.
            // No parcel was selected, so this motion states no transferred basis.
            let row = self.posting(
                event,
                (from_place, to_place),
                amounts,
                [BasisKnowledge::Unknown; 2],
                true,
            )?;
            self.append_posting(row);
            if from_owned {
                let position = self.place_position(from_place, out.unit);
                self.state
                    .record(position, event.day, HistoryOrigin::Posting(posting));
            }
            return Ok(Some(Movement::with_amounts(
                amounts,
                self.state.run.realizations.len(),
                crate::recognition::Fact::Posted(PostId(posting)),
            )));
        }
        if from_owned && !self.book.active_at(event.from, event.day)
            || to_owned && !self.book.active_at(event.to, event.day)
        {
            return Err(Fault::new(
                Code::Assertion,
                "flow uses an account or owner after it ended",
            ));
        }
        let payment = self
            .state
            .memory
            .payment
            .filter(|(_, source)| *source == event.source.reference())
            .map(|(id, _)| id);
        let restored = if event.reversal {
            self.state.reverse_settlements(
                self.book,
                self.returned_post(event).ok_or_else(|| {
                    Fault::new(Code::Assertion, "a return needs its original motion")
                })?,
                event.day,
                PostId(posting),
                from_place,
                to_place,
            )?
        } else {
            (Money::ZERO, Money::ZERO)
        };
        let departure = out
            .filter(|_| from_owned)
            .map(|quantity| {
                let p = self.place_position(from_place, quantity.unit);
                let leaves = quantity
                    .value
                    .checked_sub(restored.0)
                    .ok_or_else(Fault::overflow)?;
                let balance = self.state.run.positions[p]
                    .balance
                    .checked_sub(leaves)
                    .ok_or_else(Fault::overflow)?;
                Ok::<_, Fault>((p, quantity, leaves, balance))
            })
            .transpose()?;
        let arrival = incoming
            .filter(|_| to_owned)
            .map(|quantity| {
                let p = self.place_position(to_place, quantity.unit);
                let arrives = quantity
                    .value
                    .checked_sub(restored.1)
                    .ok_or_else(Fault::overflow)?;
                let balance = self.state.run.positions[p]
                    .balance
                    .checked_add(arrives)
                    .ok_or_else(Fault::overflow)?;
                Ok::<_, Fault>((p, quantity, balance))
            })
            .transpose()?;
        let source_debt = from_place.is_debt(self.book);
        let destination_debt = to_place.is_debt(self.book);
        let growth = !from_owned && self.book.text(event.from) == "market" && to_owned;
        let loss = from_owned && !to_owned && self.book.text(event.to) == "market";
        let unbased = growth || self.property(event.to, "basis", event.day) == Some("zero");
        let deferred = self.property(event.from, "deferred", event.day).is_some();
        let target_deferred = self.property(event.to, "deferred", event.day).is_some();
        let stays = loss
            || from_owned
                && to_owned
                && !destination_debt
                && from_place.owner(self.book) == to_place.owner(self.book);
        let realizes = from_owned
            && !source_debt
            && !loss
            && !(deferred && target_deferred)
            && (exchange || deferred || !stays);
        let purchase = exchange && amounts.outgoing.unit() == self.book.base;
        let mut plan = ReliefPlan::default();
        let mut shortfall = Money::ZERO;
        let basis = if !from_owned && unbased {
            Some(Money::ZERO)
        } else if let Some((p, quantity, _, _)) = departure {
            if source_debt {
                self.observed_value(quantity, event)
            } else {
                let available = if spender != Sym(0) || self.state.run.plain_cash(p) < Money::ZERO {
                    quantity.value
                } else {
                    self.state.run.positions[p].balance.max(Money::ZERO)
                };
                plan = self.relief(p, available.min(quantity.value), event, spender)?;
                shortfall = quantity
                    .value
                    .checked_sub(plan.quantity)
                    .ok_or_else(Fault::overflow)?;
                if shortfall > Money::ZERO && quantity.unit != self.book.base {
                    self.state.run.diagnostics.push(Diagnostic::error(Code::Insufficient, event.location,
                        format!("{} does not hold {} {}; the missing {shortfall} remains as a negative plain balance",
                            self.book.text(from_place.label()), quantity.value, self.book.text(quantity.unit))));
                }
                if plan.basis_known()
                    && (shortfall.is_zero()
                        || quantity.unit == self.book.base
                        || from_place.is_claim(self.book))
                {
                    // Plain claim-tab credit has the existing explicit zero-basis policy.
                    Some(
                        plan.basis
                            .checked_add(if quantity.unit == self.book.base {
                                shortfall
                            } else {
                                Money::ZERO
                            })
                            .ok_or_else(Fault::overflow)?,
                    )
                } else {
                    None
                }
            }
        } else if out.is_some() && !from_owned && to_owned {
            incoming.and_then(|quantity| self.observed_value(quantity, event))
        } else {
            None
        };
        // A quote is not evidence of unknown consideration. For a purchase the
        // actual outgoing cash establishes cost; other disposals use proceeds.
        let gross_proceeds = if realizes {
            let observed = if purchase || exchange && event.exchange == ExchangeKind::Buy {
                out.and_then(|quantity| self.state.run.convert(quantity, self.book.base, event.day))
            } else {
                incoming.and_then(|quantity| {
                    self.state
                        .run
                        .convert(quantity, self.book.base, event.day)
                        .or_else(|| {
                            out.and_then(|out| {
                                self.state.run.convert(out, self.book.base, event.day)
                            })
                        })
                })
            };
            if observed.is_none() && amounts.complete().is_some() {
                self.state.run.diagnostics.push(Diagnostic::error(
                    Code::MissingPrice,
                    event.location,
                    "realization needs a price in the reporting currency",
                ));
            }
            observed
        } else {
            basis
        };
        let proceeds = gross_proceeds
            .map(|value| {
                if exchange && !purchase {
                    value.checked_sub(cost).ok_or_else(Fault::overflow)
                } else {
                    Ok(value)
                }
            })
            .transpose()?;
        let stated_basis = event
            .basis
            .map(|quantity| self.value(quantity, event.day))
            .transpose()?;
        let incoming_basis = if let Some(basis) = stated_basis {
            Some(basis)
        } else if unbased {
            Some(Money::ZERO)
        } else if incoming.is_some_and(|quantity| quantity.unit == self.book.base) {
            incoming.map(|quantity| quantity.value)
        } else if realizes {
            gross_proceeds
                .map(|value| {
                    if purchase {
                        value.checked_add(cost).ok_or_else(Fault::overflow)
                    } else {
                        Ok(value.round_dp(self.book.precision(self.book.base)))
                    }
                })
                .transpose()?
        } else {
            basis
        };
        let mut movement = Movement::with_amounts(
            amounts,
            self.state.run.realizations.len(),
            crate::recognition::Fact::Posted(PostId(posting)),
        );
        if realizes {
            if let Some(quantity) = out.filter(|quantity| !quantity.value.is_zero()) {
                self.realize(event, quantity, proceeds, &plan.takes, &mut movement)?;
            } else if out.is_none() {
                movement.gain = None;
            }
        }
        if realizes && (basis.is_none() || proceeds.is_none()) {
            movement.gain = None;
        }
        if !stays {
            for take in &plan.takes {
                if take.tie == Sym(0) {
                    continue;
                }
                if let Some((_, quantity)) =
                    movement.spent.iter_mut().find(|(tie, _)| *tie == take.tie)
                {
                    quantity.value = quantity
                        .value
                        .checked_add(take.quantity)
                        .ok_or_else(Fault::overflow)?;
                } else {
                    movement.spent.push((
                        take.tie,
                        Quantity::new(take.quantity, amounts.outgoing.unit()),
                    ));
                }
            }
        }
        let resource = SourceRef::posting(posting)
            .map_err(|code| Fault::new(code, "posting source exceeds compact domain"))?;
        let issued_first = self.state.run.claims.len();
        if let Some((p, quantity, leaves, balance)) = departure {
            if source_debt {
                if event.reversal || !from_place.is_claim(self.book) {
                    if !leaves.is_zero() {
                        self.borrow_plain(p, leaves)?;
                    }
                } else {
                    self.land(
                        ParcelSeed {
                            position: p.try_into().map_err(|_| Fault::overflow())?,
                            quantity: -quantity.value,
                            basis: Money::ZERO,
                            acquired: event.day,
                            held_since: event.day,
                            status: ParcelStatus::Known,
                            carriage: Carriage::Part,
                            origin: event.anchor,
                            provenance: resource,
                            tie: event.tie,
                        },
                        event,
                        HistoryOrigin::Posting(posting),
                    )?;
                }
            }
            self.consume_motion(p, &plan, event.day, posting)?;
            if !source_debt && shortfall > Money::ZERO {
                self.borrow_plain(p, shortfall)?;
            }
            if loss && let Some(basis) = basis {
                self.rebase(p, basis, event)?;
            }
            self.state.save_position(p);
            self.state.run.positions[p].balance = balance;
            self.state
                .record(p, event.day, HistoryOrigin::Posting(posting));
        }
        if let Some((p, quantity, balance)) = arrival {
            self.state.save_position(p);
            self.state.run.positions[p].balance = balance;
            if destination_debt && quantity.value > Money::ZERO {
                let paid = self.relief(p, quantity.value, event, Sym(0))?;
                self.consume_motion(p, &paid, event.day, posting)?;
                let excess = quantity
                    .value
                    .checked_sub(paid.quantity)
                    .ok_or_else(Fault::overflow)?;
                if !excess.is_zero() {
                    self.state.run.parcels.push(
                        &mut self.state.run.positions,
                        Lot {
                            basis: Money::ZERO,
                            ..Lot::cash(p.try_into().map_err(|_| Fault::overflow())?, excess)
                        },
                        &mut self.state.memory.undo,
                    )?;
                }
            }
            if !destination_debt && quantity.value > Money::ZERO {
                let mut deliver = if self.state.run.plain_cash(p) < Money::ZERO {
                    quantity.value
                } else {
                    quantity.value.min(balance.max(Money::ZERO))
                };
                let mut costs = incoming_basis
                    .map(|basis| {
                        Shares::new(basis, quantity.value, self.book.precision(self.book.base))
                    })
                    .transpose()?;
                if !realizes && amounts.outgoing.unit() == quantity.unit {
                    for (take, plain_cash) in plan.slices(p as u32) {
                        if deliver.is_zero() {
                            break;
                        }
                        let amount = take.quantity.min(deliver);
                        let allocated = allocate(&mut costs, amount)?;
                        let reset = stated_basis.is_some() || unbased && !deferred;
                        let basis = if reset {
                            allocated
                        } else {
                            take.basis()
                                .map(|basis| {
                                    Shares::new(
                                        basis,
                                        take.quantity,
                                        self.book.precision(self.book.base),
                                    )
                                    .and_then(|mut shares| shares.take(amount))
                                })
                                .transpose()?
                        };
                        let tie = self.arrival_tie(event, take.tie);
                        let plain = quantity.unit == self.book.base
                            && basis == Some(amount)
                            && tie == Sym(0)
                            && !to_place.is_claim(self.book);
                        self.land(
                            ParcelSeed {
                                position: p as u32,
                                quantity: amount,
                                basis: basis.unwrap_or(Money::ZERO),
                                acquired: if plain {
                                    Day::EPOCH
                                } else {
                                    event.acquired.unwrap_or(if plain_cash {
                                        event.day
                                    } else {
                                        take.acquired
                                    })
                                },
                                held_since: if plain {
                                    Day::EPOCH
                                } else {
                                    event.acquired.unwrap_or(if plain_cash {
                                        event.day
                                    } else {
                                        take.held_since
                                    })
                                },
                                status: if reset {
                                    ParcelStatus::from_known(basis.is_some())
                                } else {
                                    take.status
                                },
                                carriage: if plain {
                                    Carriage::Plain
                                } else if !exchange {
                                    take.carriage
                                } else {
                                    Carriage::Part
                                },
                                origin: if plain {
                                    Anchor::default()
                                } else if plain_cash {
                                    event.anchor
                                } else {
                                    take.origin
                                },
                                provenance: if plain {
                                    SourceRef::Plain
                                } else if plain_cash || exchange {
                                    resource
                                } else {
                                    take.provenance
                                },
                                tie,
                            },
                            event,
                            HistoryOrigin::Posting(posting),
                        )?;
                        deliver = deliver.checked_sub(amount).ok_or_else(Fault::overflow)?;
                    }
                }
                if deliver > Money::ZERO {
                    let basis = allocate(&mut costs, deliver)?;
                    let source = if from_owned {
                        self.book.owner(event.from)
                    } else {
                        event.from
                    };
                    let carried = if self.book.is_a(source, "restricted")
                        || self
                            .book
                            .property_at(source, "restricted", event.day)
                            .is_some()
                    {
                        source
                    } else {
                        Sym(0)
                    };
                    let tie = self.arrival_tie(event, carried);
                    let plain = quantity.unit == self.book.base
                        && basis == Some(deliver)
                        && tie == Sym(0)
                        && !to_place.is_claim(self.book);
                    self.land(
                        ParcelSeed {
                            position: p as u32,
                            quantity: deliver,
                            basis: basis.unwrap_or(Money::ZERO),
                            acquired: if plain {
                                Day::EPOCH
                            } else {
                                event.acquired.unwrap_or(event.day)
                            },
                            held_since: if plain {
                                Day::EPOCH
                            } else {
                                event.acquired.unwrap_or(event.day)
                            },
                            status: ParcelStatus::from_known(basis.is_some()),
                            carriage: if plain {
                                Carriage::Plain
                            } else if from_owned && !realizes && !exchange {
                                Carriage::Fresh
                            } else {
                                Carriage::Part
                            },
                            origin: if plain {
                                Anchor::default()
                            } else {
                                event.anchor
                            },
                            provenance: if plain { SourceRef::Plain } else { resource },
                            tie,
                        },
                        event,
                        HistoryOrigin::Posting(posting),
                    )?;
                }
            }
            self.state
                .record(p, event.day, HistoryOrigin::Posting(posting));
        }
        if exchange
            && !event.reversal
            && let Some((out, incoming)) = amounts.complete()
        {
            if let Some(price) = event.price {
                let base = if price.unit == out.unit {
                    incoming.unit
                } else {
                    out.unit
                };
                if base != price.unit {
                    self.rate((base, price.unit), event.day, price.value, event.anchor);
                }
            } else if out.value > Money::ZERO {
                let price = incoming
                    .value
                    .checked_div(out.value)
                    .ok_or_else(Fault::overflow)?;
                self.rate((out.unit, incoming.unit), event.day, price, event.anchor);
            }
        }
        if to_owned
            && !destination_debt
            && (realizes || exchange || !from_owned || source_debt)
            && let Some(incoming) = incoming
        {
            self.state
                .match_pending_carries(self.book, event.to, incoming.unit, event.day)?;
        }
        let mut row = self.posting(
            event,
            (from_place, to_place),
            amounts,
            [
                BasisKnowledge::from(basis.is_some()),
                BasisKnowledge::from(incoming_basis.is_some()),
            ],
            movement.gain.is_some(),
        )?;
        row.basis = basis.unwrap_or(Money::ZERO);
        row.gain = movement.gain.unwrap_or(Money::ZERO);
        if self.state.run.claims.len() > issued_first {
            row.cause = PostingCause::Issued(ClaimIssue {
                claims: ClaimRange::new(issued_first, self.state.run.claims.len())?,
                payment,
                course: if event.reversal {
                    Course::Back
                } else {
                    Course::Forward
                },
            });
        }
        self.append_posting(row);
        if !event.reversal
            && !from_place.is_claim(self.book)
            && !to_place.is_claim(self.book)
            && let Some(incoming) = incoming
        {
            self.pay_claims(event, incoming, HistoryOrigin::Posting(posting))?;
        }
        Ok(Some(movement))
    }
}
