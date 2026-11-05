# Loan statements and the remaining source protocols

The reference is `fed4762467258d6f8be8957c4f4d894fd57c1b59`. This change closes a working reference feature and ports the seven remaining exclusions from the archived source-input bridge. It does not establish that all original Rust assertions have been ported.

## Lender statements

Previously, a statement was checked only against posted debt. A 120,000 USD loan at 6%, over three years, with its February payment recorded and March payment missing, holds 116,949.37 USD of posted debt. A March 31 statement of that amount passed the native check. The actual reference reports `loan-balance`: its expected schedule owes 113,883.49 USD, and the missing March payment explains exactly 3,065.88 USD.

The native checker now compares a refused statement with the existing immutable `LoanSchedule`, separately from the posted balance. Its `LoanBalance` diagnostic carries the authored statement location and the loan declaration location. It includes the last scheduled transition, exact cause evidence and source edits where applicable. Diagnostics use the native typed representation; reference wording and JSON layout are not copied wholesale.

| Finite statement family | Reference evidence | Native assertion |
|---|---|---|
| Statement agrees with posted debt but not terms | `engine/src/loan_tests.rs::a_statement_where_a_payment_was_missed_is_held_to_the_schedule_and_names_the_payment` | Expected 113,883.49, stated 116,949.37; March 1 missing; posted debt remains 116,949.37 |
| Book and schedule agree, lender differs | `where_the_book_and_the_schedule_agree_and_the_statement_does_not_the_loan_says_it_once` | One `LoanBalance`, no duplicate `Assertion`; unwritten prepayment 1,949.37; executable insertion |
| Book and schedule disagree differently | Reference `reconcile.rs` and the executed 115,000 USD March statement | Preserve both independent diagnostics |
| Matching, accepted, foreign-unit and pre-origination statements | Original engine admission controls and model pre-origination assertion | No schedule disagreement |
| Exact short payment | `model/tests/loans.rs::a_short_payment_and_an_extra_are_each_a_cause_and_two_that_tie_are_no_cause` | February shortage 1,650.63 USD |
| Exact excess | Same original test | March excess 1,000.00 USD |
| Unexplained difference | Same test and `what_a_statement_says_is_explained_by_the_one_thing_that_explains_it_to_the_cent` | Combined 2,650.63 USD and a lone cent remain unexplained |
| Equal explanations | `two_causes_that_explain_a_difference_alike_are_not_guessed_between` | Missing and excess 3,081.29 USD tie; no speculative edit |
| Payments before observation began | `a_payment_due_before_the_book_began_is_not_one_that_was_missed` | Only February 2026 is named for the reconstructed historical loan |
| Source and historical isolation | Native multi-file/historical control | Correct sorted source identity, original statement span, declaration link and insertion file; earlier query remains clean |

A written opening still controls posted debt. The existing 280 USD opening/100 USD payment control retains its 180 USD debt and 900 USD cash. Its statement now reports the independent schedule's 200 USD expectation, exactly as the actual reference does when the lender is explicitly declared. The old test's clean-diagnostics expectation changed; its financial assertions did not.

Accepted gaps retain the existing adjustment path. This checker does not change loan principal, amortization, inventory, statement amounts or recognition dates. A halted expected schedule cannot supply an invented later balance.

## Seven source-bridge exclusions

`ledger/reference_protocol_tests.rs` ports the six remaining mutable-ledger source cases and the compiler-only itemized payment case, using the original `CLOSING`, `INSURANCE` and split source bytes. No fold date is invented for the compiler-only case.

| Original test | Asserted native result |
|---|---|
| `a_flow_applied_on_a_day_whose_closings_are_still_to_come_is_counted_by_them` | Same-day 50 USD payment reaches the closing; one failed requirement |
| `a_view_checkpoint_preserves_closings_after_same_day_flows` | Resumed state closes once; original saved state remains open |
| `advancing_to_an_earlier_day_keeps_the_checkpoint_boundary` | Earlier advance leaves the saved closing frontier intact |
| `resuming_after_an_applied_flow_keeps_its_cause_sequence` | Second application posts once; resumed and uninterrupted typed run projections agree; total remains 200 USD |
| `a_flow_applied_on_a_day_already_closed_is_late_for_its_closings` | Later application does not rerun the completed closing |
| `a_planned_flow_reaches_the_months_ahead_as_its_ledger_advances` | The 1,200 USD January 10–March 31 support causes one breach initially, then three as February and March arrive |
| `an_itemized_paid_for_split_keeps_the_header_and_each_legs_due_override` | Both original arrow spellings retain 3,150 USD, three legs, Ben/Cleo attribution and March 8/15 due dates |

The native fold prepares its final horizon before advancing through earlier phases; the planned-support port prepares through March 31 and observes the earlier states in order. Native budget breaches are warnings, so that port counts their `OverBudget` diagnostics independently of severity. Those host/API distinctions do not alter the financial assertions. The native causal-state check compares the existing canonical run projection instead of exposing v5's private `clock.applied` field.

## Executed validation

The actual reference binaries pass all 11 engine loan tests, all 21 model loan tests and all 60 engine source tests. Thirteen exact-source statement CLI controls retain their raw reference and frozen native outputs; the independent written-opening control also retains its actual reference output.

The candidate passes 226 kernel unit tests, including all seven new source protocol/compiler ports, eight loan statement integration tests, and 61 existing tests across loan terms, loan lifecycle, loan expectations, loan layout, reconciliation, claim terms and exchanges. Kernel Clippy passes with `-D warnings`.

A stdio LSP code-action test additionally checks the authored statement range, target file, insertion text and buffer version. It is authored here and requires the composed host rebuild before it can be counted as executed.

The full-reference assertion migration remains separate from this finite completion. Existing native policies for source identity, historical evaluation, per-contract ownership, report timing and diagnostic representation remain explicit; a clean source check alone is not assertion or report parity.
