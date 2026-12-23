//! Benchmark conversion, JSON serialization or validation in memory.
#![forbid(unsafe_code)]
use jsonxml::{Catalog, Result, Schema, Validator, Value, parse, stringify, xml};
use std::{
    env, fs,
    hint::black_box,
    io::{self, Read},
    time::Instant,
};

fn measure(name: &str, rounds: usize, mut run: impl FnMut()) {
    for _ in 0..5 {
        run()
    }
    let mut times = Vec::new();
    for _ in 0..rounds {
        let start = Instant::now();
        run();
        times.push(start.elapsed().as_secs_f64() * 1000.);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "{name}: n={rounds} p50_ms={:.6} p95_ms={:.6}",
        times[rounds / 2],
        times[(rounds * 95).div_ceil(100) - 1]
    );
}

fn conversion(input: &str) -> Result<()> {
    let doc = xml::Document::parse(input)?;
    let tree = doc.to_value();
    assert_eq!(doc.to_json()?, stringify(&tree)?);
    measure("parse", 31, || {
        black_box(xml::Document::parse(black_box(input)).unwrap());
    });
    measure("stringify", 31, || {
        black_box(black_box(&doc).to_json().unwrap());
    });
    measure("xml-to-json", 31, || {
        let doc = xml::Document::parse(black_box(input)).unwrap();
        black_box(doc.to_json().unwrap());
    });
    measure("editable-tree-stringify", 31, || {
        black_box(stringify(black_box(&tree)).unwrap());
    });
    Ok(())
}

fn serialization(input: &str) -> Result<()> {
    let tree = parse(input)?;
    let output = stringify(&tree)?;
    assert_eq!(parse(&output)?, tree);
    measure("stringify", 101, || {
        black_box(stringify(black_box(&tree)).unwrap());
    });
    measure("clone-string", 101, || {
        black_box(black_box(&output).clone());
    });
    println!("matches_input={}", output == input);
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    if args == ["--xml"] {
        return conversion(&input);
    }
    if args == ["--json"] {
        return serialization(&input);
    }
    let docs = input.lines().map(parse).collect::<Result<Vec<Value>>>()?;
    if docs.is_empty() {
        return Err("expected one valid JSON document per line".into());
    }
    let s = parse(&fs::read_to_string(
        args.first().ok_or("supply a schema path")?,
    )?)?;
    let start = Instant::now();
    let v = Validator::compile(&s)?;
    println!(
        "documents={} bytes={} compile_ms={:.3}",
        docs.len(),
        input.len(),
        start.elapsed().as_secs_f64() * 1000.
    );
    for (i, d) in docs.iter().enumerate() {
        v.validate(d)
            .map_err(|e| format!("document {}: {e}", i + 1))?;
    }
    measure("validate", 101, || {
        for d in black_box(&docs) {
            assert!(black_box(&v).is_valid(black_box(d)))
        }
    });
    measure("parse+validate", 51, || {
        for line in black_box(&input).lines() {
            assert!(v.is_valid(&parse(line).unwrap()))
        }
    });
    measure("stringify", 101, || {
        for d in black_box(&docs) {
            black_box(stringify(d).unwrap());
        }
    });
    let xmls = docs
        .iter()
        .map(xml::to_string)
        .collect::<Result<Vec<_>>>()?;
    measure("serialize", 101, || {
        for d in black_box(&docs) {
            black_box(xml::to_string(black_box(d)).unwrap());
        }
    });
    if args.len() >= 2 {
        let catalog = args
            .get(2)
            .map(Catalog::from_path)
            .transpose()?
            .unwrap_or_default();
        let start = Instant::now();
        let schema = Schema::from_path(&args[1], &catalog)?;
        println!(
            "xsd_ms={:.3} {:?}",
            start.elapsed().as_secs_f64() * 1000.,
            schema.projection()?.stats()
        );
        let start = Instant::now();
        let projection = schema.json_schema()?;
        println!("project_ms={:.3}", start.elapsed().as_secs_f64() * 1000.);
        let generated = Validator::compile(&projection)?;
        for (i, d) in docs.iter().enumerate() {
            generated
                .validate(d)
                .map_err(|e| format!("generated document {}: {e}", i + 1))?;
            schema
                .validate_xml(&xmls[i])
                .map_err(|e| format!("XML {}: {e}", i + 1))?;
            generated.validate(&xml::from_str(&xmls[i])?)?;
        }
        measure("generated", 101, || {
            for d in black_box(&docs) {
                assert!(generated.is_valid(d))
            }
        });
        measure("parse-xml+validate-xsd", 51, || {
            for d in black_box(&xmls) {
                schema.validate_xml(d).unwrap();
            }
        });
    }
    Ok(())
}
