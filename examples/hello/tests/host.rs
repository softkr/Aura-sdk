//! The sample, as a real process, against the fake host.

use std::process::Command;

use aura_ext::protocol::manifest::Manifest;
use aura_ext::protocol::method;
use aura_ext::testing::{Answer, FakeHost};
use serde_json::json;

fn manifest() -> Manifest {
    Manifest::parse(include_str!("../package.json")).expect("the sample's package.json")
}

fn host() -> FakeHost {
    let mut host = FakeHost::from_manifest(&manifest());
    host.folder("file:///work/demo", "demo");
    host
}

fn process() -> Command {
    Command::new(env!("CARGO_BIN_EXE_hello"))
}

#[test]
fn the_sample_talks_to_the_fake_host() {
    let mut host = host();
    host.spawn(process());

    assert_eq!(
        host.received(method::STATUS_SET)[0]["command"]["command"],
        "hello.say"
    );
    host.execute_command("hello.say", vec![]).expect("say");
    assert_eq!(
        host.received(method::SHOW_MESSAGE),
        [json!({"type": 3, "message": "Hello, 1 folder(s)"})]
    );
    host.shutdown();
    assert!(host.violations().is_empty(), "{:?}", host.violations());
}

#[test]
fn greet_asks_for_a_name_and_validates_it() {
    let mut host = host();
    host.on(method::SHOW_INPUT_BOX, |_| {
        Answer::Type(vec!["".into(), "Ada".into()])
    });
    host.spawn(process());

    host.execute_command("hello.greet", vec![]).expect("greet");

    let checks = host.validations();
    assert_eq!(checks[0].as_ref().expect("a problem").severity, 3);
    assert_eq!(checks[1], None);
    assert_eq!(
        host.received(method::SHOW_MESSAGE)[0]["message"],
        "Hello, Ada"
    );
    host.shutdown();
}
