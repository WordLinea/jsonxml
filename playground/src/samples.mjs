export const samples = {
  mixed: {
    xml: '<p>Fly <b>due</b> east.</p>',
    xsd: `<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:element name="p">
    <xs:complexType mixed="true">
      <xs:sequence>
        <xs:element name="b" type="xs:string"/>
      </xs:sequence>
      <xs:assert test="string-length(b) gt 0"/>
    </xs:complexType>
  </xs:element>
</xs:schema>`,
  },
  attributes: {
    xml: '<code id="007" language="en">A little structure.</code>',
    xsd: `<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:element name="code">
    <xs:complexType>
      <xs:simpleContent>
        <xs:extension base="xs:string">
          <xs:attribute name="id" type="xs:string" use="required"/>
          <xs:attribute name="language" type="xs:language"/>
        </xs:extension>
      </xs:simpleContent>
    </xs:complexType>
  </xs:element>
</xs:schema>`,
  },
  catalog: {
    xml: `<catalog>
  <product id="001">
    <name>Field notes</name>
    <price>12.50</price>
  </product>
  <product id="002">
    <name>Drawing pencil</name>
    <price>3.00</price>
  </product>
</catalog>`,
    xsd: `<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:element name="catalog">
    <xs:complexType>
      <xs:sequence>
        <xs:element name="product" maxOccurs="unbounded">
          <xs:complexType>
            <xs:sequence>
              <xs:element name="name" type="xs:string"/>
              <xs:element name="price" type="xs:decimal"/>
            </xs:sequence>
            <xs:attribute name="id" type="xs:string" use="required"/>
            <xs:assert test="price ge 0"/>
          </xs:complexType>
        </xs:element>
      </xs:sequence>
    </xs:complexType>
  </xs:element>
</xs:schema>`,
  },
};
