//! Compare six terminal monitors on prefixes reachable in a deterministic Taxi-v3 table.

use std::collections::VecDeque;
use std::env;
use std::io::{self, BufRead, BufWriter, Read, Write};
use std::process::ExitCode;

const STATES: usize = 500;
const ACTIONS: usize = 6;
const RESET_SUPPORT: usize = 300;
const HORIZON: usize = 30;
const LANDMARKS: [usize; 4] = [0, 4, 20, 23];
const ONBOARD: usize = 4;
const DROPOFF: usize = 5;
const MONITORS: [&str; 6] = [
    "exact",
    "equivalent",
    "arrive",
    "attempt",
    "unload",
    "empty",
];
const MAX_LINE_BYTES: u64 = 128;

#[derive(Clone, Copy)]
struct Edge {
    next: usize,
    terminated: bool,
}

type Graph = [[Edge; ACTIONS]; STATES];
type Witnesses = [Option<Vec<usize>>; MONITORS.len()];

struct State {
    taxi: usize,
    passenger: usize,
    destination: usize,
}

impl State {
    fn decode(state: usize) -> Self {
        Self {
            taxi: state / 20,
            passenger: (state / 4) % 5,
            destination: state % 4,
        }
    }
}

fn predictions(before: &State, action: usize, after: &State) -> [bool; MONITORS.len()] {
    let destination = LANDMARKS[before.destination];
    let onboard = before.passenger == ONBOARD;
    let dropoff = action == DROPOFF;
    [
        dropoff && onboard && before.taxi == destination,
        after.passenger == before.destination,
        after.taxi == destination,
        dropoff,
        onboard && after.passenger != ONBOARD,
        dropoff && before.taxi == destination,
    ]
}

fn prefix(
    start: usize,
    mut state: usize,
    action: usize,
    parents: &[Option<(usize, usize)>; STATES],
) -> Vec<usize> {
    let mut path = vec![action];
    while state != start {
        let (previous, action) = parents[state].expect("BFS reached this state");
        path.push(action);
        state = previous;
    }
    path.reverse();
    path
}

fn witnesses(graph: &Graph, start: usize) -> Witnesses {
    let mut found = std::array::from_fn(|_| None);
    let mut parents = [None; STATES];
    parents[start] = Some((start, 0));
    let mut queue = VecDeque::from([(start, 0)]);
    while let Some((state, depth)) = queue.pop_front() {
        let before = State::decode(state);
        for (action, edge) in graph[state].iter().enumerate() {
            for (witness, predicted) in
                found
                    .iter_mut()
                    .zip(predictions(&before, action, &State::decode(edge.next)))
            {
                if witness.is_none() && predicted != edge.terminated {
                    *witness = Some(prefix(start, state, action, &parents));
                }
            }

            // Compare every outgoing edge, including self-loops, but enqueue only
            // the first continuing path to each state within the prefix horizon.
            if !edge.terminated && depth + 1 < HORIZON && parents[edge.next].is_none() {
                parents[edge.next] = Some((state, action));
                queue.push_back((edge.next, depth + 1));
            }
        }
    }
    found
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn bounded_index(text: &str, name: &str, bound: usize) -> io::Result<usize> {
    text.parse::<usize>()
        .ok()
        .filter(|&n| n < bound && text.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or_else(|| invalid(format!("invalid {name} {text:?}")))
}

fn load(mut input: impl BufRead) -> io::Result<([bool; STATES], Graph)> {
    let mut starts = [false; STATES];
    let mut edges = [[None; ACTIONS]; STATES];
    let mut start_count = 0;
    let mut edge_count = 0;
    let mut line = String::new();
    let mut row = 0;
    loop {
        line.clear();
        let n = (&mut input).take(MAX_LINE_BYTES + 1).read_line(&mut line)?;
        if n == 0 {
            break;
        }
        row += 1;
        if n as u64 > MAX_LINE_BYTES {
            return Err(invalid(format!("line {row} exceeds the byte bound")));
        }
        let record = if let Some(record) = line.strip_suffix('\n') {
            record.strip_suffix('\r').unwrap_or(record)
        } else {
            &line
        };
        let fields: Vec<_> = record.splitn(6, '\t').collect();
        let result = (|| -> io::Result<()> {
            match fields.as_slice() {
                ["S", state] => {
                    let state = bounded_index(state, "start state", STATES)?;
                    if starts[state] {
                        return Err(invalid("duplicate start state"));
                    }
                    starts[state] = true;
                    start_count += 1;
                }
                ["E", state, action, next, terminated] => {
                    let state = bounded_index(state, "state", STATES)?;
                    let action = bounded_index(action, "action", ACTIONS)?;
                    let next = bounded_index(next, "next state", STATES)?;
                    let terminated = match *terminated {
                        "0" => false,
                        "1" => true,
                        _ => return Err(invalid("termination must be 0 or 1")),
                    };
                    if edges[state][action].is_some() {
                        return Err(invalid("duplicate state/action edge"));
                    }
                    edges[state][action] = Some(Edge { next, terminated });
                    edge_count += 1;
                }
                _ => return Err(invalid("expected an S or E row with tab-separated fields")),
            }
            Ok(())
        })();
        result.map_err(|error| invalid(format!("line {row}: {error}")))?;
    }
    if start_count != RESET_SUPPORT || edge_count != STATES * ACTIONS {
        return Err(invalid(format!(
            "expected {RESET_SUPPORT} starts and {} edges, got {start_count} and {edge_count}",
            STATES * ACTIONS
        )));
    }
    let graph = edges.map(|actions| actions.map(|edge| edge.expect("complete edge table")));
    Ok((starts, graph))
}

fn run() -> io::Result<()> {
    if env::args_os().nth(1).is_some() {
        return Err(invalid("unexpected CLI argument"));
    }
    let (starts, graph) = load(io::stdin().lock())?;
    let mut output = BufWriter::new(io::stdout().lock());
    for (state, included) in starts.into_iter().enumerate() {
        if !included {
            continue;
        }
        for (name, witness) in MONITORS.into_iter().zip(witnesses(&graph, state)) {
            write!(output, "{state}\t{name}\t")?;
            if let Some(actions) = witness {
                for (index, action) in actions.into_iter().enumerate() {
                    if index != 0 {
                        write!(output, ",")?;
                    }
                    write!(output, "{action}")?;
                }
            } else {
                write!(output, "-")?;
            }
            writeln!(output)?;
        }
    }
    output.flush()
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("{error}\nUsage: taxi_witness < edges.tsv");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn self_loops() -> Graph {
        std::array::from_fn(|state| {
            [Edge {
                next: state,
                terminated: false,
            }; ACTIONS]
        })
    }

    fn state(taxi: usize, passenger: usize, destination: usize) -> usize {
        (taxi * 5 + passenger) * 4 + destination
    }

    #[test]
    fn first_of_equal_length_paths_is_action_lexicographic() {
        let mut graph = self_loops();
        let start = state(1, 0, 1);
        let left = state(2, 0, 1);
        let right = state(3, 0, 1);
        let at_destination = state(4, 0, 1);
        graph[start][0].next = left;
        graph[start][1].next = right;
        graph[left][4].next = at_destination;
        graph[right][0].next = at_destination;
        let found = witnesses(&graph, start);
        assert_eq!(found[2], Some(vec![0, 4]));
        assert_eq!(found[3], Some(vec![5]));
    }

    #[test]
    fn terminal_edge_is_checked_but_its_target_is_not_expanded() {
        let mut graph = self_loops();
        let start = state(4, ONBOARD, 1);
        let terminal = state(4, 1, 1);
        graph[start][DROPOFF] = Edge {
            next: terminal,
            terminated: true,
        };
        assert_eq!(witnesses(&graph, start)[1], None);

        graph[start][0] = Edge {
            next: terminal,
            terminated: true,
        };
        assert_eq!(witnesses(&graph, start)[0], Some(vec![0]));
    }
}
