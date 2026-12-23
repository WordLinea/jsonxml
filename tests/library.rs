use jsonxml::{Catalog, Schema, Validator, Value, parse, stringify, xml};
const S: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:t="urn:orders" targetNamespace="urn:orders" elementFormDefault="qualified">
 <xs:simpleType name="State"><xs:restriction base="xs:token"><xs:enumeration value="new"/><xs:enumeration value="sent"/></xs:restriction></xs:simpleType>
 <xs:complexType name="Line" mixed="true">
  <xs:choice maxOccurs="unbounded" minOccurs="0">
   <xs:element name="unit" type="xs:string"/><xs:element name="part" type="t:Line"/>
  </xs:choice>
  <xs:attribute name="id" type="xs:NCName" use="required"/>
 </xs:complexType>
 <xs:element name="shipment">
  <xs:complexType><xs:sequence>
   <xs:element name="state" type="t:State"/><xs:element name="line" type="t:Line" maxOccurs="unbounded"/>
   <xs:element name="signature" type="xs:string" minOccurs="0"/>
  </xs:sequence></xs:complexType>
 </xs:element>
</xs:schema>"#;
const VALID: &str = r#"<shipment xmlns="urn:orders"><state>new</state><line id="r">once <unit>kg</unit> twice <part id="p">tea</part> again</line></shipment>"#;
fn valid(schema: &str, instance: &str) -> bool {
    Validator::compile(&parse(schema).unwrap())
        .unwrap()
        .is_valid(&parse(instance).unwrap())
}
#[test]
fn ids_can_repeat_for_one_owner_but_not_for_two_owners() {
    let schema = Schema::compile(
        r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
      <xs:simpleType name="Key"><xs:restriction base="xs:ID"/></xs:simpleType>
      <xs:element name="inventory"><xs:complexType>
        <xs:sequence><xs:element name="entry" type="Key" maxOccurs="unbounded"/>
          <xs:element name="bin"><xs:complexType><xs:attribute name="id" type="Key"/></xs:complexType></xs:element>
        </xs:sequence>
        <xs:attribute name="id" type="xs:ID"/>
      </xs:complexType></xs:element></xs:schema>"#,
    )
    .unwrap();
    let good = "<inventory id='a'><entry>b</entry><entry>c</entry><bin id='d'/></inventory>";
    schema.validate_xml(good).unwrap();
    // An ID-typed child and a parent attribute identify the same parent.
    schema.validate_xml(&good.replace(">c<", "> a <")).unwrap();
    assert!(
        schema
            .validate_xml(&good.replace("id='d'", "id=' b '"))
            .is_err()
    );
    schema.to_xml(&xml::from_str(good).unwrap()).unwrap();
}
#[test]
fn recursive_mixed_types() {
    let s = Schema::compile(S).unwrap();
    let input = xml::from_str(VALID).unwrap();
    assert_eq!(xml::to_string(&input).unwrap(), VALID);
    s.validate_xml(VALID).unwrap();
    let g = s.json_schema().unwrap();
    Validator::compile(&g).unwrap().validate(&input).unwrap();
    assert_eq!(
        stringify(&g).unwrap(),
        stringify(&Schema::compile(S).unwrap().json_schema().unwrap()).unwrap()
    );
    for bad in [
        "<shipment/>",
        r#"<shipment xmlns="urn:orders"><line id="n"/><state>new</state></shipment>"#,
        r#"<shipment xmlns="urn:orders"><state>sent</state><line/></shipment>"#,
        r#"<shipment xmlns="urn:orders"><state>wrong</state><line id="n"/></shipment>"#,
    ] {
        assert!(s.validate_xml(bad).is_err(), "{bad}");
    }
}
#[test]
fn retain_namespaces_and_escaping() {
    let text = r#"<a xmlns="a" xmlns:b="b"> A &amp; B<b:item b:id="x&#10;&quot;">café</b:item> 😀<c xmlns="">中文</c><![CDATA[<x>]]><!--ok--><?tag next?></a>"#;
    let json = xml::from_str(text).unwrap();
    let encoded = xml::to_string(&json).unwrap();
    assert_eq!(xml::from_str(&encoded).unwrap(), json);
    assert!(encoded.contains("xmlns=\"\""));
    assert_eq!(parse(&stringify(&json).unwrap()).unwrap(), json);
}

#[test]
fn stringify_preserves_scalar_spelling() {
    let numbers = [
        0.0,
        -0.0,
        1.0,
        -42.0,
        0.125,
        -0.1,
        f64::MIN_POSITIVE,
        f64::MAX,
        9_007_199_254_740_991.0,
        -9_007_199_254_740_991.0,
        10_000_000_000_000_012.0,
        1e20,
    ];
    let mut items = vec![Value::Null, Value::Boolean(true), Value::Boolean(false)];
    items.extend(numbers.map(Value::Number));
    let value = Value::Array(items);
    assert_eq!(stringify(&value).unwrap(), value.stringify().unwrap());
    for n in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(stringify(&Value::Number(n)).is_err());
    }
}

#[test]
fn stringify_sorts_nested_keys_and_preserves_array_order() {
    let value = parse(r#"{"z":[2,1],"a":{"β":null,"a":true}}"#).unwrap();
    assert_eq!(
        stringify(&value).unwrap(),
        r#"{"a":{"a":true,"β":null},"z":[2,1]}"#
    );
}

#[test]
fn stringify_escapes_keys_and_values_identically() {
    let mut text = String::from("中文😀\"/\\");
    text.extend('\0'..='\u{1f}');
    let value = Value::Object([(text.clone(), Value::String(text))].into());
    assert_eq!(stringify(&value).unwrap(), value.stringify().unwrap());
}

#[test]
fn direct_json_matches_the_editable_tree() {
    for input in [
        "<empty/>",
        r#"<r z="2" a="1"><x id="007"/>before<b>bold</b> after</r>"#,
        r#"<p xmlns="urn:p" xmlns:t="urn:t"><t:x t:a="&quot;&#10;">中文😀</t:x><y xmlns=""/></p>"#,
        r#"<r>one&amp;two<![CDATA[<x>]]><!-- "a" --><?tag next?><?empty?></r>"#,
        r#"<r xmlns:a="urn:u" xmlns:b="urn:u"><b:x a:k="v"/><a:x b:k="v"/></r>"#,
        r#"<r xml:lang="en"><!-- "quoted" \ --><?pi "data" \?>end</r>"#,
    ] {
        let document = xml::Document::parse(input).unwrap();
        let expected = stringify(&document.to_value()).unwrap();
        assert_eq!(document.to_json().unwrap(), expected, "{input}");
    }
}

#[test]
fn namespace_changes_belong_to_the_declaring_element() {
    let input = r#"<r xmlns:p="urn:a"><p:x label="> xmlns"/><p:y label=">" xmlns:p="urn:b"><p:z/></p:y><p:w/></r>"#;
    let expected = parse(
        r#"[{"r":[
        {"p:x":[],":@":{"@_label":"> xmlns"}},
        {"p:y":[{"p:z":[]}],":@":{"@_label":">","@_xmlns:p":"urn:b"}},
        {"p:w":[]}
    ],":@":{"@_xmlns:p":"urn:a"}}]"#,
    )
    .unwrap();
    let doc = xml::Document::parse(input).unwrap();
    assert_eq!(doc.to_value(), expected);
    assert_eq!(doc.to_json().unwrap(), stringify(&expected).unwrap());
}

#[test]
fn escaped_bytes_across_utf8_block_boundaries() {
    for n in 0..=65 {
        let text = format!("{}😀\"\\\n{}\t", "x".repeat(n), "界".repeat(24));
        let value = Value::String(text);
        assert_eq!(stringify(&value).unwrap(), value.stringify().unwrap());
    }
}

#[test]
fn valid_names_and_reserved_bindings() {
    for input in [
        r#"[{"a/b":[]}]"#,
        r#"[{"a":[],"b":[]}]"#,
        r#"[{"p:x":[]}]"#,
        r#"[{"a":[],":@":{"@_xmlns:xml":"urn:wrong"}}]"#,
        r#"[{"a":[],":@":{"@_xmlns:a":"urn:s","@_xmlns:b":"urn:s","@_a:id":"x","@_b:id":"y"}}]"#,
        r##"[{"a":[{"#text":"\u0001"}]}]"##,
        r#"[]"#,
    ] {
        assert!(xml::to_string(&parse(input).unwrap()).is_err(), "{input}");
    }
}
#[test]
fn both_byte_orders() {
    for le in [true, false] {
        let buf = std::iter::once(0xfeff)
            .chain("<v>✓</v>".encode_utf16())
            .flat_map(|u| if le { u.to_le_bytes() } else { u.to_be_bytes() })
            .collect::<Vec<_>>();
        assert_eq!(xml::decode(&buf).unwrap(), "<v>✓</v>");
    }
    assert!(xml::decode(&[0xfe, 0xff, 0]).is_err());
}
#[test]
fn group_bounds_and_types() {
    let s=Schema::compile(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
    <xs:group name="g"><xs:sequence><xs:element name="x" type="xs:int"/><xs:element name="y" type="xs:int"/></xs:sequence></xs:group>
    <xs:complexType name="Base"><xs:group ref="g" maxOccurs="2"/><xs:attribute name="enabled" type="xs:boolean" use="required"/></xs:complexType>
    <xs:element name="root"><xs:complexType><xs:complexContent><xs:extension base="Base"><xs:sequence><xs:element name="z" type="xs:string"/></xs:sequence></xs:extension></xs:complexContent></xs:complexType></xs:element>
    </xs:schema>"#).unwrap();
    for n in 0..=3 {
        let xml = format!(
            "<root enabled='true'>{}<z/></root>",
            "<x>-1</x><y>4</y>".repeat(n)
        );
        assert_eq!(s.validate_xml(&xml).is_ok(), (1..=2).contains(&n));
        assert!(s.validate_xml(&xml.replace("true", "unclear")).is_err());
        assert!(s.validate_xml(&xml.replace("-1", "bad")).is_err());
    }
}
#[test]
fn all_and_facets() {
    let s=Schema::compile(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
    <xs:element name="r"><xs:complexType><xs:all><xs:element name="a" type="xs:int"/><xs:element name="b" minOccurs="0">
    <xs:simpleType><xs:restriction base="xs:string"><xs:pattern value="[A-Z]+"/><xs:minLength value="2"/></xs:restriction></xs:simpleType>
    </xs:element></xs:all></xs:complexType></xs:element></xs:schema>"#).unwrap();
    for v in ["<r><b>AB</b><a>4</a></r>", "<r><a>0</a></r>"] {
        s.validate_xml(v).unwrap()
    }
    for v in [
        "<r><a>4</a><a>5</a></r>",
        "<r><a>4</a><b>A</b></r>",
        "<r><a>4</a><b>bB</b></r>",
    ] {
        assert!(s.validate_xml(v).is_err(), "{v}")
    }
}
#[test]
fn local_catalog_and_chameleon() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let mut catalog = Catalog::new();
    assert!(Schema::from_path(root.join("shipment.xsd"), &catalog).is_err());
    catalog.insert("urn:library:tags", root.join("tags.xsd"));
    let s = Schema::from_path(root.join("shipment.xsd"), &catalog).unwrap();
    assert_eq!(s.projection().unwrap().stats().files, 3);
    let good =
        r#"<log xmlns="urn:log" xmlns:tags="urn:tags"><tags:flag>blue</tags:flag><id>2</id></log>"#;
    s.validate_xml(good).unwrap();
    s.validate_xml(
        &good
            .replace("tags:flag", "t:flag")
            .replace("xmlns:tags", "xmlns:t"),
    )
    .unwrap();
    assert!(
        s.validate_xml(&good.replace("urn:tags", "urn:other"))
            .is_err()
    );
    assert!(s.validate_xml(&good.replace(">2<", ">0<")).is_err());
    Validator::compile(&s.json_schema().unwrap())
        .unwrap()
        .validate(&xml::from_str(good).unwrap())
        .unwrap();
}
#[test]
fn references_and_aliases() {
    let rule = r##"{"$defs":{"entry":{"type":"object","properties":{"next":{"$ref":"#/$defs/entry"},"a/b":{"type":"string"}}}},"$ref":"#/$defs/entry"}"##;
    let v = Validator::compile(&parse(rule).unwrap()).unwrap();
    assert!(v.is_valid(&parse(r#"{"next":{"a/b":"yes"}}"#).unwrap()));
    let e = v
        .validate(&parse(r#"{"next":{"a/b":false}}"#).unwrap())
        .unwrap_err()
        .to_string();
    assert!(e.contains("/next/a~1b"));
    for bad in [
        r##"{"$ref":"#"}"##,
        r##"{"$ref":"#/$defs/absent"}"##,
        r#"{"unsupported":true}"#,
    ] {
        assert!(Validator::compile(&parse(bad).unwrap()).is_err());
    }
}
#[test]
fn union_dispatch_checks_each_possible_branch() {
    let schema = r#"{"oneOf":[{"type":"object","required":["x"]},{"type":"object","required":["y"]},{"type":"string"}]}"#;
    assert!(!valid(schema, r#"{"y":0,"x":1}"#));
    assert!(valid(schema, r#"{"x":"ok"}"#));
    assert!(valid(schema, r#""str""#));
    assert!(!valid(schema, "2"));
    let overlapping = r#"{"anyOf":[{"type":"object","required":["x"],"properties":{"x":{"const":1}}},{"type":"object","required":["x"],"properties":{"x":{"const":2}}}]}"#;
    assert!(valid(overlapping, r#"{"x":2}"#));
    assert!(!valid(overlapping, r#"{"x":3}"#));
    assert!(valid(r#"{"anyOf":[{"required":["y"]}]}"#, "null"));
}
#[test]
fn pattern_overlap_and_counts() {
    let s = r#"{"properties":{"a":{"minimum":1}},"patternProperties":{"^a":{"maximum":5},"a$":{"type":"integer"}},"additionalProperties":false,"propertyNames":{"enum":["a","ab","b"]}}"#;
    for v in [
        r#"{"a":6}"#,
        r#"{"a":1.5}"#,
        r#"{"a":0}"#,
        r#"{"a":1,"b":2}"#,
        r#"{"aaa":0}"#,
    ] {
        assert!(!valid(s, v), "{v}")
    }
    assert!(valid(s, r#"{"a":2,"ab":4}"#));
    let s = r#"{"type":"array","contains":{"type":"string"},"minContains":1,"maxContains":2}"#;
    assert!(valid(s, r#"[7,"two",false]"#));
    assert!(!valid(s, r#"["a","b","c"]"#));
}
#[test]
fn document_order_is_checked_on_xml_emission() {
    let s = Schema::compile(S).unwrap();
    let order = VALID
        .replace("<state>new</state>", "")
        .replace("</shipment>", "<state>new</state></shipment>");
    let tree = xml::from_str(&order).unwrap();
    assert!(s.to_xml(&tree).is_err());
}
#[test]
fn elements_substitute_for_abstract_heads() {
    let xsd = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
        <xs:element name="event" type="xs:string" abstract="true"/>
        <xs:element name="arrival" substitutionGroup="event"/>
        <xs:element name="log"><xs:complexType><xs:sequence>
          <xs:element ref="event" maxOccurs="unbounded"/>
        </xs:sequence></xs:complexType></xs:element>
    </xs:schema>"#;
    let schema = Schema::compile(xsd).unwrap();
    schema
        .validate_xml("<log><arrival>noon</arrival></log>")
        .unwrap();
    assert!(
        schema
            .validate_xml("<log><event>noon</event></log>")
            .is_err()
    );
}
#[test]
fn union_of_list_and_token() {
    let xsd = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
      <xs:simpleType name="codes"><xs:list itemType="xs:unsignedByte"/></xs:simpleType>
      <xs:element name="box"><xs:simpleType><xs:union memberTypes="codes xs:boolean"/></xs:simpleType></xs:element>
    </xs:schema>"#;
    let schema = Schema::compile(xsd).unwrap();
    for txt in ["4 5 66", "true", "0", "255"] {
        schema.validate_xml(&format!("<box>{txt}</box>")).unwrap();
    }
    assert!(schema.validate_xml("<box>3 256</box>").is_err());
}
#[test]
fn recursive_property_and_object_conditionals() {
    let s = r#"{"if":{"required":["label"]},"then":{"properties":{"label":{"type":"string","minLength":2}}},"else":{"not":{"required":["bad"]}}}"#;
    assert!(valid(s, r#"{"label":"✓✓"}"#));
    assert!(!valid(s, r#"{"label":"✓"}"#));
    assert!(!valid(s, r#"{"bad":1}"#));
}

#[test]
fn explicit_type_errors() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<Schema>();
    send_sync::<Validator>();
    assert!(Schema::compile(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="root" type="unknown"/></xs:schema>"#).is_err());
    assert!(xml::to_string(&Value::Null).is_err());
}
