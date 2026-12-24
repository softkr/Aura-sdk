//! The smallest useful extension: two commands and a status bar item.

use aura_ext::protocol::types::{Command, InputBoxParams, Validation};
use aura_ext::{Context, Extension, Result, StatusBarAlignment, run};
use serde_json::Value;

struct Hello;

impl Extension for Hello {
    fn activate(&mut self, cx: &mut Context) -> Result<()> {
        cx.commands().register("hello.say", |cx, _args| {
            let folders = cx.workspace().workspace_folders().len();
            cx.window()
                .show_information_message(&format!("Hello, {folders} folder(s)"), &[])?;
            Ok(Value::Null)
        });
        cx.commands().register("hello.greet", |cx, _args| {
            let input = InputBoxParams {
                prompt: Some("Your name".to_owned()),
                ..InputBoxParams::default()
            };
            let name = cx.window().show_validated_input_box(input, |value| {
                value.trim().is_empty().then(|| Validation {
                    message: "Enter a name.".to_owned(),
                    severity: 3,
                })
            })?;
            if let Some(name) = name {
                cx.window()
                    .show_information_message(&format!("Hello, {name}"), &[])?;
            }
            Ok(Value::Null)
        });

        let mut item = cx
            .window()
            .create_status_bar_item("hello", StatusBarAlignment::Left, 10.0);
        item.text = "$(smiley) Hello".to_owned();
        item.command = Some(Command {
            command: "hello.say".to_owned(),
            arguments: Vec::new(),
        });
        item.show()?;
        cx.subscribe(item);
        Ok(())
    }
}

fn main() -> Result<()> {
    run(Hello)
}
