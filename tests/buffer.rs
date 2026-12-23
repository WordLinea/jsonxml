use jsonxml::{JsonBuffer, Value, parse, stringify, xml};

#[test]
fn borrowed_output_tracks_real_xml_edits() -> jsonxml::Result<()> {
    let tree = xml::from_str(r#"<p id="007">Fly <b>due</b> east.</p>"#)?;
    let mut doc = JsonBuffer::new(&tree)?;
    assert_eq!(doc.as_str(), stringify(&tree)?);
    let ptr = doc.as_str().as_ptr();
    doc.replace("/0/:@/@_id", &Value::String("008".into()))?;
    doc.replace_text("/0/p/2/#text", 1..5, "west")?;
    assert_eq!(
        xml::to_string(&parse(doc.as_str())?)?,
        r#"<p id="008">Fly <b>due</b> west.</p>"#
    );
    assert_eq!(doc.as_str().as_ptr(), ptr);
    let owned = doc.into_string();
    assert_eq!(owned.as_ptr(), ptr);
    Ok(())
}

#[test]
fn replace_subtrees_and_address_their_new_children() -> jsonxml::Result<()> {
    let mut doc = JsonBuffer::new(&parse(r#"{"z":2,"":[0,1],"a/b":null}"#)?)?;
    doc.replace("/a~1b", &parse(r#"{"~1":[0,"test"],"01":true}"#)?)?;
    doc.replace("/a~1b/~01/0", &Value::String("🍵".into()))?;
    doc.replace("/a~1b/01", &Value::Boolean(false))?;
    doc.replace("//1", &parse(r#"{"a":1}"#)?)?;
    doc.replace("/z", &Value::Null)?;
    assert_eq!(
        doc.as_str(),
        r#"{"":[0,{"a":1}],"a/b":{"01":false,"~1":["🍵","test"]},"z":null}"#
    );
    doc.replace("", &parse("[true]")?)?;
    doc.replace("/0", &Value::Null)?;
    assert_eq!(doc.as_str(), "[null]");
    Ok(())
}

#[test]
fn text_ranges_use_decoded_utf8_offsets() -> jsonxml::Result<()> {
    let mut doc = JsonBuffer::new(&parse(r#"["茶ab","end"]"#)?)?;
    doc.replace_text("/0", 3..4, "\"\n\\")?;
    assert_eq!(doc.as_str(), r#"["茶\"\n\\b","end"]"#);
    doc.replace_text("/0", 3..6, "😀")?;
    doc.replace_text("/0", 0..3, "")?;
    doc.replace_text("/1", 3..3, "\0")?;
    assert_eq!(doc.as_str(), r#"["😀b","end\u0000"]"#);
    doc.replace("", &Value::String("".into()))?;
    doc.replace_text("", 0..0, "hi")?;
    assert_eq!(doc.as_str(), r#""hi""#);
    Ok(())
}

#[test]
fn invalid_edits_leave_text_and_index_intact() -> jsonxml::Result<()> {
    let original = r#"{"a":["🦀","\n中"],"x":1}"#;
    let mut doc = JsonBuffer::new(&parse(original)?)?;
    for pointer in [
        "a", "/a/-", "/a/2", "/a/+0", "/a/01", "/a/", "/a/1/x", "/~2", "/x/0",
    ] {
        assert!(doc.replace(pointer, &Value::Null).is_err(), "{pointer}");
    }
    assert!(
        doc.replace("/a/1", &Value::Array(vec![Value::Number(f64::NAN)]))
            .is_err()
    );
    assert!(doc.replace_text("/a/0", 1..3, "").is_err());
    assert!(doc.replace_text("/a/1", 0..2, "").is_err());
    assert!(doc.replace_text("/x", 0..1, "2").is_err());
    assert_eq!(doc.as_str(), original);
    doc.replace("/x", &Value::Boolean(true))?;
    assert_eq!(doc.as_str(), r#"{"a":["🦀","\n中"],"x":true}"#);
    Ok(())
}

#[test]
fn changing_lengths_match_full_serialization_after_every_edit() -> jsonxml::Result<()> {
    let mut tree = Value::Array(vec![parse(r#"{"a":"x","nested":[1,2],"z":null}"#)?; 129]);
    let mut doc = JsonBuffer::new(&tree)?;
    for step in 0..512 {
        let i = step * 73 % 129;
        let val = Value::String("🐦\"\n".repeat(step % 17));
        doc.replace(&format!("/{i}/nested/0"), &val)?;
        tree[i]["nested"][0] = val;
        assert_eq!(doc.as_str(), stringify(&tree)?, "edit {step}");
    }
    Ok(())
}

#[test]
fn chunked_edits_preserve_utf8_and_untouched_storage() -> jsonxml::Result<()> {
    let mut tree = Value::Array(vec![
        Value::String("old".into()),
        Value::String("雪😀".repeat(50_000)),
        Value::String("end".into()),
    ]);
    let mut doc = JsonBuffer::new(&tree)?.into_chunked();
    assert!(doc.chunks().len() > 2);
    let tail = doc.chunks().last().unwrap().as_ptr();
    tree[0] = Value::String("a longer label".into());
    doc.replace("/0", &tree[0])?;
    assert_eq!(tail, doc.chunks().last().unwrap().as_ptr());

    assert!(doc.replace_text("/1", 1..7, "").is_err());
    assert_eq!(doc.chunks().collect::<String>(), stringify(&tree)?);
    doc.replace_text("/1", 70_000..210_000, "\n")?;
    tree[1] = Value::String(format!(
        "{}\n{}",
        "雪😀".repeat(10_000),
        "雪😀".repeat(20_000)
    ));
    assert_eq!(doc.chunks().collect::<String>(), stringify(&tree)?);

    // The edited string contains an escape and spans several chunks.
    doc.replace_text("/1", 70_000..70_001, "🌍")?;
    tree[1] = Value::String(format!(
        "{}🌍{}",
        "雪😀".repeat(10_000),
        "雪😀".repeat(20_000)
    ));
    doc.replace("/2", &Value::Null)?;
    tree[2] = Value::Null;
    assert_eq!(doc.chunks().collect::<String>(), stringify(&tree)?);
    doc.replace("", &Value::Boolean(true))?;
    assert!(doc.chunks().eq(["true"]));
    Ok(())
}

#[test]
fn chunked_growth_and_shrinking_match_contiguous_edits() -> jsonxml::Result<()> {
    let tree = Value::Array(vec![Value::String(String::new()); 17]);
    let mut flat = JsonBuffer::new(&tree)?;
    let mut chunks = JsonBuffer::new(&tree)?.into_chunked();
    for i in 0..60 {
        let path = format!("/{}", i * 7 % 17);
        let value = Value::String("a中".repeat([0, 16_384, 32_769, 100][i % 4]));
        flat.replace(&path, &value)?;
        chunks.replace(&path, &value)?;
        assert_eq!(chunks.chunks().collect::<String>(), flat.as_str());
    }
    Ok(())
}
