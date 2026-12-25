# An agent fetches an attachment into a file and reads it itself

An agent asked about a Message saw an attachment's name and size and
nothing of what it holds: the Cache never keeps an attachment (ADR 0024),
and only the TUI could fetch one. Issue #477.

`postal attachment save <message> <number>`, the tool `attachment_save`
(ADR 0030), fetches one part and writes it to a file, in the directory
`--dir` names or else where the TUI's `s` saves. It answers with the path.
Postal reads nothing out of the file: an agent that opens PDFs and images
does it better than any text Postal could cut from them, scans included.
`message show` and `thread show` number the attachments.

A Message known only from its Thread (ADR 0009) has no UID to fetch by until
the TUI's Folder pass (ADR 0032) has cached All Mail. Its attachments are
numbered all the same, as it does carry them, and the command answers that
its Folder is yet to be fetched rather than that the ID is unknown.

## Beside an open TUI

The command takes no lock (ADR 0033), as it shares nothing that lock
guards: it opens the Cache read-only, never touches the Outbox, and
`EXAMINE`s the Folder on a connection of its own. The editor is open over
the TUI when the plugin's agent asks, so stepping aside would refuse it
every time.

It may refresh the OAuth access token while the TUI holds the same refresh
token. Google does not rotate one; Microsoft hands out a new one and lets
the old one live on, so neither process signs the other out.

A cached UID names its Message under the UIDVALIDITY it was cached with.
The command reads both in one query and compares the Folder it opened, so
a renumbered Folder gives an error, not another Message's file.

## In the plugin

The agent in the pane gets `fetch_attachment` over a Draft and over a
Message (ADR 0020). It runs the command with the agent's own working
directory as `--dir`. That directory was empty (ADR 0018), and an agent
reads there without asking: `claude-agent-acp` 0.116 opened a PDF so. No
permission is granted past the plugin's own tools, so the rest of the disk
stays closed. The directory goes when the agent ends.

The plugin's MCP server used to wait on a request to the editor, which
would hold the editor until the fetch ended. A tool now answers by a
notification once it is done. The command runs in the editor and not in
the MCP server, which an agent may start without the `XDG_*` variables and
the session bus the secret store needs.

An attachment is sent to the agent's provider only when the agent fetches
it for the user's question, never ahead of one.

## Considered options

- **Text cut from the PDF by Postal.** A parser of untrusted files in the
  binary, nothing for a scan, and a format at a time.
- **The bytes in the tool's result**, as an MCP blob. Each agent treats one
  its own way, and base64 of a large file fills its context.
- **Every attachment fetched as the chat starts.** Megabytes for a question
  that may not need them, sent on without the user's asking.
- **The TUI's fetch connection asked over a socket.** It saves a sign-in of
  a second, for a protocol between two processes.
