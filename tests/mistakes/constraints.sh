#!/bin/sh
# Probes for "constraint surfacing": can a user find out which laws govern an
# account, what limits apply this year and how close they are, and why a
# violation fired? Every probe is a real command; the outputs are captured in
# constraints.out and discussed in REPORT.md.
#
#   sh tests/mistakes/constraints.sh
set -u
cd "$(dirname "$0")"
axiom=${AXIOM:-../../target/release/axiom}
[ -x "$axiom" ] || (cd ../.. && cargo build --release -q)
household=../../examples/02-household
budget_cause_line=$(awk '/^2026-01-19 / {print NR; exit}' 77-budget-overspend.ax)

probe() {
    title=$1
    shift
    printf '\n══ %s\n$ axiom %s\n' "$title" "$*"
    timeout 60 "$axiom" "$@" --color never 2>&1
    printf '[exit status %s]\n' "$?"
}

{
    echo "Constraint-surfacing probes. Household example at 2026-03-31 unless a case file is named."

    probe "1. Laws governing the retirement position" \
        why retirement -C "$household" --today 2026-03-31
    probe "2. Current limits, counted amounts and headroom" \
        limits -C "$household" --today 2026-03-31
    probe "3. The deferral cap and its counted values" \
        why deferral-limit -C "$household" --today 2026-03-31
    probe "4. The elective-deferral tally" \
        why elective-deferrals -C "$household" --today 2026-03-31
    probe "5. The year’s tax tallies" \
        tax 2026 -C "$household" --today 2026-03-31
    probe "6. Household diagnostics, including priced violations" \
        check -C "$household" --today 2026-03-31
    probe "7. Early-withdrawal diagnostics" \
        check 71-early-withdrawal.ax --today 2026-06-30
    probe "8. The early-withdrawal tax cost" \
        tax 2026 -C 71-early-withdrawal.ax --today 2026-06-30
    probe "9. A law name shared by two systems" \
        why early-withdrawal -C 71-early-withdrawal.ax --today 2026-06-30
    probe "10. Report access while a deferral limit is exceeded" \
        why retirement -C 69-401k-two-employers.ax --today 2026-06-30
    probe "11. Explicit relaxed report access" \
        why retirement -C 69-401k-two-employers.ax --today 2026-06-30 --relaxed
    probe "12. Laws governing a grant’s destination position" \
        why checking -C 70-grant-wrong-purpose.ax --today 2026-06-30 --relaxed
    probe "13. The grant entity, purpose and laws" \
        why scholarship -C 70-grant-wrong-purpose.ax --today 2026-06-30 --relaxed
    probe "14. The flow that first crossed the food budget" \
        why "77-budget-overspend.ax:$budget_cause_line" -C 77-budget-overspend.ax --today 2026-01-31
    probe "15. Budget law provenance and counted values" \
        why '#food' -C "$household" --today 2026-03-31
    probe "16. Available money and the cost of drawing retirement funds" \
        available -C "$household" --today 2026-03-31
} > constraints.out
