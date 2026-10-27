# Numeric member facts share runtime field selection

A required singleton property's declared numeric range now supplies a transient
Fact to the existing static expression analysis when its receiver is proven.
For example, `has minimum USD` lets compilation reject `self.minimum + 1 EUR`
before a law has any occurrence. Same-unit addition and explicit conversion keep
their existing values. No second dimensional checker is introduced.

The private `schema::named_field` decision is shared with runtime field selection.
Inventory, owner, kind, age and parts keep precedence over user properties.
An intrinsic spelling that falls back to property lookup for one receiver remains
unproven statically: a kind's eventual instance can supply that intrinsic. Unknown,
optional, local and caller-dependent receivers remain deferred. Dynamic self
cost/basis and Purpose receivers retain their previous conservative treatment.

This deliberately strengthens admission: incompatible member arithmetic is now a
static error, including in an unreachable if branch under the existing policy
that checks both retained branches. It does not evaluate that branch, infer
exchange rates, implement contextual enum words or remove rename's spelling
collision guard. `has minimum amount USD` is not the fixed-unit declaration;
trailing tokens after `amount` remain a separate parser-admission issue.

The isolated patch is based on `6e3e50d` (production `8f47bb0`), SHA256
`509560cfd34f5ad08ade77dab815630f9aa574f88c096eacd735bbc932fb8a4f`.
The full report, commands, fixtures, artifact pins and failed first test
expectations are retained in `/workspace/axiom-member-facts`.

Private validation passes 363 tests and strict kernel Clippy. Across 128 cases,
all 2,176 complete typed tables and raw source/payment comparisons match the
immutable baseline. Existing allocation controls match. A separate 1,000-member
compile/evaluate workload has equal allocation, reallocation and deallocation
counts and bytes in three paired samples, producing 1,000 effects totaling
2,000 USD in each variant. These are bounded equivalence checks, not timing or
universal allocation claims.

The change adds 51 shipping lines. Fact stays 12 bytes, NameUseKind 24 and NameUse
40 on the measured native target. Public financial layouts are unchanged and no
retained fields, caches, variants or public APIs are added. Root's composition
with the Goal core additionally passes all 24 goal/member/explicit-plan tests;
full composed release validation is subsequent work.
