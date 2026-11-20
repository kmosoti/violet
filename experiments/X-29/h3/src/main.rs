use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

const STATE_CAP: usize = 32 * 1024;
const REQUEST_CAP: usize = 32 * 1024;
const RETRIEVAL_CAP: usize = 4 * 1024;
const ANSWER_CAP: usize = 8 * 1024;
const RESTORE_ENVELOPE: usize = 512;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Arm {
    FlatOff,
    FlatOn,
    StructuredOff,
    StructuredOn,
    Timestamp,
    GuardedTimestamp,
}

impl Arm {
    fn structured(self) -> bool {
        matches!(self, Self::StructuredOff | Self::StructuredOn)
    }

    fn checks_corrections(self) -> bool {
        matches!(
            self,
            Self::FlatOn | Self::StructuredOn | Self::GuardedTimestamp
        )
    }

    fn timestamp_policy(self) -> bool {
        matches!(self, Self::Timestamp | Self::GuardedTimestamp)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Event {
    id: String,
    observed: u64,
    effective: u64,
    source: String,
    entity: String,
    relation: String,
    object: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    supersedes: Option<String>,
}

impl Event {
    fn valid(&self) -> bool {
        [
            &self.id,
            &self.source,
            &self.entity,
            &self.relation,
            &self.object,
        ]
        .into_iter()
        .all(|value| !value.trim().is_empty())
    }

    fn corrects(&self, prior: &Self) -> bool {
        self.source == prior.source
            && self.entity == prior.entity
            && self.relation == prior.relation
            && self.observed > prior.observed
            && self.effective >= prior.effective
    }
}

type Slots = BTreeMap<String, BTreeMap<String, Vec<Event>>>;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "representation", content = "records", rename_all = "snake_case")]
enum Store {
    Flat(Vec<String>),
    Structured(Slots),
}

impl Store {
    fn empty(arm: Arm) -> Self {
        if arm.structured() {
            Self::Structured(BTreeMap::new())
        } else {
            Self::Flat(Vec::new())
        }
    }

    fn all_events(&self) -> impl Iterator<Item = Event> + '_ {
        let (plain, structured) = match self {
            Self::Flat(records) => (Some(records.as_slice()), None),
            Self::Structured(slots) => (None, Some(slots)),
        };
        plain
            .into_iter()
            .flatten()
            .filter_map(|record| serde_json::from_str(record).ok())
            .chain(
                structured
                    .into_iter()
                    .flat_map(BTreeMap::values)
                    .flat_map(BTreeMap::values)
                    .flatten()
                    .cloned(),
            )
    }

    fn put(&mut self, event: Event) {
        match self {
            Self::Flat(records) => records.push(serde_json::to_string(&event).unwrap()),
            Self::Structured(slots) => slots
                .entry(event.entity.clone())
                .or_default()
                .entry(event.relation.clone())
                .or_default()
                .push(event),
        }
    }

    fn select(&self, entity: &str, relation: &str, at: u64) -> Option<Event> {
        let pick = |left: &Event, right: &Event| {
            (left.effective, left.observed, &left.id).cmp(&(
                right.effective,
                right.observed,
                &right.id,
            ))
        };
        match self {
            Self::Flat(_) => self
                .all_events()
                .filter(|e| e.entity == entity && e.relation == relation && e.effective <= at)
                .max_by(pick),
            Self::Structured(slots) => slots
                .get(entity)?
                .get(relation)?
                .iter()
                .filter(|e| e.effective <= at)
                .max_by(|left, right| pick(left, right))
                .cloned(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: u8,
    arm: Arm,
    store: Store,
}

impl State {
    fn new(arm: Arm) -> Self {
        Self {
            version: 1,
            arm,
            store: Store::empty(arm),
        }
    }

    fn observe(&mut self, event: Event) -> Result<&'static str, &'static str> {
        if !event.valid() {
            return Err("invalid_event");
        }
        if let Some(existing) = self
            .store
            .all_events()
            .find(|existing| existing.id == event.id)
        {
            return if existing == event {
                Ok("duplicate")
            } else {
                Err("conflicting_id")
            };
        }
        if self.arm.checks_corrections()
            && let Some(id) = &event.supersedes
            && !self
                .store
                .all_events()
                .any(|prior| &prior.id == id && event.corrects(&prior))
        {
            return Err("invalid_correction");
        }
        let mut proposed = self.clone();
        proposed.store.put(event);
        if serde_json::to_vec(&proposed).unwrap().len() > STATE_CAP {
            return Err("state_cap");
        }
        *self = proposed;
        Ok("applied")
    }

    fn restore(&mut self, state: State) -> Result<&'static str, &'static str> {
        if state.version != self.version || state.arm != self.arm {
            return Err("state_identity");
        }
        if serde_json::to_vec(&state).unwrap().len() > STATE_CAP {
            return Err("state_cap");
        }
        let mut reconstructed = State::new(self.arm);
        // Corrections remain in the same slot as their predecessors. Stored
        // per-slot order is therefore sufficient to revalidate correction chains.
        for event in state.store.all_events() {
            if reconstructed.observe(event)? != "applied" {
                return Err("duplicate_snapshot_event");
            }
        }
        if reconstructed != state {
            return Err("noncanonical_state");
        }
        *self = state;
        Ok("restored")
    }

    fn query(&self, query: Query, action: Option<ActionSpec>) -> Value {
        let lookup = |entity: &str, relation: &str, at: u64| {
            if self.arm.timestamp_policy() {
                let mut eligible: Vec<_> = self.store.all_events().collect();
                eligible.sort_unstable_by(|left, right| {
                    (right.effective, right.observed, &right.id).cmp(&(
                        left.effective,
                        left.observed,
                        &left.id,
                    ))
                });
                eligible.into_iter().find(|event| {
                    event.entity == entity && event.relation == relation && event.effective <= at
                })
            } else {
                self.store.select(entity, relation, at)
            }
        };
        let Some(primary) = lookup(&query.entity, &query.relation, query.at) else {
            return json!({"status":"ok", "value":null, "evidence_ids":[], "action":null});
        };
        let mut evidence = vec![primary.id];
        let mut proposal = None;
        if let Some(action) = action
            && !action.verb.trim().is_empty()
        {
            let target = action.noun.unwrap_or(query.entity);
            let mut proposed = json!({
                "verb": action.verb,
                "target": target,
                "argument": primary.object,
            });
            if let Some(relation) = action.relation {
                if let Some(secondary) = lookup(&primary.object, &relation, query.at) {
                    evidence.push(secondary.id);
                    proposed["secondary"] = json!(secondary.object);
                    proposal = Some(proposed);
                }
            } else {
                proposal = Some(proposed);
            }
        }
        json!({"status":"ok", "value":primary.object, "evidence_ids":evidence, "action":proposal})
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    entity: String,
    relation: String,
    at: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ActionSpec {
    verb: String,
    noun: Option<String>,
    relation: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Observe {
        event: Event,
    },
    Query {
        query: Query,
        action: Option<ActionSpec>,
        evidence: Option<Vec<Event>>,
    },
    Snapshot,
    Restore {
        state: State,
    },
}

fn result(value: Result<&str, &str>) -> Value {
    match value {
        Ok(status) => json!({"status":status}),
        Err(reason) => json!({"status":"rejected","reason":reason}),
    }
}

fn respond(state: &mut State, request: Request) -> Value {
    match request {
        Request::Observe { event } => result(state.observe(event)),
        Request::Query {
            query,
            action,
            evidence,
        } => {
            if let Some(evidence) = evidence {
                if serde_json::to_vec(&evidence).unwrap().len() > RETRIEVAL_CAP {
                    return result(Err("retrieval_cap"));
                }
                let mut clamp = State::new(state.arm);
                for event in evidence {
                    match clamp.observe(event) {
                        Ok(_) | Err("invalid_correction") => {}
                        Err(reason) => return result(Err(reason)),
                    }
                }
                clamp.query(query, action)
            } else {
                state.query(query, action)
            }
        }
        Request::Snapshot => json!({"status":"ok","state":state}),
        Request::Restore { state: saved } => result(state.restore(saved)),
    }
}

fn read_request(input: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<Option<bool>> {
    line.clear();
    let mut oversized = false;
    loop {
        let buffer = input.fill_buf()?;
        if buffer.is_empty() {
            return Ok((oversized || !line.is_empty()).then_some(oversized));
        }
        let end = buffer.iter().position(|byte| *byte == b'\n');
        let count = end.unwrap_or(buffer.len());
        if line.len() + count > STATE_CAP + RESTORE_ENVELOPE {
            oversized = true;
        }
        if !oversized {
            line.extend_from_slice(&buffer[..count]);
        }
        input.consume(count + usize::from(end.is_some()));
        if end.is_some() {
            return Ok(Some(oversized));
        }
    }
}

fn main() -> io::Result<()> {
    let argument = std::env::args()
        .nth(1)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "expected a study arm"))?;
    let arm = serde_json::from_value(json!(argument))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let mut state = State::new(arm);
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    let mut input = io::stdin().lock();
    let mut line = Vec::with_capacity(REQUEST_CAP);
    while let Some(oversized) = read_request(&mut input, &mut line)? {
        let (response, administrative) = if oversized {
            (result(Err("request_cap")), false)
        } else if let Ok(request) = serde_json::from_slice::<Request>(&line) {
            let restore = matches!(request, Request::Restore { .. });
            let administrative = matches!(request, Request::Snapshot | Request::Restore { .. });
            let response = if !restore && line.len() > REQUEST_CAP {
                result(Err("request_cap"))
            } else {
                respond(&mut state, request)
            };
            (response, administrative)
        } else {
            (result(Err("malformed_request")), false)
        };
        let mut encoded = serde_json::to_vec(&response)?;
        if !administrative && encoded.len() > ANSWER_CAP {
            encoded = serde_json::to_vec(&result(Err("answer_cap")))?;
        }
        stdout.write_all(&encoded)?;
        stdout.write_all(b"\n")?;
        stdout.flush()?;
    }
    Ok(())
}
