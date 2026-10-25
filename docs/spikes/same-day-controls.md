# Same-day payment declarations

Pending sources declare a potential payment; their settlement controls move
value. The shared event order now establishes openings and quotes first, then
deferred declarations, then controls, ordinary movements, expected installments,
write-offs and closing assertions. Compiler ordering, inference and continuation
merges use that same key. No payment index or additional runtime storage is added.

The actual reference accepts both source orders for a pending payment and a
settlement on the same day. Previously the rewrite ran the control first and
reported an unknown payment. Three native/reference controls now agree exactly:
the two source orders leave checking at 88 USD, and a same-day additional 95 USD
transfer leaves checking at -7 USD and savings at 95 USD. The source, raw outputs,
binary hashes and earlier failed project-directory setup remain in the proof
archive. A separate importer fixture originally exposed this ordering issue.

Additional maintained regressions cover same-day void, a deferred tracked
exchange using that day's opening inventory, and inference through a same-day
settlement. Existing partial settlements, returns, invalid controls, atomic
rollback and continuation tests pass. Main verification: 439 workspace tests,
346 serial kernel tests, strict Clippy and formatting.

The proof also preserves differences rather than counting them as parity: the
reference rejects the authored pending compound and `all` forms while the
rewrite executes them; its same-day claim retains the liability. This patch
does not change that claim policy. The quote prelude agrees with the reference's
day-effective price policy; this targeted proof does not establish every
intraday law/claim interaction.
