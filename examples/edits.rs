//! Rust side of benchmarks/edits.mjs. Each timed batch restores the input.
use jsonxml::{JsonBuffer, Result, Value, parse};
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

fn main() -> Result<()> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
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
