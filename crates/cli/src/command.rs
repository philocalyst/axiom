//! The commands and flags of `axiom`, each read once from the words typed, and the help that lists them.

use axiom_syntax::{Offered, Vocabulary, vocabulary};

vocabulary! {
    /// What `axiom` is asked to do: the first word that is no flag and no folder. Each is listed in `axiom help` with
    /// what it takes and what it does.
    pub enum Command {
        Check = "check" => "what is wrong, and the fix for each, as a diff (the default)",
        Fix = "fix" => "write the fixes check shows: the sure ones, or those\nof the codes named (`axiom fix owed`)",
        Fmt = "fmt" => "write every journal as an aligned table",
        Import = "import" => "a bank's CSV or OFX export, read by a `format` the\nbook declares, as the lines the book does not hold",
        Sync = "sync" => "every `sync` source the book declares, or those\nnamed: its export files read, each row held already\nor proposed as a line, and the memos no party is\nnamed in; a source that runs a command is run only\nwith --run",
        Export = "export" => "the book as another program's file: what happened,\nas balanced postings, the rest kept as notes",
        Balance = "balance" => "what every place holds, what is owed, and your things:\nwhat you are worth",
        Register = "register" => "a place's flows with its running balance",
        Lots = "lots" => "a place's open lots: units, day bought, basis,\nand the gain not yet realized",
        Flow = "flow" => "income and spending by purpose",
        Gains = "gains" => "what sales realized, lot by lot, short and long term",
        Contracts = "contracts" => "every contract: kept, owed, and next due",
        Claims = "claims" => "what is owed between you and each party",
        Tax = "tax" => "the year's tallies and, once its return has closed\n(--on 2027-04-16), what is owed or refunded",
        Limits = "limits" => "every limit a law reads: counted, allowed, room",
        Budget = "budget" => "every budget against what it has taken",
        Available = "available" => "what can actually be spent, and what is held back",
        Forecast = "forecast" => "money in hand month by month on 64 possible futures\n(a year past the books by default), what is safe to\nspend, and the chance of going below zero",
        Why = "why" => "everything the books know of a place, purpose,\ntally, contract, commodity or ^code, and the line each\nthing is written on; for a tally, every count",
        Agenda = "agenda" => "what falls due in a window (30 days from --on or\nthe books' end), overdue first",
        Parts = "parts" => "an asset's purchase and improvements: basis, what\nthe laws took of each, and the sale",
        Lsp = "lsp" => "the language server, for an editor (stdin and stdout)",
        Help = "help" => "this list",
    }
}

impl Command {
    /// What follows it on the command line, as the help shows it.
    pub const fn usage(self) -> &'static str {
        match self {
            Command::Check => "",
            Command::Fix => "[CODE…] [--dry-run]",
            Command::Fmt => "[--check]",
            Command::Import => "FILE --into PLACE [--format NAME] [--write]",
            Command::Sync => "[NAME…] [--run] [--write]",
            Command::Export => "beancount|ledger|hledger [--out FILE]",
            Command::Balance => "[--on DAY]",
            Command::Register => "PLACE [--from DAY] [--on DAY]",
            Command::Lots => "PLACE [--on DAY]",
            Command::Flow => "[--month M | --year Y] [--by month]",
            Command::Gains => "[--year Y]",
            Command::Contracts => "[--on DAY]",
            Command::Claims => "[--on DAY]",
            Command::Tax => "[YEAR] [--on DAY]",
            Command::Limits => "[YEAR]",
            Command::Budget => "[--month M]",
            Command::Available => "[--on DAY]",
            Command::Forecast => "[--until DAY]",
            Command::Why => "NAME [--year Y] [--on DAY]",
            Command::Agenda => "[--from DAY] [--until DAY]",
            Command::Parts => "ASSET",
            Command::Lsp => "",
            Command::Help => "",
        }
    }
}

vocabulary! {
    /// The flags: a word that begins with a dash.
    pub enum Flag {
        On = "--on",
        From = "--from",
        Until = "--until",
        Month = "--month",
        Year = "--year",
        By = "--by",
        DryRun = "--dry-run",
        Write = "--write",
        Run = "--run",
        Into = "--into",
        Format = "--format",
        Check = "--check",
        ShortHelp = "-h",
        Help = "--help",
    }
}

vocabulary! {
    /// What `--by` groups by.
    pub enum Grouping {
        Month = "month",
    }
}

const PREAMBLE: &str = "axiom: books in plain text, checked against what they say of themselves

usage: axiom [DIR] COMMAND [OPTIONS]

commands:
";

const POSTAMBLE: &str = "
A day is never read from the clock. Views stand on the last day the books say
anything about, unless --on says otherwise.

exit status: 0 when the books read cleanly, 1 when they have errors, 2 when the
command could not run.
";

/// How many columns the usage of a command may take beside its name before what it does goes on a line of its own.
const USAGE_WIDTH: usize = 16;
/// Where what a command does begins, on the lines after the first.
const DETAIL_COLUMN: usize = 28;

/// What `axiom help` says: the commands with what they take and do, then how days and exit statuses work.
pub fn help() -> String {
    let mut out = String::from(PREAMBLE);
    for command in Command::ALL.iter().filter(|command| **command != Command::Help) {
        let mut detail = command.detail().lines();
        let usage = command.usage();
        if usage.chars().count() < USAGE_WIDTH {
            out.push_str(&format!("  {:<9} {usage:<USAGE_WIDTH$}{}\n", command.word(), detail.next().unwrap_or("")));
        } else {
            out.push_str(&format!("  {:<9} {usage}\n", command.word()));
        }
        for line in detail {
            out.push_str(&format!("{:DETAIL_COLUMN$}{line}\n", ""));
        }
    }
    out.push_str(POSTAMBLE);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_help_lists_every_command_with_what_it_does() {
        let help = help();
        for command in Command::ALL.iter().filter(|command| **command != Command::Help) {
            assert!(help.contains(&format!("  {:<9} ", command.word())), "{}", command.word());
            assert!(help.contains(command.detail().lines().next().unwrap_or("")), "{}", command.word());
        }
    }

    #[test]
    fn a_command_is_read_by_its_word() {
        assert_eq!(Command::of("forecast"), Some(Command::Forecast));
        assert_eq!(Command::of("forcast"), None);
        assert_eq!(Command::nearest("forcast"), [Command::Forecast]);
    }
}
