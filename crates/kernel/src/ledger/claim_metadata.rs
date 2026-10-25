//! Acquisition metadata follows the canonical parcel. Issuance remains a
//! separate direct Posting/ClaimIssue relation, including for carried sources.
use super::*;
use crate::provenance::SourceMetadata;

/// The claim clause governing a parcel at its current place. This is a read
/// over acquisition provenance, independent of its retained purpose metadata.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClaimTerms {
    pub payee: Option<Sym>,
    pub due: Option<Day>,
    pub from: Place,
    pub location: Location,
}

impl ClaimSource {
    fn metadata(&self) -> SourceMetadata<'_> {
        SourceMetadata {
            attribution: self.attribution,
            due: self.due,
            covers: match self.origin {
                ClaimOrigin::Source { covers } => covers,
                _ => None,
            },
            codes: SourceCodes {
                header: &self.codes,
                local: &[],
            },
            location: self.location,
        }
    }
}
impl Claim {
    pub fn provenance(&self, run: &Run) -> SourceRef {
        run.parcels.provenance[self.parcel.index()]
    }

    pub fn acquired(&self, run: &Run) -> Day {
        run.parcels.acquired[self.parcel.index()]
    }

    pub fn terms(&self, book: &Book, run: &Run) -> Option<ClaimTerms> {
        let source = self.provenance(run);
        let scheduled = |stream, due| {
            let contract = book.stream_contract(book.stream(stream));
            ClaimTerms {
                payee: Some(contract.party),
                due: Some(due),
                from: Place::Account(contract.party),
                location: contract.location,
            }
        };
        let (site, day) = match run.source_group(book, source) {
            SourceRef::Compiled(site) => (site, self.acquired(run)),
            SourceRef::Instance(id) => {
                let instance = run.source_instances.get(id.index())?;
                (instance.site?, instance.day)
            }
            SourceRef::Claim(id) => {
                let claim = run.claims.get(id.get() as usize - 1)?;
                return match claim.source.origin {
                    ClaimOrigin::Generated { stream, recognized } => {
                        Some(scheduled(stream, recognized))
                    }
                    _ => None,
                };
            }
            SourceRef::Plain
            | SourceRef::Posting(_)
            | SourceRef::Part(_)
            | SourceRef::PartWithoutLocalCodes(_) => return None,
        };
        match book.source_site(site)? {
            SourceSite::Event(event) => {
                let source = book.first_claim_source(event, self.place(run))?;
                let metadata = source.template().metadata()?;
                let (from, to) = source.ends(book)?;
                let from = if self.place(run).is_debt(book) {
                    to
                } else {
                    from
                };
                Some(ClaimTerms {
                    payee: (metadata.attribution.payee != Sym(0))
                        .then_some(metadata.attribution.payee)
                        .or_else(|| {
                            matches!(source.header.action, Action::Claim | Action::ClaimItems(_))
                                .then_some(from.label())
                        }),
                    due: metadata.due,
                    from,
                    location: metadata.location,
                })
            }
            SourceSite::Stream(stream) => Some(scheduled(stream, day)),
            SourceSite::Part { .. } | SourceSite::RuleStep(_) => None,
        }
    }

    pub fn part<'a>(&'a self, book: &'a Book, run: &'a Run) -> Option<SourceMetadata<'a>> {
        if run.parcels.metadata[self.parcel.index()].carriage != Carriage::Part {
            return None;
        }
        let source = self.provenance(run);
        let mut metadata = match source {
            SourceRef::Claim(id) => run.claims[id.get() as usize - 1].source.metadata(),
            source => run
                .source_metadata(book, source)
                .unwrap_or_else(|| self.source.metadata()),
        };
        metadata.attribution.owner = self.place(run).owner(book);
        Some(metadata)
    }
    pub fn retained_measure(&self, book: &Book, run: &Run) -> crate::recognition::Measure {
        use crate::recognition::Support;
        let source = self.provenance(run);
        let fallback = match source {
            SourceRef::Claim(id) => run.claims[id.get() as usize - 1].source.measure(),
            _ => self.source.measure(),
        };
        let occurred = run.source_day(book, source).unwrap_or(fallback.occurred);
        let support = match source {
            // Generated occurrences have no authored template. Their immutable
            // descriptor retains the contractual period independently of money.
            SourceRef::Claim(_) => fallback.support,
            _ => match self.part(book, run).and_then(|part| part.covers) {
                Some((from, until)) => Support::Over { from, until },
                None => Support::On(occurred),
            },
        };
        crate::recognition::Measure {
            occurred,
            support,
            quantity: self.source.amount,
        }
    }
}
