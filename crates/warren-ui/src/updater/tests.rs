use super::*;

#[test]
fn parse_release_response_strips_leading_v() {
    let body = r#"{"tag_name": "v0.1.99"}"#;
    let info = parse_release_response(body).unwrap();
    assert_eq!(info.latest, Version::parse("0.1.99").unwrap());
}

#[test]
fn parse_release_response_accepts_bare_semver() {
    let body = r#"{"tag_name": "1.2.3"}"#;
    let info = parse_release_response(body).unwrap();
    assert_eq!(info.latest, Version::parse("1.2.3").unwrap());
}

#[test]
fn parse_release_response_rejects_missing_tag_name() {
    let body = r#"{"name": "v0.1.18"}"#;
    let err = parse_release_response(body).unwrap_err();
    assert!(err.to_string().contains("parsing releases JSON"));
}

#[test]
fn parse_release_response_rejects_bad_semver() {
    let body = r#"{"tag_name": "v-not-a-version"}"#;
    let err = parse_release_response(body).unwrap_err();
    assert!(
        err.to_string().contains("parsing release tag"),
        "unexpected error: {err}"
    );
}

#[test]
fn current_version_parses() {
    let _ = current_version();
}
