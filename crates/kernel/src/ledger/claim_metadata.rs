//! Acquisition metadata follows the canonical parcel. Issuance remains a
//! separate direct Posting/ClaimIssue relation, including for carried sources.
use super::*;
use crate::provenance::SourceMetadata;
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
    pub fn part<'a>(&'a self, book: &'a Book, run: &'a Run) -> Option<SourceMetadata<'a>> {
        if run.parcels.metadata[self.parcel.index()].carriage != Carriage::Part {
            return None;
        }
        let source = run.parcels.provenance[self.parcel.index()];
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
        let source = run.parcels.provenance[self.parcel.index()];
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
