# Aura SDK

Aura 편집기의 확장을 Rust로 만드는 SDK입니다. 확장은 Aura가 띄우는 별도의 프로그램이고, 표준 입출력으로 JSON-RPC 2.0(LSP의 `Content-Length` 프레임)을 주고받습니다. 프로토콜 버전은 1.0.0입니다.

*English: an SDK for writing extensions of the Aura editor in Rust. An extension is a program Aura starts and talks to over stdio with JSON-RPC 2.0 (LSP `Content-Length` framing). Protocol version 1.0.0. See [English summary](#english-summary).*

## 구성

| 폴더 | 내용 |
|---|---|
| `aura-protocol` | 메서드 이름, 메시지 타입, 권한, 프레이밍, manifest(`package.json`) 형식 |
| `aura-extension-sdk` | 확장이 쓰는 크레이트. 코드에서는 `aura_ext`입니다. `window`, `workspace`, `commands`와 테스트용 가짜 host(`aura_ext::testing`)가 있습니다 |
| `examples/hello` | 명령 두 개와 상태 표시줄 항목 하나를 가진 표본 확장 |

의존성은 `serde`와 `serde_json`뿐이고, 모든 크레이트가 `unsafe`를 금지합니다. Rust 1.89 이상이 필요합니다.

## 시작하기

```toml
[dependencies]
aura-extension-sdk = { git = "https://github.com/softkr/Aura-sdk" }
serde_json = "1"
```

```rust
use aura_ext::{Context, Extension, Result, run};

struct Hello;

impl Extension for Hello {
    fn activate(&mut self, cx: &mut Context) -> Result<()> {
        cx.commands().register("hello.say", |cx, _args| {
            let folders = cx.workspace().workspace_folders().len();
            cx.window()
                .show_information_message(&format!("Hello, {folders} folder(s)"), &[])?;
            Ok(serde_json::Value::Null)
        });
        Ok(())
    }
}

fn main() -> Result<()> {
    run(Hello)
}
```

`package.json`은 `examples/hello/package.json`을 보면 됩니다. 프로그램을 실행하려면 `engines.aura`와 `aura.main`이 있어야 하고, 권한이 필요한 메서드를 쓰려면 `aura.permissions`에 적어야 합니다.

## 묶고 설치하기

macOS에서 다음을 돌리면 확장을 release로 빌드해 `<publisher>.<name>-<version>.auraext`와 `.sha256`을 씁니다.

```sh
scripts/pack.sh examples/hello          # examples/hello/dist/ 에 씀
scripts/pack.sh <확장 폴더> <출력 폴더>
```

`.auraext`는 zip이고 모든 것이 `extension/` 아래에 있습니다. `package.json`, `aura.main`의 `darwin-arm64`·`darwin-x64` 프로그램(`bin/<platform>/<program>`, `<program>`은 그 폴더 Cargo 패키지의 binary 이름), 있으면 `README.md`, `CHANGELOG.md`, `LICENSE`, `NOTICES.md`, `icon.png`, `language-configuration.json`, `themes/`, `snippets/`, `syntaxes/`가 들어갑니다. 이름이 `.`으로 시작하는 파일은 넣지 않고, link는 가리키는 파일의 내용으로 넣습니다. 내 컴퓨터의 경로는 binary에서 지웁니다. 묶을 파일에 `/Users/`나 `/Volumes/` 경로, 또는 개인 키나 token처럼 보이는 글자가 남아 있으면 실패하고 아무것도 쓰지 않습니다. 이 검사는 사람의 검토를 대신하지 않습니다. `darwin-x64`는 `rustup target add x86_64-apple-darwin`이 필요합니다.

Aura에서는 `Extensions: Install from File...`로 설치합니다. 같은 확장의 새 파일을 설치하면 업데이트이고, 지우는 것은 Extensions 뷰의 Uninstall입니다. 서명은 없고 설치 질문에 파일의 SHA-256이 보입니다.

## 알아 둘 것

- 표준 출력은 프로토콜 전용입니다. `println!`을 쓰지 말고 `log_message`나 출력 채널을 쓰세요.
- 핸들러는 한 스레드에서 하나씩 실행되고, 요청은 Aura가 답할 때까지 기다립니다. 명령이 3초 넘게 Aura에 아무것도 보내지 않으면 Aura가 확장을 응답 없음으로 표시할 수 있습니다. 긴 일은 `Context::spawn`으로 넘기세요.
- 종료할 때 Aura는 `deactivate`를 5초까지 기다립니다.
- `commands().execute`의 결과는 Aura 1.0에서 항상 `null`입니다.
- 열린 문서의 사본은 `workspace.read` 권한과 `aura.documentSelector`가 있을 때만 옵니다. 열 위치는 UTF-16 단위입니다.
- tree view, webview, terminal, decoration, diagnostics, secrets, clipboard, language server 요청과 `setContext`에는 아직 타입이 있는 API가 없습니다. 메서드 이름은 `aura_ext::protocol::method`에 있고 `Client::request`와 `Client::notify`로 보낼 수 있지만, Aura가 그 메서드에 답하거나 알림을 보내도 SDK가 확장에 전달하는 것은 위에 적은 것뿐입니다.

## 테스트

`aura_ext::testing::FakeHost`로 Aura 없이 시험합니다. 권한이 없는 메서드는 거절하고, 답은 테스트가 정합니다. Aura의 크기·개수 제한은 흉내 내지 않고 파일도 건드리지 않습니다. 예시는 `examples/hello/tests/host.rs`에 있습니다.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
scripts/test-pack.sh
```

## English summary

`aura-protocol` holds the wire definitions, `aura-extension-sdk` (imported as `aura_ext`) is what an extension depends on, and `examples/hello` is a sample with a test against the fake host. Implement `Extension`, register commands and event handlers in `activate`, and call `run`. Never write to standard output. Methods a permission guards need it in `aura.permissions` of `package.json`. `scripts/pack.sh <extension folder>` builds an extension and writes the `.auraext` file Aura installs with Extensions: Install from File... (macOS).

## License

MIT. See [LICENSE](LICENSE).
