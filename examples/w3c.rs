//! Offline W3C XML Schema Test Suite runner. This calls the same native validator as the CLI.
#![forbid(unsafe_code)]
#[path = "w3c/score.rs"]
mod score;
use jsonxml::{Catalog, Result, Schema, Value, xml};
use roxmltree::{Document, Node};
use score::{Grade, Summary, csv};
use std::{
    collections::{BTreeSet, HashMap},
    env, fs,
    io::{self, Write},
    panic::catch_unwind,
    path::{Path, PathBuf},
};

const TS: &str = "http://www.w3.org/XML/2004/xml-schema-test-suite/";
const XL: &str = "http://www.w3.org/1999/xlink";
fn text(p: &Path) -> Result<String> {
    Ok(xml::decode(&fs::read(p)?)?.into_owned())
}
fn href(n: Node<'_, '_>) -> Result<String> {
    Ok(n.attribute((XL, "href"))
        .ok_or("missing xlink:href")?
        .to_owned())
}
fn children<'a, 'b>(node: Node<'a, 'b>, name: &'a str) -> impl Iterator<Item = Node<'a, 'b>> + 'a {
    node.children().filter(move |n| n.has_tag_name((TS, name)))
}
fn attr<'a>(node: Node<'a, '_>, name: &str) -> &'a str {
    node.attribute(name).unwrap_or("")
}
fn s(value: impl Into<String>) -> Value {
    Value::String(value.into())
}
fn map<const N: usize>(items: [(&str, Value); N]) -> Value {
    Value::Object(items.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
fn version(n: Node<'_, '_>) -> String {
    attr(n, "version")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn metadata(t: Node<'_, '_>) -> Value {
    let expected = children(t, "expected").map(|e| {
        map([
            ("version", s(version(e))),
            ("validity", s(attr(e, "validity"))),
        ])
    });
    let status = children(t, "current")
        .next()
        .and_then(|n| n.attribute("status"))
        .unwrap_or("unspecified");
    map([
        ("name", s(attr(t, "name"))),
        ("version", s(version(t))),
        ("current", s(status)),
        ("expected", Value::Array(expected.collect())),
        (
            "line",
            Value::Number(t.document().text_pos_at(t.range().start).row as f64),
        ),
    ])
}
struct Outcome {
    status: &'static str,
    detail: String,
}
impl Outcome {
    fn new(status: &'static str, detail: impl Into<String>) -> Self {
        Self {
            status,
            detail: detail.into(),
        }
    }
    fn rejected(err: Box<dyn std::error::Error + Send + Sync>) -> Self {
        let msg = err.to_string();
        // A file read or resolution error is not a validity decision.
        let status = if err.is::<io::Error>()
            || msg.contains("supply catalog entry")
            || msg.contains("No such file or directory")
        {
            "resolution"
        } else if err.is::<std::str::Utf8Error>()
            || err.is::<std::char::DecodeUtf16Error>()
            || msg.contains("truncated UTF-16")
        {
            "encoding"
        } else {
            "invalid"
        };
        Self::new(status, msg)
    }
}
fn compile(paths: &[PathBuf], catalog: &Catalog) -> (Option<Schema>, Outcome) {
    if let Some(p) = paths.iter().find(|p| !p.is_file()) {
        return (None, Outcome::new("missing", p.display().to_string()));
    }
    let result = catch_unwind(|| Schema::from_paths(paths, catalog));
    match result {
        Ok(Ok(schema)) => (Some(schema), Outcome::new("valid", "")),
        Ok(Err(e)) => (None, Outcome::rejected(e)),
        Err(_) => (None, Outcome::new("panic", "schema compiler panicked")),
    }
}
fn validate(schema: Option<&Schema>, path: &Path, root: &Path) -> Outcome {
    if !path.is_file() {
        return Outcome::new("missing", path.display().to_string());
    }
    let Some(schema) = schema else {
        return Outcome::new("blocked", "no compiled schema");
    };
    match catch_unwind(std::panic::AssertUnwindSafe(|| {
        schema.validate_local(path, root)
    })) {
        Ok(Ok(())) => Outcome::new("valid", ""),
        Ok(Err(e)) => Outcome::rejected(e),
        Err(_) => Outcome::new("panic", "instance validator panicked"),
    }
}
fn run_set(
    root: &Path,
    suite: &str,
    set: &str,
    catalog: &Catalog,
    out: &mut impl Write,
    sheet: &mut dyn Write,
    summary: &mut Summary,
) -> Result<usize> {
    let file = root.join(set);
    let home = file.parent().ok_or("missing test set directory")?;
    let data = text(&file)?;
    let tree = Document::parse(&data)?;
    let set_node = tree.root_element();
    let mut count = 0;
    for group in children(set_node, "testGroup") {
        let st = children(group, "schemaTest").next();
        let links = st
            .into_iter()
            .flat_map(|n| children(n, "schemaDocument"))
            .map(href)
            .collect::<Result<Vec<_>>>()?;
        let docs = links.iter().map(|p| home.join(p)).collect::<Vec<_>>();
        let (model, result) = compile(&docs, catalog);
        let multiple = docs.len() > 1;
        let files = Value::Array(links.iter().map(s).collect());
        for t in group
            .children()
            .filter(|n| n.has_tag_name((TS, "schemaTest")) || n.has_tag_name((TS, "instanceTest")))
        {
            let is_schema = t.has_tag_name((TS, "schemaTest"));
            let mut instance = String::new();
            let outcome;
            let actual = if is_schema {
                &result
            } else {
                instance = href(
                    children(t, "instanceDocument")
                        .next()
                        .ok_or("missing instanceDocument")?,
                )?;
                let path = home.join(&instance);
                outcome = validate(model.as_ref(), &path, root);
                &outcome
            };
            let mode = if multiple {
                "multi"
            } else if docs.is_empty() {
                "builtins"
            } else {
                "single"
            };
            let kind = if is_schema { "schema" } else { "instance" };
            let a = Grade::for_version(t, "1.0", actual.status);
            let b = Grade::for_version(t, "1.1", actual.status);
            if suite == "suite.xml" {
                summary.add(kind, a, b);
            }
            let clean = |s: &str| s.replace(root.to_string_lossy().as_ref(), ".");
            let detail = clean(&actual.detail);
            let prior = clean(&result.detail);
            let state = children(t, "current")
                .next()
                .map(|e| attr(e, "status"))
                .unwrap_or("unspecified");
            csv(
                sheet,
                &[
                    suite,
                    set,
                    attr(group, "name"),
                    attr(t, "name"),
                    kind,
                    state,
                    mode,
                    a.expected,
                    a.outcome,
                    b.expected,
                    b.outcome,
                    actual.status,
                    &links.join(" | "),
                    &instance,
                    &detail,
                    &prior,
                ],
            )?;
            let value = map([
                ("suite", s(suite)),
                ("set", s(set)),
                ("group", s(attr(group, "name"))),
                ("set_version", s(version(set_node))),
                ("group_version", s(version(group))),
                ("test", metadata(t)),
                ("kind", s(kind)),
                ("grade_10", s(a.outcome)),
                ("grade_11", s(b.outcome)),
                ("schemas", files.clone()),
                ("document", s(instance)),
                ("mode", s(mode)),
                ("schema_outcome", s(result.status)),
                ("actual", s(actual.status)),
                ("detail", s(detail)),
                ("schema_detail", s(prior)),
            ]);
            writeln!(out, "{}", value.stringify()?)?;
            count += 1
        }
    }
    out.flush()?;
    Ok(count)
}
fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let root = fs::canonicalize(
        args.next()
            .ok_or("usage: w3c PATH_TO_XSDTESTS [test set]")?,
    )?;
    let catalog = env::var_os("W3C_CATALOG")
        .map(Catalog::from_path)
        .transpose()?
        .unwrap_or_default();
    let only = args.next();
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut summary = Summary::default();
    let mut table: Box<dyn Write> = if let Some(path) = env::var_os("W3C_CSV") {
        Box::new(io::BufWriter::new(fs::File::create(path)?))
    } else {
        Box::new(io::sink())
    };
    csv(
        &mut table,
        &[
            "suite",
            "set",
            "group",
            "test",
            "kind",
            "status",
            "input_mode",
            "expected_10",
            "grade_10",
            "expected_11",
            "grade_11",
            "actual",
            "schemas",
            "instance",
            "detail",
            "schema_detail",
        ],
    )?;
    let mut seen = BTreeSet::new();
    let mut total = HashMap::new();
    for suite in ["suite.xml", "extra-suite.xml"] {
        let data = text(&root.join(suite))?;
        let tree = Document::parse(&data)?;
        for n in children(tree.root_element(), "testSetRef") {
            let link = href(n)?;
            if !seen.insert(link.clone()) || only.as_ref().is_some_and(|name| name != &link) {
                continue;
            }
            eprint!("{link} ");
            let count = run_set(
                &root,
                suite,
                &link,
                &catalog,
                &mut out,
                &mut table,
                &mut summary,
            )?;
            eprintln!("{count}");
            *total.entry(suite).or_insert(0usize) += count;
        }
    }
    if total.is_empty() {
        return Err("no matching test set".into());
    }
    eprintln!("{total:?}");
    table.flush()?;
    summary.print();
    Ok(())
}
