use jsonxml::{JsonBuffer, Value, parse, stringify};

#[test]
fn unicode_escapes_require_four_consecutive_hex_digits() -> jsonxml::Result<()> {
    for input in [r#""\u00 41""#, r#"{"\u 0041":1}"#, r#""\\\u00 41""#] {
        assert!(parse(input).is_err(), "{input}");
        assert!(JsonBuffer::from_json(input.into()).is_err(), "{input}");
    }
    assert_eq!(
        parse(r#""\\u00 41\u0041""#)?,
        Value::String(r"\u00 41A".into())
    );
    Ok(())
}

#[test]
fn edit_pointers_treat_percent_signs_literally() -> jsonxml::Result<()> {
    let mut doc = JsonBuffer::from_json(r#"{"a b":1,"a%20b":2}"#.into())?;
    doc.replace("/a%20b", &Value::Null)?;
    assert_eq!(doc.as_str(), r#"{"a b":1,"a%20b":null}"#);
    Ok(())
}

#[test]
fn owned_input_keeps_its_allocation_and_untouched_tokens() -> jsonxml::Result<()> {
    let source = String::from(" \n{ \"z\": 1.20e+4, \"a\" : [ 0, -0, 123456789012345678901 ] }\t");
    let ptr = source.as_ptr();
    let mut doc = JsonBuffer::from_json(source)?;
    assert_eq!(ptr, doc.as_str().as_ptr());
    doc.replace("/a/0", &Value::Null)?;
    doc.replace("/a/1", &Value::Boolean(false))?;
    assert_eq!(
        doc.as_str(),
        r#"{ "z": 1.20e+4, "a" : [ null, false, 123456789012345678901 ] }"#
    );
    Ok(())
}

#[test]
fn escaped_keys_and_decoded_text_offsets() -> jsonxml::Result<()> {
    let mut doc = JsonBuffer::from_json(
        r#"{"\u0061\/b":{"\u007e":"\uD83D\uDE00\u8336\\\"\n"},"":0}"#.into(),
    )?;
    assert!(doc.replace_text("/a~1b/~0", 1..3, "").is_err());
    doc.replace_text("/a~1b/~0", 4..7, "tea")?;
    doc.replace("/", &Value::Null)?;
    assert_eq!(
        doc.as_str(),
        r#"{"\u0061\/b":{"\u007e":"😀tea\\\"\n"},"":null}"#
    );
    Ok(())
}

#[test]
fn repeated_keys_address_the_last_value_like_parse() -> jsonxml::Result<()> {
    let mut doc = JsonBuffer::from_json(r#"{"a":false,"\u0061":1}"#.into())?;
    doc.replace("/a", &Value::Null)?;
    assert_eq!(doc.as_str(), r#"{"a":false,"\u0061":null}"#);
    Ok(())
}

#[test]
fn revisiting_rows_after_eviction_preserves_offsets_and_edits() -> jsonxml::Result<()> {
    let mut tree = Value::Array(vec![parse(r#"{"foo":[0,1],"id":1}"#)?; 257]);
    let mut raw = JsonBuffer::from_json(stringify(&tree)?)?;
    let mut typed = JsonBuffer::new(&tree)?;
    for pass in 0..4 {
        for n in 0..257 {
            let i = (n * 181) % 257;
            let path = format!("/{i}/foo/1");
            let value = Value::String("茶".repeat((i + pass) % 200));
            raw.replace(&path, &value)?;
            typed.replace(&path, &value)?;
            tree[i]["foo"][1] = value;
        }
        let expected = stringify(&tree)?;
        assert!(raw.as_str() == expected);
        assert!(typed.as_str() == expected);
    }
    Ok(())
}

#[test]
fn validation_and_editing_handle_delimiters_across_blocks() -> jsonxml::Result<()> {
    for n in 0..65 {
        let value = Value::String(format!("{}🌏\n\"\\\0", "x".repeat(n)));
        let mut doc = JsonBuffer::from_json(stringify(&value)?)?;
        doc.replace_text("", n..n + 4, "earth")?;
        assert_eq!(
            parse(doc.as_str())?,
            Value::String(format!("{}earth\n\"\\\0", "x".repeat(n)))
        );
    }
    Ok(())
}

#[test]
fn typed_scalars_preserve_number_spelling_and_errors() -> jsonxml::Result<()> {
    for n in [
        0.0,
        -0.0,
        -123.0,
        1.25,
        9_007_199_254_740_991.0,
        1e20,
        f64::MAX,
    ] {
        let v = Value::Number(n);
        assert_eq!(JsonBuffer::new(&v)?.as_str(), v.stringify()?);
    }
    for n in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        assert!(JsonBuffer::new(&Value::Number(n)).is_err());
    }
    Ok(())
}

#[test]
fn first_access_across_chunks_and_later_resizes_match_full_output() -> jsonxml::Result<()> {
    let row = parse(r#"{"id":"007","items":[0,{},{"label":"茶"}]}"#)?;
    let mut tree = Value::Array(vec![row; 3001]);
    let mut chunks = JsonBuffer::from_json(stringify(&tree)?)?.into_chunked();
    for i in [3000, 0, 1560, 20, 2999, 0, 3000] {
        let key = format!("/{i}/items/2/label");
        let label = Value::String(format!("record {i}"));
        chunks.replace(&key, &label)?;
        tree[i]["items"][2]["label"] = label;
        assert_eq!(chunks.chunks().collect::<String>(), stringify(&tree)?);
    }
    Ok(())
}

#[test]
fn invalid_deferred_members_fail_at_open() {
    for text in [
        "",
        " \n",
        "{",
        "[1,]",
        "{1:2}",
        r#"{"a":0,}"#,
        r#"{"x" 2}"#,
        "true false",
        "[1 2]",
        "01",
        "1.",
        "-",
        "-.5",
        "1e+",
        "+0",
        "NaN",
        "\u{00a0}0",
        r#""abc"#,
        "\"a\nb\"",
        r#""\x""#,
        r#""\u+012""#,
        r#""\u00 1""#,
        r#""\uD800""#,
        r#""\uDC00""#,
        r#""\uD800\u0041""#,
        r#"[{"a":{"b":[0, {"k":"\uD800"}]}}]"#,
    ] {
        assert!(JsonBuffer::from_json(text.into()).is_err(), "{text:?}");
    }
}

#[test]
fn scalar_roots_and_depth_limit() -> jsonxml::Result<()> {
    for input in [
        "false",
        "true",
        "null",
        "-1.2E-03",
        "0e+2",
        r#""🦀""#,
        "{}",
        "[]",
    ] {
        let mut doc = JsonBuffer::from_json(input.into())?;
        assert_eq!(doc.as_str(), input);
        doc.replace("", &Value::Boolean(true))?;
        assert_eq!(doc.as_str(), "true");
    }
    let nested = |n| format!("{}0{}", "[".repeat(n), "]".repeat(n));
    let mut doc = JsonBuffer::from_json(nested(256))?;
    doc.replace(&"/0".repeat(256), &Value::Null)?;
    assert_eq!(doc.as_str(), nested(256).replace('0', "null"));
    assert!(JsonBuffer::from_json(nested(257)).is_err());
    Ok(())
}
