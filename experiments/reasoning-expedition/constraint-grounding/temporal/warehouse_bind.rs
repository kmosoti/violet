//! Ground author-supplied warehouse proposition spans by exact normalized surface match.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::process::ExitCode;

const MAX_ROW_BYTES: u64 = 16_384;
const MAX_ROWS: usize = 32_768;
const MAX_FIELD_BYTES: usize = 256;
const MAX_SPANS: usize = 64;
const MAX_SURFACES: usize = 500_000;

type Index = BTreeMap<String, BTreeSet<String>>;
type Candidates<'a> = BTreeSet<&'a str>;

#[derive(Clone, Copy)]
enum Mode {
    Canonical,
    Aliases,
    Joint,
}

struct Action {
    arity: usize,
    verbs: BTreeSet<String>,
}

#[derive(Default)]
struct Lexicon {
    actions: BTreeMap<String, Action>,
    items: BTreeMap<String, BTreeSet<String>>,
    locations: BTreeSet<String>,
}

fn normalize(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    let mut separated = false;
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() {
            if separated && !normalized.is_empty() {
                normalized.push(' ');
            }
            normalized.push(char::from(byte.to_ascii_lowercase()));
            separated = false;
        } else {
            separated = true;
        }
    }
    normalized
}

fn gerund(verb: &str) -> String {
    let (first, rest) = verb.split_once(' ').unwrap_or((verb, ""));
    let mut result = if let Some(root) = first.strip_suffix("ie") {
        format!("{root}ying")
    } else if first.ends_with('e') && !first.ends_with("ee") {
        format!("{}ing", &first[..first.len() - 1])
    } else {
        format!("{first}ing")
    };
    if !rest.is_empty() {
        result.push(' ');
        result.push_str(rest);
    }
    result
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn identifier(name: &str) -> io::Result<()> {
    if name.len() > MAX_FIELD_BYTES
        || !name.bytes().any(|byte| byte.is_ascii_alphanumeric())
        || name
            .bytes()
            .any(|byte| !byte.is_ascii_graphic() || b"(),|=".contains(&byte))
    {
        return Err(invalid(format!("invalid canonical name {name:?}")));
    }
    Ok(())
}

fn add_alias(names: &mut BTreeSet<String>, alias: &str, mode: Mode) -> io::Result<()> {
    if alias.len() > MAX_FIELD_BYTES {
        return Err(invalid("alias exceeds the field bound"));
    }
    if !matches!(mode, Mode::Canonical) {
        let alias = normalize(alias);
        if !alias.is_empty() {
            names.insert(alias);
        }
    }
    Ok(())
}

impl Lexicon {
    fn insert(&mut self, row: &str, mode: Mode) -> io::Result<()> {
        let fields: Vec<_> = row.splitn(5, '\t').collect();
        match fields.as_slice() {
            ["A", name, arity, alias] => {
                identifier(name)?;
                let arity = match *arity {
                    "0" => 0,
                    "1" => 1,
                    "2" => 2,
                    _ => return Err(invalid("action arity must be 0, 1, or 2")),
                };
                let action = self
                    .actions
                    .entry((*name).to_owned())
                    .or_insert_with(|| Action {
                        arity,
                        verbs: BTreeSet::from([normalize(name)]),
                    });
                if action.arity != arity {
                    return Err(invalid(format!("inconsistent action arity for {name:?}")));
                }
                add_alias(&mut action.verbs, alias, mode)?;
            }
            ["I", name, alias] => {
                identifier(name)?;
                let names = self
                    .items
                    .entry((*name).to_owned())
                    .or_insert_with(|| BTreeSet::from([normalize(name)]));
                add_alias(names, alias, mode)?;
            }
            ["L", name] => {
                identifier(name)?;
                self.locations.insert((*name).to_owned());
            }
            _ => return Err(invalid("expected an A, I, or L lexicon row")),
        }
        Ok(())
    }

    fn index(&self) -> io::Result<Index> {
        if self.actions.is_empty() {
            return Err(invalid("lexicon has no actions"));
        }
        let locations: Vec<_> = self
            .locations
            .iter()
            .map(|name| (name, normalize(name)))
            .collect();
        let mut index = Index::new();
        let mut count = 0;
        let mut add = |surface: String, atom: String| -> io::Result<()> {
            count += 1;
            if count > MAX_SURFACES {
                return Err(invalid("lexicon exceeds the generated surface bound"));
            }
            index.entry(surface).or_default().insert(atom);
            Ok(())
        };
        for (name, action) in &self.actions {
            if (action.arity >= 1 && self.items.is_empty())
                || (action.arity == 2 && locations.is_empty())
            {
                return Err(invalid(format!("action {name:?} lacks lexicon arguments")));
            }
            let verbs: BTreeSet<_> = action
                .verbs
                .iter()
                .flat_map(|verb| [verb.clone(), gerund(verb)])
                .collect();
            for verb in verbs {
                if action.arity == 0 {
                    add(verb, name.clone())?;
                    continue;
                }
                for (item, item_names) in &self.items {
                    for item_name in item_names {
                        if action.arity == 1 {
                            add(format!("{verb} the {item_name}"), format!("{name}({item})"))?;
                        } else {
                            for (location, surface) in &locations {
                                add(
                                    format!("{verb} the {item_name} to the {surface}"),
                                    format!("{name}({item},{location})"),
                                )?;
                            }
                        }
                    }
                }
            }
        }
        Ok(index)
    }
}

fn role_candidates<'a>(index: &'a Index, spans: &str) -> io::Result<Candidates<'a>> {
    let mut candidates = Candidates::new();
    for (occurrence, span) in spans.split('|').enumerate() {
        if occurrence == MAX_SPANS || span.is_empty() {
            return Err(invalid("invalid or too many span occurrences"));
        }
        let matches = index.get(&normalize(span));
        if occurrence == 0 {
            candidates.extend(matches.into_iter().flatten().map(String::as_str));
        } else {
            candidates
                .retain(|candidate| matches.is_some_and(|matches| matches.contains(*candidate)));
        }
    }
    Ok(candidates)
}

fn supported(atom: &str, other_roles: &[&Candidates<'_>]) -> bool {
    let remaining =
        |candidates: &Candidates<'_>| candidates.len() - candidates.contains(atom) as usize;
    match other_roles {
        [] => true,
        [other] => remaining(other) != 0,
        [left, right] => {
            let (a, b) = (remaining(left), remaining(right));
            if a == 0 || b == 0 {
                return false;
            }
            // Two nonempty sets admit distinct choices unless both are the same singleton.
            a > 1
                || b > 1
                || left.iter().find(|&&value| value != atom)
                    != right.iter().find(|&&value| value != atom)
        }
        _ => unreachable!("at most three roles"),
    }
}

fn write_case(
    index: &Index,
    mode: Mode,
    row: &str,
    seen: &mut BTreeSet<String>,
    output: &mut impl Write,
) -> io::Result<()> {
    let mut fields = row.split('\t');
    let id = fields.next().unwrap_or_default();
    if id.len() != 24
        || !id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(invalid("ID must be 24 lowercase hexadecimal digits"));
    }
    if !seen.insert(id.to_owned()) {
        return Err(invalid(format!("duplicate ID {id}")));
    }
    let mut roles = Vec::new();
    for field in fields {
        let (role, spans) = field
            .split_once('=')
            .ok_or_else(|| invalid("expected prop_N=spans"))?;
        if !matches!(role, "prop_1" | "prop_2" | "prop_3")
            || roles.iter().any(|(name, _)| *name == role)
        {
            return Err(invalid(format!("invalid or repeated role {role:?}")));
        }
        roles.push((role, role_candidates(index, spans)?));
    }
    if roles.is_empty() {
        return Err(invalid("expected at least one role"));
    }
    for (role, candidates) in &roles {
        let others: Vec<_> = roles
            .iter()
            .filter(|(name, _)| name != role)
            .map(|(_, atoms)| atoms)
            .collect();
        let atoms: Vec<_> = candidates
            .iter()
            .copied()
            .filter(|atom| !matches!(mode, Mode::Joint) || supported(atom, &others))
            .collect();
        let value = if atoms.is_empty() {
            "-".to_owned()
        } else {
            atoms.join("|")
        };
        writeln!(output, "{id}\t{role}\t{value}")?;
    }
    Ok(())
}

fn rows(
    mut input: impl BufRead,
    mut consume: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    let mut buffer = String::new();
    let mut row = 0;
    loop {
        buffer.clear();
        let bytes = (&mut input)
            .take(MAX_ROW_BYTES + 1)
            .read_line(&mut buffer)?;
        if bytes == 0 {
            return Ok(());
        }
        row += 1;
        if row > MAX_ROWS || bytes as u64 > MAX_ROW_BYTES || !buffer.is_ascii() {
            return Err(invalid(format!(
                "row {row} exceeds the input bounds or is non-ASCII"
            )));
        }
        let record = if let Some(record) = buffer.strip_suffix('\n') {
            record.strip_suffix('\r').unwrap_or(record)
        } else {
            &buffer
        };
        consume(record).map_err(|error| invalid(format!("row {row}: {error}")))?;
    }
}

fn run() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [mode, path] = args.as_slice() else {
        return Err(invalid("expected a mode and lexicon path"));
    };
    let mode = match mode.to_str() {
        Some("canonical") => Mode::Canonical,
        Some("aliases") => Mode::Aliases,
        Some("joint") => Mode::Joint,
        _ => return Err(invalid("unknown binding mode")),
    };
    let mut lexicon = Lexicon::default();
    rows(BufReader::new(File::open(path)?), |row| {
        lexicon.insert(row, mode)
    })?;
    let index = lexicon.index()?;
    let mut output = BufWriter::new(io::stdout().lock());
    let mut seen = BTreeSet::new();
    rows(io::stdin().lock(), |row| {
        write_case(&index, mode, row, &mut seen, &mut output)
    })?;
    output.flush()
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("{error}\nUsage: warehouse_bind canonical|aliases|joint lexicon.tsv < spans.tsv");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_and_first_word_gerunds() {
        assert_eq!(gerund("tie up"), "tying up");
        assert_eq!(gerund("move over"), "moving over");
        assert_eq!(gerund("see out"), "seeing out");
        for mode in [Mode::Canonical, Mode::Aliases] {
            let mut lexicon = Lexicon::default();
            lexicon.insert("A\tpickup\t1\tpick up", mode).unwrap();
            lexicon.insert("I\tcardboard_box\tcrate", mode).unwrap();
            let index = lexicon.index().unwrap();
            let original = BTreeSet::from(["pickup(cardboard_box)"]);
            assert_eq!(
                role_candidates(&index, "Pickup the Cardboard-box!").unwrap(),
                original
            );
            let aliased = role_candidates(&index, "PICKING up the crate").unwrap();
            assert_eq!(aliased.is_empty(), matches!(mode, Mode::Canonical));
        }
    }

    #[test]
    fn occurrence_intersection_and_distinct_assignments() {
        let index = BTreeMap::from([
            (
                "x".to_owned(),
                BTreeSet::from(["a".to_owned(), "b".to_owned()]),
            ),
            (
                "y".to_owned(),
                BTreeSet::from(["a".to_owned(), "c".to_owned()]),
            ),
        ]);
        assert_eq!(
            role_candidates(&index, "x|Y!").unwrap(),
            BTreeSet::from(["a"])
        );
        let mut output = Vec::new();
        let id = "0123456789abcdef01234567";
        write_case(
            &index,
            Mode::Joint,
            &format!("{id}\tprop_2=x\tprop_1=x|y\tprop_3=y"),
            &mut BTreeSet::new(),
            &mut output,
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(output).unwrap(),
            format!("{id}\tprop_2\tb\n{id}\tprop_1\ta\n{id}\tprop_3\tc\n")
        );
        let only_a = BTreeSet::from(["a"]);
        assert!(!supported("b", &[&only_a, &only_a]));
    }
}
