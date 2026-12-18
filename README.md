# false-protocol

**FALSE Protocol — Functional AI-native Semantic Events.**

`false-protocol` is the versioned runtime contract that lets independently
built False Systems products compose. It holds the two halves of the FALSE
Protocol — the raw **Occurrence** (an event: what happened, facts only) and the
typed **SemanticFact** (a claim: subject → relation → object) — plus the wire
contracts (`work.v1`, `worker.v1`) that carry them. One protocol, two stages:
an event becomes a claim through enrichment, and the protocol is the vocabulary
for both.

## The two halves

### The Occurrence — the event

A raw event with an id, timestamp, source, type, severity, outcome, and three
blocks — `error` (facts), `reasoning` (empty at the producer), `history` — and
an `EnrichmentState` machine:

```
Raw → EntityResolved → ContextEnriched → CausalityScored → FullyEnriched
```

The producer fills **facts** and leaves **reasoning** for downstream; the
`validate()` method enforces that a `reasoning` block only appears once the
occurrence is past causality. A generic `data` payload carries any domain, and
`schema_id` / `schema_version` say how to validate it. `OccurrenceType` is a
`domain.action` string whose category is derived by prefix (e.g.
`kernel.oom` → `ResourceExhaustion`), so new event types are categorized by
naming convention, not by registration.

### The SemanticFact — the claim

A typed triple:

```rust
SemanticFact {
    subject: EntityRef,     // Work, WorkerRun, GateReceipt, Evidence, …
    relation: Relation,     // Implements, BoundTo, Requires, Executes, CausedBy, …
    object: EntityRef,
    source: FactSource,     // which product, which source entity, which sequence
    evidence: Vec<EvidenceRef>,
}
```

`EntityRef` is a typed, prefixed reference (`work_…`, `run_…`, `ev_…`); `Relation`
is a finite set; `validate_fact` is the finite grammar of legal
`(subject, relation, object)` shapes.

## The law

The protocol owns **shapes**, never decisions:

- **A product names itself.** `Product::new("example")`. There is no list of
  products in this crate, and no product-to-relation authority grammar here —
  a product declares its own authority in its own repository.
- **A producer states facts, never reasoning.** The `error` block is facts;
  `reasoning` is downstream's, and the enrichment state is the line between
  them. Resolving an occurrence's raw entity ids into typed `EntityRef`s is
  enrichment's job, not the raw event's.
- **`validate_fact` is the protocol's law** — what a fact *is*. What a product
  *may assert* is the product's law, elsewhere.

## Stacking occurrences

One loop of work forms a stack, and the stack is rebuilt from two fields that
are already on the occurrence:

- **`causation_id`** — the single parent, the occurrence this one directly
  caused. Follow it back and you reach the root.
- **`correlation_keys`** — the name of the stack. By convention the operation
  id rides here, so every occurrence in one loop shares the same key.

`Chain::stack(key, occurrences)` collects the occurrences carrying a key and
orders them root-first by causation; an occurrence whose causation names
something outside the set is the root of what is known, and a cycle (no root)
stacks nothing.

## The Occurrence and `event.v1`

The `event.v1` log (in false-infra's observability plan) is the **log layer**:
flat, bounded, privacy-trimmed, a finite catalog — for "is the stack healthy".
The `Occurrence` is the **evidence layer**: identity, causation, provenance,
enrichment — the thing that becomes a typed `SemanticFact`. The observability
plan already drew the line: *"operational logs cannot substitute for signed
evidence."* A transition that matters is emitted as an `Occurrence`, not just
logged.

## The wire contracts

- `work.v1` — `work.describe` / `current` / `observe` / `explain` / `close`: a
  work-contract tool owns specifications, work, obligations, gates, receipts
  and closure.
- `worker.v1` — `worker.describe` / `prepare` / `finalize`: a worker producer
  owns its runs, actions, tool outcomes, transcripts and run evidence; the
  protocol does not choose that producer.

Strict `Content-Length` framing, JSON-RPC envelopes, typed references,
canonical digests, and compatibility fixtures round them out.

## Boundaries

This crate performs no storage, no Git inspection, no process execution, no
provider calls, and no product behaviour. It has no daemon and no network. It
is the vocabulary — everything else is a product's job.

## Clean-lines

The crate stays clean by law, and these are the lines nothing may cross:

- **Four dependencies, no more.** `serde`, `serde_json`, `sha2`, `thiserror`.
  No clock (`chrono`), no id generator (`ulid`), no async runtime, no HTTP
  client. `id` and `timestamp` are producer-supplied strings (RFC 3339).
- **No product or platform names.** No `ahti`, no tool names, no Conduit or its
  specs. Test sources are role names (`producer`, `example`), and the category
  map is plain domain vocabulary.
- **No authority, no decisions.** `Product` is a transparent newtype and
  `validate_fact` is the only grammar; a product declares which `Relation`s it
  may assert in its own repository, never here.
- **No re-exporting the world.** The public surface is the shapes, nothing more.
  An internal helper that grows a public signature is a sign it wants to be a
  product.

## What's in the crate

| Module | What it holds |
| --- | --- |
| `occurrence` | the recovered Occurrence: `event`, `blocks`, `payloads`, `types`, `chain` |
| `semantic` | `EntityRef`, `Relation`, `SemanticFact`, `FactSource`, `Product`, `validate_fact` |
| `work`, `worker` | the two wire contracts and their methods |
| `envelope`, `framing` | JSON-RPC envelopes and `Content-Length` framing |
| `id` | the typed, prefixed references (`WorkRef`, `EvidenceRef`, …) |
| `digest`, `context`, `plugin`, `error` | canonical digests, execution context, plugin negotiation, errors |

## Use

The crate is released independently; products consume the tag, never another
product's source tree:

```toml
false-protocol = { version = "0.2.0", git = "https://github.com/false-systems/false-protocol.git", tag = "v0.2.0" }
```

```bash
cargo build
cargo test
```

The `Occurrence` half was re-typed against the `semantic` half: an occurrence
is the raw event (facts only), and enrichment resolves it into a typed fact.
