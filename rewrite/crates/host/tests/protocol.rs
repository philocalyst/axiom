use axiom::lsp::{byte_to_position, position_to_byte};
use lsp_types::Position;
use ropey::Rope;
use std::{
    io::Write,
    process::{Command, Stdio},
    thread,
};
#[test]
fn utf16_ranges_handle_astral_characters_crlf_and_invalid_boundaries() {
    let rope = Rope::from_str("a🦀b\r\ncafé\n");
    assert_eq!(position_to_byte(&rope, Position::new(0, 3)), Some(5));
    assert_eq!(position_to_byte(&rope, Position::new(0, 2)), None);
    assert_eq!(position_to_byte(&rope, Position::new(1, 4)), Some(13));
    assert_eq!(byte_to_position(&rope, 5), Some(Position::new(0, 3)));
    assert!(byte_to_position(&rope, 3).is_none());
}
fn message(value: serde_json::Value) -> String {
    let text = value.to_string();
    format!("Content-Length: {}\r\n\r\n{text}", text.len())
}
#[test]
fn real_stdio_lsp_initializes_diagnoses_hovers_renames_and_shuts_down() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axiom.ax");
    let source = "account checking : bank\n2026-01-01 checking <- client 100 USD\n";
    std::fs::write(&path, source).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let virtual_uri = url::Url::from_file_path(dir.path().join("temporary.ax"))
        .unwrap()
        .to_string();
    let root = url::Url::from_directory_path(dir.path())
        .unwrap()
        .to_string();
    let messages = [
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"workspaceFolders":[{"uri":root,"name":"test"}]}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":1,"text":source}}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":15}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":15},"newName":"wallet"}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"textDocument/semanticTokens/full","params":{"textDocument":{"uri":uri}}}),
        serde_json::json!({"jsonrpc":"2.0","id":8,"method":"textDocument/references","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":15},"context":{"includeDeclaration":false}}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":virtual_uri,"languageId":"axiom","version":1,"text":"account temporary : bank\n"}}}),
        serde_json::json!({"jsonrpc":"2.0","id":6,"method":"workspace/symbol","params":{"query":"temporary"}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":virtual_uri}}}),
        serde_json::json!({"jsonrpc":"2.0","id":7,"method":"workspace/symbol","params":{"query":"temporary"}}),
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ];
    let responses = exchange(messages.into());
    let response = |id| responses.iter().find(|v| v["id"] == id).unwrap();
    assert_eq!(
        response(1)["result"]["capabilities"]["positionEncoding"],
        "utf-16"
    );
    assert!(
        response(2)["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("100 USD")
    );
    let edits = response(3)["result"]["changes"][&uri].as_array().unwrap();
    assert_eq!(edits.len(), 2);
    assert!(response(4)["result"]["data"].as_array().unwrap().len() > 10);
    assert!(response(5)["result"].is_null());
    assert_eq!(response(6)["result"].as_array().unwrap().len(), 1);
    assert_eq!(response(7)["result"].as_array().unwrap().len(), 0);
    assert_eq!(response(8)["result"].as_array().unwrap().len(), 1);
    assert!(
        responses
            .iter()
            .any(|v| v["method"] == "textDocument/publishDiagnostics"
                && v["params"]["uri"] == virtual_uri
                && v["params"]["diagnostics"] == serde_json::json!([]))
    );
}

fn exchange(messages: Vec<serde_json::Value>) -> Vec<serde_json::Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_axiom"))
        .args(["--today", "2026-01-31", "lsp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let writer = thread::spawn(move || {
        for value in messages {
            input.write_all(message(value).as_bytes()).unwrap();
        }
        drop(input);
    });
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut text = String::from_utf8(output.stdout).unwrap();
    let mut responses = Vec::new();
    while !text.is_empty() {
        let end = text.find("\r\n\r\n").unwrap();
        let length = text[..end]
            .strip_prefix("Content-Length: ")
            .unwrap()
            .parse::<usize>()
            .unwrap();
        let value =
            serde_json::from_str::<serde_json::Value>(&text[end + 4..end + 4 + length]).unwrap();
        responses.push(value);
        text = text[end + 4 + length..].to_string();
    }
    responses
}

#[test]
fn shipped_modules_are_navigable_and_cannot_be_renamed_or_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axiom.ax");
    std::fs::write(&path, "use std\naccount checking : bank\n").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root = url::Url::from_directory_path(dir.path())
        .unwrap()
        .to_string();
    let module = "axiom:/systems/std.ax";
    let responses = exchange(vec![
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"workspaceFolders":[{"uri":root,"name":"test"}]}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":21}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"axiom/source","params":{"uri":module}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"textDocument/prepareRename","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":21}}}),
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":21},"newName":"renamed"}}),
        serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/formatting","params":{"textDocument":{"uri":module},"options":{"tabSize":2,"insertSpaces":true}}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":module,"languageId":"axiom","version":1,"text":"overwritten"}}}),
        serde_json::json!({"jsonrpc":"2.0","id":7,"method":"axiom/source","params":{"uri":module}}),
        serde_json::json!({"jsonrpc":"2.0","id":8,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let response = |id| responses.iter().find(|value| value["id"] == id).unwrap();
    assert_eq!(response(2)["result"]["uri"], module);
    assert_eq!(response(3)["result"]["readOnly"], true);
    assert!(
        response(3)["result"]["text"]
            .as_str()
            .unwrap()
            .contains("system std")
    );
    assert!(response(4)["result"].is_null());
    assert!(
        response(5)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("shipped-system")
    );
    assert_eq!(response(6)["result"], serde_json::json!([]));
    assert_eq!(response(7)["result"], response(3)["result"]);
}
