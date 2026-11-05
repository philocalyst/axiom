//! Explicit native command execution. Compilation and editor analysis never call this.
use anyhow::{Context, Result, bail, ensure};
use axiom_kernel::{Action, Snapshot, Sort};
use std::{
    fs::File,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub(super) fn run(
    snapshot: &Snapshot,
    name: &str,
    command: &str,
    root: &Path,
    timeout: Duration,
) -> Result<String> {
    let book = snapshot.book();
    let first = book
        .events()
        .iter()
        .filter(|e| {
            matches!(
                e.action,
                Action::Opening
                    | Action::Transfer
                    | Action::Compound(_)
                    | Action::Exchange
                    | Action::Acquire
                    | Action::Settle
                    | Action::Returned
            )
        })
        .map(|e| e.day)
        .min()
        .unwrap_or(snapshot.at());
    let account = book.names().get(name).filter(|n| {
        book.definitions()
            .get(n)
            .is_some_and(|d| d.sort == Sort::Account)
    });
    let since = account
        .and_then(|account| {
            snapshot
                .run()
                .motions(book)
                .filter(|m| {
                    m.posting.from == axiom_kernel::ledger::Place::Account(account)
                        || m.posting.to == axiom_kernel::ledger::Place::Account(account)
                })
                .map(|m| m.posting.day)
                .max()
        })
        .and_then(|day| day.add_days(1))
        .unwrap_or(first);
    let units = snapshot
        .run()
        .positions
        .iter()
        .filter(|p| !p.balance.is_zero())
        .map(|p| book.text(p.key.unit))
        .collect::<std::collections::BTreeSet<_>>();
    let args = shlex::split(command).context("source command has unclosed quotes")?;
    let mut expanded = Vec::new();
    for arg in args {
        if arg == "{units}" {
            expanded.extend(units.iter().map(|s| s.to_string()));
        } else {
            expanded.push(
                arg.replace("{since}", &since.to_string())
                    .replace("{today}", &snapshot.at().to_string())
                    .replace("{year}", &snapshot.at().year().to_string())
                    .replace(
                        "{units}",
                        &units.iter().copied().collect::<Vec<_>>().join(" "),
                    ),
            );
        }
    }
    let (program, args) = expanded.split_first().context("source command is empty")?;
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    let mut child = Command::new(program)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .spawn()
        .context("start source command")?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            bail!("source command exceeded {} seconds", timeout.as_secs());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    if !status.success() {
        bail!(
            "source command failed ({status}): {}",
            read(&mut stderr)?.trim()
        );
    }
    read(&mut stdout)
}

fn read(file: &mut File) -> Result<String> {
    use std::io::{Seek, SeekFrom};
    const LIMIT: u64 = 64 * 1024 * 1024;
    ensure!(
        file.metadata()?.len() <= LIMIT,
        "source command output exceeds 64 MiB"
    );
    file.seek(SeekFrom::Start(0))?;
    let mut text = String::new();
    file.read_to_string(&mut text)
        .context("source command output must be UTF-8")?;
    Ok(text)
}
