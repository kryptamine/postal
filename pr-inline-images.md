## Summary

Closes #534

```text
Before, a Markdown body showing ![](file)
  multipart/mixed
    multipart/alternative     text/plain + text/html, the image stays the literal ![](file)
    attachment

After
  multipart/mixed
    multipart/related
      multipart/alternative   text/plain + text/html, the image now <img src="cid:...">
      image/png               the file, its Content-ID that "..."
    attachment
```

A client that reads a Message lays the image out in the text instead of dropping it for a missing resource. An image that names a URL, a `data:` or a `cid:` stays as written, as does an image on the signature or in a trailing Quote or Forward; `plain` sends no images. The images count to the 25 MB limit with the attached files, and one that does not open refuses the Send with its Markdown named. The decision and its edges are in ADR 0036, "Inline images".

## Evidence

- **Before:** the image stayed the literal `![](chart.png)` in the HTML, and no part of the Message held it.
  **After:** `an_image_in_the_body_is_sent_as_a_part_the_html_names` sees the part, its `Content-ID` in the HTML, and the same bytes in both, through the fake SMTP server; the other seven new tests cover the refusals, the nesting, the URL, the space in the path and the signature. `cargo test --test it markdown::`: 14 passed, 0 failed.
- `cargo test` over the whole suite: 11 unit tests and 1206 integration tests pass, 0 fail, with `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean. This environment has no cargo-nextest, cargo-deny or shellcheck; the branch adds no dependency, no shell script and no C++ or Lua, so those targets are untouched.

## Merge Danger

**Door:** two-way

**Blast Radius:** compose — a Markdown Draft that names an existing local file now sends it, and the file counts to the 25 MB limit; before, the line stayed literal text in the HTML and the file went nowhere.

## Before merging

- [x] `delete-comment` ran over the branch, review fixes included.
- [x] After it, the gate for what the branch touched passes locally:
      `make check`, or less as "Landing a change" in AGENTS.md says.
- [x] Tests cover the new behaviour through the fake servers.
- [x] One logical change per commit, Conventional Commits, no co-author
      trailer.
- [x] Docs and ADRs that the change contradicts are updated.
- [x] This pull request is one thing.
