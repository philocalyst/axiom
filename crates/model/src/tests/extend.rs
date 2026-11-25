//! `extend KIND`: laws added to a kind another system declares. What it holds, and what is said of what it should not.

use axiom_syntax::{Code, Diagnostic, Edit, Help, Severity};

use super::*;
use crate::At;

/// The text with the edit made.
fn made(text: &str, edit: &Edit) -> String {
    format!("{}{}{}", &text[..edit.span.start as usize], edit.text, &text[edit.span.end as usize..])
}

fn help<'d>(d: &'d Diagnostic, title: &str) -> &'d Help {
    d.helps.iter().find(|h| h.message == title).unwrap_or_else(|| panic!("no help `{title}` in {:?}", d.helps))
}

#[test]
fn an_extension_holds_laws_and_a_kind_of_the_book_is_not_changed_by_it() {
    let text = "base USD
use std
kind pet : entity
  has age number
extend pet
  /// A law of the kind, written by whoever extends it.
  law birthday
    each year
    count 1 as birthdays
extend person
  law counted
    each year
    count 1 as people
entity rex : pet
  age 3
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(messages(&book), Vec::<&str>::new());
    assert_eq!(book.kinds.iter().filter(|(_, k)| k.name == "pet").count(), 1, "an extension declares no kind");
}

#[test]
fn an_extension_of_a_kind_nobody_declares_is_said_with_the_nearest_kinds() {
    let book = book(&[("b.ax", "base USD\nuse std\nextend persn\n  law counted\n    each year\n    count 1 as people\n")]);
    assert_eq!(messages(&book), ["no kind is called `persn`"]);
    let d = &book.diagnostics[0];
    assert_eq!((d.code, d.severity), (Code::UnknownName, Severity::Error));
    assert!(d.helps.iter().any(|h| h.message == "did you mean `person`?" && !h.edits.is_empty()), "{:?}", d.helps);
}

#[test]
fn a_line_under_an_extension_that_is_no_law_is_the_kinds_and_can_be_moved_where_the_kind_is_declared() {
    let text = "base USD
use std
kind pet : entity
  has age number
extend pet
  has weight number
  law birthday
    each year
    count 1 as birthdays
entity rex : pet
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(messages(&book), ["`extend pet` holds laws only, and the kind is declared elsewhere"]);
    let d = &book.diagnostics[0];
    assert_eq!((d.code, d.severity), (Code::Extend, Severity::Error));
    assert_eq!(d.labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["not a law", "`pet` is declared in b.ax, line 3"]);
    assert_eq!(book.text(At { file: d.labels[0].file, span: d.labels[0].span }).trim(), "has weight number");
    // The kind is in a file of the book: the line can go under it.
    let moved = help(d, "move the line under `kind pet`");
    assert_eq!(moved.edits.len(), 2);
    assert!(!made(text, &moved.edits[0]).contains("has weight number"), "removed from the extension");
    assert!(made(text, &moved.edits[1]).contains("kind pet : entity\n  has age number\n  has weight number\nextend pet"), "put at the end of the kind's lines");
}

#[test]
fn a_kind_declared_by_a_system_or_built_in_cannot_have_the_line_moved_and_is_told_where_it_is() {
    let book = book(&[("b.ax", "base USD\nuse std\nextend person\n  has weight number\n  law counted\n    each year\n    count 1 as people\n")]);
    assert_eq!(messages(&book), ["`extend person` holds laws only, and the kind is declared elsewhere"]);
    let d = &book.diagnostics[0];
    assert!(d.labels[1].text.starts_with("`person` is declared in <std>, line "), "{}", d.labels[1].text);
    assert!(d.helps.iter().all(|h| h.edits.is_empty()), "the system's file is not the book's to edit");
    assert!(d.helps[0].message.contains("write it under `kind person` where it is declared (<std>"), "{}", d.helps[0].message);
    let built_in = super::book(&[("b.ax", "base USD\nuse std\nextend entity\n  purpose x\n")]);
    assert!(built_in.diagnostics[0].labels[1].text.contains("built into Axiom"), "{:?}", built_in.diagnostics[0].labels);
}
