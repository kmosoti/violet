use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::Path;
use violet_x15::{Graph, LabeledGraph, LabeledRoot, Query, Result, Rng, new_output, read_json, write_json};

const SCHEMA: u32 = 1;
const TRAIN_STREAM: u64 = 0x5841_3500_5452_4e31;
const DEV_STREAM: u64 = 0x5841_3500_4445_5631;
const DENSITIES: [usize; 4] = [8, 9, 10, 11];
const EXTRA_COUNTS: [usize; 5] = [16, 18, 20, 22, 24];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stratum {
    Train,
    Matched,
    Depth,
    Topology,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Block {
    Upstream,
    Downstream,
    Distractor,
}

#[derive(Serialize)]
struct QueryPlan {
    id: String,
    reachable: bool,
    distance: Option<usize>,
    new_to_original: Vec<usize>,
    canonical_key: Vec<u32>,
}

#[derive(Serialize)]
struct RootPlan {
    root_id: String,
    stratum: Stratum,
    positive_distance: usize,
    density_bin: usize,
    queries: Vec<QueryPlan>,
    removed: [[usize; 2]; 2],
    inserted: [[usize; 2]; 2],
    layers: Vec<Option<usize>>,
    blocks: Vec<Block>,
    fork_join_modules: Vec<[usize; 4]>,
    cycle: Vec<usize>,
}

#[derive(Default, Serialize)]
struct StratumSummary {
    roots: usize,
    construction_rejections: usize,
    canonical_collisions: usize,
    vertex_density_counts: BTreeMap<String, usize>,
    positive_distance_counts: BTreeMap<usize, usize>,
}

#[derive(Serialize)]
struct SplitPlan {
    schema: u32,
    roots: Vec<RootPlan>,
    summaries: BTreeMap<String, StratumSummary>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SplitIndex {
    schema: u32,
    canonical_keys: BTreeSet<Vec<u32>>,
    opaque_ids: BTreeSet<String>,
}

struct BuiltRoot {
    positive: Graph,
    negative: Graph,
    removed: [[usize; 2]; 2],
    inserted: [[usize; 2]; 2],
    layers: Vec<Option<usize>>,
    blocks: Vec<Block>,
    fork_join_modules: Vec<[usize; 4]>,
    cycle: Vec<usize>,
}

fn strata_table() -> Vec<(usize, usize)> {
    let vertices = (16..=24).cycle().take(27).chain(EXTRA_COUNTS);
    vertices.enumerate().map(|(i, vertices)| (vertices, i % DENSITIES.len())).collect()
}

fn positive_distance(stratum: Stratum, rng: &mut Rng) -> usize {
    if stratum == Stratum::Depth {
        6 + rng.below(7)
    } else {
        2 + rng.below(3)
    }
}

fn attach_module(
    next_vertex: &mut usize,
    spine_node: usize,
    blocks: &mut [Block],
    layers: &mut [Option<usize>],
    edges: &mut BTreeSet<[usize; 2]>,
) -> (Vec<[usize; 4]>, Vec<usize>) {
    let start = *next_vertex;
    *next_vertex += 9;
    let block = blocks[spine_node];
    let layer = layers[spine_node];
    blocks[start..start + 9].fill(block);
    layers[start..start + 9].fill(layer);
    let modules = vec![[start, start + 1, start + 2, start + 3],
                       [start + 3, start + 4, start + 5, start + 6]];
    edges.insert([spine_node, start]);
    for &[entry, left, right, join] in &modules {
        edges.extend([[entry, left], [entry, right], [left, join], [right, join]]);
    }
    let cycle = vec![start + 6, start + 7, start + 8];
    edges.extend([[cycle[0], cycle[1]], [cycle[1], cycle[2]], [cycle[2], cycle[0]]]);
    (modules, cycle)
}

fn build_root(stratum: Stratum, n: usize, density: usize, distance: usize, rng: &mut Rng) -> Option<BuiltRoot> {
    let a = rng.below(distance);
    let b = a + 1;
    let c = distance + 1;
    let d = distance + 2;
    let removed = [[a, b], [c, d]];
    let inserted = [[a, d], [c, b]];

    let mut blocks = vec![Block::Distractor; n];
    let mut layers = vec![None; n];
    for (v, layer) in layers.iter_mut().enumerate().take(distance + 1) {
        *layer = Some(v);
        blocks[v] = if v <= a { Block::Upstream } else { Block::Downstream };
    }
    blocks[d] = Block::Upstream;
    layers[d] = Some(a);
    let mut edges: BTreeSet<_> = (0..distance).map(|u| [u, u + 1]).collect();
    edges.extend([[c, d], [d, a]]);
    let mut next_vertex = d + 1;
    let (fork_join_modules, cycle) = if stratum == Stratum::Topology {
        attach_module(&mut next_vertex, rng.below(distance + 1), &mut blocks, &mut layers, &mut edges)
    } else {
        (Vec::new(), Vec::new())
    };

    for v in next_vertex..n {
        let r = rng.below(distance + 3);
        if r <= distance {
            blocks[v] = blocks[r];
            layers[v] = Some(r);
        }
    }

    let mut filler = Vec::new();
    for from in 0..n {
        for to in 0..n {
            if from == to || edges.contains(&[from, to]) || inserted.contains(&[from, to]) {
                continue;
            }
            match (blocks[from], blocks[to]) {
                (Block::Distractor, _) => filler.push([from, to]),
                (_, Block::Distractor) | (Block::Upstream, Block::Downstream) => {}
                _ if layers[from]?.abs_diff(layers[to]?) <= 1 => filler.push([from, to]),
                _ => {}
            }
        }
    }

    let target_edges = (DENSITIES[density] * n * (n - 1)).div_ceil(100);
    let needed = target_edges.checked_sub(edges.len())?;
    if needed > filler.len() {
        return None;
    }
    rng.shuffle(&mut filler);
    edges.extend(filler.into_iter().take(needed));
    let positive = Graph {
        vertices: n,
        edges: edges.iter().copied().collect(),
        source: 0,
        target: distance,
    };
    for edge in removed {
        edges.remove(&edge);
    }
    edges.extend(inserted);
    let negative = Graph {
        vertices: n,
        edges: edges.into_iter().collect(),
        source: 0,
        target: distance,
    };

    Some(BuiltRoot { positive, negative, removed, inserted, layers, blocks, fork_join_modules, cycle })
}

fn shortest_path(graph: &Graph) -> Option<usize> {
    let mut outgoing = vec![Vec::new(); graph.vertices];
    for &[u, v] in &graph.edges {
        outgoing[u].push(v);
    }
    let mut distances = vec![None; graph.vertices];
    let mut queue = VecDeque::from([graph.source]);
    distances[graph.source] = Some(0);
    while let Some(u) = queue.pop_front() {
        let distance = distances[u]?;
        if u == graph.target {
            return Some(distance);
        }
        for &v in &outgoing[u] {
            if distances[v].is_none() {
                distances[v] = Some(distance + 1);
                queue.push_back(v);
            }
        }
    }
    None
}

fn degree_profile(graph: &Graph) -> Vec<(usize, usize)> {
    let mut profile = vec![(0, 0); graph.vertices];
    for &[u, v] in &graph.edges {
        profile[u].0 += 1;
        profile[v].1 += 1;
    }
    profile
}

fn project(graph: &Graph, rng: &mut Rng) -> (Graph, Vec<usize>) {
    let mut new_to_original: Vec<_> = (0..graph.vertices).collect();
    rng.shuffle(&mut new_to_original);
    let mut original_to_new = vec![0; graph.vertices];
    for (new, &old) in new_to_original.iter().enumerate() {
        original_to_new[old] = new;
    }
    let mut edges: Vec<_> = graph.edges.iter()
        .map(|&[u, v]| [original_to_new[u], original_to_new[v]]).collect();
    edges.sort_unstable();
    (Graph {
        vertices: graph.vertices,
        edges,
        source: original_to_new[graph.source],
        target: original_to_new[graph.target],
    }, new_to_original)
}

fn refine(adjacency: &[u32], colors: &mut [usize]) {
    loop {
        let count = 1 + *colors.iter().max().expect("nonempty graph");
        let mut signatures = Vec::with_capacity(colors.len());
        for (v, &color) in colors.iter().enumerate() {
            let mut signature = vec![0u8; 1 + 2 * count];
            signature[0] = color as u8;
            for (u, &other_color) in colors.iter().enumerate() {
                if adjacency[u] & (1 << v) != 0 {
                    signature[1 + other_color] += 1;
                }
                if adjacency[v] & (1 << u) != 0 {
                    signature[1 + count + other_color] += 1;
                }
            }
            signatures.push((signature, v));
        }
        signatures.sort_unstable();
        let mut new_color = 0;
        for (i, (signature, vertex)) in signatures.iter().enumerate() {
            if i > 0 && signatures[i - 1].0 != *signature {
                new_color += 1;
            }
            colors[*vertex] = new_color;
        }
        if new_color + 1 == count {
            return;
        }
    }
}

fn transposition_is_automorphism(adjacency: &[u32], a: usize, b: usize) -> bool {
    let bit = |u: usize, v: usize| adjacency[u] & (1 << v) != 0;
    bit(a, a) == bit(b, b) && bit(a, b) == bit(b, a)
        && (0..adjacency.len()).filter(|&u| u != a && u != b)
            .all(|u| bit(a, u) == bit(b, u) && bit(u, a) == bit(u, b))
}

fn canonical_search(adjacency: &[u32], mut colors: Vec<usize>, source: usize, target: usize) -> Vec<u32> {
    refine(adjacency, &mut colors);
    let count = 1 + *colors.iter().max().expect("nonempty graph");
    let mut cells = vec![Vec::new(); count];
    for (vertex, &color) in colors.iter().enumerate() {
        cells[color].push(vertex);
    }
    if let Some(cell) = cells.iter().find(|cell| cell.len() > 1) {
        let mut representatives = Vec::new();
        let mut best: Option<Vec<u32>> = None;
        for &v in cell {
            if representatives.iter().any(|&u| transposition_is_automorphism(adjacency, u, v)) {
                continue;
            }
            representatives.push(v);
            let mut child = colors.clone();
            child[v] = count;
            let key = canonical_search(adjacency, child, source, target);
            if best.as_ref().is_none_or(|previous| key < *previous) {
                best = Some(key);
            }
        }
        return best.expect("nonempty color cell");
    }

    let mut key = vec![adjacency.len() as u32, colors[source] as u32, colors[target] as u32];
    for cell in cells {
        let v = cell[0];
        let mut row = 0u32;
        for (u, &color) in colors.iter().enumerate() {
            if adjacency[v] & (1 << u) != 0 {
                row |= 1 << color;
            }
        }
        key.push(row);
    }
    key
}

fn canonical_key(graph: &Graph) -> Vec<u32> {
    assert!(graph.vertices <= 32);
    let mut adjacency = vec![0; graph.vertices];
    for &[u, v] in &graph.edges {
        adjacency[u] |= 1 << v;
    }
    let mut colors = vec![0; graph.vertices];
    colors[graph.source] = 1;
    colors[graph.target] = if graph.source == graph.target { 1 } else { 2 };
    canonical_search(&adjacency, colors, graph.source, graph.target)
}

fn split(name: &str, strata: &[(Stratum, usize)], seed: u64, out: &Path, index: &mut SplitIndex) -> Result<()> {
    let mut structure = Rng::new(seed);
    let mut projection = Rng::new(seed ^ 0x70726f6a65637431);
    let mut identities = Rng::new(seed ^ 0x6964656e74697479);
    let mut order = Rng::new(seed ^ 0x6f726465722d7631);
    let mut plan = SplitPlan { schema: SCHEMA, roots: Vec::new(), summaries: BTreeMap::new() };
    let mut public = Vec::new();
    let mut training: Vec<LabeledRoot> = Vec::new();
    let template = strata_table();
    for &(stratum, count) in strata {
        let mut cells: Vec<_> = template.iter().copied().cycle().take(count).collect();
        structure.shuffle(&mut cells);
        let mut summary = StratumSummary::default();
        for (vertices, density) in cells {
            let distance = positive_distance(stratum, &mut structure);
            let mut accepted = None;
            for _ in 0..2_000 {
                let Some(root) = build_root(stratum, vertices, density, distance, &mut structure) else {
                    summary.construction_rejections += 1;
                    continue;
                };
                if shortest_path(&root.positive) != Some(distance) || shortest_path(&root.negative).is_some()
                    || degree_profile(&root.positive) != degree_profile(&root.negative) {
                    return Err("internal switch or distance invariant failed".into());
                }
                let (positive, pos_map) = project(&root.positive, &mut projection);
                let (negative, neg_map) = project(&root.negative, &mut projection);
                let pos_key = canonical_key(&positive);
                let neg_key = canonical_key(&negative);
                if pos_key == neg_key || index.canonical_keys.contains(&pos_key) || index.canonical_keys.contains(&neg_key) {
                    summary.canonical_collisions += 1;
                    continue;
                }
                index.canonical_keys.extend([pos_key.clone(), neg_key.clone()]);
                accepted = Some((root, positive, negative, pos_map, neg_map, pos_key, neg_key));
                break;
            }
            let Some((root, positive, negative, pos_map, neg_map, pos_key, neg_key)) = accepted else {
                return Err(format!("exhausted generator cell {stratum:?} {vertices} {density} {distance}").into());
            };
            let root_id = identities.opaque_id();
            let pos_id = identities.opaque_id();
            let neg_id = identities.opaque_id();
            for id in [&root_id, &pos_id, &neg_id] {
                if !index.opaque_ids.insert(id.clone()) {
                    return Err("opaque generator ID collision".into());
                }
            }
            public.extend([Query { id: pos_id.clone(), case: positive.clone() },
                           Query { id: neg_id.clone(), case: negative.clone() }]);
            let pos = QueryPlan { id: pos_id, reachable: true, distance: Some(distance),
                                  new_to_original: pos_map, canonical_key: pos_key };
            let neg = QueryPlan { id: neg_id, reachable: false, distance: None,
                                  new_to_original: neg_map, canonical_key: neg_key };
            let mut root_queries = [pos, neg];
            let mut labeled = [LabeledGraph { case: positive, reachable: true },
                               LabeledGraph { case: negative, reachable: false }];
            if order.below(2) == 1 {
                root_queries.swap(0, 1);
                labeled.swap(0, 1);
            }
            plan.roots.push(RootPlan {
                root_id, stratum, positive_distance: distance, density_bin: density,
                queries: Vec::from(root_queries), removed: root.removed, inserted: root.inserted,
                layers: root.layers, blocks: root.blocks, fork_join_modules: root.fork_join_modules,
                cycle: root.cycle,
            });
            if stratum == Stratum::Train {
                training.push(labeled);
            }
            summary.roots += 1;
            *summary.vertex_density_counts.entry(format!("{vertices}:{density}")).or_default() += 1;
            *summary.positive_distance_counts.entry(distance).or_default() += 1;
        }
        summary.roots = count;
        plan.summaries.insert(format!("{stratum:?}").to_lowercase(), summary);
    }

    order.shuffle(&mut public);
    let mut output = new_output(out.join(format!("{name}-public.jsonl")))?;
    for row in public {
        serde_json::to_writer(&mut output, &row)?;
        output.write_all(b"\n")?;
    }
    output.flush()?;
    write_json(out.join(format!("{name}-plan.json")), &plan)?;
    if name == "train" {
        write_json(out.join("train.json"), &training)?;
    }
    Ok(())
}

fn confirmation_seed(key: &[u8]) -> Result<u64> {
    let key = std::str::from_utf8(key)?.trim();
    if key.len() != 64 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("confirmation key must be 64 hexadecimal digits".into());
    }
    let mut seed: u64 = 0x5841_3500_434f_4e31;
    for chunk in key.as_bytes().chunks_exact(16) {
        let word = u64::from_str_radix(std::str::from_utf8(chunk)?, 16)?;
        seed = Rng::new(seed ^ word).next_u64();
    }
    Ok(seed)
}

pub fn run(args: Vec<OsString>) -> Result<()> {
    let Some(command) = args.first().and_then(|arg| arg.to_str()) else {
        return Err("usage: x15-data development OUTPUT | confirmation KEY DEV_INDEX OUTPUT".into());
    };
    match (command, &args[1..]) {
        ("development", [out]) => {
            let out = Path::new(out);
            fs::create_dir(out)?;
            let mut index = SplitIndex { schema: SCHEMA, canonical_keys: BTreeSet::new(), opaque_ids: BTreeSet::new() };
            split("train", &[(Stratum::Train, 512)], TRAIN_STREAM, out, &mut index)?;
            split("development", &[(Stratum::Matched, 64), (Stratum::Depth, 32), (Stratum::Topology, 32)],
                  DEV_STREAM, out, &mut index)?;
            write_json(out.join("split-index.json"), &index)?;
        }
        ("confirmation", [key, development, out]) => {
            let mut index: SplitIndex = read_json(development)?;
            if index.schema != SCHEMA || index.canonical_keys.len() != 1_280 || index.opaque_ids.len() != 1_920 {
                return Err("confirmation requires the complete development split index".into());
            }
            let seed = confirmation_seed(&fs::read(key)?)?;
            let out = Path::new(out);
            fs::create_dir(out)?;
            split("confirmation", &[(Stratum::Matched, 128), (Stratum::Depth, 64), (Stratum::Topology, 64)],
                  seed, out, &mut index)?;
            write_json(out.join("split-index.json"), &index)?;
        }
        _ => return Err("usage: x15-data development OUTPUT | confirmation KEY DEV_INDEX OUTPUT".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_key_ignores_relabeling_and_marks_direction() {
        let graph = Graph { vertices: 5, edges: vec![[0, 1], [1, 2], [1, 3]], source: 0, target: 2 };
        for seed in 0..20 {
            let (renamed, _) = project(&graph, &mut Rng::new(seed));
            assert_eq!(canonical_key(&graph), canonical_key(&renamed));
        }
        let reversed = Graph { source: graph.target, target: graph.source, ..graph.clone() };
        assert_ne!(canonical_key(&graph), canonical_key(&reversed));
    }

    #[test]
    fn construction_covers_all_distance_and_density_combinations() {
        for stratum in [Stratum::Matched, Stratum::Depth, Stratum::Topology] {
            let distances = if stratum == Stratum::Depth { 6..=12 } else { 2..=4 };
            let mut rng = Rng::new(43);
            for vertices in 16..=24 {
                for density in 0..DENSITIES.len() {
                    for distance in distances.clone() {
                        let root = (0..30).find_map(|_| build_root(stratum, vertices, density, distance, &mut rng))
                            .expect("feasible generation cell");
                        root.positive.validate().unwrap();
                        root.negative.validate().unwrap();
                        assert_eq!(shortest_path(&root.positive), Some(distance));
                        assert_eq!(shortest_path(&root.negative), None);
                        assert_eq!(degree_profile(&root.positive), degree_profile(&root.negative));
                    }
                }
            }
        }
    }
}
