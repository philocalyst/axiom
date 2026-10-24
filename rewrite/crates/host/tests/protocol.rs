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

#[test]
fn analysis_does_not_block_edits_or_cancellation_and_only_current_diagnostics_publish() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axiom.ax");
    std::fs::write(&path, "").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root = url::Url::from_directory_path(dir.path())
        .unwrap()
        .to_string();
    // A real, expensive compile keeps the worker occupied while the protocol
    // thread accepts cancellation and validates a subsequent UTF-16 edit.
    let mut old = String::from("use std\n");
    for i in 0..20_000 {
        old.push_str(&format!("account old{i} : bank\n"));
    }
    let current = "use std\naccount current : bank\n; 🦀\n";
    let responses = exchange(vec![
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"workspaceFolders":[{"uri":root,"name":"test"}]}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":1,"text":old}}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":9}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"workspace/symbol","params":{"query":"old19999"}}),
        serde_json::json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":2}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":current}]}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":3},"contentChanges":[{"range":{"start":{"line":2,"character":3},"end":{"line":2,"character":3}},"text":"x"}]}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"axiom/source","params":{"uri":uri}}),
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"unknown/method","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/hover","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","id":7,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let response = |id| responses.iter().find(|value| value["id"] == id).unwrap();
    assert_eq!(response(2)["error"]["code"], -32800);
    assert_eq!(responses.iter().filter(|value| value["id"] == 2).count(), 1);
    assert_eq!(
        response(3)["result"].as_array().unwrap().len(),
        1,
        "request retains its dispatched snapshot"
    );
    assert_eq!(response(4)["result"]["text"], current);
    assert_eq!(response(5)["error"]["code"], -32601);
    assert_eq!(response(6)["error"]["code"], -32602);
    let index = |predicate: &dyn Fn(&serde_json::Value) -> bool| {
        responses.iter().position(predicate).unwrap()
    };
    let edited = index(&|value| {
        value["method"] == "window/logMessage"
            && value["params"]["message"]
                .as_str()
                .is_some_and(|text| text.contains("invalid UTF-16"))
    });
    let old_completed = index(&|value| value["id"] == 3);
    assert!(
        edited < old_completed,
        "UTF-16 edits must be accepted while old immutable analysis runs"
    );
    let mut published_current = false;
    for value in &responses[edited + 1..] {
        if value["method"] == "textDocument/publishDiagnostics" && value["params"]["uri"] == uri {
            assert_eq!(
                value["params"]["version"], 2,
                "stale analysis must never publish with a current version"
            );
            published_current = true;
        }
    }
    assert!(published_current);
}

struct Client {
    child: std::process::Child,
    input: std::process::ChildStdin,
    output: std::sync::mpsc::Receiver<lsp_server::Message>,
}
impl Client {
    fn start(root: &std::path::Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_axiom"))
            .args(["--today", "2026-01-31", "lsp"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let mut output = std::io::BufReader::new(child.stdout.take().unwrap());
        let (send, receive) = std::sync::mpsc::channel();
        thread::spawn(move || {
            while let Some(message) = lsp_server::Message::read(&mut output).unwrap() {
                if send.send(message).is_err() {
                    break;
                }
            }
        });
        let mut client = Self {
            child,
            input,
            output: receive,
        };
        client.send(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"rootUri":url::Url::from_directory_path(root).unwrap().to_string()}}));
        client.response(1);
        client.send(serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}));
        client
    }
    fn send(&mut self, value: serde_json::Value) {
        let message: lsp_server::Message = serde_json::from_value(value).unwrap();
        message.write(&mut self.input).unwrap();
    }
    fn response(&self, id: i32) -> serde_json::Value {
        loop {
            let message = self
                .output
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("LSP response deadline");
            if let lsp_server::Message::Response(response) = message {
                assert_eq!(response.id, id.into());
                return serde_json::to_value(response).unwrap();
            }
        }
    }
    fn finish(mut self) {
        self.send(serde_json::json!({"jsonrpc":"2.0","id":99,"method":"shutdown","params":null}));
        self.response(99);
        self.send(serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}));
        assert!(self.child.wait().unwrap().success());
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn watched_files_reload_disk_without_replacing_open_buffers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axiom.ax");
    std::fs::write(&path, "account original : bank\n").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let overlay = "account unsaved : bank\n";
    let disk = "account external : bank\n";
    let mut client = Client::start(dir.path());
    client.send(serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":1,"text":overlay}}}));
    client.send(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"axiom/source","params":{"uri":uri}}),
    );
    assert_eq!(client.response(2)["result"]["text"], overlay);
    std::fs::write(&path, disk).unwrap();
    client.send(serde_json::json!({"jsonrpc":"2.0","method":"workspace/didChangeWatchedFiles","params":{"changes":[{"uri":uri,"type":2}]}}));
    client.send(
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"axiom/source","params":{"uri":uri}}),
    );
    assert_eq!(client.response(3)["result"]["text"], overlay);
    client.send(serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":uri}}}));
    client.send(
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"axiom/source","params":{"uri":uri}}),
    );
    assert_eq!(client.response(4)["result"]["text"], disk);
    std::fs::remove_file(&path).unwrap();
    client.send(serde_json::json!({"jsonrpc":"2.0","method":"workspace/didChangeWatchedFiles","params":{"changes":[{"uri":uri,"type":3}]}}));
    client.send(serde_json::json!({"jsonrpc":"2.0","id":5,"method":"workspace/symbol","params":{"query":"external"}}));
    assert_eq!(client.response(5)["result"], serde_json::json!([]));
    client.finish();
}

#[test]
fn memory_transport_can_embed_the_same_server() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let uri = url::Url::from_directory_path(&root).unwrap().to_string();
    let (server, client) = lsp_server::Connection::memory();
    let worker = thread::spawn(move || {
        axiom::lsp::serve_connection(server, &root, "2026-01-31".parse().unwrap())
    });
    client
        .sender
        .send(
            lsp_server::Request::new(
                1.into(),
                "initialize".into(),
                serde_json::json!({"capabilities":{},"rootUri":uri}),
            )
            .into(),
        )
        .unwrap();
    let lsp_server::Message::Response(initialized) = client
        .receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap()
    else {
        panic!("expected initialize response")
    };
    assert_eq!(initialized.id, 1.into());
    client
        .sender
        .send(lsp_server::Notification::new("initialized".into(), serde_json::json!({})).into())
        .unwrap();
    client
        .sender
        .send(lsp_server::Request::new(2.into(), "shutdown".into(), ()).into())
        .unwrap();
    let lsp_server::Message::Response(shutdown) = client
        .receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap()
    else {
        panic!("expected shutdown response")
    };
    assert_eq!(shutdown.id, 2.into());
    client
        .sender
        .send(lsp_server::Notification::new("exit".into(), ()).into())
        .unwrap();
    worker.join().unwrap().unwrap();
}

#[test]
fn semantic_tokens_fit_utf16_lines_in_crlf_documents_and_completion_checks_positions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axiom.ax");
    // The syntax lexer accepts Unicode separators inside quoted strings. Ropey
    // counts these as line breaks, so this string requires three LSP tokens.
    let source = "account checking : bank\r\n  name \"a🦀\u{2028}b\u{85}c\"\r\n";
    std::fs::write(&path, source).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root = url::Url::from_directory_path(dir.path())
        .unwrap()
        .to_string();
    let responses = exchange(vec![
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"rootUri":root}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/semanticTokens/full","params":{"textDocument":{"uri":uri}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":10}}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":11}}}),
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":99,"character":0}}}),
        serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/completion","params":{"textDocument":{"uri":uri}}}),
        serde_json::json!({"jsonrpc":"2.0","id":8,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":12}}}),
        serde_json::json!({"jsonrpc":"2.0","id":7,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let response = |id| responses.iter().find(|value| value["id"] == id).unwrap();
    let data = response(2)["result"]["data"].as_array().unwrap();
    assert_eq!(data.len() % 5, 0);
    let rope = Rope::from_str(source);
    let (mut line, mut column) = (0, 0);
    let mut strings = Vec::new();
    for token in data.as_chunks::<5>().0 {
        let delta_line = token[0].as_u64().unwrap() as u32;
        line += delta_line;
        column = if delta_line == 0 { column } else { 0 } + token[1].as_u64().unwrap() as u32;
        let length = token[2].as_u64().unwrap() as u32;
        assert!(length > 0);
        let start = position_to_byte(&rope, Position::new(line, column)).unwrap();
        let end = position_to_byte(&rope, Position::new(line, column + length)).unwrap();
        assert!(
            !source[start..end]
                .chars()
                .any(|ch| matches!(ch, '\r' | '\n' | '\u{2028}' | '\u{85}'))
        );
        if token[3] == 4 {
            strings.push((line, column, length));
        }
    }
    assert_eq!(strings, vec![(1, 7, 4), (2, 0, 1), (3, 0, 2)]);
    for id in [3, 5, 6, 8] {
        assert_eq!(response(id)["error"]["code"], -32602);
    }
    assert!(
        !response(4)["result"]["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn negotiated_rename_keeps_original_versions_when_edits_arrive_during_analysis() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axiom.ax");
    let other = dir.path().join("events.ax");
    std::fs::write(&path, "").unwrap();
    std::fs::write(&other, "2026-01-01 checking <- client 100 USD\n").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let other_uri = url::Url::from_file_path(&other).unwrap().to_string();
    let root = url::Url::from_directory_path(dir.path())
        .unwrap()
        .to_string();
    let mut original = String::from("account checking : bank\n");
    for i in 0..20_000 {
        original.push_str(&format!("account old{i} : bank\n"));
    }
    let current = "account changed : bank\n;🦀\n";
    let responses = exchange(vec![
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{"workspace":{"workspaceEdit":{"documentChanges":true}}},"rootUri":root}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":7,"text":original}}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":{"line":0,"character":9},"newName":"wallet"}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":8},"contentChanges":[{"text":current}]}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":9},"contentChanges":[{"range":{"start":{"line":1,"character":2},"end":{"line":1,"character":2}},"text":"x"}]}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"axiom/source","params":{"uri":uri}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let renamed = responses.iter().position(|value| value["id"] == 2).unwrap();
    let accepted = responses
        .iter()
        .position(|value| value["method"] == "window/logMessage")
        .unwrap();
    assert!(
        accepted < renamed,
        "edit acceptance must precede completion of the pending rename"
    );
    let result = &responses[renamed]["result"];
    assert!(result.get("changes").is_none());
    let documents = result["documentChanges"].as_array().unwrap();
    assert_eq!(documents.len(), 2);
    let open = documents
        .iter()
        .find(|edit| edit["textDocument"]["uri"] == uri)
        .unwrap();
    assert_eq!(open["textDocument"]["version"], 7);
    assert_eq!(open["edits"][0]["newText"], "wallet");
    let closed = documents
        .iter()
        .find(|edit| edit["textDocument"]["uri"] == other_uri)
        .unwrap();
    assert!(closed["textDocument"].get("version").unwrap().is_null());
    assert_eq!(closed["edits"][0]["newText"], "wallet");
    assert_eq!(
        responses.iter().find(|value| value["id"] == 3).unwrap()["result"]["text"],
        current
    );
}

#[test]
fn quick_fixes_negotiate_versioned_document_changes_and_legacy_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axiom.ax");
    let source = "account checking : bank\r\n\tname \"Checking\"\r\n";
    std::fs::write(&path, source).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root = url::Url::from_directory_path(dir.path())
        .unwrap()
        .to_string();
    for versioned in [false, true] {
        let responses = exchange(vec![
            serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{"workspace":{"workspaceEdit":{"documentChanges":versioned}}},"rootUri":root}}),
            serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":42,"text":source}}}),
            serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/codeAction","params":{"textDocument":{"uri":uri},"range":{"start":{"line":0,"character":0},"end":{"line":2,"character":0}},"context":{"diagnostics":[]}}}),
            serde_json::json!({"jsonrpc":"2.0","id":3,"method":"shutdown","params":null}),
            serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
        ]);
        let actions = responses.iter().find(|value| value["id"] == 2).unwrap()["result"]
            .as_array()
            .unwrap();
        assert_eq!(actions.len(), 1);
        let edit = &actions[0]["edit"];
        let edits = if versioned {
            assert!(edit.get("changes").is_none());
            assert_eq!(
                edit["documentChanges"][0]["textDocument"],
                serde_json::json!({"uri":uri,"version":42})
            );
            &edit["documentChanges"][0]["edits"]
        } else {
            assert!(edit.get("documentChanges").is_none());
            &edit["changes"][&uri]
        };
        assert_eq!(edits[0]["newText"], "  ");
        assert_eq!(
            edits[0]["range"],
            serde_json::json!({"start":{"line":1,"character":0},"end":{"line":1,"character":1}})
        );
    }
}
