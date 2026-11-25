//! A one-of slot's value compared with its words in a law: `owner.filing is separate`, `owner.filing == joint`. A word
//! means the option of the slot it is compared with, whatever else in the book is called the same.


use axiom_syntax::Code;
use axiom_testkit::*;

/// The probe tally of 2026 after a project law counts the one paycheck of 1,000 USD when `condition` holds, for a
/// resident filing as `status`; `extra` is more of the book.
fn counted(status: &str, extra: &str, condition: &str) -> String {
    let book = format!(
        "base USD\nuse std\nuse us\n\nentity me : person\n  born 1988-04-12\n  filing {status}\n  lives us\n  checking : deposit\nentity acme : employer\n{extra}\n\
         law probe-law\n  on in\n  when purpose is #wages\n  when {condition}\n  count amount as probe\n"
    );
    let book = inline(&[("book.ax", &book), ("journal.ax", "2026-02-01 checking <- acme 1_000 USD #wages\n")]);
    let (_, outcome) = run(&book, "2026-12-31");
    tally(&book, &outcome, 2026, "probe")
}

#[test]
fn is_names_the_options_of_the_slot() {
    assert_eq!(counted("separate", "", "owner.filing is separate"), "1000.00");
    assert_eq!(counted("joint", "", "owner.filing is separate"), "none");
    assert_eq!(counted("head-of-household", "", "owner.filing is joint | head-of-household"), "1000.00", "`|` between the words");
    assert_eq!(counted("single", "", "owner.filing is joint | head-of-household"), "none");
    assert_eq!(counted("single", "", "not owner.filing is joint | separate"), "1000.00");
}

#[test]
fn equal_and_not_equal_take_an_option_on_either_side() {
    assert_eq!(counted("separate", "", "owner.filing == separate"), "1000.00");
    assert_eq!(counted("separate", "", "separate == owner.filing"), "1000.00");
    assert_eq!(counted("joint", "", "owner.filing == separate"), "none");
    assert_eq!(counted("joint", "", "owner.filing != separate"), "1000.00");
    assert_eq!(counted("joint", "", "separate != owner.filing"), "1000.00");
    assert_eq!(counted("surviving-spouse", "", "owner.filing == surviving-spouse"), "1000.00");
}

#[test]
fn a_word_means_the_option_of_the_slot_and_not_what_else_the_book_calls_by_it() {
    // An entity is called `joint`, a kind `separate` and a purpose `single`; `is` and `==` still read the options.
    let names = "entity joint : org\nkind separate : org\npurpose single\n";
    assert_eq!(counted("joint", names, "owner.filing is joint"), "1000.00");
    assert_eq!(counted("joint", names, "owner.filing == joint"), "1000.00");
    assert_eq!(counted("single", names, "owner.filing is joint"), "none", "the entity `joint` is not the status");
    assert_eq!(counted("single", names, "owner.filing != single"), "none");
    assert_eq!(counted("separate", names, "owner.filing is separate"), "1000.00", "nor is the kind `separate`");
}

#[test]
fn a_word_beside_anything_but_a_one_of_slot_is_a_name_as_before() {
    assert_eq!(counted("single", "entity joint : org\n", "from is acme or to is checking"), "1000.00");
    assert_eq!(counted("single", "", "owner is me"), "1000.00", "a place is still matched by `is`");
    assert_eq!(counted("single", "", "owner.age > 30y"), "1000.00");
}

fn check(extra: &str) -> Vec<axiom_syntax::Diagnostic> {
    let book = inline(&[("book.ax", &format!("base USD\nuse std\nuse us\n\nentity me : person\n  filing single\n  lives us\n  checking : deposit\n{extra}"))]);
    axiom_laws::compile(&book).1
}

/// The first fix offered, as the text it would write.
fn suggestion(d: &axiom_syntax::Diagnostic) -> Option<&str> {
    d.helps.iter().flat_map(|h| h.edits.iter()).next().map(|e| e.text.as_str())
}

#[test]
fn a_misspelt_option_is_an_error_with_the_nearest_as_a_fix() {
    for condition in ["owner.filing is seperate", "owner.filing == seperate", "seperate == owner.filing", "owner.filing != seperate", "owner.filing is joint | seperate"] {
        let diagnostics = check(&format!("law probe\n  on in\n  when {condition}\n  count amount as probe\n"));
        let errors = errors(&diagnostics);
        assert_eq!(errors.len(), 1, "{condition}: {:?}", errors.iter().map(|d| &d.message).collect::<Vec<_>>());
        let d = errors[0];
        assert_eq!((d.code, d.message.as_str()), (Code::UnknownName, "no option of `filing` is called `seperate`"), "{condition}");
        assert_eq!(suggestion(d), Some("separate"), "{condition}");
        assert_eq!(d.helps.last().map(|h| h.message.as_str()), Some("`filing` is one of single | joint | separate | head-of-household | surviving-spouse"));
    }
}

#[test]
fn a_word_that_is_no_option_names_the_options() {
    // `acme` is an entity of the book, `zebra` nothing, and neither is a status.
    for (condition, word) in [("owner.filing is acme", "acme"), ("owner.filing == zebra", "zebra")] {
        let diagnostics = check(&format!("entity acme : org\nlaw probe\n  on in\n  when {condition}\n  count amount as probe\n"));
        let errors = errors(&diagnostics);
        assert_eq!(errors.len(), 1, "{condition}");
        assert_eq!(errors[0].message, format!("no option of `filing` is called `{word}`"));
        assert_eq!(suggestion(errors[0]), None, "nothing is near it");
        assert!(errors[0].helps[0].message.contains("single | joint | separate | head-of-household | surviving-spouse"), "{:?}", errors[0].helps);
    }
}

#[test]
fn what_an_option_is_compared_with_must_be_a_word() {
    let diagnostics = check("law probe\n  on in\n  when owner.filing is #wages\n  count amount as probe\n");
    let errors = errors(&diagnostics);
    assert_eq!(errors.len(), 1);
    assert_eq!((errors[0].code, errors[0].message.as_str()), (Code::Syntax, "`filing is` takes the options of `filing`"));
}
