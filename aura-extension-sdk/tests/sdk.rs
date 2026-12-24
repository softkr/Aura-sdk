//! The SDK against the fake host.

use std::sync::{Arc, Mutex};

use aura_ext::protocol::method;
use aura_ext::protocol::permission::Permission;
use aura_ext::protocol::rpc;
use aura_ext::protocol::types::{
    Position, QuickPickItem, QuickPickParams, Range, TextEdit, WorkspaceEdit,
};
use aura_ext::testing::{Answer, FakeHost};
use aura_ext::{Context, Error, Extension, Result, StatusBarAlignment};
use serde_json::{Value, json};

type Setup = Box<dyn FnMut(&mut Context) -> Result<()> + Send>;

struct Script {
    activate: Setup,
    deactivated: Arc<Mutex<bool>>,
}

impl Extension for Script {
    fn activate(&mut self, cx: &mut Context) -> Result<()> {
        (self.activate)(cx)
    }

    fn deactivate(&mut self, _cx: &mut Context) -> Result<()> {
        *self.deactivated.lock().unwrap() = true;
        Ok(())
    }
}

fn script(activate: impl FnMut(&mut Context) -> Result<()> + Send + 'static) -> Script {
    Script {
        activate: Box::new(activate),
        deactivated: Arc::default(),
    }
}

/// A host with the command `t.run`, which runs `body`.
fn running(
    mut host: FakeHost,
    mut body: impl FnMut(&mut Context) -> Result<Value> + Send + 'static,
) -> FakeHost {
    let mut body_slot = Some(move |cx: &mut Context, _: Vec<Value>| body(cx));
    host.commands(&["t.run"]);
    host.start(script(move |cx| {
        if let Some(body) = body_slot.take() {
            cx.commands().register("t.run", body);
        }
        Ok(())
    }));
    host
}

#[test]
fn the_handshake_picks_utf_16_and_shutdown_deactivates() {
    let extension = script(|_| Ok(()));
    let deactivated = extension.deactivated.clone();
    let mut host = FakeHost::new();
    host.start(extension);
    assert_eq!(
        host.initialize_result()["capabilities"]["positionEncoding"],
        "utf-16"
    );
    host.shutdown();
    assert!(*deactivated.lock().unwrap());
}

#[test]
fn a_command_returns_its_value_and_an_error_and_a_panic_are_answered() {
    let mut host = FakeHost::new();
    host.commands(&["t.ok", "t.fail", "t.panic"]);
    host.start(script(|cx| {
        cx.commands().register("t.ok", |_, args| Ok(json!(args)));
        cx.commands()
            .register("t.fail", |_, _| Err("no such thing".into()));
        cx.commands().register("t.panic", |_, _| panic!("boom"));
        Ok(())
    }));
    assert_eq!(host.execute_command("t.ok", vec![json!(1)]), Ok(json!([1])));
    assert_eq!(
        host.execute_command("t.fail", vec![]).unwrap_err().message,
        "no such thing"
    );
    assert!(
        host.execute_command("t.panic", vec![])
            .unwrap_err()
            .message
            .contains("boom")
    );
    assert!(host.execute_command("t.none", vec![]).is_err());
    let logged = host.received(method::LOG_MESSAGE);
    assert!(
        logged
            .iter()
            .any(|line| line["message"].as_str().unwrap().contains("boom"))
    );
    // Still alive after the panic.
    assert_eq!(host.execute_command("t.ok", vec![]), Ok(json!([])));
}

#[test]
fn a_message_with_actions_answers_the_one_pressed() {
    let mut host = FakeHost::new();
    host.on(method::SHOW_MESSAGE_REQUEST, |params| {
        Answer::Ok(json!({"title": params["actions"][1]["title"]}))
    });
    let mut host = running(host, |cx| {
        let pressed = cx
            .window()
            .show_warning_message("Rescan?", &["Yes", "No"])?;
        Ok(json!(pressed))
    });
    assert_eq!(host.execute_command("t.run", vec![]), Ok(json!("No")));
}

#[test]
fn a_refusal_reaches_the_extension_with_its_code() {
    let mut host = running(FakeHost::new(), |cx| {
        match cx.workspace().read_text("file:///w/a") {
            Err(Error::Rpc(error)) => Ok(json!(error.code)),
            other => Err(format!("{other:?}").into()),
        }
    });
    assert_eq!(
        host.execute_command("t.run", vec![]),
        Ok(json!(rpc::REFUSED))
    );
}

#[test]
fn a_waiting_request_is_cancelled_with_cancel_request() {
    let mut host = FakeHost::new();
    host.on(method::SHOW_QUICK_PICK, |_| Answer::Hold);
    let mut host = running(host, |cx| {
        let pick = QuickPickParams {
            items: vec![QuickPickItem {
                label: "a".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let pending = cx
            .client()
            .start(method::SHOW_QUICK_PICK, serde_json::to_value(pick)?)?;
        pending.canceller().cancel()?;
        match pending.wait() {
            Err(Error::Rpc(error)) => Ok(json!(error.code)),
            other => Err(format!("{other:?}").into()),
        }
    });
    assert_eq!(
        host.execute_command("t.run", vec![]),
        Ok(json!(rpc::REQUEST_CANCELLED))
    );
}

#[test]
fn a_cancelled_progress_says_so_while_its_work_runs() {
    let mut host = FakeHost::new();
    host.on(method::PROGRESS, |params| {
        match params["value"]["kind"].as_str() {
            Some("begin") => {
                Answer::Notify(method::PROGRESS_CANCEL, json!({"token": params["token"]}))
            }
            _ => Answer::Ok(Value::Null),
        }
    });
    let mut host = running(host, |cx| {
        cx.window().with_progress("Scanning", true, |progress| {
            for _ in 0..500 {
                if progress.is_cancelled() {
                    return Ok(json!("cancelled"));
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Ok(json!("ran to the end"))
        })
    });
    assert_eq!(
        host.execute_command("t.run", vec![]),
        Ok(json!("cancelled"))
    );
    let kinds: Vec<Value> = host
        .received(method::PROGRESS)
        .iter()
        .map(|p| p["value"]["kind"].clone())
        .collect();
    assert_eq!(kinds, [json!("begin"), json!("end")]);
}

#[test]
fn a_status_bar_item_and_an_output_channel_are_taken_away_when_dropped() {
    let mut host = running(FakeHost::new(), |cx| {
        let mut item = cx
            .window()
            .create_status_bar_item("s", StatusBarAlignment::Right, 5.0);
        item.text = "ready".into();
        item.show()?;
        let channel = cx.window().create_output_channel("Log")?;
        channel.append_line("one")?;
        Ok(Value::Null)
    });
    host.execute_command("t.run", vec![]).unwrap();
    host.sync();
    assert_eq!(host.received(method::STATUS_SET)[0]["alignment"], "right");
    assert_eq!(host.received(method::STATUS_REMOVE), [json!({"id": "s"})]);
    assert_eq!(host.received(method::OUTPUT_APPEND)[0]["text"], "one\n");
    assert_eq!(
        host.received(method::OUTPUT_DISPOSE),
        [json!({"channel": 1})]
    );
    assert!(host.violations().is_empty(), "{:?}", host.violations());
}

#[test]
fn documents_are_kept_as_aura_changes_them_and_events_are_told() {
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let told = seen.clone();
    let mut host = FakeHost::new();
    host.permissions(&[Permission::WorkspaceRead]);
    host.commands(&["t.text"]);
    host.start(script(move |cx| {
        let told = told.clone();
        cx.workspace()
            .on_did_change_text_document(move |_, document| {
                told.lock().unwrap().push(document.text.clone());
                Ok(())
            });
        cx.commands().register("t.text", |cx, _| {
            Ok(json!(
                cx.workspace()
                    .text_documents()
                    .iter()
                    .map(|d| d.text.clone())
                    .collect::<Vec<_>>()
            ))
        });
        Ok(())
    }));
    host.notify(method::DID_OPEN, json!({"textDocument": {"uri": "file:///w/a", "languageId": "rust", "version": 1, "text": "a😀b\nsecond"}}));
    // UTF-16 columns: the emoji is two.
    host.notify(method::DID_CHANGE, json!({"textDocument": {"uri": "file:///w/a", "version": 2},
        "contentChanges": [{"range": {"start": {"line": 0, "character": 3}, "end": {"line": 1, "character": 3}}, "text": "X"}]}));
    assert_eq!(
        host.execute_command("t.text", vec![]),
        Ok(json!(["a😀Xond"]))
    );
    assert_eq!(*seen.lock().unwrap(), ["a😀Xond"]);
    host.notify(
        method::DID_CLOSE,
        json!({"textDocument": {"uri": "file:///w/a"}}),
    );
    assert_eq!(host.execute_command("t.text", vec![]), Ok(json!([])));
}

#[test]
fn configuration_edits_and_files_use_the_wire_shapes() {
    let mut host = FakeHost::new();
    host.permissions(&[Permission::WorkspaceRead, Permission::WorkspaceWrite]);
    host.on(method::CONFIGURATION, |_| Answer::Ok(json!([{"count": 3}])));
    host.on(method::CONFIGURATION_UPDATE, |_| Answer::Ok(Value::Null));
    host.on(method::FIND_FILES, |_| {
        Answer::Ok(json!({"uris": ["file:///w/a.rs"]}))
    });
    host.on(method::APPLY_EDIT, |_| {
        Answer::Ok(json!({"applied": false, "failureReason": "stale"}))
    });
    let mut host = running(host, |cx| {
        let count = cx.workspace().get_configuration("t")?["count"].clone();
        cx.workspace().update_configuration(
            "t.count",
            json!(4),
            aura_ext::ConfigurationTarget::Workspace,
        )?;
        let found = cx.workspace().find_files("**/*.rs", None, Some(5))?;
        let mut edit = WorkspaceEdit::default();
        edit.changes.insert(
            found[0].clone(),
            vec![TextEdit {
                range: Range::new(Position::new(0, 0), Position::new(0, 0)),
                new_text: "//\n".into(),
            }],
        );
        let applied = cx.workspace().apply_edit(edit, Some("Mark"))?;
        Ok(json!([count, applied.applied, applied.failure_reason]))
    });
    assert_eq!(
        host.execute_command("t.run", vec![]),
        Ok(json!([3, false, "stale"]))
    );
    assert_eq!(
        host.received(method::CONFIGURATION_UPDATE),
        [json!({"key": "t.count", "value": 4, "target": "workspace"})]
    );
    assert_eq!(
        host.received(method::FIND_FILES),
        [json!({"include": "**/*.rs", "maxResults": 5})]
    );
    assert!(host.violations().is_empty(), "{:?}", host.violations());
}
