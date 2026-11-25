//! Paths under the project folder, for a `sync` source to read: `imports/chase-*.csv`.
//!
//! A path is segments separated by `/`, and a segment may hold `*` (any run of characters) and `?` (any one
//! character), neither of which crosses a `/`. A glob names files; this crate does not look at the disk, so
//! [`Glob::expand`] is given the way to list a folder.

/// A path that stays under the project folder: relative, with no `..` and no empty part.
pub fn relative(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("is empty".into());
    }
    if path.contains('"') {
        return Err("has a quote that is never closed".into());
    }
    if path.starts_with('/') || path.contains('\\') {
        return Err("is not relative to the project folder; write it from there, like `imports/chase.csv`".into());
    }
    match path.split('/').find(|part| part.is_empty() || *part == "..") {
        Some("..") => Err("leaves the project folder with `..`".into()),
        Some(_) => Err("has an empty part between two `/`".into()),
        None => Ok(()),
    }
}

/// `read "imports/chase-*.csv"`: the files it names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Glob {
    text: String,
}

impl Glob {
    /// The glob written in `text`; the error says what is wrong with it, ready to follow `` `text` ``.
    pub fn parse(text: &str) -> Result<Glob, String> {
        relative(text)?;
        Ok(Glob { text: text.to_owned() })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Every path the glob names, in name order: each segment is matched against the names `entries` lists in the
    /// folder so far (`""` is the project folder, then `imports`, then `imports/2026`, as folders are written).
    pub fn expand(&self, entries: &mut dyn FnMut(&str) -> Vec<String>) -> Vec<String> {
        let mut paths = vec![String::new()];
        for segment in self.text.split('/') {
            let pattern: Vec<char> = segment.chars().collect();
            paths = paths
                .iter()
                .flat_map(|folder| {
                    let mut names = entries(folder);
                    names.sort();
                    names.into_iter().filter(|name| wild(&pattern, &name.chars().collect::<Vec<_>>())).map(|name| join(folder, &name)).collect::<Vec<_>>()
                })
                .collect();
        }
        paths
    }
}

fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() { name.to_owned() } else { format!("{folder}/{name}") }
}

/// Whether `name` fits `pattern`, where `*` stands for any run of characters and `?` for any one.
fn wild(pattern: &[char], name: &[char]) -> bool {
    let (mut p, mut n) = (0, 0);
    // The last `*` seen, and how much of the name it has taken so far.
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some((p, n));
                p += 1;
            }
            Some(c) if *c == '?' || *c == name[n] => (p, n) = (p + 1, n + 1),
            _ => match star {
                Some((at, taken)) => (p, n, star) = (at + 1, taken + 1, Some((at, taken + 1))),
                None => return false,
            },
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}
