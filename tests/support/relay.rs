//! The bytes between the client and the fake server. imap-codec knows no
//! Gmail extension, so its items join each `FETCH` answer here, a search by
//! a Gmail ID becomes one by header, and a label stored a keyword.

use std::{
    fmt::Write,
    sync::{Arc, Mutex},
};

use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{
        TcpStream,
        tcp::{OwnedReadHalf, OwnedWriteHalf},
    },
};

const MSGID: &str = "X-GM-MSGID";
const THRID: &str = "X-GM-THRID";
const LABELS: &str = "X-GM-LABELS";

/// Starts the keyword a label stands as, its bytes in hex after it.
pub const LABEL_KEYWORD: &str = "GmailLabel-";

/// What Gmail alone tells of a Message, the labels as the list it sends.
pub struct GmailItems {
    pub msgid: u64,
    pub thrid: u64,
    pub labels: String,
}

/// `record` gets each command line without its tag; `items` maps a
/// Folder and UID to what Gmail tells of it, and is `None` for a server
/// without Gmail's extensions.
pub async fn relay(
    client: TcpStream,
    server: TcpStream,
    record: impl Fn(String) + Send,
    items: Option<impl Fn(&str, u32) -> Option<GmailItems> + Send>,
) {
    let (client_read, client_write) = client.into_split();
    let (server_read, server_write) = server.into_split();
    let gmail = items.is_some();
    let examined = Arc::new(Mutex::new(String::from("INBOX")));
    tokio::join!(
        commands(client_read, server_write, record, &examined, gmail),
        responses(server_read, client_write, items, &examined),
    );
}

async fn commands(
    from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    record: impl Fn(String),
    examined: &Mutex<String>,
    gmail: bool,
) {
    let mut reader = BufReader::new(from);
    let mut line = String::new();
    while reader.read_line(&mut line).await.is_ok_and(|n| n > 0) {
        let command = line.trim_end_matches(['\r', '\n']);
        let untagged = command.split_once(' ').map_or(command, |(_, rest)| rest);
        if let Some(name) = untagged
            .strip_prefix("EXAMINE ")
            .or_else(|| untagged.strip_prefix("SELECT "))
        {
            *examined.lock().unwrap() = unquoted(name);
        }

        record(untagged.to_owned());
        let forwarded = if gmail && untagged.starts_with("UID SEARCH ") {
            // Passed on as header searches the fake knows how to answer.
            line.replace("X-GM-", "HEADER X-GM-")
        } else if let Some(store) = label_store(&line).filter(|_| gmail) {
            store
        } else if gmail {
            [MSGID, THRID, LABELS]
                .iter()
                .fold(line.clone(), |line, item| {
                    line.replace(&format!("{item} "), "")
                        .replace(&format!(" {item}"), "")
                })
        } else {
            line.clone()
        };

        if to.write_all(forwarded.as_bytes()).await.is_err()
            || !pass_literals(&mut reader, &mut to, literal_len(line.as_bytes())).await
        {
            break;
        }

        line.clear();
    }

    to.shutdown().await.ok();
}

/// A `UID STORE` of one quoted label, as one of the keyword it stands as.
fn label_store(line: &str) -> Option<String> {
    let (command, label) = line.split_once(LABELS)?;
    let label = label.trim().strip_prefix('(')?.strip_suffix(')')?;
    if !command.contains("UID STORE ") {
        return None;
    }

    let mut store = format!("{command}FLAGS ({LABEL_KEYWORD}");
    for byte in unquoted(label).bytes() {
        write!(store, "{byte:02x}").unwrap();
    }

    store.push_str(")\r\n");
    Some(store)
}

/// Passes on a command's literal of `len` bytes, as an `APPEND` sends, and
/// the rest of its line, none of it recorded; false once either side is gone.
async fn pass_literals(
    reader: &mut BufReader<OwnedReadHalf>,
    to: &mut OwnedWriteHalf,
    mut len: Option<usize>,
) -> bool {
    while let Some(n) = len {
        let mut bytes = vec![0; n];
        let mut rest = String::new();
        if reader.read_exact(&mut bytes).await.is_err()
            || reader.read_line(&mut rest).await.is_err()
            || to.write_all(&bytes).await.is_err()
            || to.write_all(rest.as_bytes()).await.is_err()
        {
            return false;
        }

        len = literal_len(rest.as_bytes());
    }

    true
}

async fn responses(
    from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    items: Option<impl Fn(&str, u32) -> Option<GmailItems>>,
    examined: &Mutex<String>,
) {
    let mut reader = BufReader::new(from);
    let mut line = Vec::new();
    while reader
        .read_until(b'\n', &mut line)
        .await
        .is_ok_and(|n| n > 0)
    {
        let found = items
            .as_ref()
            .and_then(|items| items(&examined.lock().unwrap(), fetched_uid(&line)?));
        if let Some(GmailItems {
            msgid,
            thrid,
            labels,
        }) = found
        {
            let at = line.windows(7).position(|w| w == b"FETCH (").unwrap() + 7;
            line.splice(
                at..at,
                format!("{MSGID} {msgid} {THRID} {thrid} {LABELS} {labels} ").into_bytes(),
            );
        }

        let literal = literal_len(&line);
        if to.write_all(&line).await.is_err() {
            break;
        }

        // A literal's bytes are passed on as they are, never read as lines.
        if let Some(len) = literal {
            let mut bytes = vec![0; len];
            if reader.read_exact(&mut bytes).await.is_err() || to.write_all(&bytes).await.is_err() {
                break;
            }
        }

        line.clear();
    }

    to.shutdown().await.ok();
}

/// The UID of a `* n FETCH (UID u ...` line, as the fake writes it.
fn fetched_uid(line: &[u8]) -> Option<u32> {
    let line = std::str::from_utf8(line).ok()?;
    let (_, rest) = line.strip_prefix("* ")?.split_once(" FETCH (UID ")?;
    let digits = rest.split(|c: char| !c.is_ascii_digit()).next()?;
    digits.parse().ok()
}

/// N, for a line ending in the literal marker `{N}`.
fn literal_len(line: &[u8]) -> Option<usize> {
    let line = std::str::from_utf8(line)
        .ok()?
        .trim_end_matches(['\r', '\n']);
    let (_, n) = line.strip_suffix('}')?.rsplit_once('{')?;
    n.parse().ok()
}

/// A mailbox name as async-imap quotes it.
fn unquoted(name: &str) -> String {
    let inner = name
        .strip_prefix('"')
        .and_then(|n| n.strip_suffix('"'))
        .unwrap_or(name);
    inner.replace("\\\"", "\"").replace("\\\\", "\\")
}
