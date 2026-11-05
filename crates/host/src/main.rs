use anyhow::{Result, bail};
use axiom::{project, sync};
use axiom_kernel::{
    Day, Diagnostic, Severity, Snapshot,
    forecast::{Spec, forecast},
    query::{Query, Table, View},
};
use clap::{Parser, Subcommand};
use std::{
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
    sync::atomic::AtomicBool,
};
#[derive(Parser)]
#[command(
    version,
    about = "Axiom: exact economic events, promises and consequences"
)]
struct Cli {
    #[arg(short = 'C', long, global = true, default_value = ".")]
    project: PathBuf,
    #[arg(long, global = true)]
    today: Option<Day>,
    #[arg(long, global = true)]
    json: bool,
    /// Whose financial share to report (a household includes its members).
    #[arg(long = "for", global = true)]
    owner: Option<String>,
    /// Recognition of covered amounts in flow and budget reports.
    #[arg(long, global = true, default_value = "accrual", value_parser = ["cash", "accrual", "accrual-rounded"])]
    recognition: String,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Check,
    Balance {
        target: Option<String>,
        #[arg(long)]
        at: Option<Day>,
        #[arg(long)]
        value: bool,
    },
    Register {
        target: Option<String>,
        #[arg(long)]
        from: Option<Day>,
        #[arg(long)]
        until: Option<Day>,
    },
    Flow {
        target: Option<String>,
        #[arg(long)]
        from: Option<Day>,
        #[arg(long)]
        until: Option<Day>,
    },
    Available,
    Lots {
        target: Option<String>,
        #[arg(long)]
        at: Option<Day>,
    },
    Parts {
        target: Option<String>,
    },
    Claims,
    Agenda,
    Contracts,
    Streams,
    Planning,
    Budget {
        window: Option<String>,
    },
    Limits {
        year: Option<i32>,
    },
    Tax {
        year: Option<i32>,
    },
    Gains {
        year: Option<i32>,
    },
    Why {
        target: String,
    },
    Timeline {
        #[arg(long)]
        from: Option<Day>,
        #[arg(long)]
        until: Option<Day>,
        #[arg(long, default_value_t = 1000)]
        pixels: u32,
    },
    Forecast {
        #[arg(long)]
        until: Day,
        #[arg(long, default_value_t = 128)]
        paths: u32,
        #[arg(long, default_value_t = 0)]
        seed: u64,
        #[arg(long)]
        no_infer: bool,
    },
    Fmt {
        #[arg(long)]
        check: bool,
    },
    /// Inspect repository state, or explicitly fetch and fast-forward.
    Sync {
        #[arg(long)]
        apply: bool,
        #[arg(long, requires = "apply")]
        push: bool,
    },
    /// Preview statement additions; --write appends validated source to a file.
    Import {
        input: Option<PathBuf>,
        #[arg(long)]
        format: Option<String>,
        #[arg(long)]
        account: Option<String>,
        #[arg(long, conflicts_with_all = ["format", "account"])]
        source: Option<String>,
        #[arg(long)]
        write: Option<PathBuf>,
    },
    Lsp,
    /// Explicitly read/run named sources; preview all document changes before --apply.
    Source {
        #[arg(required = true)]
        names: Vec<String>,
        #[arg(long)]
        apply: bool,
    },
}
fn main() -> ExitCode {
    match run() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::from(2)
        }
    }
}
fn diagnostic_status<'a>(diagnostics: impl IntoIterator<Item = &'a Diagnostic>) -> ExitCode {
    if diagnostics
        .into_iter()
        .any(|d| d.severity == Severity::Error)
    {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let today = cli.today.unwrap_or_else(|| {
        Day::from_epoch_days(
            (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                / 86400) as i32,
        )
        .unwrap_or(Day::MAX)
    });
    if matches!(cli.command, Command::Lsp) {
        return axiom::lsp::serve(&cli.project, today).map(|()| ExitCode::SUCCESS);
    }
    if let Command::Sync { apply, push } = cli.command {
        let state = if apply {
            sync::synchronize(&cli.project, push)?
        } else {
            sync::status(&cli.project)?
        };
        println!("{}", serde_json::to_string_pretty(&state)?);
        return Ok(ExitCode::SUCCESS);
    }
    let sources = project::load(&cli.project)?;
    if let Command::Fmt { check } = cli.command {
        let mut changed = 0;
        for source in &sources {
            let formatted = source.document().format();
            if formatted != source.text() {
                changed += 1;
                if !check {
                    project::write_checked(
                        &project::source_path(&cli.project, source.path()),
                        source.text(),
                        &formatted,
                    )?;
                }
            }
        }
        if check && changed > 0 {
            bail!("{changed} files need formatting");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let snapshot = Snapshot::new(sources, today);
    if let Command::Source { names, apply } = &cli.command {
        if cli.project.is_file() {
            bail!("source synchronization needs a project folder; use -C <folder>");
        }
        let root = &cli.project;
        let proposal = sync::source_proposals(&snapshot, root, names)?;
        if *apply {
            let mut session = axiom_kernel::Session::from_snapshot(std::sync::Arc::new(snapshot));
            sync::apply_source(root, &mut session, &proposal)?;
        }
        if cli.json {
            println!("{}", serde_json::to_string(&proposal)?);
        } else {
            for change in &proposal.changes {
                print!("{}", axiom_input::document::diff(change));
            }
            eprintln!(
                "{} additions, {} duplicates{}",
                proposal.added,
                proposal.duplicates,
                if *apply { "; applied" } else { "" }
            );
        }
        return Ok(ExitCode::SUCCESS);
    }
    if let Command::Import {
        input,
        format,
        account,
        source,
        write,
    } = cli.command
    {
        let result = if let Some(source) = source {
            sync::import_source(&snapshot, &cli.project, &source, input.as_deref())?
        } else {
            let input = input
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("import needs a file or --source"))?;
            let inferred = match input.extension().and_then(|s| s.to_str()) {
                Some("ofx" | "qfx") => "ofx",
                Some("xml") => "camt053",
                _ => "csv",
            };
            let mut imported = sync::import_statement(
                &snapshot,
                &std::fs::read_to_string(input)?,
                format.as_deref().unwrap_or(inferred),
                account.as_deref(),
            )?;
            for metadata in &mut imported.inputs {
                metadata.path = Some(input.display().to_string());
            }
            imported
        };
        if let Some(path) = write {
            let before = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(error) => return Err(error.into()),
            };
            project::write_checked(
                &path,
                &before,
                &format!(
                    "{before}{}{}",
                    if before.ends_with('\n') || before.is_empty() {
                        ""
                    } else {
                        "\n"
                    },
                    result.text
                ),
            )?;
        }
        if cli.json {
            println!("{}", serde_json::to_string(&result)?);
        } else {
            print!("{}", result.text);
            eprintln!(
                "{} additions, {} duplicates",
                result.added, result.duplicates
            );
        }
        return Ok(ExitCode::SUCCESS);
    }
    if let Command::Forecast {
        until,
        paths,
        seed,
        no_infer,
    } = cli.command
    {
        let result = forecast(
            &snapshot,
            &Spec {
                until,
                paths,
                seed,
                infer: !no_infer,
                scenarios: Vec::new(),
                owner: cli.owner,
            },
            &AtomicBool::new(false),
        );
        println!("{}", serde_json::to_string_pretty(&result)?);
        return Ok(diagnostic_status(result.diagnostics.iter().chain(
            result.goals.diagnostics.iter().map(|goal| &goal.diagnostic),
        )));
    }
    let mut query = Query {
        owner: cli.owner,
        recognition: cli.recognition.parse().map_err(anyhow::Error::msg)?,
        ..Query::default()
    };
    query.view = match cli.command {
        Command::Check => {
            query.owner = None;
            View::Diagnostics
        }
        Command::Balance { target, at, value } => {
            query.target = target;
            query.at = at;
            query.value = value;
            View::Balance
        }
        Command::Register {
            target,
            from,
            until,
        } => {
            query.target = target;
            query.from = from;
            query.until = until;
            View::Register
        }
        Command::Flow {
            target,
            from,
            until,
        } => {
            query.target = target;
            query.from = from;
            query.until = until;
            View::Flow
        }
        Command::Available => View::Available,
        Command::Lots { target, at } => {
            query.target = target;
            query.at = at;
            View::Lots
        }
        Command::Claims => View::Claims,
        Command::Parts { target } => {
            query.target = target;
            View::Parts
        }
        Command::Agenda => View::Agenda,
        Command::Contracts => View::Contracts,
        Command::Streams => View::Streams,
        Command::Planning => View::Planning,
        Command::Budget { window } => {
            if let Some(window) = window {
                if let Ok(year) = window.parse::<i32>() {
                    query.from = Day::ymd(year, 1, 1);
                    query.until = Day::ymd(year, 12, 31);
                } else if let Some((year, month)) = window
                    .split_once('-')
                    .and_then(|(year, month)| Some((year.parse().ok()?, month.parse().ok()?)))
                {
                    query.from = Day::ymd(year, month, 1);
                    query.until = query
                        .from
                        .and_then(|day| day.add_months(1))
                        .and_then(|day| day.add_days(-1));
                }
                if query.from.is_none() {
                    anyhow::bail!("budget window must be YYYY or YYYY-MM");
                }
            }
            View::Budget
        }
        Command::Limits { year } => {
            if let Some(year) = year {
                query.from = Day::ymd(year, 1, 1);
                query.until = Day::ymd(year, 12, 31);
            }
            View::Limits
        }
        Command::Tax { year } => {
            if let Some(year) = year {
                query.from = Day::ymd(year, 1, 1);
                query.until = Day::ymd(year, 12, 31);
            }
            View::Tax
        }
        Command::Gains { year } => {
            if let Some(year) = year {
                query.from = Day::ymd(year, 1, 1);
                query.until = Day::ymd(year, 12, 31);
            }
            View::Gains
        }
        Command::Why { target } => {
            query.target = Some(target);
            View::Why
        }
        Command::Timeline {
            from,
            until,
            pixels,
        } => {
            query.from = from;
            query.until = until;
            query.pixels = Some(pixels);
            View::Timeline
        }
        _ => unreachable!(),
    };
    let table = snapshot.query(&query);
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&table)?);
    } else {
        if query.view != View::Diagnostics {
            print_table(&table);
        }
        project::render_diagnostics(
            &snapshot,
            &snapshot.run().diagnostics,
            io::stderr().is_terminal(),
        );
        project::render_diagnostics(&snapshot, &table.diagnostics, io::stderr().is_terminal());
    }
    Ok(diagnostic_status(
        snapshot.run().diagnostics.iter().chain(&table.diagnostics),
    ))
}
fn print_table(table: &Table<'_>) {
    println!("{}", table.title);
    println!("{}", table.columns.join("\t"));
    for i in 0..table.rows.len() {
        let cells = table.row(i).unwrap();
        for (i, cell) in cells.iter().enumerate() {
            if i > 0 {
                print!("\t");
            }
            print!("{cell}");
        }
        println!();
    }
}
