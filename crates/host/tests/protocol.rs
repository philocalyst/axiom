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
fn formatting_uses_the_shared_layout_and_preserves_editor_line_endings() {
    let source = "// café\r\n2026-01-05   a -> b  5 USD";
    let canonical = "// café\r\n2026-01-05 a -> b 5 USD";
    for (source, expected) in [
        (source, Some(canonical)),
        (canonical, None),
        ("2026-01-05   a -> b 5 USD \"oops", None),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("axiom.ax");
        std::fs::write(&path, source).unwrap();
        let uri = url::Url::from_file_path(&path).unwrap().to_string();
        let root = url::Url::from_directory_path(dir.path())
            .unwrap()
            .to_string();
        let responses = exchange(vec![
            serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"workspaceFolders":[{"uri":root,"name":"test"}]}}),
            serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":1,"text":source}}}),
            serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/formatting","params":{"textDocument":{"uri":uri},"options":{"tabSize":2,"insertSpaces":true}}}),
            serde_json::json!({"jsonrpc":"2.0","id":3,"method":"shutdown","params":null}),
            serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
        ]);
        let edits = responses.iter().find(|v| v["id"] == 2).unwrap()["result"]
            .as_array()
            .unwrap();
        if let Some(expected) = expected {
            assert_eq!(edits.len(), 1);
            assert_eq!(edits[0]["newText"], expected);
            let end = byte_to_position(&Rope::from_str(source), source.len()).unwrap();
            assert_eq!(edits[0]["range"]["end"], serde_json::to_value(end).unwrap());
        } else {
            assert!(edits.is_empty());
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
    }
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
fn file_root_keeps_one_source_identity_through_open_edit_hover_and_close() {
    use lsp_server::{Connection, Message, Notification, Request};
    use std::time::Duration;

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("actual.ax");
    let disk = "account original : bank\n2026-01-01 original <- client 100 USD\n";
    let overlay = "account checking : bank\n2026-01-01 checking <- client 200 USD\n";
    let edited = "account checking : bank\n2026-01-01 checking <- client 300 USD\n";
    std::fs::write(&root, disk).unwrap();
    let uri = url::Url::from_file_path(&root).unwrap().to_string();
    let (server, client) = Connection::memory();
    let worker = thread::spawn(move || {
        axiom::lsp::serve_connection(server, &root, "2026-01-31".parse().unwrap())
    });
    let send = |message: Message| client.sender.send(message).unwrap();
    send(
        Request::new(
            1.into(),
            "initialize".into(),
            serde_json::json!({"rootUri":uri,"capabilities":{}}),
        )
        .into(),
    );
    recv_response(&client, 1);
    send(Notification::new("initialized".into(), serde_json::json!({})).into());

    send(Notification::new(
        "textDocument/didOpen".into(),
        serde_json::json!({"textDocument":{"uri":uri,"languageId":"axiom","version":1,"text":overlay}}),
    ).into());
    assert_eq!(
        recv_diagnostic_version(&client, &uri, 1)["params"]["version"],
        1
    );
    send(
        Request::new(
            2.into(),
            "axiom/source".into(),
            serde_json::json!({"uri":uri}),
        )
        .into(),
    );
    assert_eq!(recv_response(&client, 2)["text"], overlay);

    send(Notification::new(
        "textDocument/didChange".into(),
        serde_json::json!({"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":edited}]}),
    ).into());
    assert_eq!(
        recv_diagnostic_version(&client, &uri, 2)["params"]["version"],
        2
    );
    send(
        Request::new(
            3.into(),
            "textDocument/hover".into(),
            serde_json::json!({"textDocument":{"uri":uri},"position":{"line":1,"character":15}}),
        )
        .into(),
    );
    assert!(
        recv_response(&client, 3)["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("300 USD")
    );

    send(
        Notification::new(
            "textDocument/didClose".into(),
            serde_json::json!({"textDocument":{"uri":uri}}),
        )
        .into(),
    );
    send(
        Request::new(
            4.into(),
            "axiom/source".into(),
            serde_json::json!({"uri":uri}),
        )
        .into(),
    );
    assert_eq!(recv_response(&client, 4)["text"], disk);
    send(Request::new(5.into(), "shutdown".into(), ()).into());
    recv_response(&client, 5);
    send(Notification::new("exit".into(), ()).into());
    worker.join().unwrap().unwrap();

    fn recv_response(client: &Connection, id: i32) -> serde_json::Value {
        loop {
            match client
                .receiver
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                Message::Response(response) if response.id == id.into() => {
                    return response.result.unwrap_or(serde_json::Value::Null);
                }
                Message::Response(response) if response.error.is_some() => {
                    panic!("unexpected LSP error: {:?}", response.error);
                }
                _ => {}
            }
        }
    }

    fn recv_diagnostic_version(client: &Connection, uri: &str, version: i32) -> serde_json::Value {
        loop {
            let Message::Notification(notification) = client
                .receiver
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            else {
                continue;
            };
            if notification.method == "textDocument/publishDiagnostics"
                && notification.params["uri"] == uri
                && notification.params["version"] == version
            {
                return serde_json::json!({"method":notification.method,"params":notification.params});
            }
        }
    }
}

#[test]
fn declined_file_watch_registration_logs_and_keeps_the_server_alive() {
    use lsp_server::{Connection, Message, Notification, Request, Response};
    use std::time::Duration;

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().to_path_buf();
    let root_uri = url::Url::from_directory_path(&root).unwrap().to_string();
    let (server, client) = Connection::memory();
    let worker = thread::spawn(move || {
        axiom::lsp::serve_connection(server, &root, "2026-01-31".parse().unwrap())
    });
    client
        .sender
        .send(
            Request::new(
                1.into(),
                "initialize".into(),
                serde_json::json!({
                    "rootUri":root_uri,
                    "capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}
                }),
            )
            .into(),
        )
        .unwrap();
    let Message::Response(initialized) = client
        .receiver
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
    else {
        panic!("expected initialize response")
    };
    assert_eq!(initialized.id, 1.into());
    client
        .sender
        .send(Notification::new("initialized".into(), serde_json::json!({})).into())
        .unwrap();
    let Message::Request(registration) = client
        .receiver
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
    else {
        panic!("expected file-watch registration")
    };
    client
        .sender
        .send(Response::new_err(registration.id, -32601, "registration rejected".into()).into())
        .unwrap();
    loop {
        let Message::Notification(notification) = client
            .receiver
            .recv_timeout(Duration::from_secs(10))
            .unwrap()
        else {
            continue;
        };
        if notification.method == "window/logMessage" {
            assert!(
                notification.params["message"]
                    .as_str()
                    .unwrap()
                    .contains("declined")
            );
            break;
        }
    }
    client
        .sender
        .send(Request::new(2.into(), "shutdown".into(), ()).into())
        .unwrap();
    let Message::Response(shutdown) = client
        .receiver
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
    else {
        panic!("expected shutdown response")
    };
    assert_eq!(shutdown.id, 2.into());
    client
        .sender
        .send(Notification::new("exit".into(), ()).into())
        .unwrap();
    worker.join().unwrap().unwrap();
}

#[test]
fn workspace_folders_keep_nested_books_isolated_and_clear_removed_root_diagnostics() {
    use lsp_server::{Connection, Message, Notification, Request};
    use std::time::Duration;

    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("parent");
    let child = parent.join("child");
    let other = directory.path().join("other");
    std::fs::create_dir_all(&child).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let parent_file = parent.join("same.ax");
    let child_file = child.join("same.ax");
    let other_file = other.join("same.ax");
    std::fs::write(&parent_file, "account shared : bank\n").unwrap();
    std::fs::write(
        &child_file,
        "account shared : bank\naccount child_only : bank\n",
    )
    .unwrap();
    std::fs::write(&other_file, "account shared : bank\n").unwrap();
    let parent_uri = url::Url::from_directory_path(&parent).unwrap().to_string();
    let child_uri = url::Url::from_directory_path(&child).unwrap().to_string();
    let other_uri = url::Url::from_directory_path(&other).unwrap().to_string();
    let child_file_uri = url::Url::from_file_path(&child_file).unwrap().to_string();
    let other_file_uri = url::Url::from_file_path(&other_file).unwrap().to_string();
    let (server, client) = Connection::memory();
    let worker = thread::spawn(move || {
        axiom::lsp::serve_connection(server, &parent, "2026-01-31".parse().unwrap())
    });
    let send = |message: Message| client.sender.send(message).unwrap();
    send(Request::new(
        1.into(),
        "initialize".into(),
        serde_json::json!({
            "capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}},
            "workspaceFolders":[{"uri":parent_uri,"name":"parent"},{"uri":other_uri,"name":"other"}]
        }),
    ).into());
    let initialized = recv_response(&client, 1);
    assert_eq!(
        initialized["capabilities"]["workspace"]["workspaceFolders"]["supported"],
        true
    );
    send(Notification::new("initialized".into(), serde_json::json!({})).into());
    let Message::Request(registration) = client
        .receiver
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
    else {
        panic!("expected dynamic watched-file registration")
    };
    assert_eq!(registration.method, "client/registerCapability");
    assert_eq!(
        registration.params["registrations"][0]["method"],
        "workspace/didChangeWatchedFiles"
    );
    assert_eq!(
        registration.params["registrations"][0]["registerOptions"]["watchers"][0]["globPattern"],
        "**/*.ax"
    );
    send(lsp_server::Response::new_ok(registration.id, serde_json::Value::Null).into());

    // The parent initially sees child files, then the folder notification
    // moves them into an independent nested project.
    send(
        Notification::new(
            "workspace/didChangeWorkspaceFolders".into(),
            serde_json::json!({"event":{"added":[{"uri":child_uri,"name":"child"}],"removed":[]}}),
        )
        .into(),
    );
    send(
        Request::new(
            2.into(),
            "workspace/symbol".into(),
            serde_json::json!({"query":"shared"}),
        )
        .into(),
    );
    let symbols = recv_response(&client, 2);
    assert_eq!(
        symbols.as_array().unwrap().len(),
        3,
        "same names remain isolated per root"
    );
    assert_eq!(
        symbols[0]["location"]["uri"],
        url::Url::from_file_path(&child_file).unwrap().as_str()
    );

    // Open-buffer edits are routed to the deepest root and preserve the exact
    // client URI/version while the other two projects remain cached.
    send(Notification::new(
        "textDocument/didOpen".into(),
        serde_json::json!({"textDocument":{"uri":child_file_uri,"languageId":"axiom","version":1,"text":"account shared : bank\naccount from_buffer : bank\n"}}),
    ).into());
    assert_eq!(
        recv_diagnostic_version(&client, &child_file_uri, 1)["params"]["version"],
        1
    );
    send(
        Request::new(
            3.into(),
            "workspace/symbol".into(),
            serde_json::json!({"query":"from_buffer"}),
        )
        .into(),
    );
    assert_eq!(recv_response(&client, 3).as_array().unwrap().len(), 1);
    send(Notification::new(
        "textDocument/didChange".into(),
        serde_json::json!({"textDocument":{"uri":child_file_uri,"version":2},"contentChanges":[{"text":"account shared : bank\naccount edited_buffer : bank\n"}]}),
    ).into());
    assert_eq!(
        recv_diagnostic_version(&client, &child_file_uri, 2)["params"]["version"],
        2
    );
    std::fs::write(&child_file, "account changed_on_disk : bank\n").unwrap();
    send(
        Notification::new(
            "workspace/didChangeWatchedFiles".into(),
            serde_json::json!({"changes":[{"uri":child_file_uri,"type":2}]}),
        )
        .into(),
    );
    send(
        Request::new(
            8.into(),
            "axiom/source".into(),
            serde_json::json!({"uri":child_file_uri}),
        )
        .into(),
    );
    assert_eq!(
        recv_response(&client, 8)["text"],
        "account shared : bank\naccount edited_buffer : bank\n",
        "an open buffer takes precedence over the watched disk contents"
    );
    send(
        Request::new(
            4.into(),
            "workspace/symbol".into(),
            serde_json::json!({"query":"edited_buffer"}),
        )
        .into(),
    );
    assert_eq!(recv_response(&client, 4).as_array().unwrap().len(), 1);
    send(
        Request::new(
            5.into(),
            "workspace/symbol".into(),
            serde_json::json!({"query":"from_buffer"}),
        )
        .into(),
    );
    assert!(recv_response(&client, 5).as_array().unwrap().is_empty());

    // A removed independent root loses its disk source and open buffer. The
    // old published URI must receive an empty diagnostic set.
    send(Notification::new(
        "textDocument/didOpen".into(),
        serde_json::json!({"textDocument":{"uri":other_file_uri,"languageId":"axiom","version":7,"text":"account broken : bank\n\"unterminated\n"}}),
    ).into());
    let nonempty = recv_diagnostics(&client, &other_file_uri, false);
    assert!(
        !nonempty["params"]["diagnostics"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    std::fs::remove_dir_all(&other).unwrap();
    send(
        Notification::new(
            "workspace/didChangeWorkspaceFolders".into(),
            serde_json::json!({"event":{"added":[],"removed":[{"uri":other_uri,"name":"other"}]}}),
        )
        .into(),
    );
    let cleared = recv_diagnostics(&client, &other_file_uri, true);
    assert!(
        cleared["params"]["diagnostics"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Removing the nested root reassigns its still-open document to the
    // parent, which now owns the file; the captured buffer remains visible.
    std::fs::remove_dir_all(&child).unwrap();
    send(
        Notification::new(
            "workspace/didChangeWorkspaceFolders".into(),
            serde_json::json!({"event":{"added":[],"removed":[{"uri":child_uri,"name":"child"}]}}),
        )
        .into(),
    );
    send(
        Request::new(
            6.into(),
            "workspace/symbol".into(),
            serde_json::json!({"query":"edited_buffer"}),
        )
        .into(),
    );
    assert_eq!(recv_response(&client, 6).as_array().unwrap().len(), 1);

    send(Request::new(7.into(), "shutdown".into(), ()).into());
    recv_response(&client, 7);
    send(Notification::new("exit".into(), ()).into());
    worker.join().unwrap().unwrap();

    fn recv_response(client: &Connection, id: i32) -> serde_json::Value {
        loop {
            match client
                .receiver
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                Message::Response(response) if response.id == id.into() => {
                    return response.result.unwrap_or(serde_json::Value::Null);
                }
                Message::Response(response) if response.error.is_some() => {
                    panic!("unexpected LSP error: {:?}", response.error);
                }
                _ => {}
            }
        }
    }

    fn recv_diagnostics(client: &Connection, uri: &str, empty: bool) -> serde_json::Value {
        loop {
            let Message::Notification(notification) = client
                .receiver
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            else {
                continue;
            };
            if notification.method == "textDocument/publishDiagnostics"
                && notification.params["uri"] == uri
                && notification.params["diagnostics"]
                    .as_array()
                    .is_some_and(|d| d.is_empty() == empty)
            {
                return serde_json::json!({"method":notification.method,"params":notification.params});
            }
        }
    }

    fn recv_diagnostic_version(client: &Connection, uri: &str, version: i32) -> serde_json::Value {
        loop {
            let Message::Notification(notification) = client
                .receiver
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            else {
                continue;
            };
            if notification.method == "textDocument/publishDiagnostics"
                && notification.params["uri"] == uri
                && notification.params["version"] == version
            {
                return serde_json::json!({"method":notification.method,"params":notification.params});
            }
        }
    }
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

#[test]
fn loan_statement_actions_preserve_the_authored_file_range_and_buffer_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axiom.ax");
    let source = "// lender 🦀\nuse std\naccount checking : bank\nopening 2025-01-01\n  checking 900000 USD\ncontract home-loan with lender\n  loan 120000 USD on 2025-01-15 at 6% over 3y\n  monthly on 1 from checking\n  from 2025-02-01\n2025-01-15 home-loan\n2025-02-01 home-loan\n2025-02-28 home-loan = 115000 USD\n";
    std::fs::write(&path, source).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root = url::Url::from_directory_path(dir.path())
        .unwrap()
        .to_string();
    let responses = exchange(vec![
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{"workspace":{"workspaceEdit":{"documentChanges":true}}},"rootUri":root}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":42,"text":source}}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/codeAction","params":{"textDocument":{"uri":uri},"range":{"start":{"line":11,"character":0},"end":{"line":11,"character":30}},"context":{"diagnostics":[]}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let actions = responses.iter().find(|value| value["id"] == 2).unwrap()["result"]
        .as_array()
        .unwrap();
    assert_eq!(actions.len(), 1, "{actions:?}");
    let edit = &actions[0]["edit"]["documentChanges"][0];
    assert_eq!(
        edit["textDocument"],
        serde_json::json!({"uri":uri,"version":42})
    );
    assert_eq!(
        edit["edits"][0]["newText"],
        "2025-02-28 checking -> home-loan 1949.37 USD\n"
    );
    assert_eq!(
        edit["edits"][0]["range"],
        serde_json::json!({"start":{"line":11,"character":0},"end":{"line":11,"character":0}})
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), source);
}

#[test]
fn semantic_rename_selects_address_components_and_preserves_inferred_kind() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("axiom.ax");
    let source = "use std\nentity me : person\nentity acme : org\nkind pension : asset\n  has employer org\naccount me/acme/pension\nopening 2026-01-01\n  me/pension 10 USD\n";
    std::fs::write(&path, source).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut client = Client::start(dir.path());
    for (id, method, position) in [
        (2, "textDocument/prepareRename", (5, 19)),
        (3, "textDocument/prepareRename", (5, 12)),
        (4, "textDocument/definition", (5, 12)),
    ] {
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":method,"params":{"textDocument":{"uri":uri},"position":{"line":position.0,"character":position.1}}}));
        let response = client.response(id);
        match id {
            2 => {
                assert_eq!(response["result"]["placeholder"], "pension");
                assert_eq!(response["result"]["range"]["start"]["character"], 16)
            }
            3 => assert_eq!(response["result"]["placeholder"], "acme"),
            _ => assert_eq!(response["result"]["range"]["start"]["line"], 2),
        }
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":5,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":{"line":5,"character":19},"newName":"retirement"}}));
    let response = client.response(5);
    let edits = response["result"]["changes"][&uri].as_array().unwrap();
    assert_eq!(edits.len(), 3);
    assert!(edits.iter().any(|e| e["newText"] == " : pension"));
    assert!(
        edits.iter().filter(|e| e["newText"] == "retirement").all(
            |e| e["range"]["start"]["character"] == 16 || e["range"]["start"]["character"] == 5
        )
    );
    client.send(serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/prepareRename","params":{"textDocument":{"uri":uri},"position":{"line":1,"character":8}}}));
    assert!(client.response(6)["result"].is_null());
    client.finish();
}

fn service_position(text: &str, needle: &str) -> Position {
    byte_to_position(
        &Rope::from_str(text),
        text.find(needle).unwrap() + needle.len(),
    )
    .unwrap()
}
fn service_text(text: &str, range: lsp_types::Range) -> &str {
    let rope = Rope::from_str(text);
    &text
        [position_to_byte(&rope, range.start).unwrap()..position_to_byte(&rope, range.end).unwrap()]
}
#[test]
fn stdio_open_claims_share_signatures_and_exact_code_navigation() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    let text = "base USD\nentity client\nlaw inspect\n  each year\n  count open(^invoice) as observed\n2026-01-01 client owes me 100 USD ^invoice\n";
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut client = Client::start(directory.path());
    client.send(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri},"position":service_position(text,"open(")}}));
    let signature = client.response(2);
    assert_eq!(signature["result"]["signatures"][0]["label"], "open(code)");
    assert_eq!(signature["result"]["activeParameter"], 0);
    client.send(serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":service_position(text,"open(^inv")}}));
    let response = client.response(3);
    let definitions: Vec<lsp_types::Location> =
        serde_json::from_value(response["result"].clone()).unwrap();
    assert_eq!(definitions.len(), 1);
    assert_eq!(definitions[0].range.start.line, 5);
    assert!(service_text(text, definitions[0].range).contains("^invoice"));
    client.finish();
}
#[test]
fn stdio_services_navigate_exact_motion_codes_and_offer_real_builtin_context() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    let other = directory.path().join("other.ax");
    let text = "use std\r\nuse us\r\nentity client\r\naccount assets/checking : bank\r\n  law inspect\r\n    on in\r\n    let checking = 1\r\n    require checking == 1\r\n    count max(1 USD, min(2 USD, 3 USD)) as assessed\r\n2026-01-01 checking <- client 10 USD ^fact-0123456789 \"🦀 checking\"\r\n2026-01-02 checking <- client 20 USD ^fact-0123456789\r\n2026-01-03 checking <- client 30 USD ^fact-other\r\n";
    let other_text = "2026-01-04 checking <- client 40 USD ^fact-0123456789\n";
    std::fs::write(&path, text).unwrap();
    std::fs::write(&other, other_text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let other_uri = url::Url::from_file_path(&other).unwrap().to_string();
    let mut client = Client::start(directory.path());
    for (id, needle, name, argument) in [
        (2, "count max(", "max", 0),
        (3, "min(2 USD, ", "min", 1),
        (4, "min(2 USD, 3 USD)", "max", 1),
    ] {
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri},"position":service_position(text,needle)}}));
        let result = client.response(id);
        let help: lsp_types::SignatureHelp =
            serde_json::from_value(result["result"].clone()).unwrap();
        assert!(help.signatures[0].label.starts_with(name));
        assert_eq!(help.active_parameter, Some(argument));
        assert!(help.signatures[0].documentation.is_some());
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":5,"method":"textDocument/hover","params":{"textDocument":{"uri":uri},"position":service_position(text,"count ma")}}));
    let hover = client.response(5);
    assert!(
        hover["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("max(first, ...values)")
    );
    client.send(serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":8,"character":10}}}));
    let completion = client.response(6);
    for builtin in axiom_kernel::expr::Builtin::ALL {
        let info = builtin.signature();
        assert!(
            completion["result"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["label"] == info.name
                    && item["detail"] == info.label
                    && item["documentation"].is_string())
        );
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":7,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":service_position(text,"^fact-012345")}}));
    let definitions = client.response(7);
    let locations: Vec<lsp_types::Location> =
        serde_json::from_value(definitions["result"].clone()).unwrap();
    assert_eq!(locations.len(), 3);
    for location in &locations {
        let source = if location.uri.as_str() == uri {
            text
        } else {
            assert_eq!(location.uri.as_str(), other_uri);
            other_text
        };
        assert!(service_text(source, location.range).contains("^fact-0123456789"));
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":8,"method":"textDocument/references","params":{"textDocument":{"uri":uri},"position":service_position(text,"^fact-012345"),"context":{"includeDeclaration":false}}}));
    let refs = client.response(8);
    assert_eq!(refs["result"].as_array().unwrap().len(), 3);
    client.send(serde_json::json!({"jsonrpc":"2.0","id":9,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":uri},"position":service_position(text,"assets/check")}}));
    let response = client.response(9);
    let highlights: Vec<lsp_types::DocumentHighlight> =
        serde_json::from_value(response["result"].clone()).unwrap();
    assert_eq!(highlights.len(), 4);
    assert_eq!(
        highlights
            .iter()
            .filter(|highlight| highlight.kind == Some(lsp_types::DocumentHighlightKind::WRITE))
            .count(),
        1
    );
    for highlight in &highlights {
        assert_eq!(service_text(text, highlight.range), "checking");
    }
    for (id, needle) in [(10, "let check"), (11, "require check"), (12, "🦀 check")] {
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":uri},"position":service_position(text,needle)}}));
        assert_eq!(
            client.response(id)["result"].as_array().unwrap().len(),
            if id == 12 { 0 } else { 2 }
        );
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":13,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":uri},"position":service_position(text,"^fact-012345")}}));
    let labels = client.response(13);
    assert_eq!(labels["result"].as_array().unwrap().len(), 2);
    let positions = vec![
        service_position(text, "assets/check"),
        service_position(text, "min(2"),
    ];
    client.send(serde_json::json!({"jsonrpc":"2.0","id":14,"method":"textDocument/selectionRange","params":{"textDocument":{"uri":uri},"positions":positions}}));
    let response = client.response(14);
    let ranges: Vec<lsp_types::SelectionRange> =
        serde_json::from_value(response["result"].clone()).unwrap();
    assert_eq!(service_text(text, ranges[0].range), "checking");
    assert_eq!(service_text(text, ranges[1].range), "2");
    for (range, position) in ranges.iter().zip(positions) {
        let mut current = range;
        assert!(current.range.start <= position && position <= current.range.end);
        let mut depth = 1;
        while let Some(parent) = &current.parent {
            assert!(
                parent.range.start <= current.range.start && current.range.end <= parent.range.end
            );
            assert_ne!(parent.range, current.range);
            current = parent;
            depth += 1;
        }
        assert_eq!(
            current.range,
            lsp_types::Range::new(Position::new(0, 0), service_position(text, text))
        );
        assert!(depth >= 4);
    }
    let rope = Rope::from_str(text);
    let mut invalid = byte_to_position(&rope, text.find('🦀').unwrap()).unwrap();
    invalid.character += 1;
    for (id, method) in [
        (15, "textDocument/signatureHelp"),
        (16, "textDocument/documentHighlight"),
        (17, "textDocument/selectionRange"),
    ] {
        let mut params = serde_json::json!({"textDocument":{"uri":uri},"position":invalid});
        if method.ends_with("selectionRange") {
            params["positions"] = serde_json::json!([invalid]);
        }
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        assert_eq!(client.response(id)["error"]["code"], -32602);
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":18,"method":"axiom/source","params":{"uri":"axiom:/systems/us.ax"}}));
    let library = client.response(18);
    let library = library["result"]["text"].as_str().unwrap();
    let position = service_position(library, "progressive(");
    client.send(serde_json::json!({"jsonrpc":"2.0","id":19,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":"axiom:/systems/us.ax"},"position":position}}));
    assert_eq!(
        client.response(19)["result"]["signatures"][0]["label"],
        "progressive(schedule, amount)"
    );
    client.send(serde_json::json!({"jsonrpc":"2.0","id":20,"method":"textDocument/selectionRange","params":{"textDocument":{"uri":"axiom:/systems/us.ax"},"positions":[position]}}));
    assert_eq!(client.response(20)["result"].as_array().unwrap().len(), 1);
    client.send(serde_json::json!({"jsonrpc":"2.0","id":21,"method":"textDocument/foldingRange","params":{"textDocument":{"uri":uri}}}));
    assert!(!client.response(21)["result"].as_array().unwrap().is_empty());
    client.finish();
}

fn memory_service_response(client: &lsp_server::Connection, id: i32) -> serde_json::Value {
    loop {
        if let lsp_server::Message::Response(response) = client
            .receiver
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap()
        {
            assert_eq!(response.id, id.into());
            return serde_json::to_value(response).unwrap();
        }
    }
}
#[test]
fn memory_signature_context_handles_incomplete_calls_strings_groups_and_unknown_functions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    std::fs::write(&path, "").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root = directory.path().to_path_buf();
    let root_uri = url::Url::from_directory_path(&root).unwrap().to_string();
    let (server, client) = lsp_server::Connection::memory();
    let worker = thread::spawn(move || {
        axiom::lsp::serve_connection(server, &root, "2026-01-31".parse().unwrap())
    });
    let send = |value: serde_json::Value| {
        client
            .sender
            .send(serde_json::from_value::<lsp_server::Message>(value).unwrap())
            .unwrap()
    };
    send(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"rootUri":root_uri}}),
    );
    let init = memory_service_response(&client, 1);
    assert_eq!(
        init["result"]["capabilities"]["documentHighlightProvider"],
        true
    );
    assert_eq!(
        init["result"]["capabilities"]["selectionRangeProvider"],
        true
    );
    send(serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}));
    for (index, (text, expected, argument)) in [
        ("count value(\"🦀, )\", ", Some("value"), Some(1)),
        ("count max(1 USD, (2 USD + ", Some("max"), Some(1)),
        ("count max(1 USD, 50% of (", Some("max"), Some(1)),
        ("count max(1 USD, unknown(2 USD, ", None, None),
        ("count max(1 USD, value[2026, ", None, None),
        ("count max(1 USD, 2 USD, 3 USD, ", Some("max"), Some(1)),
        ("require date(2026, 1, 2, ", Some("date"), None),
        ("count max(1 USD, // comment ", None, None),
        ("count max(1 USD,\r\n", None, None),
        ("count max(1 USD, value(2 USD], ", None, None),
    ]
    .into_iter()
    .enumerate()
    {
        send(
            serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":index as i32+1,"text":text}}}),
        );
        let id = index as i32 + 2;
        send(
            serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri},"position":service_position(text,text)}}),
        );
        let response = memory_service_response(&client, id);
        if let Some(name) = expected {
            let help: lsp_types::SignatureHelp =
                serde_json::from_value(response["result"].clone()).unwrap();
            assert!(help.signatures[0].label.starts_with(name), "{text}");
            assert_eq!(help.active_parameter, argument, "{text}");
            assert!(matches!(
                help.signatures[0].documentation,
                Some(lsp_types::Documentation::String(_))
            ));
        } else {
            assert!(response["result"].is_null(), "{text}: {response}");
        }
    }
    send(serde_json::json!({"jsonrpc":"2.0","id":99,"method":"shutdown","params":null}));
    memory_service_response(&client, 99);
    send(serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}));
    worker.join().unwrap().unwrap();
}
#[test]
fn pending_services_keep_dispatched_ranges_while_edits_and_cancellation_remain_nonblocking() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    std::fs::write(&path, "").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root = url::Url::from_directory_path(directory.path())
        .unwrap()
        .to_string();
    let mut original =
        String::from("account checking : bank\r\n2026-01-01 checking <- client 1 USD\r\n");
    for index in 0..20_000 {
        original.push_str(&format!("account old{index} : bank\n"));
    }
    let current = "account shifted : bank\r\n// 🦀\r\n";
    let values = exchange(vec![
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"rootUri":root}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":7,"text":original}}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri},"position":{"line":0,"character":9}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":uri},"position":{"line":0,"character":9}}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"textDocument/selectionRange","params":{"textDocument":{"uri":uri},"positions":[{"line":0,"character":9}]}}),
        serde_json::json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":2}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":8},"contentChanges":[{"text":current}]}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":9},"contentChanges":[{"range":{"start":{"line":1,"character":4},"end":{"line":1,"character":4}},"text":"x"}]}}),
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":uri},"position":{"line":0,"character":9}}}),
        serde_json::json!({"jsonrpc":"2.0","id":6,"method":"axiom/source","params":{"uri":uri}}),
        serde_json::json!({"jsonrpc":"2.0","id":7,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let response = |id| values.iter().find(|value| value["id"] == id).unwrap();
    assert_eq!(response(2)["error"]["code"], -32800);
    assert_eq!(values.iter().filter(|value| value["id"] == 2).count(), 1);
    let old: Vec<lsp_types::DocumentHighlight> =
        serde_json::from_value(response(3)["result"].clone()).unwrap();
    assert_eq!(old.len(), 2);
    for highlight in old {
        assert_eq!(service_text(&original, highlight.range), "checking");
    }
    let old: Vec<lsp_types::SelectionRange> =
        serde_json::from_value(response(4)["result"].clone()).unwrap();
    assert_eq!(service_text(&original, old[0].range), "checking");
    let new: Vec<lsp_types::DocumentHighlight> =
        serde_json::from_value(response(5)["result"].clone()).unwrap();
    assert_eq!(new.len(), 1);
    assert_eq!(service_text(current, new[0].range), "shifted");
    assert_eq!(response(6)["result"]["text"], current);
    let edited = values
        .iter()
        .position(|value| value["method"] == "window/logMessage")
        .unwrap();
    let finished = values.iter().position(|value| value["id"] == 3).unwrap();
    assert!(edited < finished);
    for value in &values[edited + 1..] {
        if value["method"] == "textDocument/publishDiagnostics" && value["params"]["uri"] == uri {
            assert_eq!(value["params"]["version"], 8);
        }
    }
}

#[test]
fn stdio_local_origins_navigate_rebindings_and_leave_no_empty_command_lens() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    let text = "use std\r\nuse us\r\naccount cash : bank\r\n  law inspect\r\n    on in\r\n    let 𐐀 = 1 USD\r\n    let x = 𐐀 + 1 USD\r\n    let x = x + 1 USD\r\n    count x as observed\r\n2026-01-01 cash <- client 1 USD\r\n";
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut client = Client::start(directory.path());
    let position = byte_to_position(&Rope::from_str(text), text.find("𐐀 +").unwrap()).unwrap();
    client.send(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":position}}));
    let target: lsp_types::Location =
        serde_json::from_value(client.response(2)["result"].clone()).unwrap();
    assert_eq!(target.uri.as_str(), uri);
    assert_eq!(service_text(text, target.range), "𐐀");
    assert_eq!(target.range.end.character - target.range.start.character, 2);
    for (id, include, count) in [(3, false, 1), (4, true, 2)] {
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/references","params":{"textDocument":{"uri":uri},"position":position,"context":{"includeDeclaration":include}}}));
        assert_eq!(
            client.response(id)["result"].as_array().unwrap().len(),
            count
        );
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":5,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":uri},"position":position}}));
    let highlights: Vec<lsp_types::DocumentHighlight> =
        serde_json::from_value(client.response(5)["result"].clone()).unwrap();
    assert_eq!(highlights.len(), 2);
    assert_eq!(
        highlights
            .iter()
            .filter(|h| h.kind == Some(lsp_types::DocumentHighlightKind::WRITE))
            .count(),
        1
    );
    for highlight in highlights {
        assert_eq!(service_text(text, highlight.range), "𐐀");
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/prepareRename","params":{"textDocument":{"uri":uri},"position":position}}));
    assert_eq!(client.response(6)["result"]["placeholder"], "𐐀");
    client.send(serde_json::json!({"jsonrpc":"2.0","id":7,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":position,"newName":"seed"}}));
    let response = client.response(7);
    let edits: Vec<lsp_types::TextEdit> =
        serde_json::from_value(response["result"]["changes"][&uri].clone()).unwrap();
    assert_eq!(edits.len(), 2);
    for edit in edits {
        assert_eq!(edit.new_text, "seed");
        assert_eq!(service_text(text, edit.range), "𐐀");
    }
    let mut invalid = position;
    invalid.character += 1;
    client.send(serde_json::json!({"jsonrpc":"2.0","id":8,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":invalid,"newName":"seed"}}));
    assert_eq!(client.response(8)["error"]["code"], -32602);
    client.send(serde_json::json!({"jsonrpc":"2.0","id":9,"method":"textDocument/codeLens","params":{"textDocument":{"uri":uri}}}));
    assert_eq!(client.response(9)["error"]["code"], -32601);
    client.send(serde_json::json!({"jsonrpc":"2.0","id":10,"method":"textDocument/hover","params":{"textDocument":{"uri":uri},"position":service_position(text,"account ca")}}));
    assert!(
        client.response(10)["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Balance at")
    );
    client.send(serde_json::json!({"jsonrpc":"2.0","id":11,"method":"axiom/source","params":{"uri":"axiom:/systems/us.ax"}}));
    let source = client.response(11);
    let source = source["result"]["text"].as_str().unwrap();
    let local = service_position(source, "let excluded");
    // Select inside the identifier rather than its exclusive end.
    let local = lsp_types::Position::new(local.line, local.character - 1);
    client.send(serde_json::json!({"jsonrpc":"2.0","id":12,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":"axiom:/systems/us.ax"},"position":local}}));
    assert!(!client.response(12)["result"].as_array().unwrap().is_empty());
    client.send(serde_json::json!({"jsonrpc":"2.0","id":13,"method":"textDocument/prepareRename","params":{"textDocument":{"uri":"axiom:/systems/us.ax"},"position":local}}));
    assert!(client.response(13)["result"].is_null());
    client.send(serde_json::json!({"jsonrpc":"2.0","id":14,"method":"textDocument/rename","params":{"textDocument":{"uri":"axiom:/systems/us.ax"},"position":local,"newName":"private"}}));
    assert!(
        client.response(14)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("shipped-system")
    );
    let rope = Rope::from_str(text);
    for (id, start, expected_line) in [
        (15, text.find("x +").unwrap(), 6),
        (16, text.find("count x").unwrap() + 6, 7),
    ] {
        let position = byte_to_position(&rope, start).unwrap();
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":position}}));
        let target: lsp_types::Location =
            serde_json::from_value(client.response(id)["result"].clone()).unwrap();
        assert_eq!(target.range.start.line, expected_line);
        assert_eq!(service_text(text, target.range), "x");
    }
    let position = byte_to_position(&rope, text.find("x +").unwrap()).unwrap();
    client.send(serde_json::json!({"jsonrpc":"2.0","id":17,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":uri},"position":position}}));
    let highlights: Vec<lsp_types::DocumentHighlight> =
        serde_json::from_value(client.response(17)["result"].clone()).unwrap();
    assert_eq!(
        highlights
            .iter()
            .map(|h| h.range.start.line)
            .collect::<Vec<_>>(),
        vec![6, 7]
    );
    client.finish();
}
#[test]
fn pending_local_rename_keeps_its_binding_source_and_open_buffer_version() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    std::fs::write(&path, "").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root = url::Url::from_directory_path(directory.path())
        .unwrap()
        .to_string();
    let mut original="use std\naccount cash : bank\n  law inspect\n    on in\n    let x = 1 USD\n    require x == 1 USD\n".to_owned();
    for i in 0..20_000 {
        original.push_str(&format!("account account{i} : bank\n"));
    }
    let position = byte_to_position(
        &Rope::from_str(&original),
        original.find("let x").unwrap() + 4,
    )
    .unwrap();
    let current = "// 🦀\nuse std\naccount shifted : bank\n  law inspect\n    on in\n    let fresh = 2 USD\n    require fresh == 2 USD\n";
    let responses = exchange(vec![
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{"workspace":{"workspaceEdit":{"documentChanges":true}}},"rootUri":root}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":42,"text":original}}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":position,"newName":"drop"}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":position,"newName":"seed"}}),
        serde_json::json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":2}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":43},"contentChanges":[{"text":current}]}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":44},"contentChanges":[{"range":{"start":{"line":0,"character":4},"end":{"line":0,"character":4}},"text":"invalid"}]}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"axiom/source","params":{"uri":uri}}),
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"textDocument/prepareRename","params":{"textDocument":{"uri":uri},"position":service_position(current,"let fre")}}),
        serde_json::json!({"jsonrpc":"2.0","id":99,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let response = |id| responses.iter().find(|value| value["id"] == id).unwrap();
    assert!(
        response(1)["result"]["capabilities"]
            .get("codeLensProvider")
            .is_none()
    );
    assert_eq!(response(2)["error"]["code"], -32800);
    assert_eq!(responses.iter().filter(|v| v["id"] == 2).count(), 1);
    let edit = &response(3)["result"];
    assert!(edit.get("changes").is_none());
    assert_eq!(
        edit["documentChanges"][0]["textDocument"],
        serde_json::json!({"uri":uri,"version":42})
    );
    let edits: Vec<lsp_types::TextEdit> =
        serde_json::from_value(edit["documentChanges"][0]["edits"].clone()).unwrap();
    assert_eq!(edits.len(), 2);
    for edit in edits {
        assert_eq!(edit.new_text, "seed");
        assert_eq!(service_text(&original, edit.range), "x");
    }
    assert_eq!(response(4)["result"]["text"], current);
    assert_eq!(response(5)["result"]["placeholder"], "fresh");
    let edited = responses
        .iter()
        .position(|v| v["method"] == "window/logMessage")
        .unwrap();
    assert!(edited < responses.iter().position(|v| v["id"] == 3).unwrap());
    for value in &responses[edited + 1..] {
        if value["method"] == "textDocument/publishDiagnostics" && value["params"]["uri"] == uri {
            assert_eq!(value["params"]["version"], 43);
        }
    }
}

#[test]
fn memory_parameter_help_uses_the_laws_scoped_table_and_real_variant_keys() {
    let directory = tempfile::tempdir().unwrap();
    let systems = directory.path().join("systems");
    std::fs::create_dir(&systems).unwrap();
    let root_text = "use std\nuse us\nuse alpha\nuse beta\nlaw root\n  each month\n  count limit[year] as ambiguous\n";
    let alpha = "system alpha\nuse beta\nparam limit USD\n  2026 single 10 USD\n  2026 joint 20 USD\nlaw alpha\n  each month\n  count limit[year, single] as indexed\n  count limit(year, single) as called\n";
    let beta = "system beta\nparam limit EUR\n  2026 single 30 EUR\nlaw beta\n  each month\n  count limit[year, single] as indexed\n";
    let path = directory.path().join("axiom.ax");
    let alpha_path = systems.join("alpha.ax");
    let beta_path = systems.join("beta.ax");
    for (path, text) in [(&path, root_text), (&alpha_path, alpha), (&beta_path, beta)] {
        std::fs::write(path, text).unwrap();
    }
    let uri = |path: &std::path::Path| url::Url::from_file_path(path).unwrap().to_string();
    let root = directory.path().to_path_buf();
    let root_uri = url::Url::from_directory_path(&root).unwrap().to_string();
    let (server, client) = lsp_server::Connection::memory();
    let worker = thread::spawn(move || {
        axiom::lsp::serve_connection(server, &root, "2026-01-31".parse().unwrap())
    });
    let send = |value: serde_json::Value| {
        client
            .sender
            .send(serde_json::from_value::<lsp_server::Message>(value).unwrap())
            .unwrap()
    };
    send(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"rootUri":root_uri}}),
    );
    let init = memory_service_response(&client, 1);
    assert!(
        init["result"]["capabilities"]["signatureHelpProvider"]["triggerCharacters"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("["))
    );
    assert!(
        init["result"]["capabilities"]
            .get("codeLensProvider")
            .is_none()
    );
    send(serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}));
    for (id, path, text, needle, expected) in [
        (
            2,
            &alpha_path,
            alpha,
            "limit[year, ",
            "limit[year = year, key1] -> USD",
        ),
        (
            3,
            &alpha_path,
            alpha,
            "limit(year, ",
            "limit(year = year, key1) -> USD",
        ),
        (
            4,
            &beta_path,
            beta,
            "limit[year, ",
            "limit[year = year, key1] -> EUR",
        ),
        (5, &path, root_text, "limit[", ""),
    ] {
        send(
            serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri(path)},"position":service_position(text,needle)}}),
        );
        let response = memory_service_response(&client, id);
        if expected.is_empty() {
            assert!(response["result"].is_null());
            continue;
        }
        let help: lsp_types::SignatureHelp =
            serde_json::from_value(response["result"].clone()).unwrap();
        assert_eq!(help.signatures[0].label, expected);
        assert_eq!(help.active_parameter, Some(1));
        let documentation = serde_json::to_string(&help.signatures[0].parameters).unwrap();
        assert!(documentation.contains("single"));
        if id != 4 {
            assert!(documentation.contains("joint"));
        }
    }
    let incomplete = format!("{alpha}  count limit[year, ");
    send(
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri(&alpha_path),"languageId":"axiom","version":3,"text":incomplete}}}),
    );
    send(
        serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri(&alpha_path)},"position":service_position(&incomplete,&incomplete)}}),
    );
    assert_eq!(
        memory_service_response(&client, 6)["result"]["activeParameter"],
        1
    );
    send(
        serde_json::json!({"jsonrpc":"2.0","id":7,"method":"axiom/source","params":{"uri":"axiom:/systems/us.ax"}}),
    );
    let source = memory_service_response(&client, 7);
    let text = source["result"]["text"].as_str().unwrap();
    send(
        serde_json::json!({"jsonrpc":"2.0","id":8,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":"axiom:/systems/us.ax"},"position":service_position(text,"standard-deduction[year, ")}}),
    );
    let help = memory_service_response(&client, 8);
    assert!(
        help["result"]["signatures"][0]["label"]
            .as_str()
            .unwrap()
            .starts_with("standard-deduction[year = year, key1]")
    );
    send(serde_json::json!({"jsonrpc":"2.0","id":99,"method":"shutdown","params":null}));
    memory_service_response(&client, 99);
    send(serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}));
    worker.join().unwrap().unwrap();
}

#[test]
fn stdio_dotted_local_navigation_and_rename_use_the_entire_binding() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    let text = "use std\r\naccount river : bank\r\n  law inspect\r\n    on in\r\n    let river.balance = 1 USD\r\n    count river.balance as observed\r\n2026-01-01 river <- client 10 USD\r\n";
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut client = Client::start(directory.path());
    let cursor = byte_to_position(
        &Rope::from_str(text),
        text.find("river.balance as").unwrap() + 8,
    )
    .unwrap();
    client.send(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":cursor}}));
    let target: lsp_types::Location =
        serde_json::from_value(client.response(2)["result"].clone()).unwrap();
    assert_eq!(service_text(text, target.range), "river.balance");
    assert_eq!(target.range.start.line, 4);
    client.send(serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":uri},"position":cursor}}));
    let highlights: Vec<lsp_types::DocumentHighlight> =
        serde_json::from_value(client.response(3)["result"].clone()).unwrap();
    assert_eq!(highlights.len(), 2);
    for highlight in highlights {
        assert_eq!(service_text(text, highlight.range), "river.balance");
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":4,"method":"textDocument/prepareRename","params":{"textDocument":{"uri":uri},"position":cursor}}));
    assert_eq!(client.response(4)["result"]["placeholder"], "river.balance");
    client.send(serde_json::json!({"jsonrpc":"2.0","id":5,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":cursor,"newName":"seed"}}));
    let edits: Vec<lsp_types::TextEdit> =
        serde_json::from_value(client.response(5)["result"]["changes"][&uri].clone()).unwrap();
    assert_eq!(edits.len(), 2);
    for edit in edits {
        assert_eq!(service_text(text, edit.range), "river.balance");
        assert_eq!(edit.new_text, "seed");
    }
    let global =
        byte_to_position(&Rope::from_str(text), text.find("river : bank").unwrap()).unwrap();
    client.send(serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":global,"newName":"harbor"}}));
    let edits: Vec<lsp_types::TextEdit> =
        serde_json::from_value(client.response(6)["result"]["changes"][&uri].clone()).unwrap();
    assert_eq!(edits.len(), 2);
    for edit in edits {
        assert_eq!(service_text(text, edit.range), "river");
        assert!(edit.range.start.line == 1 || edit.range.start.line == 6);
    }
    client.finish();
}

#[test]
fn stdio_parameters_navigate_imports_and_outline_real_tables() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::create_dir(directory.path().join("systems")).unwrap();
    let path = directory.path().join("axiom.ax");
    let table_path = directory.path().join("systems/fees.ax");
    let text = "use std\r\nuse fees\r\nuse us\r\naccount checking : bank\r\n  law inspect\r\n    on in\r\n    count charge[year] as observed\r\n2026-01-02 checking <- client 10 USD\r\n2026-01-03 checking -> vendor charge[year]\r\n";
    let table = "system fees\r\nparam charge\r\n  2026 1 USD\r\n";
    std::fs::write(&path, text).unwrap();
    std::fs::write(&table_path, table).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let table_uri = url::Url::from_file_path(&table_path).unwrap().to_string();
    let mut client = Client::start(directory.path());
    let position =
        byte_to_position(&Rope::from_str(text), text.find("charge[").unwrap() + 2).unwrap();
    client.send(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":position}}));
    let target: lsp_types::Location =
        serde_json::from_value(client.response(2)["result"].clone()).unwrap();
    assert_eq!(target.uri.as_str(), table_uri);
    assert!(service_text(table, target.range).starts_with("param charge"));
    client.send(serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/references","params":{"textDocument":{"uri":uri},"position":position,"context":{"includeDeclaration":true}}}));
    let references: Vec<lsp_types::Location> =
        serde_json::from_value(client.response(3)["result"].clone()).unwrap();
    assert_eq!(references.len(), 3);
    for reference in references {
        assert_eq!(
            service_text(
                if reference.uri.as_str() == uri {
                    text
                } else {
                    table
                },
                reference.range
            ),
            "charge"
        );
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":4,"method":"textDocument/documentHighlight","params":{"textDocument":{"uri":uri},"position":position}}));
    assert_eq!(client.response(4)["result"].as_array().unwrap().len(), 2);
    client.send(serde_json::json!({"jsonrpc":"2.0","id":5,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":table_uri}}}));
    let response = client.response(5);
    assert_eq!(response["result"][0]["name"], "charge");
    let range = serde_json::from_value(response["result"][0]["selectionRange"].clone()).unwrap();
    assert_eq!(service_text(table, range), "charge");
    client.send(serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":position,"newName":"fee"}}));
    let response = client.response(6);
    assert_eq!(
        response["result"]["changes"][&uri]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        response["result"]["changes"][&table_uri]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let source_call = text.rfind("charge[").unwrap();
    let help_position = byte_to_position(&Rope::from_str(text), source_call + 7).unwrap();
    client.send(serde_json::json!({"jsonrpc":"2.0","id":7,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri},"position":help_position}}));
    assert!(
        client.response(7)["result"]["signatures"][0]["label"]
            .as_str()
            .unwrap()
            .starts_with("charge[")
    );
    client.send(serde_json::json!({"jsonrpc":"2.0","id":8,"method":"axiom/source","params":{"uri":"axiom:/systems/us.ax"}}));
    let response = client.response(8);
    let source = response["result"]["text"].as_str().unwrap();
    let declaration = source.find("\nparam ").unwrap() + 7;
    let position = byte_to_position(&Rope::from_str(source), declaration).unwrap();
    client.send(serde_json::json!({"jsonrpc":"2.0","id":9,"method":"textDocument/definition","params":{"textDocument":{"uri":"axiom:/systems/us.ax"},"position":position}}));
    assert_eq!(client.response(9)["result"]["uri"], "axiom:/systems/us.ax");
    client.send(serde_json::json!({"jsonrpc":"2.0","id":10,"method":"textDocument/prepareRename","params":{"textDocument":{"uri":"axiom:/systems/us.ax"},"position":position}}));
    assert!(client.response(10)["result"].is_null());
    client.send(serde_json::json!({"jsonrpc":"2.0","id":11,"method":"textDocument/rename","params":{"textDocument":{"uri":"axiom:/systems/us.ax"},"position":position,"newName":"fee"}}));
    assert_eq!(client.response(11)["error"]["code"], -32602);
    client.finish();
}

#[test]
fn pending_parameter_rename_retains_utf16_binding_and_captured_version() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    std::fs::write(&path, "").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let root = url::Url::from_directory_path(directory.path())
        .unwrap()
        .to_string();
    let mut original = "use std\r\nparam 𐐀\r\n  2026 1 USD\r\naccount river : bank\r\n  law inspect\r\n    on in\r\n    count 𐐀[year] as observed\r\n".to_owned();
    for index in 0..8_000 {
        original.push_str(&format!("account account{index} : bank\r\n"));
    }
    let position = byte_to_position(
        &Rope::from_str(&original),
        original.find("𐐀[year]").unwrap(),
    )
    .unwrap();
    let current = "// 🦀\nuse std\nparam fresh\n  2026 2 USD\n";
    let responses = exchange(vec![
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{"workspace":{"workspaceEdit":{"documentChanges":true}}},"rootUri":root}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":42,"text":original}}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":position,"newName":"drop"}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":position,"newName":"seed"}}),
        serde_json::json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":2}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":43},"contentChanges":[{"text":current}]}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":44},"contentChanges":[{"range":{"start":{"line":0,"character":4},"end":{"line":0,"character":4}},"text":"invalid"}]}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"axiom/source","params":{"uri":uri}}),
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let response = |id| responses.iter().find(|value| value["id"] == id).unwrap();
    assert_eq!(response(2)["error"]["code"], -32800);
    assert_eq!(responses.iter().filter(|value| value["id"] == 2).count(), 1);
    let edit = &response(3)["result"]["documentChanges"][0];
    assert_eq!(
        edit["textDocument"],
        serde_json::json!({"uri":uri,"version":42})
    );
    let edits: Vec<lsp_types::TextEdit> = serde_json::from_value(edit["edits"].clone()).unwrap();
    assert_eq!(edits.len(), 2);
    for edit in edits {
        assert_eq!(service_text(&original, edit.range), "𐐀");
        assert_eq!(edit.range.end.character - edit.range.start.character, 2);
        assert_eq!(edit.new_text, "seed");
    }
    assert_eq!(response(4)["result"]["text"], current);
    let edited = responses
        .iter()
        .position(|value| value["method"] == "window/logMessage")
        .unwrap();
    assert!(edited < responses.iter().position(|value| value["id"] == 3).unwrap());
    for value in &responses[edited + 1..] {
        if value["method"] == "textDocument/publishDiagnostics" && value["params"]["uri"] == uri {
            assert_eq!(value["params"]["version"], 43);
        }
    }
}

fn analysis_trace(
    value: &serde_json::Value,
    outcome: &str,
    phase: &str,
    request: i32,
) -> Option<serde_json::Value> {
    if value["method"] != "$/logTrace"
        || value["params"]["message"] != format!("analysis {outcome}")
    {
        return None;
    }
    let details: serde_json::Value =
        serde_json::from_str(value["params"]["verbose"].as_str()?).ok()?;
    (details["phase"] == phase && details["request"] == request).then_some(details)
}

#[test]
fn memory_started_compile_yields_to_latest_then_retries_the_original_ranges() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    let original = format!(
        "account cash : bank\n{}",
        "// real parser work\n".repeat(1_000_000)
    );
    std::fs::write(&path, original).unwrap();
    let root = directory.path().to_path_buf();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let (server, client) = lsp_server::Connection::memory();
    let worker = thread::spawn(move || {
        axiom::lsp::serve_connection(server, &root, "2026-01-31".parse().unwrap())
    });
    let send = |value: serde_json::Value| {
        client
            .sender
            .send(serde_json::from_value::<lsp_server::Message>(value).unwrap())
            .unwrap()
    };
    let receive = || {
        serde_json::to_value(
            client
                .receiver
                .recv_timeout(std::time::Duration::from_secs(30))
                .expect("analysis deadline"),
        )
        .unwrap()
    };
    send(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{},"trace":"verbose","rootUri":url::Url::from_directory_path(directory.path()).unwrap().as_str()}}),
    );
    assert_eq!(receive()["id"], 1);
    send(serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}));
    send(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":{"line":0,"character":9}}}),
    );
    loop {
        let value = receive();
        assert_ne!(
            value["id"], 2,
            "old analysis finished before the started-work barrier"
        );
        if analysis_trace(&value, "checkpoint", "compile", 2).is_some() {
            break;
        }
    }
    let latest = "\n\naccount cash : bank\n2026-01-01 cash <- client 9 USD\n";
    send(
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":1,"text":latest}}}),
    );
    for (id, method, line) in [
        (3, "textDocument/definition", 2),
        (4, "textDocument/hover", 3),
    ] {
        let character = if id == 3 { 9 } else { 13 };
        send(
            serde_json::json!({"jsonrpc":"2.0","id":id,"method":method,"params":{"textDocument":{"uri":uri},"position":{"line":line,"character":character}}}),
        );
    }
    let mut order = Vec::new();
    let mut current_diagnostics = false;
    let mut superseded = false;
    while order.len() < 3 || !current_diagnostics {
        let value = receive();
        if let Some(trace) = analysis_trace(&value, "superseded", "compile", 2) {
            assert!(trace["checks"].as_u64().unwrap() < 1_000_000);
            eprintln!("started compile supersession: {trace}");
            superseded = true;
        }
        if value["method"] == "textDocument/publishDiagnostics" && value["params"]["uri"] == uri {
            assert_eq!(value["params"]["version"], 1);
            current_diagnostics = true;
        }
        if let Some(id) = value["id"].as_i64() {
            assert!(value.get("error").is_none(), "{value}");
            order.push(id);
            match id {
                2 => assert_eq!(value["result"]["range"]["start"]["line"], 0),
                3 => assert_eq!(value["result"]["range"]["start"]["line"], 2),
                4 => assert!(
                    value["result"]["contents"]["value"]
                        .as_str()
                        .unwrap()
                        .contains("9 USD")
                ),
                _ => panic!("unexpected response {value}"),
            }
        }
    }
    assert!(superseded);
    assert_eq!(
        order.last(),
        Some(&2),
        "latest work must complete before the old retry: {order:?}"
    );
    send(serde_json::json!({"jsonrpc":"2.0","id":99,"method":"shutdown","params":null}));
    loop {
        if receive()["id"] == 99 {
            break;
        }
    }
    send(serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}));
    worker.join().unwrap().unwrap();
}

#[test]
fn stdio_started_evaluation_cancels_and_latest_hover_remains_responsive() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    let source = format!(
        "use std\naccount cash : bank\n{}",
        "2026-01-01 cash <- client 1 USD\n".repeat(10_000)
    );
    let complete = axiom_kernel::Snapshot::new(
        vec![axiom_kernel::Source::new("axiom.ax", source.clone())],
        "2026-01-31".parse().unwrap(),
    );
    let full_checks = std::sync::atomic::AtomicU64::new(0);
    complete
        .try_run(&|| {
            full_checks.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            false
        })
        .unwrap();
    let full_checks = full_checks.load(std::sync::atomic::Ordering::Relaxed);
    std::fs::write(&path, source).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut client = Client::start(directory.path());
    client.send(
        serde_json::json!({"jsonrpc":"2.0","method":"$/setTrace","params":{"value":"verbose"}}),
    );
    client.send(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":uri},"position":{"line":2,"character":13}}}));
    let receive = |client: &Client| {
        serde_json::to_value(
            client
                .output
                .recv_timeout(std::time::Duration::from_secs(30))
                .expect("analysis deadline"),
        )
        .unwrap()
    };
    loop {
        let value = receive(&client);
        assert_ne!(
            value["id"], 2,
            "evaluation finished before the started-work barrier"
        );
        if analysis_trace(&value, "checkpoint", "evaluate", 2).is_some() {
            break;
        }
    }
    for id in 100..164 {
        client.send(
            serde_json::json!({"jsonrpc":"2.0","id":id,"method":"unsupported/queued","params":{}}),
        );
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":2}}));
    client.send(serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":1,"text":"use std\naccount cash : bank\n2026-01-01 cash <- client 7 USD\n"}}}));
    client.send(serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{"textDocument":{"uri":uri},"position":{"line":2,"character":13}}}));
    let mut canceled = 0;
    let mut stopped = false;
    let mut latest = false;
    let mut diagnosed = false;
    let mut queued = std::collections::BTreeSet::new();
    let mut overloaded = 0;
    while canceled == 0 || !stopped || !latest || !diagnosed || queued.len() < 64 {
        let value = receive(&client);
        if let Some(trace) = analysis_trace(&value, "cancelled", "evaluate", 2) {
            assert!(
                trace["checks"].as_u64().unwrap() < full_checks,
                "{trace}; full run {full_checks}"
            );
            eprintln!("started evaluation cancellation: {trace}; full run {full_checks}");
            stopped = true;
        }
        if let Some(id) = value["id"].as_i64().filter(|id| (100..164).contains(id)) {
            assert!(queued.insert(id), "duplicate terminal response: {value}");
            let code = value["error"]["code"].as_i64().unwrap();
            assert!([-32802, -32601].contains(&code), "{value}");
            overloaded += usize::from(code == -32802);
        }
        if value["id"] == 2 {
            assert_eq!(value["error"]["code"], -32800);
            canceled += 1;
        }
        if value["id"] == 3 {
            assert!(
                value["result"]["contents"]["value"]
                    .as_str()
                    .unwrap()
                    .contains("7 USD"),
                "{value}"
            );
            latest = true;
        }
        if value["method"] == "textDocument/publishDiagnostics" && value["params"]["uri"] == uri {
            assert_eq!(value["params"]["version"], 1);
            diagnosed = true;
        }
    }
    assert_eq!(canceled, 1);
    assert!(
        overloaded > 0,
        "the started evaluation must hold admission while the queue fills"
    );
    eprintln!(
        "bounded admission: {overloaded} overloaded, {} completed",
        queued.len() - overloaded
    );
    client.finish();
}

#[test]
fn stdio_kind_totals_share_conditional_navigation_and_overload_help() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    let text = "use std\npurpose kind-meals : spending\naccount cash : cash\naccount checking : bank\n  law inspect\n    on in\n    let cash = 1 USD\n    let selected = self.kind\n    count total(in, month, if true then cash else selected) as observed\n    count cash as ordinary\n    count total(in, month, empty, cash) as physical-policy\n    count total(#kind-meals, month, cash) as legal-policy\n    count total(month, cash) as current-policy\n2026-01-01 checking <- client 10 USD\n";
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut client = Client::start(directory.path());
    for (id, needle, expected_line, virtual_kind) in [
        (2, "then ca", 0, true),
        (3, "else sele", 7, false),
        (4, "    count ca", 6, false),
    ] {
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":service_position(text,needle)}}));
        let target: lsp_types::Location =
            serde_json::from_value(client.response(id)["result"].clone()).unwrap();
        if virtual_kind {
            assert!(target.uri.as_str().contains("std.ax"));
        } else {
            assert_eq!(target.uri.as_str(), uri);
            assert_eq!(target.range.start.line, expected_line);
        }
    }
    for (id, needle, signature, argument) in [
        (5, "total(in, month, ", 1, 2),
        (6, "total(in, month, empty, ", 1, 3),
        (7, "total(#kind-meals, month, ", 0, 2),
        (8, "total(month, ", 2, 1),
    ] {
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri},"position":service_position(text,needle)}}));
        let help: lsp_types::SignatureHelp =
            serde_json::from_value(client.response(id)["result"].clone()).unwrap();
        assert_eq!(help.signatures.len(), 3);
        assert_eq!(help.active_signature, Some(signature));
        assert_eq!(help.active_parameter, Some(argument));
        assert!(help.signatures[1].label.contains("kind = empty"));
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":9,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":service_position(text,"    count ca"),"newName":"ordinary-cash"}}));
    let response = client.response(9);
    let edits: Vec<lsp_types::TextEdit> =
        serde_json::from_value(response["result"]["changes"][&uri].clone()).unwrap();
    assert_eq!(edits.len(), 2);
    assert!(
        edits
            .iter()
            .all(|edit| [6, 9].contains(&edit.range.start.line))
    );
}

#[test]
fn completion_uses_primary_lexical_bindings_in_incomplete_source() {
    let source = "base USD\naccount checking\n  law inspect\n    on out\n    let water = 2 USD\n    count water as local-observed\nentity vendor\npurpose auditfee : spending\ncontract auditplan with vendor\n  (water) monthly on 1 from checking\n  input water USD\n  + 12% of water #auditfee\n  from 2026-01-01\nopening 2026-01-01\n  checking 10000 USD\n2026-01-01 auditplan\n  -> water = 155 USD\n";
    for (label, text, needle) in [
        (Some("local binding"), source.to_owned(), "count water"),
        (Some("occurrence input"), source.to_owned(), "(water)"),
        (
            Some("local binding"),
            source.replace("count water as local-observed", "count wa"),
            "count wa",
        ),
        (
            Some("occurrence input"),
            source.replace("(water) monthly on 1 from checking", "(wa"),
            "(wa",
        ),
        (Some("occurrence input"), source.to_owned(), "-> water ="),
        (None, source.replace("  input water USD\n", "  input water USD\n  law private\n    on flow\n    let inside = 1 USD\n    count inside as nested\n"), "count inside"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("axiom.ax");
        std::fs::write(&path, &text).unwrap();
        let uri = url::Url::from_file_path(&path).unwrap().to_string();
        let mut client = Client::start(dir.path());
        client.send(serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":1,"text":text}}}));
        let position = byte_to_position(
            &Rope::from_str(&text),
            text.find(needle).unwrap() + needle.len(),
        )
        .unwrap();
        client.send(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":position}}));
        let response = client.response(2);
        let items = response["result"]["items"].as_array().unwrap();
        let water: Vec<_> = items
            .iter()
            .filter(|item| item["label"] == "water")
            .collect();
        if let Some(label) = label {
            assert_eq!(water.len(), 1, "{response}");
            assert_eq!(water[0]["detail"], label);
        } else {
            assert!(water.is_empty(), "nested law captured occurrence inputs: {response}");
            assert!(items.iter().any(|item| item["label"] == "inside"));
        }
        client.finish();
    }
}

#[test]
fn stdio_builtin_arguments_rank_retained_units_and_kinds_from_the_shared_contract() {
    fn items(
        client: &mut Client,
        uri: &str,
        text: &str,
        needle: &str,
        id: i32,
    ) -> Vec<serde_json::Value> {
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":service_position(text,needle)}}));
        client.response(id)["result"]["items"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn rank(items: &[serde_json::Value], label: &str) -> String {
        items.iter().find(|item| item["label"] == label).unwrap()["sortText"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    let text = "use std\nparam abs USD\n  2026 1 USD\nentity client\nkind receiving : bank\n  has direction one of in | out\naccount cash : bank\naccount checking : receiving\n  direction in\n  law inspect\n    on in\n    let local_unit = USD\n    count value(amount, USD) as converted\n    count value(amount, local_unit) as local-converted\n    count total(in, year, cash) as physical\n    count total(self.direction, year, bank, cash) as deferred\n    count abs[year] as indexed\n    require max(1, 2, 3) == 3\n2026-01-01 checking <- client 1 USD\naccount elsewhere\n  law unrelated\n    on out\n    let checking = USD\n    count 0 USD as unrelated\n";
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut client = Client::start(directory.path());
    let unit = items(&mut client, &uri, text, "value(amount, ", 2);
    assert!(rank(&unit, "USD") < rank(&unit, "checking"));
    assert!(
        rank(&unit, "checking").starts_with("2:"),
        "unrelated law leaked into this scope"
    );
    assert!(rank(&unit, "EUR") < rank(&unit, "client"));
    assert!(rank(&unit, "value").starts_with("1:"));
    let kind = items(&mut client, &uri, text, "total(in, year, ", 3);
    for (sort, prefix) in [("Kind", "0:"), ("Account", "2:")] {
        assert!(kind.iter().any(|item| item["label"] == "cash"
            && item["detail"].as_str().unwrap().starts_with(sort)
            && item["sortText"].as_str().unwrap().starts_with(prefix)));
    }
    let deferred = items(&mut client, &uri, text, "total(self.direction, year, ", 4);
    let indexed = items(&mut client, &uri, text, "abs[", 5);
    for candidates in [&deferred, &indexed] {
        assert_eq!(candidates.len(), unit.len());
        assert!(
            candidates
                .iter()
                .all(|item| item["sortText"].as_str().unwrap().starts_with("1:"))
        );
    }
    let local = items(&mut client, &uri, text, "value(amount, local_", 6);
    assert_eq!(local.len(), unit.len());
    client.send(serde_json::json!({"jsonrpc":"2.0","id":7,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri},"position":service_position(text,"max(1, 2, ")}}));
    let help: lsp_types::SignatureHelp =
        serde_json::from_value(client.response(7)["result"].clone()).unwrap();
    assert_eq!(help.active_parameter, Some(1));
    assert_eq!(
        help.signatures[0].parameters.as_ref().unwrap()[1].label,
        lsp_types::ParameterLabel::Simple("values".into())
    );
    let shadowed = text.replace(
        "    count value(amount, USD)",
        "    let checking = USD\n    count value(amount, USD)",
    );
    client.send(serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"axiom","version":1,"text":shadowed}}}));
    let shadow = items(&mut client, &uri, &shadowed, "value(amount, ", 8);
    assert!(rank(&shadow, "checking").starts_with("1:"));
    assert!(rank(&shadow, "USD").starts_with("0:"));
    assert!(rank(&shadow, "EUR").starts_with("0:"));
    assert_eq!(shadow.len(), unit.len());
    let kind_shadow = text.replace(
        "    let local_unit = USD",
        "    let local_unit = USD\n    let cash = 1 USD",
    );
    client.send(serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":kind_shadow}]}}));
    let kind_items = items(&mut client, &uri, &kind_shadow, "total(in, year, ", 9);
    assert!(kind_items.iter().any(|item| item["label"] == "cash"
        && item["detail"] == "local binding"
        && item["sortText"].as_str().unwrap().starts_with("1:")));
    assert!(kind_items.iter().any(|item| item["label"] == "cash"
        && item["detail"].as_str().unwrap().starts_with("Kind")
        && item["sortText"].as_str().unwrap().starts_with("0:")));
    client.finish();
}

#[test]
fn stdio_tagged_purpose_and_fixed_gain_preserve_policy_navigation_and_local_rename() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("axiom.ax");
    let text = "use std\nbase USD\npurpose in : income\naccount checking : bank\n  law inspect\n    on in\n    let cash = 9 USD\n    count cash as ordinary\n    count total(#in, month, cash) as purpose-observed\n    count total(gain, month, cash) as gains-observed\nentity client\n2026-01-05 checking <- client 1 USD #in\n";
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut client = Client::start(directory.path());
    for (id, needle) in [(2, "total(#in, month, ca"), (3, "total(gain, month, ca")] {
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":service_position(text,needle)}}));
        assert!(client.response(id)["result"].is_null());
    }
    for (id, needle) in [(4, "total(#in, month, "), (5, "total(gain, month, ")] {
        client.send(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":uri},"position":service_position(text,needle)}}));
        let help: lsp_types::SignatureHelp =
            serde_json::from_value(client.response(id)["result"].clone()).unwrap();
        assert_eq!(help.active_signature, Some(0));
        assert_eq!(help.active_parameter, Some(2));
    }
    client.send(serde_json::json!({"jsonrpc":"2.0","id":6,"method":"textDocument/rename","params":{"textDocument":{"uri":uri},"position":service_position(text,"    count ca"),"newName":"ordinary-cash"}}));
    let response = client.response(6);
    let edits: Vec<lsp_types::TextEdit> =
        serde_json::from_value(response["result"]["changes"][&uri].clone()).unwrap();
    assert_eq!(edits.len(), 2, "{response}");
    assert!(
        edits
            .iter()
            .all(|edit| [6, 7].contains(&edit.range.start.line))
    );
    client.finish();
}
