//! Tallies that are declared: a `tally` line says a tally exists and what it holds, whether or not a law counts into it,
//! and what it says is the type, whatever order the files and laws are read in.


use axiom_laws::{Origin, Quantity};
use axiom_model::{At, Book};
use axiom_syntax::{Code, Diagnostic, Edit, Severity};
use axiom_testkit::*;

/// A resident under the system `mine`, who was paid in 2026 so that the year has a return to close.
const PROJECT: &str = "base USD\nuse std\nuse mine\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives mine\n  checking : deposit\nentity acme : employer\n";
const PAID: &str = "2026-02-01 checking <- acme 1_000 USD #wages\n";

/// The system `mine`, with the lines `body` after its `use`, and the law that counts pay, so that the year has a return.
fn mine(body: &str) -> String {
    format!("system mine\n\nuse std\n\nlaw count-pay\n  on in\n  when purpose is #wages\n  count amount as pay\n\n{body}")
}

fn compile(files: &[(&str, &str)]) -> (Book, axiom_laws::Laws, Vec<Diagnostic>) {
    let mut all = files.to_vec();
    all.push(("journal.ax", PAID));
    let book = inline(&all);
    let (laws, diagnostics) = axiom_laws::compile(&book);
    (book, laws, diagnostics)
}

fn error_messages(diagnostics: &[Diagnostic]) -> Vec<&str> {
    errors(diagnostics).iter().map(|d| d.message.as_str()).collect()
}

/// The text of the book with an edit written into it.
fn applied(text: &str, edit: &Edit) -> String {
    format!("{}{}{}", &text[..edit.span.start as usize], edit.text, &text[edit.span.end as usize..])
}

fn law_names(laws: &axiom_laws::Laws) -> Vec<&str> {
    laws.laws.iter().map(|l| l.name.as_str()).collect()
}

#[test]
fn a_declared_tally_exists_with_its_doc_before_anything_counts_into_it_and_reads_as_empty() {
    let book = format!("{PROJECT}\n/// What I set aside.\n///\n/// A second paragraph.\ntally spare\n\nlaw reader\n  each year closing 04-15\n  count value(tally(spare), USD) + 5 USD as seen\n");
    let (book, laws, diagnostics) = compile(&[("book.ax", &book), ("mine.ax", &mine(""))]);
    assert!(errors(&diagnostics).is_empty(), "{:?}", error_messages(&diagnostics));
    let spare = laws.tally_id("spare").expect("a declared tally exists");
    let declared = laws.declaration(spare).expect("and says it was declared");
    assert_eq!((declared.quantity, declared.system), (Quantity::Money, Origin::Project));
    assert_eq!(declared.doc.text, "What I set aside.\n\nA second paragraph.");
    assert_eq!(book.text(declared.at), "spare");
    let outcome = axiom_laws::evaluate(&book, &laws, day("2027-12-31"));
    assert_eq!(tally(&book, &outcome, 2026, "seen"), "5.00", "a tally nothing counts into is empty");
    assert_eq!(tally(&book, &outcome, 2026, "spare"), "none");
}

#[test]
fn the_declaring_system_is_the_home_whoever_counts_first() {
    let system = mine("/// The pool.\ntally pool\n");
    let project = format!("{PROJECT}law first\n  each year closing 04-15\n  count 3 USD as pool\n");
    for files in [[("a.ax", project.as_str()), ("mine.ax", system.as_str())], [("mine.ax", system.as_str()), ("a.ax", project.as_str())]] {
        let (book, laws, diagnostics) = compile(&files);
        assert!(errors(&diagnostics).is_empty(), "{:?}", error_messages(&diagnostics));
        let pool = laws.tally_id("pool").unwrap();
        assert_eq!(laws.tally_home[pool.0 as usize], Origin::System(book.system("mine").unwrap()));
    }
}

#[test]
fn a_tally_of_numbers_is_declared_with_the_word_number() {
    let system = mine("/// How many.\ntally pair number\n\nlaw twice\n  each year closing 04-15\n  count 2 as pair\n");
    let (book, laws, diagnostics) = compile(&[("book.ax", PROJECT), ("mine.ax", &system)]);
    assert!(errors(&diagnostics).is_empty(), "{:?}", error_messages(&diagnostics));
    assert_eq!(laws.quantity(laws.tally_id("pair").unwrap()), Quantity::Number);
    let outcome = axiom_laws::evaluate(&book, &laws, day("2027-12-31"));
    assert_eq!(tally(&book, &outcome, 2026, "pair"), "2");
}

#[test]
fn a_count_of_the_other_kind_is_an_error_at_that_count_whatever_the_order_and_says_where_the_declaration_is() {
    let system = mine("/// Money set aside.\ntally pool\n\nlaw early\n  each year closing 04-15\n  count 5 USD as pool\n");
    let project = format!("{PROJECT}law late\n  each year closing 04-15\n  count 3 as pool\n");
    for files in [[("a.ax", project.as_str()), ("mine.ax", system.as_str())], [("mine.ax", system.as_str()), ("a.ax", project.as_str())]] {
        let (book, laws, diagnostics) = compile(&files);
        let [d] = errors(&diagnostics)[..] else { panic!("{:?}", error_messages(&diagnostics)) };
        assert_eq!(d.code, Code::Tally);
        assert_eq!(d.message, "`pool` is declared to hold amounts, and this counts numbers");
        let labels: Vec<(String, &str)> = d.labels.iter().map(|l| (book.text(At { file: l.file, span: l.span }).to_owned(), l.text.as_str())).collect();
        assert_eq!(labels, [("3".to_owned(), "this counts numbers"), ("pool".to_owned(), "declared to hold amounts in mine")]);
        assert_eq!(book.path(d.labels[1].file), "mine.ax");
        assert_eq!(law_names(&laws).iter().filter(|n| ["early", "late"].contains(n)).collect::<Vec<_>>(), [&"early"], "only the law that disagrees is left out");
        // The way out that is mechanical: declare the tally to hold numbers.
        let choice = d.helps.iter().find(|h| !h.edits.is_empty()).expect("a choice carrying the edit");
        assert!(!choice.sure, "it decides something");
        assert_eq!(applied(&system, &choice.edits[0]), system.replace("tally pool\n", "tally pool number\n"));
    }
}

#[test]
fn a_declaration_of_numbers_counted_as_money_offers_to_say_amount() {
    let system = mine("/// How many.\ntally pair number\n\nlaw dollars\n  each year closing 04-15\n  count 5 USD as pair\n");
    let (_, laws, diagnostics) = compile(&[("book.ax", PROJECT), ("mine.ax", &system)]);
    let [d] = errors(&diagnostics)[..] else { panic!("{:?}", error_messages(&diagnostics)) };
    assert_eq!(d.message, "`pair` is declared to hold numbers, and this counts amounts");
    assert_eq!(applied(&system, d.helps.iter().find_map(|h| h.edits.first()).unwrap()), system.replace("pair number", "pair amount"));
    assert!(!law_names(&laws).contains(&"dollars"));
}

#[test]
fn an_undeclared_tally_is_what_the_counts_of_its_home_system_say_and_a_project_count_that_comes_first_does_not_decide() {
    let system = mine("law early\n  each year closing 04-15\n  count 5 USD as pool\n");
    let project = format!("{PROJECT}law late\n  each year closing 04-15\n  count 3 as pool\n");
    for files in [[("a.ax", project.as_str()), ("mine.ax", system.as_str())], [("mine.ax", system.as_str()), ("a.ax", project.as_str())]] {
        let (book, laws, diagnostics) = compile(&files);
        let [d] = errors(&diagnostics)[..] else { panic!("{:?}", error_messages(&diagnostics)) };
        assert_eq!(d.message, "`pool` is counted as numbers here, and as amounts elsewhere");
        let primary = d.primary().unwrap();
        assert_eq!(book.text(At { file: primary.file, span: primary.span }), "3", "the project's count is the error");
        assert_eq!(law_names(&laws).iter().filter(|n| ["early", "late"].contains(n)).collect::<Vec<_>>(), [&"early"], "the system's law stands");
        let outcome = axiom_laws::evaluate(&book, &laws, day("2027-12-31"));
        assert_eq!(tally(&book, &outcome, 2026, "pool"), "5.00");
    }
}

#[test]
fn the_laws_keep_the_order_they_were_written_in() {
    // The project's laws are checked after the system's, but a report lists them as written.
    let system = mine("law s1\n  each year closing 04-15\n  count 1 USD as one\nlaw s2\n  each year closing 04-15\n  count 2 USD as two\n");
    let project = format!("{PROJECT}law p1\n  each year closing 04-15\n  count 3 USD as three\n");
    let (_, laws, diagnostics) = compile(&[("a.ax", &project), ("mine.ax", &system)]);
    assert!(errors(&diagnostics).is_empty());
    assert_eq!(law_names(&laws).iter().filter(|n| ["s1", "s2", "p1"].contains(n)).collect::<Vec<_>>(), [&"p1", &"s1", &"s2"]);
}

#[test]
fn a_tally_declared_twice_is_an_error_unless_the_lines_agree_and_are_the_same_systems() {
    let (_, _, diagnostics) = compile(&[("book.ax", PROJECT), ("mine.ax", &mine("tally pool\n\ntally pool\n"))]);
    assert!(errors(&diagnostics).is_empty(), "twice, the same: {:?}", error_messages(&diagnostics));
    let (book, _, diagnostics) = compile(&[("book.ax", PROJECT), ("mine.ax", &mine("tally pool\n\ntally pool number\n"))]);
    let [d] = errors(&diagnostics)[..] else { panic!("{:?}", error_messages(&diagnostics)) };
    assert_eq!((d.code, d.message.as_str()), (Code::Duplicate, "tally `pool` is declared twice"));
    assert!(d.helps.iter().any(|h| h.message.contains("holds numbers") && h.message.contains("says amounts")), "{:?}", d.helps);
    assert_eq!(d.labels.iter().map(|l| book.text(At { file: l.file, span: l.span })).collect::<Vec<_>>(), ["pool", "pool"]);
    // Two systems each say the tally is theirs.
    let other = "system other\n\nuse std\n\ntally pool\n";
    let (_, _, diagnostics) = compile(&[("book.ax", PROJECT), ("mine.ax", &mine("tally pool\n")), ("other.ax", other)]);
    let [d] = errors(&diagnostics)[..] else { panic!("{:?}", error_messages(&diagnostics)) };
    assert_eq!(d.message, "tally `pool` is declared twice");
    assert!(d.helps[0].message.contains("belongs to one system, mine here"), "{:?}", d.helps);
}

#[test]
fn a_project_does_not_declare_a_tally_a_system_declares_or_counts_and_its_declaration_cannot_unseat_the_system() {
    let counted = mine("law early\n  each year closing 04-15\n  count 5 USD as pool\n");
    let declared = mine("tally pool\n\nlaw early\n  each year closing 04-15\n  count 5 USD as pool\n");
    for (system, message) in [(counted, "tally `pool` is a tally of mine already"), (declared, "tally `pool` is declared twice")] {
        for project in [format!("{PROJECT}tally pool number\n"), format!("{PROJECT}tally pool\n")] {
            let (book, laws, diagnostics) = compile(&[("a.ax", &project), ("mine.ax", &system)]);
            let [d] = errors(&diagnostics)[..] else { panic!("{:?}", error_messages(&diagnostics)) };
            assert_eq!((d.code, d.message.as_str()), (Code::Duplicate, message));
            assert_eq!(book.path(d.primary().unwrap().file), "a.ax");
            let remove = d.helps.iter().find_map(|h| h.edits.first()).expect("a choice that removes the line");
            assert_eq!(applied(&project, remove), PROJECT.to_owned() + "\n", "the whole line goes");
            assert!(law_names(&laws).contains(&"early"), "the system's law is never dropped for the project's mistake");
        }
    }
}

#[test]
fn a_tally_nobody_declares_or_counts_is_unknown_and_the_help_says_how_to_declare_it() {
    let book = format!("{PROJECT}\nlaw probe\n  each year closing 04-15\n  count tally(pooll) as probe\n");
    let (book, _, diagnostics) = compile(&[("book.ax", &book), ("mine.ax", &mine("tally pool\n"))]);
    let [d] = errors(&diagnostics)[..] else { panic!("{:?}", error_messages(&diagnostics)) };
    assert_eq!(d.code, Code::UnknownTally);
    assert_eq!(d.message, "no tally is called `pooll`: none is declared, and no law counts it");
    assert_eq!(d.helps.first().and_then(|h| h.edits.first()).map(|e| e.text.as_str()), Some("pool"), "a declared name is the nearest");
    let help = d.helps.iter().find(|h| h.edits.is_empty()).expect("a help that says how to declare one");
    assert!(help.message.contains("`tally pooll`") && help.message.contains("`tally pooll number`") && help.message.contains("doc comment"), "{}", help.message);
    assert_eq!(book.text(At { file: d.labels[0].file, span: d.labels[0].span }), "pooll");
}

#[test]
fn a_tally_line_that_does_not_read_is_said_with_the_word_it_wanted() {
    for (line, message) in [("tally\n", "expected the name of a tally"), ("tally pool many\n", "a tally holds `amount` or `number`, not `many`"), ("tally pool number twice\n", "`twice` does not belong on a `tally` line")] {
        let (_, _, diagnostics) = compile(&[("book.ax", PROJECT), ("mine.ax", &mine(line))]);
        let [d] = errors(&diagnostics)[..] else { panic!("{line}: {:?}", error_messages(&diagnostics)) };
        assert_eq!((d.code, d.message.as_str(), d.severity), (Code::Syntax, message, Severity::Error));
    }
    let (_, _, diagnostics) = compile(&[("book.ax", PROJECT), ("mine.ax", &mine("tally pool numbr\n"))]);
    let fix = errors(&diagnostics)[0].helps.iter().find_map(|h| h.edits.first()).expect("the nearest word");
    assert_eq!(fix.text, "number");
}

#[test]
fn the_shipped_systems_declare_what_a_project_counts_into() {
    let book = inline(&[("book.ax", "base USD\nuse std\nuse us\nuse us/ira\nuse us/business\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us\n  checking : deposit\n")]);
    let (laws, diagnostics) = axiom_laws::compile(&book);
    assert!(errors(&diagnostics).is_empty(), "{:?}", error_messages(&diagnostics));
    let us = Origin::System(book.system("us").unwrap());
    for slot in ["adjustments", "excluded-income", "itemized", "deductions", "qbi-deduction", "amt-adjustments", "other-taxes", "credits", "refundable-credits", "ira-deduction"] {
        let id = laws.tally_id(slot).unwrap_or_else(|| panic!("`{slot}` should exist"));
        let declared = laws.declaration(id).unwrap_or_else(|| panic!("`{slot}` should be declared"));
        assert_eq!((declared.system, laws.tally_home[id.0 as usize]), (us, us), "{slot}");
        assert!(!declared.doc.text.is_empty(), "{slot} says what it holds");
    }
    assert_eq!(laws.quantity(laws.tally_id("aged-filers").unwrap()), Quantity::Number);
    assert!(!law_names(&laws).iter().any(|n| ["open-slots", "ira-deduction-slot"].contains(n)), "no law counts nothing to make a name exist");
}
