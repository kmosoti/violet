use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{self, BufRead, Write};

const STATE_CAP: usize = 32 * 1024;
const EVIDENCE_CAP: usize = 4 * 1024;

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    session: usize,
    turn: usize,
    timestamp: String,
    role: String,
    source_id: String,
    content: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    Structured(Turn),
    Flat((usize, usize, String, String, String, String)),
}

impl Entry {
    fn unpack(self) -> Turn {
        match self {
            Self::Structured(turn) => turn,
            Self::Flat((session, turn, timestamp, role, source_id, content)) => Turn {
                session,
                turn,
                timestamp,
                role,
                source_id,
                content,
            },
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct State {
    next_page: usize,
    turns: Vec<Turn>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Ingest { page: usize, records: Vec<Entry> },
    Snapshot,
    Restore { state: State },
    Query { question: String },
}

fn words(text: &str) -> BTreeSet<String> {
    const STOP: [&str; 24] = [
        "about", "after", "also", "been", "could", "did", "does", "from", "have", "into", "just",
        "last", "like", "many", "more", "most", "said", "that", "them", "then", "they", "this",
        "what", "when",
    ];
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter_map(|word| {
            let word = word.to_lowercase();
            (word.len() >= 3 && !STOP.contains(&word.as_str())).then_some(word)
        })
        .collect()
}

fn state_size(state: &State) -> usize {
    serde_json::to_vec(state).unwrap().len()
}

fn ingest(state: &mut State, page: usize, records: Vec<Entry>) -> Value {
    if page != state.next_page || records.is_empty() {
        return json!({"status":"invalid_page"});
    }
    let mut proposed = state.clone();
    for record in records {
        let turn = record.unpack();
        if let Some(previous) = proposed.turns.last()
            && (turn.session, turn.turn) <= (previous.session, previous.turn)
        {
            return json!({"status":"invalid_order"});
        }
        proposed.turns.push(turn);
    }
    proposed.next_page += 1;
    while state_size(&proposed) > STATE_CAP && !proposed.turns.is_empty() {
        proposed.turns.remove(0);
    }
    *state = proposed;
    json!({"status":"ingested","next_page":state.next_page,"retained_turns":state.turns.len()})
}

fn answer(state: &State, question: &str, lexical: bool) -> Value {
    let keywords = words(question);
    let best = state
        .turns
        .iter()
        .filter(|turn| !turn.content.is_empty())
        .filter_map(|turn| {
            let best_line = turn
                .content
                .split_inclusive(['.', '?', '!', '\n'])
                .map(str::trim)
                .filter(|line| {
                    !line.is_empty()
                        && serde_json::to_vec(line).unwrap().len() <= EVIDENCE_CAP - 128
                })
                .map(|line| (keywords.intersection(&words(line)).count(), line))
                .max_by_key(|(overlap, _)| *overlap)?;
            (best_line.0 > 0 || !lexical).then_some((turn, best_line))
        })
        .max_by_key(|(turn, (overlap, _))| {
            (if lexical { *overlap } else { 0 }, turn.session, turn.turn)
        });
    if let Some((turn, (_, excerpt))) = best {
        json!({"status":"answered","hypothesis":excerpt,"evidence_ids":[turn.source_id]})
    } else {
        json!({"status":"answered","hypothesis":"I do not know.","evidence_ids":[]})
    }
}

fn main() -> io::Result<()> {
    let lexical = match std::env::args().nth(1).as_deref() {
        Some("recent") => false,
        Some("lexical") => true,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "unknown policy",
            ));
        }
    };
    let mut state = State {
        next_page: 0,
        turns: Vec::new(),
    };
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let request = serde_json::from_str(&line)?;
        let response = match request {
            Request::Ingest { page, records } => ingest(&mut state, page, records),
            Request::Snapshot => json!({"status":"ok","state":state}),
            Request::Restore { state: saved } if state_size(&saved) <= STATE_CAP => {
                state = saved;
                json!({"status":"restored"})
            }
            Request::Restore { .. } => json!({"status":"state_cap"}),
            Request::Query { question } => answer(&state, &question, lexical),
        };
        writeln!(stdout, "{response}")?;
        stdout.flush()?;
    }
    Ok(())
}
