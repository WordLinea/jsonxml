use jsonxml::{parse, stringify, xml};

#[test]
fn qualified_names_use_xml_whitespace_boundaries() -> jsonxml::Result<()> {
    let name = "p:a\u{1680}b";
    let input = format!(r#"<{name} {name}="ok" xmlns:p="urn:p"/>"#);
    let doc = xml::Document::parse(&input)?;
    let tree = doc.to_value();
    assert_eq!(xml::to_string(&tree)?, input);
    assert_eq!(doc.to_json()?, stringify(&tree)?);
    Ok(())
}

#[test]
fn long_attribute_names_survive_both_json_paths() -> jsonxml::Result<()> {
    for prefix in ["", "p:"] {
        // The 16-bit length boundary falls inside the last code point.
        let name = format!("{prefix}{}雪", "a".repeat(65534 - prefix.len()));
        let input = format!(r#"<r {name}="ok" xmlns:p="urn:p"/>"#);
        let doc = xml::Document::parse(&input)?;
        let tree = doc.to_value();
        assert!(xml::to_string(&tree)? == input);
        assert_eq!(doc.to_json()?, stringify(&tree)?);
    }
    Ok(())
}

#[test]
fn processing_instruction_data_must_be_a_string_when_present() -> jsonxml::Result<()> {
    let bad = parse(r##"[{"r":[{"#pi":{"name":"flag","value":false}}]}]"##)?;
    assert!(xml::to_string(&bad).is_err());
    let empty = parse(r##"[{"r":[{"#pi":{"name":"flag"}}]}]"##)?;
    assert_eq!(xml::to_string(&empty)?, "<r><?flag?></r>");
    Ok(())
}

#[test]
fn reject_invalid_processing_instructions_on_input() -> jsonxml::Result<()> {
    for input in [
        "<p><?XmL?></p>",
        "<?XML x?><p/>",
        "<p><?p:flag?></p>",
        "<p><?flag!data?></p>",
    ] {
        assert!(xml::Document::parse(input).is_err(), "{input}");
    }
    let xml = r#"<?xml version="1.0"?><p><?xml-stylesheet href="x"?><?flag?><!--<?XML?>--><![CDATA[<?XML?>]]></p>"#;
    let doc = xml::Document::parse(xml)?;
    assert_eq!(doc.to_json()?, stringify(&doc.to_value())?);
    Ok(())
}

#[test]
fn namespace_declarations_are_unambiguous() -> jsonxml::Result<()> {
    for input in [
        r#"<r xmlns="a" xmlns="b"/>"#,
        r#"<r xmlns="a"><x xmlns="a" xmlns="a"/></r>"#,
        r#"<r xmlns:xmlns="urn:reserved"/>"#,
        r#"<r xmlns:p=""/>"#,
        r#"<r xmlns:xml="http://www.w3.org/XML/1998/namespace" xmlns:xml="http://www.w3.org/XML/1998/namespace"/>"#,
    ] {
        assert!(xml::Document::parse(input).is_err(), "{input}");
    }
    let input = r#"<r xmlns="a"><x xmlns="" xmlns:p="urn:p" p:id=""/></r>"#;
    let doc = xml::Document::parse(input)?;
    assert_eq!(doc.to_json()?, stringify(&doc.to_value())?);
    assert_eq!(
        xml::from_str(&xml::to_string(&doc.to_value())?)?,
        doc.to_value()
    );
    Ok(())
}

#[test]
fn xmlns_as_a_local_attribute_name_keeps_its_prefix() -> jsonxml::Result<()> {
    let input = r#"<r xmlns:p="urn:p" xmlns="urn:root" p:xmlns="v&amp;x"><x p:xmlns="y">a<!--b--><?flag c?></x></r>"#;
    let expected = parse(
        r##"[{
        ":@":{"@_xmlns:p":"urn:p","@_xmlns":"urn:root","@_p:xmlns":"v&x"},
        "r":[{":@":{"@_p:xmlns":"y"},"x":[{"#text":"a"},{"#comment":"b"},{"#pi":{"name":"flag","value":"c"}}]}]
    }]"##,
    )?;
    let doc = xml::Document::parse(input)?;
    assert_eq!(doc.to_value(), expected);
    assert_eq!(doc.to_json()?, stringify(&expected)?);
    assert_eq!(xml::from_str(&xml::to_string(&expected)?)?, expected);
    assert!(xml::Document::parse(r#"<r p:xmlns="v"/>"#).is_err());
    for uri in [
        "http://www.w3.org/2000/xmlns/",
        "http://www.w3.org/XML/1998/namespace",
    ] {
        let input = format!(r#"<p q:xmlns="{uri}" xmlns:q="urn:q"/>"#);
        assert_eq!(xml::to_string(&xml::from_str(&input)?)?, input);
    }
    Ok(())
}

#[test]
fn xml_prefix_is_bound_for_element_names() -> jsonxml::Result<()> {
    let input = r#"<xml:note xml:lang="en"><xml:child/></xml:note>"#;
    let doc = xml::Document::parse(input)?;
    assert_eq!(doc.to_json()?, stringify(&doc.to_value())?);
    assert_eq!(xml::to_string(&doc.to_value())?, input);
    assert!(xml::Document::parse("<other:note/>").is_err());
    assert!(xml::Document::parse("<!DOCTYPE r><xml:note/>").is_err());
    assert!(xml::Document::parse("<!DOCTYPE r><r xmlns:q='u' q:xmlns='v'/>").is_err());
    Ok(())
}

#[test]
fn namespace_and_pi_checks_respect_the_xml_declaration() -> jsonxml::Result<()> {
    xml::Document::parse("<?xml\nversion='1.0'?><r/>")?;
    xml::Document::parse(r#"<?xml version="1.1"?><r xmlns:p="u"><x xmlns:p=""/></r>"#)?;
    assert!(xml::Document::parse("<r xmlns:p='u'><x xmlns:p=''/></r>").is_err());
    Ok(())
}
