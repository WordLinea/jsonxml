use super::{Node, attr, children};
use jsonxml::Result;
use std::{collections::BTreeMap, io::Write};

#[derive(Clone, Copy)]
pub struct Grade {
    pub expected: &'static str,
    pub outcome: &'static str,
}
impl Grade {
    fn omitted(outcome: &'static str) -> Self {
        Self {
            expected: "",
            outcome,
        }
    }
    pub fn for_version(case: Node<'_, '_>, version: &str, actual: &'static str) -> Self {
        // Test, group and set select processors with OR. A single expected
        // outcome may require the conjunction of several features.
        for n in case.ancestors().filter(Node::is_element) {
            let tokens = attr(n, "version").trim();
            if !tokens.is_empty() && !tokens.split_whitespace().any(|s| s == version) {
                return Self::omitted(
                    if tokens
                        .split_whitespace()
                        .any(|s| matches!(s, "1.0" | "1.1"))
                    {
                        "other-version"
                    } else {
                        "feature"
                    },
                );
            }
        }
        let mut choices = children(case, "expected")
            .filter(|e| attr(*e, "version").split_whitespace().all(|s| s == version));
        let expected = match choices.next().map(|n| attr(n, "validity")) {
            Some("valid") => "valid",
            Some("invalid") => "invalid",
            _ => return Self::omitted("no-binary-expectation"),
        };
        if choices.next().is_some() {
            return Self::omitted("conflict");
        }
        let state = children(case, "current").next().map(|n| attr(n, "status"));
        let outcome = if matches!(state, Some("accepted" | "stable")) {
            match actual {
                "valid" if expected == "invalid" => "false-accept",
                "invalid" if expected == "valid" => "false-reject",
                "valid" | "invalid" => "agree",
                _ => actual,
            }
        } else {
            "other-status"
        };
        Self { expected, outcome }
    }
    fn scored(self) -> bool {
        !self.expected.is_empty() && self.outcome != "other-status"
    }
}

#[derive(Default)]
struct Tally {
    agree: usize,
    accepted: usize,
    rejected: usize,
    unresolved: usize,
}
impl Tally {
    fn add(&mut self, g: Grade) {
        if !g.scored() {
            return;
        }
        match g.outcome {
            "agree" => self.agree += 1,
            "false-accept" => self.accepted += 1,
            "false-reject" => self.rejected += 1,
            _ => self.unresolved += 1,
        }
    }
}
#[derive(Default)]
pub struct Summary(BTreeMap<(&'static str, &'static str), Tally>);
impl Summary {
    pub fn add(&mut self, kind: &'static str, a: Grade, b: Grade) {
        for k in [kind, "total"] {
            self.0.entry(("1.0", k)).or_default().add(a);
            self.0.entry(("1.1", k)).or_default().add(b);
            if a.outcome == "other-version" {
                self.0.entry(("1.1-only", k)).or_default().add(b);
            }
        }
    }
    pub fn print(&self) {
        eprintln!("main suite: stable + accepted with one binary expectation");
        eprintln!("profile\tkind\teligible\tagree\tfalse_accept\tfalse_reject\tunresolved");
        for ((profile, k), v) in &self.0 {
            let n = v.agree + v.accepted + v.rejected + v.unresolved;
            eprintln!(
                "{profile}\t{k}\t{n}\t{}\t{}\t{}\t{}",
                v.agree, v.accepted, v.rejected, v.unresolved
            );
        }
    }
}
pub fn csv(out: &mut dyn Write, values: &[&str]) -> Result<()> {
    for (i, value) in values.iter().enumerate() {
        if i != 0 {
            write!(out, ",")?
        }
        let text = value.replace('"', "\"\"").replace(['\r', '\n'], " ");
        let prefix = if text.starts_with(['=', '+', '-', '@', '\t']) {
            "'"
        } else {
            ""
        };
        write!(out, "\"{prefix}{text}\"")?;
    }
    writeln!(out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn score(body: &str, profile: &str, actual: &'static str) -> Grade {
        let xml = format!(
            r#"<testSet xmlns="{}"><testGroup version="1.0 1.1"><schemaTest>{body}</schemaTest></testGroup></testSet>"#,
            crate::TS
        );
        let doc = roxmltree::Document::parse(&xml).unwrap();
        Grade::for_version(
            doc.descendants()
                .find(|n| n.has_tag_name((crate::TS, "schemaTest")))
                .unwrap(),
            profile,
            actual,
        )
    }
    #[test]
    fn same_actual_different_expectation() {
        let t = r#"<expected version="1.0" validity="invalid"/><expected version="1.1" validity="valid"/><current status="accepted"/>"#;
        assert_eq!(score(t, "1.0", "valid").outcome, "false-accept");
        assert_eq!(score(t, "1.1", "valid").outcome, "agree");
        assert_eq!(score(t, "1.0", "blocked").outcome, "blocked");
    }
    #[test]
    fn exclusions() {
        assert!(
            !score(
                r#"<expected validity="valid"/><current status="queried"/>"#,
                "1.0",
                "valid"
            )
            .scored()
        );
        assert!(!score(r#"<expected validity="invalid" version="1.1 full-xpath-in-CTA"/><current status="stable"/>"#,"1.1","invalid").scored());
        assert!(!score(r#"<expected validity="valid"/><expected version="1.0" validity="invalid"/><current status="stable"/>"#,"1.0","invalid").scored());
    }
}
