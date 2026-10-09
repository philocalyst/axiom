//! Addresses: an account written as the entities that fill its slots and then its name, and a reference that is any run
//! of those words that means one account open on the line's day.

use axiom_core::{Day, FileId, Id};
use axiom_model::book::Book;
use axiom_model::{Entity, Holder, Miss, Place, Role, Select, Source, Value, build};
use axiom_syntax::{Folder, parse};

const STD: &str = "\
system std
kind person : entity
kind household : entity
kind org : entity
kind employer : org
kind deposit : asset
kind 401k : asset
  has employer employer optional
kind 529 : asset
  has beneficiary person
kind currency : commodity
commodity USD : currency
  precision 2
";

/// The entities every book below has.
const PEOPLE: &str = "use std\nbase USD\nentity me : person\nentity jordan : person\nentity riley : person\n\
entity family : household\nentity acme : employer\nentity bluefin : employer\nentity fidelity : org\n";

fn source<'s>(id: u16, path: &'s str, text: &'s str, embedded: bool) -> Source<'s> {
    let (file, syntax) = parse(FileId(id), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");
    Source { path, file, embedded }
}

/// What building `PEOPLE` and then `text` makes, and what it says is wrong.
fn built<R>(text: &str, then: impl FnOnce(&Book<'_>, &[axiom_core::Diagnostic]) -> R) -> R {
    let text = merge_people(PEOPLE, text);
    let sources = [source(0, "std.ax", STD, true), source(1, "journal/2026/01.ax", &text, false)];
    let (book, diagnostics) = build(&sources);
    then(&book, &diagnostics)
}

/// Move position blocks from the test's source fragment into the shared
/// declarations, so each entity still has exactly one declaration.
fn merge_people(people: &str, text: &str) -> String {
    let mut people_lines: Vec<String> = people.lines().map(str::to_owned).collect();
    let base_entities: std::collections::HashSet<String> = people_lines
        .iter()
        .filter_map(|line| line.strip_prefix("entity ").map(|tail| tail.split_whitespace().next().unwrap().to_owned()))
        .collect();
    let mut children: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    let text_lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut kept = Vec::new();
    let mut at = 0;
    while at < text_lines.len() {
        let name = text_lines[at]
            .strip_prefix("entity ")
            .and_then(|tail| tail.split_whitespace().next())
            .filter(|name| base_entities.contains(*name))
            .map(str::to_owned);
        if let Some(name) = name {
            at += 1;
            while at < text_lines.len() && (text_lines[at].is_empty() || text_lines[at].starts_with(' ')) {
                if !text_lines[at].is_empty() {
                    children.entry(name.clone()).or_default().push(text_lines[at].clone());
                }
                at += 1;
            }
        } else {
            kept.push(text_lines[at].clone());
            at += 1;
        }
    }
    for (name, lines) in children {
        let start = people_lines.iter().position(|line| {
            line.strip_prefix("entity ").and_then(|tail| tail.split_whitespace().next()) == Some(name.as_str())
        });
        let Some(start) = start else { continue };
        let mut end = start + 1;
        while end < people_lines.len() && (people_lines[end].is_empty() || people_lines[end].starts_with(' ')) {
            end += 1;
        }
        people_lines.splice(end..end, lines);
    }
    kept.insert(0, String::new());
    format!("{}\n{}\n", people_lines.join("\n"), kept.join("\n"))
}

fn clean<R>(text: &str, then: impl FnOnce(&Book<'_>) -> R) -> R {
    built(text, |book, diagnostics| {
        assert!(diagnostics.is_empty(), "{diagnostics:#?}");
        then(book)
    })
}

#[test]
fn repeated_nested_positions_resolve_their_own_properties_laws_and_lot_sources() {
    let text = r#"kind branch-deposit : deposit
  has branch-id text
entity bank-a : org
  checking : branch-deposit
    owner jordan
    branch-id "A"
    law bank-a-checking
      on in
      warn self.balance >= empty "overdrawn"
entity bank-b : org
  checking : branch-deposit
    owner riley
    branch-id "B"
    law bank-b-checking
      on in
      warn self.balance >= empty "overdrawn"
2026-01-01 jordan -> bank-a/checking 10 USD ^a
2026-01-01 riley -> bank-b/checking 20 USD ^b
2026-01-02 bank-a/checking[^a] all -> jordan
2026-01-02 bank-b/checking[^b] all -> riley
"#;
    clean(text, |book| {
        let first = book.place("jordan/checking").unwrap();
        let second = book.place("riley/checking").unwrap();
        let bank_a = book.entity("bank-a").unwrap();
        let bank_b = book.entity("bank-b").unwrap();
        let jordan = book.entity("jordan").unwrap();
        let riley = book.entity("riley").unwrap();
        assert_eq!(book.places[first].owner, jordan);
        assert_eq!(book.places[second].owner, riley);
        assert_eq!(book.places[first].role, Role::Account { institution: Some(bank_a) });
        assert_eq!(book.places[second].role, Role::Account { institution: Some(bank_b) });
        assert!(matches!(book.place("checking"), Err(Miss::Ambiguous(_))), "unqualified names stay ambiguous");

        let spends: Vec<_> = book.flows.iter().filter(|(_, flow)| flow.mode == axiom_model::Mode::Actual).collect();
        assert_eq!(spends.len(), 4);
        for (source, code, target) in [(first, "a", jordan), (second, "b", riley)] {
            let picked = spends
                .iter()
                .find(|(_, flow)| flow.from == source && flow.to == book.entities[target].place.unwrap())
                .expect("qualified lot source is lowered to its own position");
            let selectors = &book.selectors[picked.1.select];
            assert!(matches!(selectors, [Select::Code(found)] if book.name(*found) == code));
        }
    });
}

fn codes(diagnostics: &[axiom_core::Diagnostic]) -> Vec<&str> {
    diagnostics.iter().map(|diagnostic| &*diagnostic.code).collect()
}

fn entity(book: &Book<'_>, name: &str) -> Id<Entity> {
    book.entity(name).unwrap()
}

/// What an account says of one of its slots.
fn said(book: &Book<'_>, place: Id<Place>, slot: &str) -> Option<Value> {
    book.said(Holder::Place(place), book.names.get(slot)?, Day::MIN)
}

#[test]
fn the_words_before_the_name_fill_the_slots_they_fit() {
    clean("entity me\n  jordan/bluefin/401k : 401k\n", |book| {
        let place = book.place("jordan/bluefin/401k").unwrap();
        let account = &book.places[place];
        assert_eq!(account.owner, entity(book, "jordan"), "a person fits no slot but the owner");
        assert_eq!(said(book, place, "employer"), Some(Value::Entity(entity(book, "bluefin"))));
        assert_eq!(book.name(book.kinds[account.kind].name), "401k", "the name is a kind, so the account is of it");
        assert!(book.is_spelled(place));
    });
}

#[test]
fn a_spelled_account_is_a_root_with_no_place_for_the_words_before_its_name() {
    clean("entity me\n  family/checking : deposit\n  family/savings : deposit\n", |book| {
        let checking = book.place("family/checking").unwrap();
        assert_eq!(book.places.parent(checking), None);
        assert_eq!(book.places.depth(checking), 0);
        let family = entity(book, "family");
        assert_eq!(book.places[checking].owner, family);
        // `family` is the party that owns it, and holds what it owns: its own place is a holding, not a group of accounts.
        assert_eq!(book.places[book.entities[family].place.unwrap()].role, Role::Holding(family));
        assert_eq!(book.place("family").unwrap(), book.entities[family].place.unwrap());
    });
}

#[test]
fn a_path_whose_words_are_not_entities_is_a_tree_as_it_was() {
    clean("entity me\n  assets/bank/checking : deposit\n", |book| {
        let place = book.place("assets/bank/checking").unwrap();
        assert!(!book.is_spelled(place));
        assert_eq!(book.places.depth(place), 2);
        assert_eq!(book.places[place].owner, entity(book, "me"));
    });
}

#[test]
fn a_word_that_fits_two_slots_is_placed_where_the_other_words_leave_it() {
    // `bluefin` fits the owner and the employer, `jordan` only the owner: jordan takes it, bluefin is the employer.
    clean("entity me\n  bluefin/jordan/401k : 401k\n", |book| {
        let place = book.place("bluefin/jordan/401k").unwrap();
        assert_eq!(book.places[place].owner, entity(book, "jordan"));
        assert_eq!(said(book, place, "employer"), Some(Value::Entity(entity(book, "bluefin"))));
    });
    // `family` is no person, so it is the owner and `riley` the beneficiary of the 529.
    clean("entity me\n  family/riley/529 : 529\n", |book| {
        let place = book.place("family/riley/529").unwrap();
        assert_eq!(book.places[place].owner, entity(book, "family"));
        assert_eq!(said(book, place, "beneficiary"), Some(Value::Entity(entity(book, "riley"))));
    });
}

#[test]
fn a_role_line_settles_what_a_word_could_fill_two_ways() {
    // Rung 3 of the ladder: `employer bluefin` says what the path would have left open.
    clean("entity me\n  jordan/401k : 401k\n    employer bluefin\n", |book| {
        let place = book.place("jordan/401k").unwrap();
        assert_eq!(book.places[place].owner, entity(book, "jordan"));
        assert_eq!(said(book, place, "employer"), Some(Value::Entity(entity(book, "bluefin"))));
    });
}

#[test]
fn two_words_that_could_each_fill_two_slots_are_ambiguous_with_the_role_that_settles_it() {
    built("entity me\n  bluefin/acme/401k : 401k\n", |_, diagnostics| {
        assert_eq!(codes(diagnostics), ["ambiguous-placement", "ambiguous-placement"], "{diagnostics:#?}");
        let first = &diagnostics[0];
        assert_eq!(first.message, "`bluefin` could fill `owner` or `employer` of `bluefin/acme/401k`");
        let edits: Vec<&str> = first.help.iter().map(|help| help.edit.as_ref().unwrap().1.as_str()).collect();
        assert_eq!(edits, ["acme/401k : 401k\n  owner bluefin", "acme/401k : 401k\n  employer bluefin"]);
    });
}

#[test]
fn a_word_that_fits_no_free_slot_and_words_that_cannot_all_be_placed_are_said() {
    // The owner is given by a line, and riley is no employer: nothing is left for the word.
    built("entity jordan\n  riley/401k : 401k\n    owner jordan\n", |_, diagnostics| {
        assert_eq!(codes(diagnostics), ["wrong-kind"], "{diagnostics:#?}");
        assert_eq!(diagnostics[0].message, "`riley` fits no slot of `riley/401k` that is still free");
    });
    // Two people, and a 401(k) takes one of them: both can only be the owner.
    built("entity me\n  jordan/riley/401k : 401k\n", |_, diagnostics| {
        assert_eq!(codes(diagnostics), ["too-many"], "{diagnostics:#?}");
        assert_eq!(diagnostics[0].notes[0], "`jordan` fits `owner`; `riley` fits `owner`");
    });
}

#[test]
fn a_slot_a_word_fills_is_not_called_missing_and_one_nothing_fills_still_is() {
    clean("entity me\n  family/riley/529 : 529\n", |_| ());
    built("entity me\n  family/529 : 529\n", |_, diagnostics| {
        assert_eq!(codes(diagnostics), ["missing-role"], "family is the owner, and nobody is the beneficiary");
    });
    built("entity me\n  riley/529 : 529\n", |_, diagnostics| {
        assert_eq!(
            codes(diagnostics),
            ["ambiguous-placement"],
            "a person is the owner or the beneficiary: no other word says which"
        );
    });
}

#[test]
fn a_position_without_address_fillers_reads_every_reference_by_its_name() {
    let text = "opening 2026-01-01\n  me-checking 10 USD\n2026-01-02 me-checking -> jordan-401k 5 USD\nentity fidelity\n  jordan-401k : 401k\n    owner jordan\n    employer bluefin\nentity me\n  me-checking : deposit\n";
    clean(text, |book| {
        let place = book.place("jordan-401k").unwrap();
        assert!(!book.is_spelled(place));
        assert_eq!(book.place("jordan/jordan-401k").unwrap(), place);
    });
    // A declared entity path remains a party even when its words overlap an account filler.
    let party = "opening 2026-01-01\n  bank/rent 10 USD\n2026-01-02 bank/rent -> clients/receivable 5 USD\n2026-01-03 bank/rent -> jordan/landlord 5 USD\nentity clients/receivable\nentity jordan/landlord\nentity jordan\n  jordan-401k : 401k\n    owner jordan\nentity me\n  bank/rent : deposit\n";
    clean(party, |book| {
        assert!(book.entity("clients/receivable").is_ok() && book.entity("jordan/landlord").is_ok());
    });
}

#[test]
fn a_nested_position_has_an_address_from_its_owner_and_role_fillers() {
    let text = "opening 2026-01-01\n  me-checking 10 USD\n2026-01-02 me-checking -> jordan-401k 5 USD\nentity fidelity\n  jordan-401k : 401k\n    owner jordan\n    employer bluefin\n  me/acme/401k : 401k\nentity me\n  me-checking : deposit\n";
    clean(text, |book| {
        let place = book.place("jordan-401k").unwrap();
        assert!(!book.is_spelled(place));
        // Its fillers are in its address, so it is reached by them, and by the name alone as ever.
        assert_eq!(book.place("bluefin/jordan-401k").unwrap(), place);
        assert_eq!(book.place("jordan/fidelity/jordan-401k").unwrap(), place);
        assert_eq!(book.place("fidelity/jordan-401k").unwrap(), place);
        assert!(matches!(book.place("fidelity/bluefin/jordan-401k"), Err(Miss::Unknown { .. })), "out of order");
    });
}

#[test]
fn a_reference_that_is_a_run_of_the_address_means_the_account() {
    let text = "opening 2026-01-01\n  jordan/bluefin/401k 10 USD\n  me/acme/401k 10 USD\n2026-01-02 jordan/bluefin/401k -> me/401k 1 USD\n2026-01-03 jordan/401k -> acme/401k 1 USD\n2026-01-04 bluefin/401k -> me/acme/fidelity/401k 1 USD\nentity fidelity\n  jordan/bluefin/401k : 401k\n  me/acme/401k : 401k\n";
    clean(text, |book| {
        let (jordan, me) = (book.place("jordan/bluefin/401k").unwrap(), book.place("me/acme/401k").unwrap());
        let ends: Vec<_> = book.flows.values().map(|flow| (flow.from, flow.to)).collect();
        assert!(
            ends.contains(&(jordan, me)) && ends.iter().filter(|&&end| end == (jordan, me)).count() == 3,
            "{ends:?}"
        );
    });
}

#[test]
fn a_name_two_accounts_share_means_the_one_that_is_ever_open_where_no_line_gives_a_day() {
    let text = "entity fidelity\n  jordan/bluefin/401k : 401k\n  me/acme/401k : 401k\n    opened 2026-08-02\n    closed 2026-07-05\n";
    clean(text, |book| {
        let (open, never) = (book.place("jordan/bluefin/401k").unwrap(), book.place("me/acme/401k").unwrap());
        assert_eq!(book.place("401k").unwrap(), open, "the other closes before it opens");
        assert_ne!(open, never);
    });
}

#[test]
fn a_reference_that_means_several_accounts_says_each_with_the_shortest_address_that_means_only_it() {
    let text = "2026-01-02 me/acme/401k -> fidelity/401k 1 USD\nentity fidelity\n  jordan/bluefin/401k : 401k\n  me/acme/401k : 401k\n";
    built(text, |_, diagnostics| {
        let error = diagnostics.iter().find(|diagnostic| diagnostic.code == "ambiguous-address").expect("said");
        assert_eq!(error.message, "`fidelity/401k` could be either of these addresses");
        let writes: Vec<&str> = error.help.iter().map(|help| help.edit.as_ref().unwrap().1.as_str()).collect();
        assert_eq!(writes, ["jordan/401k", "me/401k"]);
        assert!(error.help[0].text.contains("jordan/bluefin/fidelity/401k"), "{:?}", error.help[0]);
    });
}

#[test]
fn nothing_with_the_address_is_unknown_with_the_closest_name_and_never_a_party() {
    let text = "2026-01-02 jordan/bluefin/401k -> jordan/40lk 1 USD\nentity fidelity\n  jordan/bluefin/401k : 401k\n";
    built(text, |book, diagnostics| {
        assert_eq!(codes(diagnostics).iter().filter(|&&code| code == "unknown-address").count(), 1, "{diagnostics:#?}");
        let error = diagnostics.iter().find(|diagnostic| diagnostic.code == "unknown-address").unwrap();
        assert_eq!(error.message, "there is no address `jordan/40lk`");
        assert_eq!(error.help[0].edit.as_ref().unwrap().1, "jordan/401k");
        assert!(book.entity("jordan/40lk").is_err(), "a mistyped address is no party");
    });
}

#[test]
fn what_is_suggested_for_an_unknown_address_is_an_address_that_means_the_account() {
    // `bluefin` fills the 401(k) and not the IRA, so `jordan/bluefin/ira` is no address either: the closest name is the IRA's,
    // and what can be written in place of the typo is the IRA's own address.
    let accounts = "entity fidelity\n  jordan/bluefin/401k : 401k\n  jordan/ira : asset\n";
    let line = |to: &str| format!("{accounts}2026-01-02 jordan/bluefin/401k -> {to} 1 USD\n");
    built(&line("jordan/bluefin/irq"), |_, diagnostics| {
        let error = diagnostics.iter().find(|diagnostic| diagnostic.code == "unknown-address").expect("said");
        let write = &error.help[0].edit.as_ref().expect("an edit").1;
        assert_eq!(write, "jordan/fidelity/ira");
        let fixed = line(write);
        built(&fixed, |_, diagnostics| {
            assert!(codes(diagnostics).iter().all(|&code| code != "unknown-address"), "{diagnostics:#?}");
        });
    });
}

/// A kind of account that says who may own it, and a beneficiary, as a 529 plan does.
const PLAN: &str = "kind plan : asset\n  owner person, household\n  has beneficiary person\nentity me\n";

#[test]
fn a_word_before_the_name_is_no_owner_when_the_kind_says_it_may_not_own() {
    built(&format!("{PLAN}  acme/plan : plan\n    beneficiary riley\n"), |_, diagnostics| {
        let [error] = diagnostics else { panic!("{diagnostics:#?}") };
        assert_eq!(
            (&*error.code, error.message.as_str()),
            ("wrong-kind", "`acme` fits no slot of `acme/plan` that is still free")
        );
        assert_eq!(error.notes, ["a plan still has: `owner` takes a person or a household"]);
    });
    clean(&format!("{PLAN}  acme/deposit-box : deposit\n  family/plan : plan\n    beneficiary riley\n"), |book| {
        let owner = |name: &str| book.places[book.place(name).unwrap()].owner;
        assert_eq!(owner("family/plan"), entity(book, "family"));
        assert_eq!(owner("acme/deposit-box"), entity(book, "acme"), "a kind that says nothing takes any entity");
    });
}

#[test]
fn an_owner_line_is_held_to_the_same_range() {
    let lines = format!("{PLAN}  college : plan\n    owner jordan 50%, acme 50%\n    beneficiary riley\n");
    built(&lines, |_, diagnostics| {
        let [error] = diagnostics else { panic!("{diagnostics:#?}") };
        assert_eq!(error.code, "wrong-kind");
        assert_eq!(error.message, "`acme` is an employer, and `owner` takes a person or a household");
        assert!(error.notes[0].contains("`family`") && !error.notes[0].contains("`acme`"), "{:?}", error.notes);
    });
    let fine = format!(
        "{PLAN}  till : deposit\n    owner acme\n  college : plan\n    owner jordan 50%, family 50%\n    beneficiary riley\n"
    );
    clean(&fine, |_| ());
}

#[test]
fn a_path_that_ends_in_an_accounts_name_is_an_address_attempt_and_makes_no_party_whatever_its_first_word() {
    // `jordanq` is no entity, but `401k` is an account's name: the path was meant as an address, and a party named
    // `jordanq/401k` would also be known as `401k`, and make the name ambiguous for every line that uses it.
    let text = "2026-01-02 family/checking -> jordanq/401k 1 USD\n2026-01-03 family/checking -> 401k 1 USD\nentity fidelity\n  jordan/bluefin/401k : 401k\nentity me\n  family/checking : deposit\n";
    built(text, |book, diagnostics| {
        let said: Vec<&str> = codes(diagnostics).into_iter().filter(|&code| code != "flow-shape").collect();
        assert_eq!(said, ["unknown-address"], "{diagnostics:#?}");
        assert!(book.entity("jordanq/401k").is_err());
    });
}

#[test]
fn a_declared_party_that_cannot_be_an_address_is_used_as_a_party() {
    // `fidelity` fills no slot and `hq` is no position's name, so this declared path is an ordinary party.
    let text =
        "entity fidelity/hq\n2026-01-02 family/checking -> fidelity/hq 1 USD\nentity me\n  family/checking : deposit\n";
    clean(text, |book| assert!(book.entity("fidelity/hq").is_ok()));
}

#[test]
fn a_sibling_that_opens_later_does_not_make_the_earlier_lines_ambiguous() {
    let accounts = "opening 2026-01-01\n  family/checking 100 USD\nentity me\n  family/checking : deposit\n  jordan/401k : 401k\n    employer bluefin\n  401k : 401k\n    opened 2026-06-01\n";
    // On 01-02 only jordan's 401(k) is open, so the bare name means it: nothing is said.
    built(&format!("{accounts}2026-01-02 family/checking -> 401k 1 USD\n"), |_, diagnostics| {
        assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    });
    // The shortest unique address keeps the root `401k` distinct from `jordan/401k`, even when both are open.
    let later =
        format!("{accounts}2026-01-02 family/checking -> 401k 1 USD\n2026-07-01 family/checking -> 401k 1 USD\n");
    built(&later, |_, diagnostics| {
        let ambiguous: Vec<_> =
            diagnostics.iter().filter(|diagnostic| diagnostic.code == "ambiguous-address").collect();
        assert!(ambiguous.is_empty(), "{diagnostics:#?}");
    });
}

#[test]
fn an_account_is_not_found_before_it_opens_or_after_it_closes_and_the_diagnostic_says_so() {
    let accounts = "entity me\n  family/checking : deposit\n  jordan/401k : 401k\n    employer bluefin\n    opened 2026-06-01\n    closed 2026-08-31\n";
    for (day, found) in [("2026-05-31", false), ("2026-06-01", true), ("2026-08-31", true), ("2026-09-01", false)] {
        built(&format!("{accounts}{day} family/checking -> bluefin/401k 1 USD\n"), |_, diagnostics| {
            let said: Vec<&str> = codes(diagnostics).into_iter().filter(|&code| code != "flow-shape").collect();
            assert_eq!(said.is_empty(), found, "{day}: {diagnostics:#?}");
            if !found {
                assert_eq!(said, ["unknown-address"]);
                let note = diagnostics.iter().find(|d| d.code == "unknown-address").unwrap().notes[0].clone();
                assert_eq!(note, format!("`jordan/bluefin/me/401k` is not open on {day}"));
            }
        });
    }
}

#[test]
fn a_name_that_resolved_before_means_the_same_account() {
    // `checking` is the one account of that name by suffix; the index is not asked, and nothing declared later changes it.
    let text = "opening 2026-01-01\n  checking 5 USD\nentity me\n  family/checking : deposit\n";
    clean(text, |book| {
        assert_eq!(book.place("checking").unwrap(), book.place("family/checking").unwrap());
    });
}
