//! `postal mcp` serves the CLI's commands to an agent as MCP tools on its
//! stdio, one to one: the same arguments, the `--json` array under
//! `items`, a failure as the CLI words it. See ADR 0030.

use crate::support;

use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Stdio},
};

use serde_json::{Value, json};
use support::{
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage},
    home::Home,
    wait_for,
};
use termlens::Key;

/// A client speaking JSON-RPC to `postal mcp`, one message per line.
struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start(home: &Home) -> Self {
        let mut child = home
            .command(env!("CARGO_BIN_EXE_postal"))
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut client = Self {
            child,
            input,
            output,
            next: 1,
        };

        let init = client.request(
            "initialize",
            &json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" }
            }),
        );
        assert_eq!(init["serverInfo"]["name"], "postal");
        client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        client
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }

    /// The result of `method`, skipping any notification before it.
    fn request(&mut self, method: &str, params: &Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).unwrap() > 0,
                "the server hung up"
            );
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == id {
                assert!(message["error"].is_null(), "{message}");
                return message["result"].clone();
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: &Value) -> Value {
        self.request(
            "tools/call",
            &json!({ "name": tool, "arguments": arguments }),
        )
    }

    /// Closing stdin ends the server.
    fn close(self) {
        let Self {
            mut child, input, ..
        } = self;
        drop(input);
        assert!(child.wait().unwrap().success());
    }
}

fn inbox() -> Vec<FakeMessage> {
    vec![
        FakeMessage {
            from_address: "ada@example.com",
            ..FakeMessage::new("Ada Lovelace", "Weekly notes", "2024-11-18T09:00:00Z")
        }
        .body(FakeBody::plain("The notes")),
        FakeMessage::new("Bob", "Invoice 1042", "2024-11-16T09:00:00Z").body(FakeBody::multipart(
            "mixed",
            vec![
                FakeBody::plain("Please pay"),
                FakeBody::file("application", "pdf").disposition_param("filename", "invoice.pdf"),
            ],
        )),
    ]
}

#[test]
fn each_command_is_a_tool_with_its_arguments() {
    let server = FakeImap::start(inbox());
    let home = Home::for_server(&server);
    let mut client = Client::start(&home);
    let tools = client.request("tools/list", &json!({}));
    let tools = tools["tools"].as_array().unwrap();
    let mut names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "attachment_save",
            "correspondent_list",
            "folder_list",
            "folder_sync",
            "message_list",
            "message_search",
            "message_show",
            "thread_show"
        ]
    );

    // A tool's parameters are the command's arguments, `--json` aside.
    let list = tools.iter().find(|tool| tool["name"] == "message_list");
    let mut parameters: Vec<&String> = list.unwrap()["inputSchema"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    parameters.sort_unstable();
    assert_eq!(parameters, ["account", "folder", "limit"]);
    // Its description is the command's help.
    assert_eq!(
        list.unwrap()["description"],
        "The newest Threads of a Folder, by default every account's Inbox"
    );
    client.close();
}

#[test]
fn a_tool_answers_as_its_command_beside_an_open_tui() {
    let server = FakeImap::start(inbox());
    let home = Home::for_server(&server);
    let mut t = home.terminal().spawn(env!("CARGO_BIN_EXE_postal")).unwrap();
    t.wait_until(|s| s.contains("The notes")).unwrap();
    // The row's Snippet reads the same before the body is cached.
    wait_for(|| home.cached_bodies() == 2);

    let mut client = Client::start(&home);
    let listed = client.call("message_list", &json!({}));
    assert_eq!(listed["isError"], false);
    let rows = listed["structuredContent"]["items"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let text = listed["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("Invoice 1042"), "{text}");

    let shown = client.call("message_show", &json!({ "id": rows[0]["message"] }));
    assert_eq!(shown["structuredContent"]["items"][0]["body"], "The notes");
    let thread = client.call("thread_show", &json!({ "id": rows[0]["thread"] }));
    let subject = &thread["structuredContent"]["items"][0]["subject"];
    assert_eq!(subject, "Weekly notes");
    let found = client.call("message_search", &json!({ "query": "invoice" }));
    let subject = &found["structuredContent"]["items"][0]["subject"];
    assert_eq!(subject, "Invoice 1042");
    let found = client.call("message_search", &json!({ "query": "from:bob -is:unread" }));
    let subject = &found["structuredContent"]["items"][0]["subject"];
    assert_eq!(subject, "Invoice 1042");

    let dir = tempfile::tempdir().unwrap();
    let saved = client.call(
        "attachment_save",
        &json!({ "id": rows[1]["message"], "number": 1, "dir": dir.path() }),
    );
    let path = dir.path().join("invoice.pdf");
    assert_eq!(saved["structuredContent"]["items"][0]["path"], json!(path));
    assert!(path.exists());

    // A failure is the tool's, and the server keeps serving.
    let refused = client.call("message_show", &json!({ "id": "nonsense" }));
    assert_eq!(refused["isError"], true);
    assert_eq!(refused["content"][0]["text"], "nonsense is no Message ID");
    let folders = client.call("folder_list", &json!({}));
    assert_eq!(folders["isError"], false);
    let known = client.call("correspondent_list", &json!({}));
    let addresses = text_of(&known, "address");
    assert!(addresses.contains(&"ada@example.com".to_owned()), "{known}");
    // `id` and `draft` exclude each other, as the flags do.
    let both = client.call(
        "thread_show",
        &json!({ "id": rows[0]["thread"], "draft": "x" }),
    );
    assert_eq!(both["isError"], true);
    client.close();

    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
}

// An agent learns of the matches left out as a person does: in a text of
// its own, the rows under `items` as they were.
#[test]
fn a_search_tells_what_trash_holds_in_a_text_beside_the_rows() {
    let server = FakeImap::start(inbox());
    let binned = FakeMessage::new("Eve", "Old invoice", "2024-11-09T09:00:00Z");
    server.add_folder("Trash", &["\\Trash"], vec![binned]);
    let home = Home::for_server(&server);
    let mut t = home.terminal().spawn(env!("CARGO_BIN_EXE_postal")).unwrap();
    t.wait_until(|s| s.contains("The notes")).unwrap();

    let mut client = Client::start(&home);
    let mut found = Value::Null;
    // Until the background pass has cached Trash, there is nothing to tell.
    wait_for(|| {
        found = client.call("message_search", &json!({ "query": "invoice" }));
        found["content"].as_array().is_some_and(|c| c.len() == 2)
    });
    assert_eq!(
        found["content"][1]["text"],
        "1 more in Trash: add in:trash to list them"
    );
    assert_eq!(text_of(&found, "subject"), ["Invoice 1042"]);
    client.close();

    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
}

fn text_of(result: &Value, field: &str) -> Vec<String> {
    let items = result["structuredContent"]["items"].as_array().unwrap();
    items
        .iter()
        .map(|item| item[field].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_tools_name_the_labels_of_a_message() {
    let server = FakeImap::start(inbox());
    server.add_folder("Work/Ada", &[], Vec::new());
    server.label(FIRST_UID, "Work/Ada");
    let home = Home::for_server(&server);
    let mut client = Client::start(&home);
    client.call("folder_sync", &json!({}));
    let listed = client.call("message_list", &json!({}));
    let listed = &listed["structuredContent"]["items"][0];
    assert_eq!(listed["labels"], json!(["Work/Ada"]));
    let found = client.call("message_search", &json!({ "query": "weekly" }));
    let found = &found["structuredContent"]["items"][0];
    assert_eq!(found["labels"], json!(["Work/Ada"]));
    let under = client.call("message_search", &json!({ "query": "label:work" }));
    assert_eq!(
        text_of(&under, "subject"),
        [found["subject"].as_str().unwrap()]
    );
    let shown = client.call("message_show", &json!({ "id": listed["message"] }));
    let shown = &shown["structuredContent"]["items"][0];
    assert_eq!(shown["labels"], json!(["Work/Ada"]));
    client.close();
}

#[test]
fn without_a_cache_a_tool_says_so() {
    let server = FakeImap::start(inbox());
    let home = Home::for_server(&server);
    let mut client = Client::start(&home);
    let listed = client.call("message_list", &json!({}));
    assert_eq!(listed["isError"], true);
    assert_eq!(
        listed["content"][0]["text"],
        "Cache not ready: run `postal` once"
    );
    client.close();
}

// After a Release's install the TUI migrates the Cache, while a
// `postal mcp` started before it still runs the old binary: it must say
// how to recover, not send the agent to run `postal` again.
#[test]
fn a_cache_from_a_newer_postal_asks_for_a_restart_of_the_server() {
    let server = FakeImap::start(inbox());
    let home = Home::for_server(&server);
    let mut client = Client::start(&home);
    let synced = client.call("folder_sync", &json!({}));
    assert_eq!(synced["isError"], false, "{synced}");
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let version: i64 = cache
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    cache
        .pragma_update(None, "user_version", version + 1)
        .unwrap();
    drop(cache);

    let listed = client.call("message_list", &json!({}));

    assert_eq!(listed["isError"], true);
    assert_eq!(
        listed["content"][0]["text"],
        "Cache was written by a newer Postal: restart `postal mcp`, or run the newer `postal`"
    );
    client.close();
}

#[test]
fn folder_sync_brings_the_cache_up_for_the_tools_that_read_it() {
    let server = FakeImap::start(inbox());
    let home = Home::for_server(&server);
    let mut client = Client::start(&home);
    let synced = client.call("folder_sync", &json!({}));
    assert_eq!(synced["isError"], false, "{synced}");
    assert_eq!(synced["structuredContent"]["items"][0]["new"], 2);
    let listed = client.call("message_list", &json!({}));
    assert_eq!(
        text_of(&listed, "subject"),
        ["Weekly notes", "Invoice 1042"]
    );
    client.close();
}
