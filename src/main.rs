#![forbid(unsafe_code)]
use jsonxml::{Catalog, Result, Schema, Validator, parse, stringify, xml};
use std::{
    env, fs,
    io::{self, BufRead, Read, Write},
    process::ExitCode,
};

const HELP: &str = "jsonxml schema FILE.xsd [catalog.json]
jsonxml validate FILE.xsd [catalog.json]   < document.xml
jsonxml check FILE.schema.json            < document.json
jsonxml filter FILE.schema.json           < documents.jsonl
jsonxml to-xml [FILE.xsd [catalog.json]]   < document.json
jsonxml to-json                           < document.xml
Use - instead of a catalog to resolve only relative file references.";

fn get_schema(args: &[String]) -> Result<Schema> {
    let catalog = args
        .get(2)
        .filter(|s| *s != "-")
        .map(Catalog::from_path)
        .transpose()?
        .unwrap_or_default();
    let schema = Schema::from_path(args.get(1).ok_or(HELP)?, &catalog)?;
    Ok(schema)
}
fn stdin() -> Result<String> {
    let mut bytes = vec![];
    io::stdin().read_to_end(&mut bytes)?;
    Ok(xml::decode(&bytes)?.into_owned())
}
fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let mut out = io::BufWriter::new(io::stdout().lock());
    match cmd {
        "to-json" => writeln!(out, "{}", xml::Document::parse(&stdin()?)?.to_json()?)?,
        "to-xml" => {
            let tree = parse(&stdin()?)?;
            let document = if args.len() > 1 {
                get_schema(&args)?.to_xml(&tree)?
            } else {
                xml::to_string(&tree)?
            };
            writeln!(out, "{document}")?
        }
        "schema" | "validate" => {
            let schema = get_schema(&args)?;
            if cmd == "schema" {
                let projection = schema.projection()?;
                eprintln!("{:?}", projection.stats());
                for note in projection.diagnostics() {
                    eprintln!("note: {note}")
                }
                writeln!(out, "{}", stringify(&projection.json_schema())?)?;
            } else {
                schema.validate_xml(&stdin()?)?;
            }
        }
        "check" | "filter" => {
            let v = Validator::compile(&parse(&fs::read_to_string(args.get(1).ok_or(HELP)?)?)?)?;
            if cmd == "filter" {
                for line in io::stdin().lock().split(b'\n') {
                    let accepted = std::str::from_utf8(&line?)
                        .is_ok_and(|s| parse(s).is_ok_and(|doc| v.is_valid(&doc)));
                    writeln!(out, "{accepted}")?;
                }
            } else {
                v.validate(&parse(&stdin()?)?)?;
            }
        }
        "help" | "-h" | "--help" => writeln!(out, "{HELP}")?,
        "-V" | "--version" => writeln!(
            out,
            "{} {}",
            env!("CARGO_PKG_NAME"),
            env!("CARGO_PKG_VERSION")
        )?,
        _ => return Err(HELP.into()),
    }
    out.flush()?;
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
