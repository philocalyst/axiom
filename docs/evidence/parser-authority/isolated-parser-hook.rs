#[cfg(test)]
mod authority_differential {
    use super::*;
    use std::{io::Write, sync::atomic::{AtomicUsize, Ordering}};
    struct Budget { stop: usize, calls: AtomicUsize }
    impl Control for Budget {
        fn cancelled(&self) -> bool { self.calls.fetch_add(1, Ordering::Relaxed) >= self.stop }
    }
    #[test]
    #[ignore]
    fn emit_actual_source_transcript() {
        let mut corpus = Vec::new();
        let ops = ["or", "and", "==", "!=", "<", "<=", ">", ">=", "is", "up to", "+", "-", "*", "of", "/"];
        for a in ops { for b in ops { for prefix in ["", "not ", "-", "!"] {
            corpus.push(format!("{prefix}A {a} B {b} C"));
        } } }
        corpus.extend(["", "1", "α", "2 + 3 * 4", "A.lives is 1 up X", "A.lives is 1 up", "A.lives is B | C", "A.lives is B | 1", "A is B | C + 1", "A is", "A is B |", "A up", "A up X", "A up to", "A + B up X", "A / B up to C", "A is B up X", "A *", "(A", "A)", "f(A, B + 1)", "f(", "f(A,)", "not A is B", "! A and B", "--1", "A-name + -2", "if A then B else C", "if A then B", "if A then B else", "10 of cash up to 20", "(10 + 2) of cash", "2025-12-31", "\"é\"", "\"bad", "A + @", "A up to B message later", "1 EUR to cash", "count[year]", "1e100000", "1 / 0", "A + (B * C)", "of", "then", "A is B | C up X"].into_iter().map(str::to_owned));
        for depth in [1, 2, 64, 126, 127, 128, 129, 130] {
            corpus.push(format!("{}A{}", "(".repeat(depth), ")".repeat(depth)));
            corpus.push(format!("{}1", "-".repeat(depth)));
            corpus.push(format!("{}A", "not ".repeat(depth)));
            corpus.push(format!("{}1{}", "f(".repeat(depth), ")".repeat(depth)));
        }
        // Deterministic malformed token sequences exercise mixed lexical/grammar failures.
        let atoms = ["A", "1", "up", "to", "is", "|", "(", ")", "and", "+", "not", ",", "if", "then", "else", "A.lives"];
        let mut seed = 0x12345678u64;
        for _ in 0..1000 { let mut text = String::new(); for _ in 0..8 { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1); text.push_str(atoms[(seed >> 32) as usize % atoms.len()]); text.push(' '); } corpus.push(text); }
        let mut output = std::io::BufWriter::new(std::fs::File::create(std::env::var("AXIOM_DIFFERENTIAL_OUTPUT").unwrap()).unwrap());
        let mut count = 0usize;
        for (case, text) in corpus.iter().enumerate() {
            let wrapped = format!("skip {text} finish");
            let doc = Document::parse(&wrapped);
            let tokens = doc.tokens();
            let window = tokens.slice(1..tokens.len().saturating_sub(1).max(1));
            for (mode_id, mode) in [ParseMode::Expression, ParseMode::Prefix, ParseMode::JournalAmount].into_iter().enumerate() {
                for source_window in [false, true] {
                    let limits: Vec<usize> = if case < 1100 { (0..48).chain(std::iter::once(usize::MAX)).collect() } else { vec![usize::MAX] };
                    for stop in limits {
                        let control = Budget { stop, calls: AtomicUsize::new(0) };
                        let mut arena = Arena::default();
                        let result = if source_window { arena.parse_source(&doc, window, mode, &control) } else { arena.parse(text, mode, &control) };
                        writeln!(output, "{case}/{mode_id}/{source_window}/{stop}: {result:?} {:?} polls={}", arena.nodes, control.calls.load(Ordering::Relaxed)).unwrap();
                        count += 1;
                    }
                }
            }
        }
        output.flush().unwrap();
        println!("{count} records from {} authored inputs", corpus.len());
    }
}
