# XSD 1.1 conformance run

**jsonxml 0.1.1 agreed with 41,176 of 41,389 eligible XSD 1.1 expectations (99.49%).** All 105 blocked instances remain in the denominator. The score measures binary validation outcomes. It makes no claim of W3C certification, diagnostic accuracy or JSON Schema equivalence.

The fixture is the [W3C XSD test suite, revision 7bc3365](https://github.com/w3c/xsdtests/tree/7bc3365c652a322f3d762021b3879eb92dae7e30). The run used an Apple M4, macOS arm64, Rust 1.100.1 and a release build with locked dependencies. [Nimloth 0.3.0](https://docs.rs/nimloth-xsd/0.3.0/nimloth_xsd/) provides XML Schema 1.1 assessment. jsonxml implements the JSON Schema projection, ordered codec, offline resolver and indexed JSON validator. All locked dependencies forbid unsafe code.

## Outcomes

| XSD 1.1 | Eligible | Agreed | Accepted invalid | Rejected valid | Blocked | Agreement |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Schema | 15,291 | 15,183 | 4 | 104 | 0 | 99.29% |
| Instance | 26,098 | 25,993 | 0 | 0 | 105 | 99.60% |
| **Combined** | **41,389** | **41,176** | **4** | **104** | **105** | **99.49%** |
| 1.1-only subset | 2,143 | 2,136 | 1 | 2 | 4 | 99.67% |

The [main suite](https://github.com/w3c/xsdtests/blob/7bc3365c652a322f3d762021b3879eb92dae7e30/suite.xml) contains 41,735 entries. Stable and accepted cases with an unambiguous binary expectation for 1.1 are eligible. 50 entries are outside the version, 48 depend on other features, 23 lack a single binary expectation and 225 have another status. The extra suite adds 123 separate entries, outside these totals. The runner records all 41,858 results. It uses 1.0 expectations to identify tests unique to 1.1. Every test runs under XSD 1.1.

## Remaining cases

The following groups are disjoint. A blocked instance means the schema was unavailable for validation. A match counts only when the observed decision equals the expected one.

| Source of difference | Schema | Instance | Total |
| --- | ---: | ---: | ---: |
| Restriction of a strict element wildcard | 70 | 64 | 134 |
| Restriction of a strict attribute wildcard | 30 | 31 | 61 |
| Substitution blocked by a type | 3 | 3 | 6 |
| NOTATION in a union | 1 | 1 | 2 |
| Accepted schemas expected to be invalid | 4 | 0 | 4 |
| Unusable prerequisite with a queried, indeterminate or invalid expectation | 0 | 6 | 6 |
| **Total** | **108** | **105** | **213** |

### Standards review

- A strict wildcard with no governing global declaration has the default binding `strict`. That binding cannot subsume a local declaration. See [Structures §§3.4.6.3–4](https://www.w3.org/TR/xmlschema11-1/#cos-ct-derived-ok-restriction) and the original [ctG001 metadata](https://github.com/w3c/xsdtests/blob/7bc3365c652a322f3d762021b3879eb92dae7e30/msMeta/ComplexType_w3c.xml#L3467-L3483). The note for that test explicitly discusses 1.0. A separate diagnostic probe enabling an older wildcard policy changed 195 outcomes. The release build uses the strict policy.
- [disallowedSubst00503m3](https://github.com/w3c/xsdtests/blob/7bc3365c652a322f3d762021b3879eb92dae7e30/sunData/ElemDecl/disallowedSubst/disallowedSubst00503m/disallowedSubst00503m3.xsd) and its two siblings need review against [element declaration properties](https://www.w3.org/TR/xmlschema11-1/#e-props-correct) and valid substitutability. The validator also rejects [particlesZ007](https://github.com/w3c/xsdtests/blob/7bc3365c652a322f3d762021b3879eb92dae7e30/msData/particles/particlesZ007.xsd) under the [NOTATION enumeration rule](https://github.com/w3c/xsdtests/issues/12).
- The four false acceptances by suite expectation are [annotF001](https://github.com/w3c/xsdtests/blob/7bc3365c652a322f3d762021b3879eb92dae7e30/msData/annotations/annotF001.xsd) (empty language), [particlesK006](https://github.com/w3c/xsdtests/blob/7bc3365c652a322f3d762021b3879eb92dae7e30/msData/particles/particlesK006.xsd) (optional all group restriction), [particlesZ033_g](https://github.com/w3c/xsdtests/blob/7bc3365c652a322f3d762021b3879eb92dae7e30/msData/particles/particlesZ033_g.xsd) (nested repetitions and wildcards), and [s3_4_2_4si03s](https://github.com/w3c/xsdtests/blob/7bc3365c652a322f3d762021b3879eb92dae7e30/ibmData/schema_invalid/S3_4_2_4/s3_4_2_4si03.xsd) (cyclic default attribute groups). Treat these as discrepancies pending review. In particular, 1.1 explicitly permits cycles in [attribute group references](https://www.w3.org/TR/xmlschema11-1/#ag-props-correct).
- Five blocked instances depend on schema tests whose status is queried or whose expected result is indeterminate. The sixth is [over027](https://github.com/w3c/xsdtests/blob/7bc3365c652a322f3d762021b3879eb92dae7e30/saxonMeta/Override.testSet#L940-L955). Both its schema and instance are expected invalid. Correctly rejecting the schema leaves no compiled grammar to assess the instance. With this scoring contract the pair cannot contribute two matches. No test expectation, version filter, case-specific exception or skip was added.

## Method

The runner passes ordered document sets to `Schema::from_paths`. A later file already used as an override or redefinition source stays available as a dependency. The local instance API resolves schema hints within the checkout and the explicit [catalog](catalog.json). The normal in-memory validator ignores instance hints.

In a separate check, projection and JSON validator compilation succeeded for all 11,547 single-document schemas that the suite expected to be valid and the XML engine accepted. XML validation enforces XPath, cross-field conditions and namespace rules.

## Reproduce

Run these commands from the repository root. The runner uses a local copy of the suite and three schema resources.

```sh
git clone https://github.com/w3c/xsdtests.git ../xsdtests
git -C ../xsdtests checkout 7bc3365c652a322f3d762021b3879eb92dae7e30
cargo test --release --locked
cargo test --release --locked --example w3c
mkdir -p target/w3c11
curl -fsSL https://www.w3.org/2001/xml.xsd -o target/w3c11/xml.xsd
curl -fsSL https://www.w3.org/XML/2008/06/xlink.xsd -o target/w3c11/xlink.xsd
curl -fsSL https://www.w3.org/2001/XMLSchema-instance.xsd -o target/w3c11/XMLSchema-instance.xsd
cp reports/catalog.json target/w3c11/catalog.json
export W3C_CATALOG="$PWD/target/w3c11/catalog.json"
export W3C_CSV="$PWD/target/w3c11/cases.csv"
cargo run --release --locked --example w3c -- ../xsdtests > target/w3c11/cases.jsonl
```

For the headline filter `suite=suite.xml`, then select the 1.1 grades `agree`, `false-accept`, `false-reject`, `blocked`, `resolution`, `encoding`, `missing` and `panic`. Inspect both `detail` and `schema_detail`. A runner panic or unavailable prerequisite earns no credit.

| Resource | SHA-256 |
| --- | --- |
| xml.xsd | `61960fb3131e38022caad5360e2f33a3382578ab3c80cd58bd74320ede61b20c` |
| xlink.xsd | `c83df86c7fdc16eb9c862b83dfb53fc1b1a4bcafd6e1d1217199e0188b82f24a` |
| XMLSchema-instance.xsd | `21992a2e3e7825a9d6dedd65d74a2ff7c2e3eb537c82e3e32342189428413637` |
