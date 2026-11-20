//! Streaming host boundary for the world reducer.
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use violet_modules::world::{Event, Query, World};

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Event { event: Event },
    Query { query: Query },
}

fn handle(world: &mut World, line: &str) -> Result<Value, String> {
    match serde_json::from_str(line).map_err(|error| format!("invalid command: {error}"))? {
        Command::Event { event } => world
            .apply(event)
            .map(|admission| json!({ "admission": admission })),
        Command::Query { query } => world.view(&query).map(|view| json!({ "view": view })),
    }
}

fn main() -> io::Result<()> {
    let mut world = World::default();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let reply = handle(&mut world, &line?).unwrap_or_else(|error| json!({ "error": error }));
        writeln!(stdout, "{reply}")?;
        stdout.flush()?;
    }
    Ok(())
}
