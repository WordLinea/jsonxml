use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn filter_isolates_bad_lines_and_continues() -> jsonxml::Result<()> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_jsonxml"))
        .args(["filter", "tests/data/any.schema.json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"null\r\n\xff\n\"\\u00 41\"\n\n[]")?;
    let output = child.wait_with_output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"true\nfalse\nfalse\nfalse\ntrue\n");
    Ok(())
}
