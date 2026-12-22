//! Independent examples for the XML and JSON validation boundaries.
use jsonxml::{Catalog, Schema, Validator, xml};
use std::path::Path;

fn grammar(body: &str) -> Schema {
    Schema::compile(&format!(
        r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">{body}</xs:schema>"#
    ))
    .unwrap()
}
#[test]
fn assertion_sees_typed_attributes() {
    let s = grammar(
        r#"<xs:element name="window"><xs:complexType>
        <xs:attribute name="start" type="xs:integer" use="required"/>
        <xs:attribute name="end" type="xs:integer" use="required"/>
        <xs:assert test="@start le @end"/>
    </xs:complexType></xs:element>"#,
    );
    s.validate_xml("<window start='9' end='10'/>").unwrap();
    let bad = xml::from_str("<window start='10' end='9'/>").unwrap();
    let shape = Validator::compile(&s.json_schema().unwrap()).unwrap();
    shape.validate(&bad).unwrap();
    assert!(s.to_xml(&bad).is_err());
}
#[test]
fn alternative_types_are_dispatched_on_xml() {
    let s = grammar(
        r#"
    <xs:complexType name="Ground">
       <xs:attribute name="air" type="xs:boolean"/>
    </xs:complexType>
    <xs:complexType name="Air"><xs:complexContent><xs:extension base="Ground">
       <xs:attribute name="flight" type="xs:string" use="required"/>
    </xs:extension></xs:complexContent></xs:complexType>
    <xs:element name="booking" type="Ground">
        <xs:alternative test="@air = 'true'" type="Air"/>
    </xs:element>"#,
    );
    s.validate_xml("<booking/>").unwrap();
    let good = "<booking air='true' flight='ABC'/>";
    s.validate_xml(good).unwrap();
    Validator::compile(&s.json_schema().unwrap())
        .unwrap()
        .validate(&xml::from_str(good).unwrap())
        .unwrap();
    assert!(s.validate_xml("<booking air='true'/>").is_err());
    assert!(s.validate_xml("<booking flight='ABC'/>").is_err());
}
#[test]
fn open_content_preserves_required_elements() {
    let s = grammar(
        r#"<xs:element name="r"><xs:complexType>
    <xs:openContent mode="interleave"><xs:any namespace='##other' processContents="lax"/></xs:openContent>
    <xs:sequence><xs:element name="name" type="xs:string"/></xs:sequence>
    </xs:complexType></xs:element>"#,
    );
    let good = "<r xmlns:e='urn:foreign'><e:meta/><name>Blue</name></r>";
    s.validate_xml(good).unwrap();
    Validator::compile(&s.json_schema().unwrap())
        .unwrap()
        .validate(&xml::from_str(good).unwrap())
        .unwrap();
    assert!(
        s.validate_xml("<r xmlns:e='urn:foreign'><e:meta/></r>")
            .is_err()
    );
    assert!(s.validate_xml("<r><meta/><name>Blue</name></r>").is_err());
}
#[test]
fn decimal_digits_and_temporal_facets_are_typed() {
    let s = grammar(
        r#"
      <xs:element name="amount"><xs:simpleType><xs:restriction base="xs:decimal">
        <xs:fractionDigits value="2"/><xs:totalDigits value="5"/>
      </xs:restriction></xs:simpleType></xs:element>
      <xs:element name="when"><xs:simpleType><xs:restriction base="xs:dateTimeStamp">
        <xs:minInclusive value="2024-03-01T00:00:00Z"/>
      </xs:restriction></xs:simpleType></xs:element>
      <xs:element name="duration"><xs:simpleType><xs:restriction base="xs:dayTimeDuration">
        <xs:maxExclusive value="P1D"/>
      </xs:restriction></xs:simpleType></xs:element>"#,
    );
    for good in [
        "<amount>00123.450</amount>",
        "<when>2024-02-29T23:00:00-01:00</when>",
        "<duration>PT23H59M</duration>",
    ] {
        s.validate_xml(good).unwrap()
    }
    for bad in [
        "<amount>1234.56</amount>",
        "<amount>0.001</amount>",
        "<when>2024-03-01T00:00:00</when>",
        "<duration>PT24H</duration>",
    ] {
        assert!(s.validate_xml(bad).is_err(), "{bad}");
    }
}
#[test]
fn restricted_pattern_and_identity_bindings() {
    let s = grammar(
        r#"<xs:element name="inventory"><xs:complexType>
    <xs:sequence>
      <xs:element name="sku" maxOccurs="unbounded"><xs:simpleType><xs:restriction base="xs:string">
        <xs:pattern value="[A-Z-[IO]]+"/></xs:restriction></xs:simpleType></xs:element>
      <xs:element name="ref" type="xs:string"/>
    </xs:sequence></xs:complexType>
    <xs:key name="K"><xs:selector xpath="sku"/><xs:field xpath="."/></xs:key>
    <xs:keyref name="R" refer="K"><xs:selector xpath="ref"/><xs:field xpath="."/></xs:keyref>
    </xs:element>"#,
    );
    s.validate_xml("<inventory><sku>AZ</sku><ref>AZ</ref></inventory>")
        .unwrap();
    for bad in [
        "<sku>IO</sku><ref>IO</ref>",
        "<sku>AZ</sku><ref>AB</ref>",
        "<sku>AZ</sku><sku>AZ</sku><ref>AZ</ref>",
    ] {
        assert!(
            s.validate_xml(&format!("<inventory>{bad}</inventory>"))
                .is_err()
        );
    }
}
#[test]
fn conditional_inclusion_and_default_attribute_group() {
    let s=Schema::compile(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:vc="http://www.w3.org/2007/XMLSchema-versioning" defaultAttributes="tracking">
    <xs:attributeGroup name="tracking"><xs:attribute name="rev" type="xs:int" use="required"/></xs:attributeGroup>
    <xs:element name="order" vc:maxVersion="1.1" type="xs:string"/>
    <xs:element name="order" vc:minVersion="1.1"><xs:complexType/></xs:element>
    <xs:element name="anonymous"><xs:complexType defaultAttributesApply="false"/></xs:element>
    </xs:schema>"#).unwrap();
    let v = Validator::compile(&s.json_schema().unwrap()).unwrap();
    for (text, expected) in [
        ("<order rev='3'/>", true),
        ("<order/>", false),
        ("<anonymous/>", true),
    ] {
        assert_eq!(s.validate_xml(text).is_ok(), expected);
        assert_eq!(v.is_valid(&xml::from_str(text).unwrap()), expected);
    }
}
#[test]
fn overrides_replace_supplied_dependencies() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let main = folder.join("revised.xsd");
    let catalog = Catalog::new();
    let one = Schema::from_path(&main, &catalog).unwrap();
    let set = Schema::from_paths(&[main, folder.join("terms.xsd")], &catalog).unwrap();
    for s in [&one, &set] {
        s.validate_xml("<record revision='7'/>").unwrap();
        assert!(s.validate_xml("<record revision='legacy'/>").is_err());
    }
    let v = Validator::compile(&one.json_schema().unwrap()).unwrap();
    assert!(v.is_valid(&xml::from_str("<record revision='7'/>").unwrap()));
}
#[test]
fn local_hints_require_an_explicit_collection() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let anonymous = Schema::from_paths(&[] as &[&Path], &Catalog::new()).unwrap();
    let doc = dir.join("hinted.xml");
    assert!(
        anonymous
            .validate_xml(&std::fs::read_to_string(&doc).unwrap())
            .is_err()
    );
    anonymous.validate_local(&doc, &dir).unwrap();
    assert!(
        anonymous
            .validate_local(&doc, dir.join("terms.xsd"))
            .is_err()
    );
}
#[test]
fn invalid_schema_never_compiles_to_permissive_rules() {
    for source in [
        r#"<xs:complexType name="A" abstract="maybe"/>"#,
        r#"<xs:element name="id"><xs:simpleType><xs:restriction base="xs:string"><xs:pattern value="["/></xs:restriction></xs:simpleType></xs:element>"#,
        r#"<xs:simpleType name="limit"><xs:restriction base="xs:decimal"><xs:totalDigits value="0"/></xs:restriction></xs:simpleType>"#,
        r#"<xs:complexType name="T"><xs:assert test="1 eq"/></xs:complexType>"#,
    ] {
        assert!(
            Schema::compile(&format!(
                r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">{source}</xs:schema>"#
            ))
            .is_err(),
            "{source}"
        );
    }
}
