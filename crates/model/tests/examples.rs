//! The example books, held to the figures their READMEs give by hand.

use std::path::Path;


use axiom_core::{Day, Id, Qty};
use axiom_engine::{Admit, Modality, Positions};
use axiom_model::{Book, Gain, Line, Source, Taking};
use axiom_syntax::{Code, Diagnostic, Severity};

fn read(dir: &str) -> Book {
    let files = axiom_model::project(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(dir)).unwrap();
    let sources: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: t }).collect();
    Book::read(&sources)
}

fn day(s: &str) -> Day {
    Day::parse(s.as_bytes()).unwrap()
}

fn errors(book: &Book) -> Vec<&str> {
    book.diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.as_str()).collect()
}

fn usd(book: &Book, text: &str) -> Qty {
    Qty::parse(text, book.units[book.base.0 as usize].scale).unwrap()
}

#[test]
fn the_household_reads_cleanly_and_meets_its_hand_checked_figures() {
    let book = read("02-household");
    assert_eq!(errors(&book), Vec::<&str>::new());
    let end = day("2026-03-31");
    let usd_unit = book.base;
    let vti = book.unit("VTI").unwrap();
    let p = Positions::new(&book.flows, Admit::ACTUAL);
    let held = |name: &str, unit| {
        let place = book.place(name).unwrap();
        Qty(p.balance(place, unit, end).0 * book.places[place.0 as usize].class.sign())
    };
    for (place, amount) in [("checking", "10332.70"), ("savings", "16647.05"), ("retirement", "43700"), ("college", "6700"), ("cash", "63"), ("brokerage", "1.88"), ("visa", "452")] {
        assert_eq!(held(place, usd_unit), usd(&book, amount), "{place}");
    }
    assert_eq!(held("brokerage", vti), Qty(2));
    // Net worth at the quarter-end price of 302.55 USD a share.
    let worth: Qty = p.keys().iter().filter(|k| book.owned(k.place)).filter_map(|k| book.value(p.balance(k.place, k.unit, end), k.unit, end)).sum();
    assert_eq!(worth, usd(&book, "77597.73"));
    // The March sale realizes 141.55 USD of short-term gain, oldest lots first.
    let gain: Qty = book.gains.iter().filter(|g| g.taking == Taking::Sale).map(|g| g.gain()).sum();
    assert_eq!(gain, usd(&book, "141.55"));
    assert!(book.gains.iter().all(|g| !g.long));
    // The 529 relieves its basis pro rata: of the February tuition of 1,200.00, 290.11 is earnings, paid for what the
    // plan pays; of the March withdrawal of 1,500.00, 349.37 is earnings, taken out.
    let earnings: Vec<(Taking, Qty)> = book.gains.iter().filter(|g| g.taking != Taking::Sale).map(|g| (g.taking, g.gain())).collect();
    assert_eq!(earnings, [(Taking::Paid, usd(&book, "290.11")), (Taking::Withdrawn, usd(&book, "349.37"))]);
    // A quarter of wages, interest and dividends.
    let income = |purpose: &str| -> Qty {
        let range = book.purpose_range(book.purpose(purpose).unwrap());
        let f = &book.flows;
        (0..f.len()).filter(|&i| f.modality[i] == axiom_engine::Modality::Actual && range.contains(&f.purpose[i].0) && book.owned(f.to[i]) && !book.owned(f.from[i])).map(|i| f.amount[i]).sum()
    };
    assert_eq!(income("wages"), usd(&book, "24000"));
    assert_eq!(income("interest"), usd(&book, "147.05"));
    assert_eq!(income("dividend"), usd(&book, "1.88"));
    // The renter's policy is recognized over its year: about 148 USD by the end of March.
    let insurance = book.budgets.iter().find(|b| book.purpose_name(b.purpose) == "food").map(|_| ()).is_some();
    assert!(insurance);
    let policy: Qty = (0..book.flows.len()).filter(|&i| book.line(i).covers.is_some() && book.flows.modality[i] == axiom_engine::Modality::Actual).map(|i| book.recognized(i, day("2026-01-01"), end)).sum();
    assert_eq!(policy, usd(&book, "147.95"));
    // The scholarship is held for education until tuition spends it.
    let scholarship = book.place("scholarship").unwrap();
    assert_eq!(book.held(day("2026-02-10")), vec![(scholarship, usd(&book, "1200"))]);
    assert_eq!(book.held(end), vec![(scholarship, Qty::ZERO)]);
    // Every contract occurrence due by the end of the books is kept.
    assert!(book.diagnostics.iter().all(|d| d.code != Code::Owed));
}

#[test]
fn the_budgeter_reconciles_and_its_envelopes_and_budgets_match() {
    let book = read("10-budgeter");
    assert_eq!(errors(&book), Vec::<&str>::new());
    let end = day("2026-02-14");
    let held: Vec<(String, Qty)> = book.held(end).into_iter().map(|(p, q)| (book.place_name(p).to_owned(), q)).collect();
    let expected = [("car-fund", "113.75"), ("emergency-fund", "3000"), ("insurance-fund", "200"), ("trip-fund", "1500")];
    assert_eq!(held, expected.map(|(p, q)| (p.to_owned(), usd(&book, q))));
    let budget = |purpose: &str, on: &str| -> Qty {
        let b = book.budgets.iter().find(|b| book.purpose_name(b.purpose) == purpose).unwrap();
        let (from, until) = b.period.window(day(on));
        book.taken(b, &book.counted(b), from, until).total()
    };
    assert_eq!(budget("fun", "2025-10-01"), usd(&book, "323.02"), "a written check counts the day it is written");
    assert_eq!(budget("gifts", "2025-10-01"), usd(&book, "460.60"), "a voided check never happened");
    assert_eq!(budget("subscriptions", "2025-11-01"), usd(&book, "64.12"), "a year of Prime counts a day at a time");
    assert_eq!(budget("insurance", "2026-01-01"), usd(&book, "1152"), "a premium paid for 2026 counts in 2026");
    assert_eq!(budget("insurance", "2025-06-01"), Qty::ZERO);
    let warned: Vec<&str> = book.diagnostics.iter().filter(|d| d.code == Code::Budget).map(|d| d.message.as_str()).collect();
    assert_eq!(
        warned,
        [
            "fun: 323.02 USD spent in 2025-10, 203.02 USD over its budget of 120.00 USD",
            "dining: 163.17 USD spent in 2025-11, 13.17 USD over its budget of 150.00 USD",
            "dining: 160.00 USD spent in 2025-12, 10.00 USD over its budget of 150.00 USD",
        ]
    );
}

#[test]
fn the_shared_flat_settles_its_claims_by_code_and_two_stay_overdue() {
    let book = read("09-shared");
    assert_eq!(errors(&book), Vec::<&str>::new());
    let open = |on: &str| -> Qty { book.claims.iter().map(|c| c.open(day(on))).filter(|q| q.0 > 0).sum() };
    assert_eq!(open("2025-05-01"), usd(&book, "4100"), "May's rent from Ben and Cleo, and Riley's loan");
    let late: Vec<String> = book.diagnostics.iter().filter(|d| d.code == Code::Overdue).map(|d| d.message.clone()).collect();
    assert_eq!(late, ["riley owes 50.00 USD, due 2025-12-15", "cleo owes 50.00 USD, due 2025-11-08"]);
}

/// A contract's loan, and every payment of it the books make.
fn loan<'b>(book: &'b Book, name: &str) -> (&'b axiom_model::Loan, &'b axiom_model::Payments) {
    let contract = book.contract(name).unwrap();
    (book.contracts[contract].loan.as_ref().unwrap(), book.unfolds[contract].payments.as_ref().unwrap())
}

#[test]
fn the_landlords_loan_follows_from_its_terms_and_meets_its_eleven_statements() {
    let book = read("07-landlord");
    let (home, paid) = loan(&book, "home-loan");
    assert_eq!(home.payment, usd(&book, "1809.59"));
    assert_eq!(paid.len(), 11, "the sale pays it off, so nothing is due after");
    assert_eq!(paid.iter().map(|p| p.interest).sum::<Qty>(), usd(&book, "17187.54"));
    assert_eq!(home.owed_before(paid, day("2025-12-29")), usd(&book, "276282.05"), "what the sale pays off");
    let statements: Vec<&str> = book.diagnostics.iter().filter(|d| d.code == Code::Statement && d.message.starts_with("home-loan")).map(|d| d.message.as_str()).collect();
    assert_eq!(statements, Vec::<&str>::new(), "every statement of the loan agrees with the books");
    assert!(book.asserts.iter().filter(|a| a.place == book.place("home-loan").unwrap()).count() >= 11);
}

#[test]
fn the_familys_loans_are_planned_from_their_terms_and_the_2025_interest_is_the_books() {
    let book = read("05-family");
    assert_eq!(errors(&book), Vec::<&str>::new());
    let ((mortgage, owed), (car, paid)) = (loan(&book, "mortgage"), loan(&book, "car-loan"));
    assert_eq!((mortgage.payment, owed.len()), (usd(&book, "2487.48"), 330));
    assert_eq!((car.payment, paid.len()), (usd(&book, "602.42"), 30));
    assert_eq!(paid.last().map(|p| p.due), Some(day("2028-06-05")));
    let (lender, house) = (book.place("lender").unwrap(), book.place("house"));
    let f = &book.flows;
    let interest: Qty = (0..f.len())
        .filter(|&i| f.modality[i] == axiom_engine::Modality::Actual && f.to[i] == lender && book.purpose_name(f.purpose[i]) == "interest" && book.line(i).of == house && f.day[i].year() == 2025)
        .map(|i| f.amount[i])
        .sum();
    assert_eq!(interest, usd(&book, "24077.32"), "2025's mortgage interest");
    let first = owed[0];
    assert_eq!((first.due, first.interest, first.principal), (day("2026-01-01"), usd(&book, "1991.10"), usd(&book, "496.38")));
    assert_eq!(first.owed, usd(&book, "406195.64"));
    // The employer's match follows the deferral: 40% of 575.00 in a paycheck, 40% of 1,200.00 in the bonus.
    let (acme, k401) = (book.place("acme").unwrap(), book.place("alex-401k").unwrap());
    let mut matches: Vec<Qty> = (0..f.len()).filter(|&i| f.modality[i] == axiom_engine::Modality::Planned && f.from[i] == acme && f.to[i] == k401).map(|i| f.amount[i]).collect();
    matches.sort();
    matches.dedup();
    assert_eq!(matches, [usd(&book, "230"), usd(&book, "480")], "the paycheck's 230.00, and the bonus's 480.00 in March");
}

#[test]
fn sams_mortgage_opens_owing_what_its_terms_say_and_pays_down_as_the_books_have_it() {
    let book = read("11-sam");
    let (mortgage, paid) = loan(&book, "mortgage");
    assert_eq!(mortgage.payment, usd(&book, "1892.92"));
    let interest: Vec<Qty> = paid.iter().filter(|p| p.due >= day("2026-01-01")).take(3).map(|p| p.interest).collect();
    assert_eq!(interest, ["1529.66", "1527.88", "1526.09"].map(|q| usd(&book, q)));
    let actual = Positions::new(&book.flows, Admit::ACTUAL);
    let owed = |on: &str| Qty(-actual.balance(book.place("mortgage").unwrap(), book.base, day(on)).0);
    assert_eq!(owed("2026-03-31"), usd(&book, "311345.99"), "the balance after March");
    let note = book.diagnostics.iter().find(|d| d.code == Code::LoanOpening).expect("the opening is said");
    assert_eq!(note.message, "`mortgage` opens owing 312_441.12 USD, what its terms say on 2026-01-01");
    assert!(book.diagnostics.iter().all(|d| d.code != Code::Owed || !d.message.starts_with("`mortgage`")), "the payments before the books are behind them");
}

type Realized = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, bool);

/// The realized gains of 2025 line by line, as the independent lot engine (`examples/verify/oracle06.json`) books them:
/// the day, the place, the commodity, its units, the proceeds, the basis, the day bought, and whether it was long-term.
const ORACLE_2025: [Realized; 23] = [
        ("2025-02-15", "etrade", "NWND", "13.2001", "2079.53", "1788.75", "2024-11-15", false),
        ("2025-02-15", "etrade", "NWND", "4.0578", "639.26", "549.87", "2024-11-15", false),
        ("2025-04-08", "coinbase", "BTC", "0.15", "12263.64", "9760.24", "2024-10-14", false),
        ("2025-04-10", "wallet", "ETH", "0.0021", "3.65", "3.70", "2025-04-08", false),
        ("2025-05-15", "etrade", "NWND", "13.2000", "1957.03", "1788.73", "2024-11-15", false),
        ("2025-05-15", "etrade", "NWND", "0.8701", "128.99", "117.91", "2024-11-15", false),
        ("2025-05-27", "fidelity", "UNH", "14.9072", "4650.45", "7599.99", "2025-01-14", false),
        ("2025-08-15", "etrade", "NWND", "13.2000", "2223.80", "1788.73", "2024-11-15", false),
        ("2025-08-15", "etrade", "NWND", "0.8701", "146.57", "117.91", "2024-11-15", false),
        ("2025-08-19", "schwab", "BND", "200", "14644.00", "17000.00", "2021-08-11", true),
        ("2025-09-02", "fidelity", "FAST", "60", "2748.60", "2406.60", "2024-12-10", false),
        ("2025-09-15", "etrade", "NWND", "99.0799", "16704.87", "14115.91", "2024-12-31", false),
        ("2025-10-10", "fidelity", "VTI", "5.4840", "1783.56", "1499.98", "2024-10-05", true),
        ("2025-10-10", "fidelity", "VTI", "4.5160", "1468.74", "1212.86", "2024-09-05", true),
        ("2025-11-06", "fidelity", "MSFT", "8", "4147.52", "3440.00", "2024-10-08", true),
        ("2025-11-15", "etrade", "NWND", "0.2574", "47.41", "34.88", "2024-11-15", false),
        ("2025-11-15", "etrade", "NWND", "12.9427", "2383.77", "2038.99", "2025-02-15", false),
        ("2025-11-15", "etrade", "NWND", "0.8701", "160.24", "137.08", "2025-02-15", false),
        ("2025-12-02", "coinbase", "BTC", "0.02", "1825.72", "1301.37", "2024-10-14", true),
        ("2025-12-04", "fidelity", "VTI", "4.5614", "1510.46", "1499.97", "2025-11-05", false),
        ("2025-12-04", "fidelity", "VTI", "3.4386", "1138.66", "1113.28", "2025-10-05", false),
        ("2025-12-09", "wallet", "ETH", "1", "3027.21", "1762.86", "2025-04-08", false),
        ("2025-12-16", "fidelity", "VNQ", "120.0480", "10261.70", "11000.00", "2025-02-20", false),
];

fn net_worth(book: &Book, on: Day) -> Qty {
    let worth = book.net_worth(&Positions::new(&book.flows, Admit::ACTUAL), on);
    assert!(worth.unpriced.is_empty(), "every commodity has a price");
    worth.total()
}

#[test]
fn the_investor_reconciles_and_realizes_what_the_independent_lot_engine_does() {
    let book = read("06-investor");
    assert_eq!(errors(&book), Vec::<&str>::new(), "every statement reconciles");
    let rows: Vec<&Gain> = book.gains.iter().filter(|g| g.sold.year() == 2025 && g.taking == Taking::Sale).collect();
    assert_eq!(rows.len(), ORACLE_2025.len());
    for (g, (sold, place, unit, units, proceeds, basis, acquired, long)) in rows.iter().zip(ORACLE_2025) {
        let line = format!("{sold} {place} {unit}");
        assert_eq!((g.sold, book.place_name(g.place), book.unit_name(g.unit), g.acquired, g.long), (day(sold), place, unit, day(acquired), long), "{line}");
        assert_eq!(g.units, Qty::parse(units, book.scale(g.unit)).unwrap(), "{line}: units");
        assert_eq!((g.proceeds, g.basis), (usd(&book, proceeds), usd(&book, basis)), "{line}");
    }
    let sum = |long: bool, part: fn(&Gain) -> Qty| -> Qty { rows.iter().filter(|g| g.long == long).map(|g| part(g)).sum() };
    assert_eq!((rows.iter().filter(|g| !g.long).count(), rows.iter().filter(|g| g.long).count()), (18, 5));
    assert_eq!((sum(false, |g| g.proceeds), sum(false, |g| g.basis), sum(false, |g| g.gain())), (usd(&book, "62075.84"), usd(&book, "57625.40"), usd(&book, "4450.44")));
    assert_eq!((sum(true, |g| g.proceeds), sum(true, |g| g.basis), sum(true, |g| g.gain())), (usd(&book, "23869.54"), usd(&book, "24454.21"), usd(&book, "-584.67")));
    let unh = rows.iter().find(|g| book.unit_name(g.unit) == "UNH").unwrap();
    assert_eq!(unh.gain(), usd(&book, "-2949.54"), "the loss at its full amount: carrying it into the replacement lot is a law's");
    assert_eq!(net_worth(&book, day("2026-04-16")), usd(&book, "469860.96"));
}

#[test]
fn a_commodity_relieved_by_the_rank_query_agrees_with_the_walk_on_the_investors_gains() {
    let book = read("06-investor");
    // A split before anything is held changes nothing, but a commodity that splits is walked, not ranked.
    let names: Vec<&str> = book.units.iter().map(|u| u.name.as_str()).filter(|n| book.unit(n).is_some_and(|u| book.holds_lots(u))).collect();
    let splits: String = names.iter().map(|n| format!("2000-01-01 {n} split 1 for 1\n")).collect();
    let files = axiom_model::project(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/06-investor")).unwrap();
    let mut sources: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: &t[..] }).collect();
    sources.push(Source { path: "walked.ax", text: &splits });
    let walked = Book::read(&sources);
    assert_eq!(errors(&walked), Vec::<&str>::new());
    let key = |g: &Gain| (g.sold, g.place, g.unit, g.acquired, g.units, g.basis, g.proceeds);
    let (mut ranked, mut walking): (Vec<_>, Vec<_>) = (book.gains.iter().map(key).collect(), walked.gains.iter().map(key).collect());
    ranked.sort();
    walking.sort();
    assert!(ranked.len() > 20);
    assert_eq!(ranked, walking);
}

#[test]
fn a_move_or_a_split_takes_lots_out_and_puts_them_back_at_the_cost_they_had() {
    let book = read("06-investor");
    let mut basis: std::collections::BTreeMap<Id<Line>, Qty> = std::collections::BTreeMap::new();
    for shift in &book.shifts {
        *basis.entry(shift.line).or_default() += shift.basis;
    }
    assert!(basis.len() >= 2, "the wallet takes ETH from coinbase and FAST splits");
    assert!(basis.values().all(|b| b.is_zero()), "nothing is realized by a move or a split");
    let fast = book.unit("FAST").expect("the investor holds FAST");
    let split = book.splits.iter().find(|s| s.unit == fast).expect("FAST splits");
    let gained: Qty = book.shifts.iter().filter(|s| s.line == split.line).map(|s| s.units).sum();
    assert_eq!(gained, Qty::parse("50.9847", book.scale(fast)).expect("a quantity"), "the split doubles the 50.9847 held");
}

#[test]
fn the_violations_say_which_lot_was_sold_and_what_a_price_does_not_add_up_to() {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/03-violations.ax")).unwrap();
    let book = Book::read(&[Source { path: "03-violations.ax", text: &text }]);
    let by = |code: Code| -> Vec<&Diagnostic> { book.diagnostics.iter().filter(|d| d.code == code).collect() };
    let (ambiguous, price) = (by(Code::Ambiguous), by(Code::Price));
    assert_eq!(ambiguous.len(), 1);
    assert_eq!(ambiguous[0].message, "which BTC did this sell? The lots give different gains");
    let gains: Vec<&str> = ambiguous[0].labels.iter().skip(1).map(|l| l.text.rsplit(' ').nth(1).unwrap()).collect();
    assert_eq!(gains, ["9_000.00", "1_500.00"]);
    assert_eq!(price.len(), 1);
    assert_eq!(price[0].message, "4.000 VTI at 285.70 USD cost 1_142.80 USD, and the line says 1_000.00 USD");
    assert_eq!(errors(&book).len(), 3, "the misspelt property, the lot and the price: nothing else in the file is the model's to say");
}

// ─── Sam: place paths, shares, inputs, restated paystubs, money lent and a standing order ───────

#[test]
fn sams_laptop_holds_the_sales_tax_its_price_includes_and_a_grocers_price_holds_none() {
    let book = read("11-sam");
    let (visa, store, grocer) = (book.place("visa").unwrap(), book.place("best-buy").unwrap(), book.place("trader-joes").unwrap());
    let f = &book.flows;
    let laptop: Vec<usize> = (0..f.len()).filter(|&i| f.from[i] == visa && f.to[i] == store).collect();
    assert_eq!(laptop.len(), 1, "the purchase is one flow, never split into a price and a tax");
    let i = laptop[0];
    assert_eq!(f.amount[i], usd(&book, "1739.13"));
    assert_eq!(book.sales_tax(i), Some(usd(&book, "138.09")), "8.625% of the price, inside what was paid");
    assert_eq!(f.amount[i] - book.sales_tax(i).unwrap(), usd(&book, "1601.04"), "the price without it");
    assert!((0..f.len()).filter(|&i| f.to[i] == grocer).all(|i| book.sales_tax(i).is_none()), "a party with no sales tax holds none");
    assert_eq!((0..f.len()).filter(|&i| book.sales_tax(i).is_some()).count(), 1, "the laptop is the only flow that holds any");
}

#[test]
fn sams_journal_reads_its_paths_paystubs_shares_water_loan_and_standing_order_and_reconciles() {
    let book = read("11-sam");
    // The studio is Sam's, so what a client owes it is Sam's claim.
    assert_eq!(errors(&book), Vec::<&str>::new());
    assert!(book.diagnostics.iter().all(|d| d.code != Code::Statement), "every statement of the journal agrees with its books, the checking account's 8,828.85 at the end of January among them");

    let place = |name: &str| book.place(name).unwrap();
    let f = &book.flows;
    let moved = |from: &str, to: &str, on: &str, modality: Modality| -> Vec<Qty> {
        (0..f.len()).filter(|&i| f.from[i] == place(from) && f.to[i] == place(to) && f.day[i] == day(on) && f.modality[i] == modality).map(|i| f.amount[i]).collect()
    };
    let actual = |from: &str, to: &str, on: &str| moved(from, to, on, Modality::Actual);
    // A paystub restated under the occurrence: 4,600.00 less the legs written, and the employer's 50% of the 276.00 put in.
    assert_eq!(actual("me", "checking", "2026-01-15"), [usd(&book, "3054.70")]);
    for on in ["2026-01-15", "2026-01-31", "2026-02-15", "2026-02-28", "2026-03-15", "2026-03-31"] {
        assert_eq!(actual("lumen", "retirement", on), [usd(&book, "138.00")], "{on}");
        assert_eq!(actual("me", "retirement", on), [usd(&book, "276.00")], "{on}");
    }
    // The studio's shares are rows of their own, tied to it: 12% of the rent, 60% of the phone, all of Figma.
    let tied = |on: &str| -> Vec<Qty> { (0..f.len()).filter(|&i| f.day[i] == day(on) && f.tie[i] == place("studio") && f.modality[i] == Modality::Actual).map(|i| f.amount[i]).collect() };
    assert_eq!((tied("2026-01-01"), tied("2026-01-08"), tied("2026-01-03")), (vec![usd(&book, "348.00")], vec![usd(&book, "27.00")], vec![usd(&book, "15.00")]));
    assert_eq!(actual("checking", "greystar", "2026-01-01"), [usd(&book, "2552.00"), usd(&book, "348.00")]);
    // March's water: 12% of the 155.00 the occurrence gave, for utilities; the other months give none.
    assert_eq!(actual("checking", "greystar", "2026-03-01"), [usd(&book, "2552.00"), usd(&book, "348.00"), usd(&book, "18.60")]);
    // Jo was lent 600.00 on the 12th of January, paid back 200.00, and owes the rest on April 1.
    let jo = book.claims.iter().find(|c| book.place_name(c.debtor) == "jo").expect("the loan to jo is a claim");
    assert_eq!((jo.open(day("2026-02-11")), jo.open(day("2026-03-31")), jo.due), (usd(&book, "600"), usd(&book, "400"), Some(day("2026-04-01"))));
    // The standing order bought 1.620, 1.660 and 1.640 shares for 500.00 each, in the brokerage at Fidelity, and sold 1.620.
    let (brokerage, vti) = (place("brokerage"), book.unit("VTI").unwrap());
    let held = Positions::new(&book.flows, Admit::ACTUAL);
    assert_eq!(held.balance(brokerage, vti, day("2026-03-31")), Qty::parse("213.300", 3).unwrap());
    let bought: Vec<(Day, Qty)> = book.acquisitions.iter().filter(|a| a.place == brokerage && a.unit == vti && a.day >= day("2026-01-20")).map(|a| (a.day, a.units)).collect();
    assert_eq!(bought, [(day("2026-01-20"), Qty(1_620)), (day("2026-02-20"), Qty(1_660)), (day("2026-03-20"), Qty(1_640))]);
    assert_eq!(actual("checking", "market", "2026-01-20"), [usd(&book, "500.00")]);
    // Nothing planned has bought a lot; April's order buys 500.00 at the March price, 304.88.
    assert_eq!(moved("market", "brokerage", "2026-04-20", Modality::Planned), [Qty(1_640)]);
}
