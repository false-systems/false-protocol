# false-protocol

`false-protocol` is the small wire contract connecting independently
built False Systems products:

- A work-contract tool owns specifications, work, obligations, gates,
  receipts, and closure.
- A repository-facts tool owns current repository points and repository
  capabilities.
- A `worker.v1` producer owns its runs, actions, tool outcomes, transcripts,
  and run evidence; the protocol does not choose that producer.

Protocol `1.0` provides strict `Content-Length` framing, JSON-RPC envelopes,
`work.v1`, `worker.v1`, typed references, canonical digests, and compatibility
fixtures. It performs no storage, Git inspection, process execution, provider
calls, or product behaviour.

The crate is released independently. Products consume the tag, never another
product's source tree:

```toml
false-protocol = { version = "0.1.3", git = "https://github.com/false-systems/false-protocol.git", tag = "v0.1.3" }
```

```bash
cargo build
cargo test
```
