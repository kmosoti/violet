//! File/process shell for the Sans-I/O module boundary.
use serde::de::DeserializeOwned;
use serde_json::json;
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};
use violet_modules::{CONTRACTS, Catalog, Outcome, Reply, Request, finish};

fn rows<T: DeserializeOwned>(reader: impl BufRead) -> Outcome<Vec<T>> {
    reader
        .lines()
        .enumerate()
        .map(|(i, line)| {
            serde_json::from_str(&line.map_err(|e| e.to_string())?)
                .map_err(|e| format!("row {}: {e}", i + 1))
        })
        .collect()
}

fn file_rows<T: DeserializeOwned>(path: &str) -> Outcome<Vec<T>> {
    rows(BufReader::new(
        File::open(path).map_err(|e| format!("{path}: {e}"))?,
    ))
}

fn write_rows<T: serde::Serialize>(writer: &mut impl Write, values: &[T]) -> Outcome<()> {
    for value in values {
        serde_json::to_writer(&mut *writer, value).map_err(|e| e.to_string())?;
        writeln!(writer).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn grid_check(request: &Request) -> bool {
    let cells = request.case["cells"]
        .as_str()
        .expect("checked Sudoku solution")
        .as_bytes();
    let mut rows = [0u16; 9];
    let mut cols = [0u16; 9];
    let mut boxes = [0u16; 9];
    for (i, value) in cells.iter().enumerate() {
        let bit = 1u16 << (value - b'1');
        rows[i / 9] |= bit;
        cols[i % 9] |= bit;
        boxes[(i / 27) * 3 + (i % 9) / 3] |= bit;
    }
    rows.into_iter()
        .chain(cols)
        .chain(boxes)
        .all(|mask| mask == 511)
}

fn run(args: &[String]) -> Outcome<()> {
    let catalog = Catalog::from_json(CONTRACTS)?;
    let mut stdout = io::stdout().lock();
    let out = match args {
        [op, module, cases, predictions] if op=="replay" => {
            let calls=catalog.batch(module,file_rows(cases)?)?;
            let replies=finish(calls,file_rows(predictions)?)?;
            json!({"module":module,"validated":replies.len()})
        }
        [op, producer, consumer, cases, predictions] if op=="route" => {
            catalog.connect(producer,consumer)?;
            let calls=catalog.batch(producer,file_rows(cases)?)?;
            let replies=finish(calls,file_rows(predictions)?)?;
            let next=replies.into_iter().map(|r| Request {id:r.id, case:r.prediction}).collect();
            let inputs=catalog.batch(consumer,next)?.into_iter().map(|c| c.request).collect::<Vec<_>>();
            return write_rows(&mut stdout,&inputs);
        }
        [op] if op=="check-sudoku-grids" => {
            let calls=catalog.batch("sudoku-grid-checker",rows(io::stdin().lock())?)?;
            let replies=calls.into_iter().map(|c| {
                let r=Reply {id:c.request.id.clone(),prediction:json!({"kind":"sudoku_grid_validity","valid":grid_check(&c.request)})};
                c.accept(r)
            }).collect::<Outcome<Vec<_>>>()?;
            return write_rows(&mut stdout,&replies);
        }
        [op,module,cases,directory,separator,launcher,rest @ ..] if op=="invoke" && separator=="--" => {
            // Launchers are supplied by the operator. Case contents cannot select programs or arguments.
            let calls=catalog.batch(module,file_rows(cases)?)?;
            let path=Path::new(directory);
            fs::create_dir(path).map_err(|e| format!("new attempt directory: {e}"))?;
            let frozen=path.join("requests.jsonl");
            let requests: Vec<_>=calls.iter().map(|c| &c.request).collect();
            write_rows(&mut File::create_new(&frozen).map_err(|e|e.to_string())?,&requests)?;
            let native=path.join("native");
            let launcher_stdout = File::create_new(path.join("launcher.stdout")).map_err(|e| e.to_string())?;
            let status=Command::new(launcher).args(rest).arg(&frozen).arg(&native)
                .stdout(Stdio::from(launcher_stdout))
                .status().map_err(|e| format!("launcher failed: {e}"))?;
            if !status.success() {return Err(format!("launcher returned {status}"));}
            let predictions=File::open(native.join("predictions.jsonl")).map_err(|e|e.to_string())?;
            let replies=finish(calls,rows(BufReader::new(predictions))?)?;
            let mut pending=tempfile::NamedTempFile::new_in(path).map_err(|e|e.to_string())?;
            write_rows(&mut pending,&replies)?;
            pending.as_file().sync_all().map_err(|e|e.to_string())?;
            pending.persist_noclobber(path.join("predictions.jsonl")).map_err(|e|e.to_string())?;
            json!({"module":module,"validated":replies.len()})
        }
        _=>return Err("expected replay MODULE CASES PREDICTIONS | route PRODUCER CONSUMER CASES PREDICTIONS | invoke MODULE CASES NEW_DIR -- TRUSTED_LAUNCHER [ARGS] | check-sudoku-grids".into())
    };
    writeln!(stdout, "{out}").map_err(|e| e.to_string())
}

fn main() {
    if let Err(e) = run(&env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
