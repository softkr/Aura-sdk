use aura_protocol::framing;
use aura_protocol::manifest::Manifest;
use aura_protocol::method::{self, FROM_EXTENSION, TO_EXTENSION};
use aura_protocol::permission::Permission;
use aura_protocol::rpc;
use aura_protocol::types::{InitializeParams, InitializeResult, Position};
use aura_protocol::version::{PROTOCOL_VERSION, Version, VersionRange};
use serde_json::{Value, json};

#[test]
fn a_frame_counts_bytes_and_reads_back_one_message_at_a_time() {
    let mut bytes = Vec::new();
    framing::write(&mut bytes, &json!({"method": "한글"})).unwrap();
    framing::write(&mut bytes, &json!({"id": 2})).unwrap();
    assert!(bytes.starts_with(b"Content-Length: 19\r\n\r\n{"));
    let mut input = bytes.as_slice();
    assert_eq!(
        framing::read(&mut input).unwrap(),
        Some(json!({"method": "한글"}))
    );
    assert_eq!(framing::read(&mut input).unwrap(), Some(json!({"id": 2})));
    assert_eq!(framing::read(&mut input).unwrap(), None);
}

#[test]
fn other_headers_are_skipped_and_the_length_name_has_no_case() {
    let text = "Content-Type: x\r\ncontent-length: 5\r\n\r\n\"é1\"";
    assert_eq!(
        framing::read(&mut text.as_bytes()).unwrap(),
        Some(json!("é1"))
    );
}

#[test]
fn a_broken_stream_is_an_error() {
    for text in [
        "Content-Length: 4\r\n\r\n{}",
        "Content-Length: 99999999999\r\n\r\n",
        "Content-Type: x\r\n\r\n{}",
        "Content-Length: 2\r\n",
        "Content-Length: 3\r\n\r\ntru",
    ] {
        assert!(framing::read(&mut text.as_bytes()).is_err(), "{text:?}");
    }
}

#[test]
fn permissions_have_the_twelve_names_of_the_manifest() {
    let names: Vec<&str> = Permission::ALL.iter().map(|p| p.name()).collect();
    assert_eq!(
        names,
        [
            "workspace.read",
            "workspace.write",
            "outside",
            "commands",
            "secrets",
            "terminal",
            "network",
            "process",
            "settings.read",
            "settings.write",
            "clipboard",
            "webview",
        ]
    );
    for permission in Permission::ALL {
        assert_eq!(Permission::parse(permission.name()), Some(permission));
        assert_eq!(
            serde_json::to_value(permission).unwrap(),
            json!(permission.name())
        );
    }
    assert_eq!(Permission::parse("root"), None);
}

#[test]
fn the_method_table_has_one_row_a_name_and_says_what_it_needs() {
    let mut names: Vec<&str> = FROM_EXTENSION.iter().map(|m| m.name).collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
    assert_eq!(count, 52);
    let row = |name| method::from_extension(name).unwrap();
    assert_eq!(
        row(method::READ_TEXT).needs,
        Some(Permission::WorkspaceRead)
    );
    assert!(row(method::READ_TEXT).request);
    assert_eq!(
        row(method::APPLY_EDIT).needs,
        Some(Permission::WorkspaceWrite)
    );
    assert_eq!(row(method::LOG_MESSAGE).needs, None);
    assert!(!row(method::LOG_MESSAGE).request);
    assert!(method::from_extension(method::DID_OPEN).is_none());
    assert!(TO_EXTENSION.contains(&method::DID_OPEN));
    assert!(TO_EXTENSION.contains(&method::INITIALIZE));
}

#[test]
fn versions_and_ranges_are_read_as_aura_reads_them() {
    assert_eq!(PROTOCOL_VERSION.to_string(), "1.0.0");
    assert_eq!(Version::parse("1.2.3-beta+5"), Version::parse("1.2.3"));
    assert_eq!(Version::parse("1.2"), None);
    let caret = VersionRange::parse("^1.0.0").unwrap();
    assert!(caret.admits(PROTOCOL_VERSION));
    assert!(!caret.admits(Version::parse("2.0.0").unwrap()));
    assert!(
        VersionRange::parse(">=1.0.0")
            .unwrap()
            .admits(Version::parse("3.0.0").unwrap())
    );
    assert_eq!(VersionRange::parse("~1.0"), None);
}

#[test]
fn initialize_as_aura_sends_it_is_read_and_unknown_fields_are_ignored() {
    let params: InitializeParams = serde_json::from_value(json!({
        "protocolVersion": "1.0.0",
        "clientInfo": {"name": "Aura", "version": "0.1.2"},
        "extension": {"id": "example.hello", "version": "0.1.0", "path": "/x"},
        "workspaceFolder": null,
        "workspaceFolders": [{"uri": "file:///w/demo", "name": "demo"}],
        "trusted": true,
        "activationEvent": "onCommand:hello.say",
        "positionEncodings": ["utf-8", "utf-16"],
        "logLevel": "info",
        "capabilities": {"methods": ["window/logMessage"]},
        "storagePath": null,
        "somethingNewer": 1
    }))
    .unwrap();
    assert_eq!(params.workspace_folders[0].name, "demo");
    assert!(params.trusted);
    assert_eq!(params.storage_path, None);
    let result = serde_json::to_value(InitializeResult::new("utf-16", vec!["a.b".into()])).unwrap();
    assert_eq!(result["capabilities"]["positionEncoding"], "utf-16");
    assert_eq!(
        result["capabilities"]["executeCommandProvider"]["commands"],
        json!(["a.b"])
    );
}

#[test]
fn a_position_is_line_and_character() {
    assert_eq!(
        serde_json::to_value(Position::new(1, 2)).unwrap(),
        json!({"line": 1, "character": 2})
    );
}

#[test]
fn messages_are_json_rpc_2() {
    assert_eq!(
        rpc::request(&json!(1), "m", json!({})),
        json!({"jsonrpc": "2.0", "id": 1, "method": "m", "params": {}})
    );
    assert_eq!(
        rpc::notification("m", Value::Null),
        json!({"jsonrpc": "2.0", "method": "m", "params": null})
    );
    assert_eq!(
        rpc::response(&json!("shutdown"), Value::Null)["result"],
        Value::Null
    );
    assert_eq!(
        rpc::error(&json!(1), rpc::METHOD_NOT_FOUND, "no")["error"]["code"],
        -32601
    );
}

fn manifest(extra: &str) -> Result<Manifest, String> {
    Manifest::parse(&format!(
        r#"{{"name":"x","publisher":"p","version":"1.0.0"{extra}}}"#
    ))
}

#[test]
fn a_manifest_is_read_with_its_aura_part() {
    let found = manifest(
        r#","engines":{"aura":"^1.0.0"},"aura":{"main":{"darwin-arm64":["bin/x"]},
        "permissions":["workspace.read"],"documentSelector":[{"language":"rust"}]}"#,
    )
    .unwrap();
    assert_eq!(found.id(), "p.x");
    let aura = found.aura.unwrap();
    assert_eq!(aura.permissions, [Permission::WorkspaceRead]);
    assert_eq!(
        aura.main.unwrap().for_platform("darwin-arm64"),
        Some(&["bin/x".to_string()][..])
    );
    assert_eq!(aura.document_selector[0].language.as_deref(), Some("rust"));
}

#[test]
fn what_makes_aura_call_a_package_broken_is_refused() {
    for (extra, part) in [
        (r#","aura":{"main":["x"]}"#, "engines.aura"),
        (
            r#","engines":{"aura":"~1"},"aura":{"main":["x"]}"#,
            "engines.aura",
        ),
        (r#","engines":{"aura":"*"},"aura":{"main":[]}"#, "aura.main"),
        (
            r#","engines":{"aura":"*"},"aura":{"permissions":["root"]}"#,
            "root",
        ),
    ] {
        let error = manifest(extra).unwrap_err();
        assert!(error.contains(part), "{extra}: {error}");
    }
    assert!(Manifest::parse(r#"{"name":"a b","publisher":"p","version":"1.0.0"}"#).is_err());
    assert!(Manifest::parse(r#"{"name":"x","publisher":"p","version":"1"}"#).is_err());
    assert!(manifest("").is_ok());
}
