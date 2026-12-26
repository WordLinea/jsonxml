use jsonxml::{Validator, parse};

#[test]
fn local_references_require_well_formed_pointer_tokens() -> jsonxml::Result<()> {
    for reference in ["#/$defs/a~2", "#/$defs/a~", "#/allOf/00", "#/allOf/+0"] {
        let schema = parse(&format!(
            r##"{{"$defs":{{"a~2":true,"a~":true}},"allOf":[true],"$ref":"{reference}"}}"##
        ))?;
        assert!(Validator::compile(&schema).is_err(), "{reference}");
    }
    Validator::compile(&parse(
        r##"{"$defs":{"a~/b":true},"allOf":[{"$ref":"#/$defs/a~0~1b"}],"$ref":"#/allOf/0"}"##,
    )?)?;
    Ok(())
}

#[test]
fn cached_references_still_require_progress() -> jsonxml::Result<()> {
    // The alias is first compiled for a child. Reusing it on the parent
    // would evaluate the same schema on the same instance indefinitely.
    let schema = parse(
        r##"{
        "$defs": {"alias": {"$ref": "#"}},
        "allOf": [
            {"properties": {"item": {"$ref": "#/$defs/alias"}}},
            {"$ref": "#/$defs/alias"}
        ]
    }"##,
    )?;
    assert!(Validator::compile(&schema).is_err());
    Ok(())
}

#[test]
fn recursive_aliases_can_descend_to_children() -> jsonxml::Result<()> {
    let schema = parse(
        r##"{
        "$defs": {"alias": {"$ref": "#"}},
        "type": "object",
        "properties": {"item": {"$ref": "#/$defs/alias"}}
    }"##,
    )?;
    let validator = Validator::compile(&schema)?;
    assert!(validator.is_valid(&parse(r#"{"item":{"item":{}}}"#)?));
    assert!(!validator.is_valid(&parse(r#"{"item":{"item":false}}"#)?));
    Ok(())
}

#[test]
fn uri_fragments_are_decoded_once_before_pointer_tokens() -> jsonxml::Result<()> {
    // The literal percent spelling and the decoded key can name opposite rules.
    let schema = parse(
        r##"{
            "$defs":{"a b":false,"a%20b":true,"雪/":true,"a+b":true},
            "properties":{
                "space":{"$ref":"#/$defs/a%20b"},
                "percent":{"$ref":"#/$defs/a%2520b"},
                "unicode":{"$ref":"#%2f$defs/%E9%9B%AA%7E1"},
                "plus":{"$ref":"#/$defs/a+b"}
            }
        }"##,
    )?;
    let validator = Validator::compile(&schema)?;
    assert!(!validator.is_valid(&parse(r#"{"space":null}"#)?));
    assert!(validator.is_valid(&parse(r#"{"percent":null,"unicode":0,"plus":1}"#)?));

    for encoded in ["%", "%a", "%zz", "%FF", "%7E2"] {
        let bad = parse(&format!(
            r##"{{"$defs":{{"{encoded}":true}},"$ref":"#/$defs/{encoded}"}}"##
        ))?;
        assert!(Validator::compile(&bad).is_err(), "{encoded}");
    }
    Ok(())
}
