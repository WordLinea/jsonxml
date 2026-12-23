//! Rust side of the editing benchmarks. Each timed batch restores the input.
use jsonxml::{JsonBuffer, Result, Value, parse, xml};
use std::{
    hint::black_box,
    io::{self, Read},
    time::Instant,
};

fn measure(name: &str, count: usize, mut run: impl FnMut()) {
    let mut samples = Vec::new();
    for round in 0..36 {
        let start = Instant::now();
        run();
        let us = start.elapsed().as_secs_f64() * 1e6 / count as f64;
        if round >= 5 {
            samples.push(us);
        }
    }
    samples.sort_by(f64::total_cmp);
    println!("{name} {:.4} {:.4}", samples[15], samples[29]);
}

// Generate a manifest from newline-delimited file paths outside the timed process.
fn corpus(paths: &str) -> Result<()> {
    let mut rows = Vec::new();
    for path in paths.lines() {
        let bytes = std::fs::read(path)?;
        let Ok(input) = xml::decode(&bytes) else {
            continue;
        };
        let Ok(doc) = xml::Document::parse(&input) else {
            continue;
        };
        let name = Value::String(format!("file-{path}")).stringify()?;
        rows.push((name, doc.to_json()?));
    }
    if rows.is_empty() {
        return Err("expected at least one XML document".into());
    }
    let last = rows.len() - 1;
    let mut cases = Vec::new();
    for (name, i) in [
        ("first", 0),
        ("middle", rows.len() / 2),
        ("last", last),
        ("same-size", 0),
    ] {
        let old = &rows[i].0;
        let prefix = if name == "same-size" {
            "edit-"
        } else {
            "updated-file-"
        };
        let new = old.replacen("file-", prefix, 1);
        cases.push(format!(r#"["{name}","/{i}/name",{old},{new}]"#));
    }
    println!("[{}]", cases.join(","));
    let mut source = String::from("[");
    for (i, (name, tree)) in rows.into_iter().enumerate() {
        if i > 0 {
            source.push(',');
        }
        source.push_str(&format!(r#"{{"name":{name},"tree":{tree}}}"#));
    }
    source.push(']');
    eprintln!("corpus {} rows {} bytes", last + 1, source.len());
    print!("{source}");
    Ok(())
}

// Consume the input directly. The full editing benchmark retains a separate
// reference copy so it can check every byte after changes and reversals.
fn open(sweep: Option<usize>) -> Result<()> {
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    input.clear();
    io::stdin().read_to_string(&mut input)?;
    let ptr = input.as_ptr();
    let start = Instant::now();
    let mut doc = JsonBuffer::from_json(input)?;
    println!("build_ms {:.2}", start.elapsed().as_secs_f64() * 1000.0);
    assert_eq!(black_box(doc.as_str()).as_ptr(), ptr);
    if let Some(count) = sweep {
        let label = Value::String("edit-00000000".into());
        let start = Instant::now();
        for i in 0..count {
            doc.replace(&format!("/{i}/name"), &label)?;
        }
        println!("sweep_ms {:.2}", start.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(doc.as_str().matches("edit-00000000").count(), count);
    }
    Ok(())
}

fn large(input: &str, direct: bool) -> Result<()> {
    let (header, source) = input.split_once('\n').ok_or("missing edit list")?;
    let cases = parse(header)?;
    let cases = cases
        .get::<Vec<Value>>()
        .ok_or("expected an array of edits")?;
    let prepared = Instant::now();
    let (mut doc, build) = if direct {
        let input = source.to_owned();
        let start = Instant::now();
        (JsonBuffer::from_json(input)?, start.elapsed())
    } else {
        let tree = parse(source)?;
        let start = Instant::now();
        (JsonBuffer::new(&tree)?, start.elapsed())
    };
    println!("build_ms {:.2}", build.as_secs_f64() * 1000.0);
    println!("ready_ms {:.2}", prepared.elapsed().as_secs_f64() * 1000.0);
    assert!(doc.as_str() == source);

    for case in cases {
        let name = case[0].get::<String>().unwrap();
        let path = case[1].get::<String>().unwrap();
        let (old, new) = (&case[2], &case[3]);
        // Each label occurs exactly once in the generated input.
        let (prefix, suffix) = source.split_once(&old.stringify()?).unwrap();
        let cold = Instant::now();
        doc.replace(path, new)?;
        println!("{name}-cold_us {:.2}", cold.elapsed().as_secs_f64() * 1e6);
        let changed = doc
            .as_str()
            .strip_prefix(prefix)
            .and_then(|s| s.strip_suffix(suffix));
        assert_eq!(changed, Some(new.stringify()?.as_str()));
        doc.replace(path, old)?;
        assert!(doc.as_str() == source);
        for copy in [false, true] {
            let mode = if copy { "copy" } else { "borrow" };
            measure(&format!("{name}-{mode}"), 2, || {
                for value in [new, old] {
                    doc.replace(path, black_box(value)).unwrap();
                    if copy {
                        black_box(doc.as_str().to_owned());
                    } else {
                        black_box(doc.as_str());
                    }
                }
            });
        }
    }
    let start = Instant::now();
    let mut chunks = doc.into_chunked();
    println!("split_ms {:.2}", start.elapsed().as_secs_f64() * 1000.0);
    for case in cases {
        let name = case[0].get::<String>().unwrap();
        let path = case[1].get::<String>().unwrap();
        let (old, new) = (&case[2], &case[3]);
        chunks.replace(path, new)?;
        let (prefix, suffix) = source.split_once(&old.stringify()?).unwrap();
        let encoded = new.stringify()?;
        let expected = [prefix, &encoded, suffix].into_iter().flat_map(str::bytes);
        assert!(chunks.chunks().flat_map(str::bytes).eq(expected));
        chunks.replace(path, old)?;
        assert!(chunks.chunks().flat_map(str::bytes).eq(source.bytes()));
        measure(&format!("{name}-chunks"), 2, || {
            for value in [new, old] {
                chunks.replace(path, black_box(value)).unwrap();
                for part in chunks.chunks() {
                    black_box(part);
                }
            }
        });
    }
    Ok(())
}

fn main() -> Result<()> {
    let mode = std::env::args().nth(1);
    if mode.as_deref() == Some("--open") {
        return open(std::env::args().nth(2).map(|s| s.parse()).transpose()?);
    }
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    match mode.as_deref() {
        Some("--large") => return large(&input, false),
        Some("--large-json") => return large(&input, true),
        Some("--corpus") => return corpus(&input),
        _ => {}
    }
    let request = parse(&input)?;
    let tree = &request["tree"];
    let changes = request["edits"].get::<Vec<Value>>().unwrap();
    let mut doc = JsonBuffer::new(tree)?;
    let apply = |doc: &mut JsonBuffer, change: &Value| {
        let path = change[0].get::<String>().unwrap();
        if let Some(&i) = change[2].get::<f64>() {
            let start = i as usize;
            doc.replace_text(path, start..start + 1, change[1].get::<String>().unwrap())
        } else {
            doc.replace(path, &change[1])
        }
    };
    for change in changes {
        apply(&mut doc, change)?;
        println!("{}", doc.as_str());
    }
    measure("build", 1, || {
        black_box(JsonBuffer::new(black_box(tree)).unwrap());
    });
    let replay = |doc: &mut JsonBuffer| {
        for change in changes {
            apply(doc, black_box(change)).unwrap();
            black_box(doc.as_str());
        }
    };
    measure("session", changes.len(), || {
        let mut fresh = JsonBuffer::new(black_box(tree)).unwrap();
        replay(&mut fresh);
    });
    measure("borrow", changes.len(), || replay(&mut doc));
    measure("copy", changes.len(), || {
        for change in changes {
            apply(&mut doc, black_box(change)).unwrap();
            black_box(doc.as_str().to_owned());
        }
    });
    Ok(())
}
