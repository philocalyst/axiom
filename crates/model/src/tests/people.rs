//! The people of a return: a dependent is claimed on a return and files none of its own on it, and a person who files
//! jointly with nobody in the book is said.

use axiom_syntax::{Diagnostic, Edit, Help, Severity};

use super::*;
use crate::At;

const FAMILY: &str = "base USD
use std
entity family : household
entity me : person
  born 1988-02-10
  member family
  checking : deposit
entity jordan : person
  born 1987-06-21
  member family
entity kid : person
  born 2019-08-22
  claimed-by family
entity ward : person
  born 2020-01-01
  claimed-by me
";

/// A book of `text` after std.
fn book_of(text: &str) -> Book {
    book(&[("b.ax", &format!("base USD\nuse std\n{text}"))])
}

/// The text with the edit made.
fn made(text: &str, edit: &Edit) -> String {
    format!("{}{}{}", &text[..edit.span.start as usize], edit.text, &text[edit.span.end as usize..])
}

/// The help of a diagnostic that carries `title`.
fn help<'d>(d: &'d Diagnostic, title: &str) -> &'d Help {
    d.helps.iter().find(|h| h.message == title).unwrap_or_else(|| panic!("no help `{title}` in {:?}", d.helps))
}

/// What the first label of a diagnostic points at, as it is written.
fn pointed_at<'b>(book: &'b Book, d: &Diagnostic) -> &'b str {
    book.text(At { file: d.labels[0].file, span: d.labels[0].span })
}

// ─── Dependents ─────────────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_dependent_is_claimed_by_a_household_or_a_person_and_is_no_member() {
    let book = book(&[("b.ax", FAMILY)]);
    assert_eq!(messages(&book), Vec::<&str>::new());
    let place = |name: &str| book.place(name).unwrap();
    assert_eq!(book.claimed_by(place("kid")), Some(place("family")), "claimed on the household's return");
    assert_eq!(book.claimed_by(place("ward")), Some(ME), "or on a person's");
    assert_eq!(book.claimed_by(place("me")), None);
    assert_eq!(book.household(place("kid")), None, "a dependent is no filer: it is not a member");
}

#[test]
fn what_claims_a_dependent_is_a_taxpayer_as_what_a_member_belongs_to_is_an_entity() {
    let typo = book(&[("b.ax", &FAMILY.replace("claimed-by family", "claimed-by famly"))]);
    let d = &typo.diagnostics[0];
    assert_eq!((d.code, d.message.as_str()), (Code::UnknownName, "no entity is called `famly`"));
    assert_eq!(d.helps[0].message, "did you mean `family`?", "the nearest taxpayer, as `member` says it");
    assert_eq!(typo.claimed_by(typo.place("kid").unwrap()), None, "a name nobody declared claims nothing");

    // Not an entity: an account is no one's return.
    let account = book(&[("b.ax", &FAMILY.replace("claimed-by family", "claimed-by checking"))]);
    let d = &account.diagnostics[0];
    assert_eq!(d.message, "`checking` is not an entity, and `claimed-by` names one");
    assert_eq!(d.labels[0].text, "`checking` is a deposit");

    // An entity that files no return claims no one: the taxpayers are the choices.
    let chase = FAMILY.replace("entity kid", "entity chase : bank\nentity kid").replace("claimed-by family", "claimed-by chase");
    let party = book(&[("b.ax", &chase)]);
    let d = &party.diagnostics[0];
    assert_eq!((d.code, d.message.as_str()), (Code::Syntax, "`chase` is not a taxpayer, and `claimed-by` names one"));
    assert_eq!(d.labels[0].text, "`chase` is a bank");
    let titles: Vec<&str> = d.helps.iter().map(|h| h.message.as_str()).collect();
    assert_eq!(titles[..3], ["name `me`", "name `family`", "name `jordan`"], "taxpayers, never the bank");
    assert!(d.helps.iter().all(|h| !h.sure), "which return claims a child is a choice");
    assert!(made(&chase, &help(d, "name `family`").edits[0]).contains("  born 2019-08-22\n  claimed-by family\n"));

    let twice = book(&[("b.ax", &FAMILY.replace("  claimed-by me\n", "  claimed-by me\n  claimed-by family\n"))]);
    assert_eq!(messages(&twice), ["`claimed-by` is said twice"]);
}

#[test]
fn a_member_that_is_also_claimed_by_its_household_is_an_error_with_either_line_to_remove() {
    let text = FAMILY.replace("  claimed-by family\n", "  member family\n  claimed-by family\n");
    let book = book(&[("b.ax", &text)]);
    assert_eq!(messages(&book), ["`kid` is a member of `family` and a dependent claimed by it"]);
    let d = &book.diagnostics[0];
    assert_eq!((d.code, d.severity), (Code::Dependent, Severity::Error));
    assert_eq!(d.labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["claimed here", "a member here"]);
    let dependent = made(&text, &help(d, "it is a dependent: remove `member`").edits[0]);
    assert!(dependent.contains("  born 2019-08-22\n  claimed-by family\n"), "{dependent}");
    assert_eq!(dependent.matches("member family").count(), 2, "the other two stay");
    let filer = made(&text, &help(d, "it files with the household: remove `claimed-by`").edits[0]);
    assert!(filer.contains("  born 2019-08-22\n  member family\n") && filer.matches("claimed-by").count() == 1, "{filer}");
    assert_eq!(book.household(book.place("kid").unwrap()), Some(book.place("family").unwrap()), "the member is kept");
    assert_eq!(book.claimed_by(book.place("kid").unwrap()), None);

}

#[test]
fn a_dependent_that_files_elsewhere_is_said_with_either_line_to_remove() {
    // A member of one household may be claimed on another's return; the book does not figure that return, and says so.
    let other = FAMILY.replace("entity kid", "entity aunt : person\nentity kid").replace("  claimed-by family\n", "  member family\n  claimed-by aunt\n");
    let book = book(&[("b.ax", &other)]);
    assert_eq!(messages(&book), ["`kid` is claimed by `aunt` and files a return of its own"]);
    let d = &book.diagnostics[0];
    assert_eq!((d.code, d.severity), (Code::Dependent, Severity::Warning));
    assert_eq!(d.labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["claimed here", "files here"]);
    let dependent = made(&other, &help(d, "it is a dependent: remove the line that makes it file").edits[0]);
    assert!(dependent.contains("  born 2019-08-22\n  claimed-by aunt\n") && !dependent.contains("  member family\n  claimed-by aunt"), "{dependent}");
    let filer = made(&other, &help(d, "it files its own return: remove `claimed-by`").edits[0]);
    assert!(filer.contains("  member family\n") && !filer.contains("claimed-by aunt"), "{filer}");
    // So is one that lives under a system of its own.
    let lives = FAMILY.replace("  claimed-by family\n", "  claimed-by family\n  lives us\n");
    let book = super::book(&[("b.ax", &lives)]);
    assert_eq!(messages(&book), ["`kid` is claimed by `family` and files a return of its own"]);
}

#[test]
fn nobody_is_a_dependent_of_themselves() {
    let book = book(&[("b.ax", &FAMILY.replace("claimed-by me", "claimed-by ward"))]);
    assert_eq!(messages(&book), ["`ward` cannot be claimed by itself"]);
    assert_eq!(book.diagnostics[0].code, Code::Dependent);
    assert_eq!(book.diagnostics[0].helps[0].message, "remove the line");
    assert_eq!(book.claimed_by(book.place("ward").unwrap()), None);
}

#[test]
fn a_book_that_sets_children_is_told_which_lines_declare_a_child() {
    let text = FAMILY.replace("entity kid : person\n  born 2019-08-22\n  claimed-by family\n", "").replace("  born 1988-02-10\n", "  born 1988-02-10\n  children 2\n");
    let book = book(&[("b.ax", &text)]);
    let d = book.diagnostics.iter().find(|d| d.message.contains("children")).expect("children is said");
    assert_eq!((d.code, d.severity), (Code::Slot, Severity::Error));
    assert_eq!(d.message, "a person has no `children`: a child is a person, claimed on a return");
    assert_eq!(pointed_at(&book, d), "children");
    let help = &d.helps[0].message;
    assert!(help.contains("entity kid : person") && help.contains("born 2019-08-22") && help.contains("claimed-by me") && help.contains("dependents(...)"), "{help}");

    // A kind that gives the old slot a default is told the same.
    let kind = book_of("kind pair : person\n  children 1\nentity ours : pair\n");
    let d = kind.diagnostics.iter().find(|d| d.message.contains("children")).expect("children is said");
    assert_eq!(d.message, "a pair has no `children`: a child is a person, claimed on a return");
}

// ─── A joint return with nobody to share it ─────────────────────────────────────────────────────────────────────────

#[test]
fn a_person_who_files_joint_with_no_household_is_warned_of_the_spouse_the_book_does_not_have() {
    let alone = book_of("entity me : person\n  born 1988-02-10\n  filing joint\n  checking : deposit\n");
    assert_eq!(alone.diagnostics.len(), 1, "{:?}", messages(&alone));
    let d = &alone.diagnostics[0];
    assert_eq!((d.code, d.severity), (Code::Spouse, Severity::Warning));
    assert_eq!(d.message, "`me` files jointly, and the book has no spouse for it");
    assert_eq!(pointed_at(&alone, d), "filing");
    assert!(d.notes[0].contains("age, blindness and income are not read"), "{:?}", d.notes);
    assert!(d.helps[0].message.contains("entity family : household") && d.helps[0].message.contains("member family"), "{:?}", d.helps);

    // A household with its members, and a single filer, need none.
    assert_eq!(messages(&book(&[("b.ax", FAMILY)])), Vec::<&str>::new());
    assert_eq!(messages(&book_of("entity me : person\n  filing single\n  checking : deposit\n")), Vec::<&str>::new());
    // A person who is a member of a household files with it, whatever the person's own status says.
    let member = FAMILY.replace("  born 1988-02-10\n", "  born 1988-02-10\n  filing joint\n");
    assert_eq!(messages(&book(&[("b.ax", &member)])), Vec::<&str>::new());
    // A household nobody is a member of has no spouse either, and the warning points at where it is declared.
    let empty = book_of("entity family : household\nentity me : person\n");
    assert_eq!(empty.diagnostics.len(), 1, "{:?}", messages(&empty));
    assert_eq!((empty.diagnostics[0].code, pointed_at(&empty, &empty.diagnostics[0])), (Code::Spouse, "family"));
}

#[test]
fn a_status_that_becomes_joint_on_a_day_is_warned_of_as_well() {
    let book = book_of("entity me : person\n  born 1988-02-10\n  checking : deposit\n2026-12-20 me now filing joint\n");
    assert_eq!(book.diagnostics.len(), 1, "{:?}", messages(&book));
    let d = &book.diagnostics[0];
    assert_eq!((d.code, d.severity), (Code::Spouse, Severity::Warning));
    assert_eq!(pointed_at(&book, d), "2026-12-20 me now filing joint");
}
