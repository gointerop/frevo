use serde_json::Value;

use super::*;

fn repo_file(path: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn statement(settings: Settings, address: &str) -> (Generated, Value) {
    let generated = Generator::new(&Wiring::skeleton(), settings).generate(address);
    let value = serde_json::from_slice(generated.encoded().compact()).expect("compact JSON");
    (generated, value)
}

fn keys(v: &Value) -> Vec<&str> {
    v.as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect()
}

/// The member names of the compact bytes in written order (serde_json's map sorts them).
fn written_keys_of_top_level(compact: &[u8]) -> Vec<String> {
    let text = std::str::from_utf8(compact).expect("UTF-8");
    let mut out = Vec::new();
    let mut depth = 0_i32;
    let mut chars = text.char_indices().peekable();
    let mut expect_key = false;
    while let Some((i, c)) = chars.next() {
        match c {
            '{' => {
                depth += 1;
                expect_key = depth == 1;
            }
            '}' | ']' => depth -= 1,
            '[' => depth += 1,
            ',' if depth == 1 => expect_key = true,
            '"' => {
                let start = i + 1;
                let mut end = start;
                while let Some((j, d)) = chars.next() {
                    if d == '\\' {
                        chars.next();
                    } else if d == '"' {
                        end = j;
                        break;
                    }
                }
                if expect_key {
                    out.push(text[start..end].to_owned());
                    expect_key = false;
                }
            }
            _ => {}
        }
    }
    out
}

// covers: server.metadata.004, server.metadata.008
#[test]
fn the_members_are_hapis_in_element_order() {
    let (generated, cs) = statement(Settings::default(), "http://localhost:8080/fhir");
    assert_eq!(
        written_keys_of_top_level(generated.encoded().compact()),
        [
            "resourceType",
            "id",
            "text",
            "name",
            "status",
            "date",
            "publisher",
            "kind",
            "software",
            "implementation",
            "fhirVersion",
            "format",
            "patchFormat",
            "rest"
        ]
    );
    assert_eq!(cs["resourceType"], "CapabilityStatement");
    assert_eq!(cs["name"], "RestServer");
    assert_eq!(cs["status"], "active");
    assert_eq!(cs["publisher"], "Not provided");
    assert_eq!(cs["kind"], "instance");
    assert_eq!(cs["fhirVersion"], "4.0.1");
}

// covers: server.metadata.005
#[test]
fn each_generation_has_a_new_version_4_uuid() {
    let generator = Generator::new(&Wiring::skeleton(), Settings::default());
    let a = generator.generate("http://x/fhir");
    let b = generator.generate("http://x/fhir");
    assert_ne!(a.id(), b.id());
    for id in [a.id(), b.id()] {
        let bytes = id.as_bytes();
        assert_eq!(bytes.len(), 36, "{id}");
        for (i, &c) in bytes.iter().enumerate() {
            if matches!(i, 8 | 13 | 18 | 23) {
                assert_eq!(c, b'-', "{id}");
            } else {
                assert!(c.is_ascii_digit() || (b'a'..=b'f').contains(&c), "{id}");
            }
        }
        assert_eq!(bytes[14], b'4', "version 4: {id}");
        assert!(
            matches!(bytes[19], b'8' | b'9' | b'a' | b'b'),
            "variant: {id}"
        );
    }
    let cs: Value = serde_json::from_slice(a.encoded().compact()).unwrap();
    assert_eq!(cs["id"], a.id());
}

// covers: server.metadata.006, server.metadata.009, server.metadata.010
#[test]
fn the_identity_strings_are_frevos() {
    let (_, cs) = statement(Settings::default(), "http://fhir.test:8080/fhir/");
    assert_eq!(cs["text"]["status"], "generated");
    assert_eq!(
        cs["text"]["div"],
        "<div xmlns=\"http://www.w3.org/1999/xhtml\">Frevo</div>"
    );
    assert_eq!(keys(&cs["software"]), ["name", "version"]);
    assert_eq!(cs["software"]["name"], "Frevo");
    assert_eq!(cs["software"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(cs["implementation"]["description"], "Frevo R4 Server");
    // what the strategy determined, its trailing `/` kept
    assert_eq!(cs["implementation"]["url"], "http://fhir.test:8080/fhir/");
    let (_, cs) = statement(Settings::default(), "  ");
    assert!(
        cs["implementation"].get("url").is_none(),
        "a blank url is omitted"
    );
}

// covers: server.metadata.007
#[test]
fn the_date_is_the_constant_build_time() {
    let generator = Generator::new(&Wiring::skeleton(), Settings::default());
    for _ in 0..2 {
        let cs: Value =
            serde_json::from_slice(generator.generate("http://x/fhir").encoded().compact())
                .unwrap();
        assert_eq!(cs["date"], "2026-10-02T19:32:18Z");
    }
}

// covers: server.metadata.011, server.metadata.012, server.metadata.013
#[test]
fn format_and_patch_format_and_nothing_else() {
    let (_, cs) = statement(Settings::default(), "http://x/fhir");
    assert_eq!(
        cs["format"],
        serde_json::json!(["application/fhir+json", "json"])
    );
    assert_eq!(
        cs["patchFormat"],
        serde_json::json!([
            "application/fhir+json",
            "application/fhir+xml",
            "application/json-patch+json",
            "application/xml-patch+xml"
        ])
    );
    for absent in [
        "copyright",
        "instantiates",
        "url",
        "version",
        "title",
        "contact",
    ] {
        assert!(cs.get(absent).is_none(), "{absent}");
    }
}

// covers: server.metadata.002, server.metadata.003, server.metadata.014
#[test]
fn the_one_resource_is_the_operation_definition_read() {
    let (generated, cs) = statement(Settings::default(), "http://x/fhir");
    let rest = cs["rest"].as_array().unwrap();
    assert_eq!(rest.len(), 1);
    assert_eq!(keys(&rest[0]), ["mode", "resource"]);
    let resources = rest[0]["resource"].as_array().unwrap();
    assert_eq!(resources.len(), 1);
    let r = &resources[0];
    assert_eq!(r["type"], "OperationDefinition");
    assert_eq!(
        r["profile"],
        "http://hl7.org/fhir/StructureDefinition/OperationDefinition"
    );
    assert_eq!(r["interaction"], serde_json::json!([{"code": "read"}]));
    assert_eq!(r["versioning"], "versioned-update");
    assert_eq!(r["conditionalDelete"], "single");
    assert!(r.get("supportedProfile").is_none());
    let text = std::str::from_utf8(generated.encoded().compact()).unwrap();
    let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s}"));
    assert!(
        at(r#""type":"OperationDefinition""#) < at(r#""profile":"#)
            && at(r#""profile":"#) < at(r#""interaction":"#)
            && at(r#""interaction":"#) < at(r#""versioning":"#)
            && at(r#""versioning":"#) < at(r#""conditionalDelete":"#)
            && at(r#""conditionalDelete":"#) < at(r#""searchParam":"#),
        "the resource entry's element order"
    );
    let (_, cs) = statement(
        Settings {
            allow_multiple_delete: true,
        },
        "http://x/fhir",
    );
    assert_eq!(
        cs["rest"][0]["resource"][0]["conditionalDelete"],
        "multiple"
    );
}

// covers: server.metadata.014
#[test]
fn the_search_parameters_are_hapis_in_hapis_order() {
    let record: Value = serde_json::from_str(&repo_file(
        "harness/server-probe/operationdefinition-searchparams.json",
    ))
    .unwrap();
    let expected: Vec<(String, String, String)> = record["searchParam"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_owned(),
                p["definition"].as_str().unwrap().to_owned(),
                p["type"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let actual: Vec<(String, String, String)> = search_params(OPERATION_DEFINITION)
        .iter()
        .map(|r| {
            (
                r.code.to_owned(),
                r.url.to_owned(),
                r.search_type.to_owned(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
    assert!(record["supportedProfile"].is_null());
}

// covers: server.metadata.014
#[test]
fn relative_links_become_absolute() {
    assert_eq!(
        transform_relative_urls(
            "* [CapabilityStatement](capabilitystatement.html): x\r\n* [A](a-b2.html#frag)"
        ),
        "* [CapabilityStatement](https://hl7.org/fhir/R4/capabilitystatement.html): x\r\n* [A](https://hl7.org/fhir/R4/a-b2.html#frag)"
    );
    for kept in [
        "[A](http://x.org/a.html)",
        "[A](Abc.html)",
        "[A](a.htm)",
        "[A](a.html",
        "](",
        "",
        "plain",
    ] {
        assert_eq!(transform_relative_urls(kept), kept);
    }
}

// covers: server.route.010
#[test]
fn the_wiring_is_the_operation_definition_read_routing_serves() {
    use crate::params::Params;
    use crate::route::{self, Route};
    let wiring = Wiring::skeleton();
    assert!(wiring.serves(OPERATION_DEFINITION, Interaction::Read));
    assert_eq!(
        wiring.resources(),
        vec![(OPERATION_DEFINITION, vec![Interaction::Read])]
    );
    let path = route::parse("OperationDefinition/x").unwrap();
    assert_eq!(
        route::select(
            &axum::http::Method::GET,
            &path,
            "OperationDefinition/x",
            &Params::default()
        )
        .ok(),
        Some(Route::OperationDefinitionRead)
    );
}

// covers: server.header.006
#[test]
fn content_location_names_this_requests_base_and_the_id() {
    let generated =
        Generator::new(&Wiring::skeleton(), Settings::default()).generate("http://a/fhir/");
    let mut context = test_context();
    context.server_address = "http://b:9/fhir/".to_owned();
    let response = generated.respond(&context);
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[CONTENT_LOCATION],
        format!("http://b:9/fhir/CapabilityStatement/{}", generated.id()).as_str()
    );
}

fn test_context() -> RequestContext {
    let uri: axum::http::Uri = "/fhir/metadata".parse().unwrap();
    let headers = axum::http::HeaderMap::new();
    RequestContext {
        started: std::time::Instant::now(),
        request_id: "a".repeat(16),
        method: axum::http::Method::GET,
        request_path: "metadata".to_owned(),
        path: crate::route::RequestPath::default(),
        query: None,
        params: crate::params::Params::default(),
        contents: None,
        respond_gzip: false,
        negotiated: crate::negotiate::Negotiated::default(),
        servlet: crate::address::ServletRequest::new(&headers, &uri, None),
        server_address: String::new(),
    }
}
