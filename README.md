<img src="diagrams/red-dot.svg" height="9" alt=""> <sub>FALSE PROTOCOL · FUNCTIONAL AI-NATIVE SEMANTIC EVENTS</sub>

# Shapes,<br>never decisions.

**Facts. Causation. Claims.**

The FALSE Protocol is the vocabulary for durable work: the **Occurrence** — an
event, facts only — and the **SemanticFact** — a typed claim. A producer states
what happened. Reasoning is downstream's. A product names itself and declares
its own authority. The protocol owns the shapes; it never makes the decisions.

<p align="center"><img src="diagrams/two-halves.svg" width="100%" alt="Two halves: the Occurrence, the orange circle, resolves through enrichment into a SemanticFact, a subject-relation-object claim."></p>

*Fig. 01 / One event, facts only. Enrichment turns it into a typed claim.*

---

<sub>01 / THE TWO HALVES</sub>

## An event, then a claim.

The protocol is two stages. An **Occurrence** is the raw event — an id, a
timestamp, a source, a type, a severity, an outcome, and three blocks: `error`
(facts), `reasoning` (empty at the producer), `history`. It carries an
`EnrichmentState` machine:

```
Raw → EntityResolved → ContextEnriched → CausalityScored → FullyEnriched
```

A generic `data` payload carries any domain, and `schema_id` / `schema_version`
say how to validate it. `OccurrenceType` is a `domain.action` string whose
category is derived by prefix — `kernel.oom` → `ResourceExhaustion` — so a new
event type is categorized by naming, not by registration. Both schema fields
are required even when `data` is absent. An explicit JSON `null` payload stays
distinct from absence across a round trip. A cluster is optional.

A **SemanticFact** is the typed claim:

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
is finite; `validate_fact` is the grammar of legal `(subject, relation, object)`
shapes.

---

<sub>02 / THE LAW</sub>

## Shapes, never decisions.

Every product today ships its own event shape, and authority is whatever string
fits. The protocol answers with one shape and one line a producer may not
cross:

- **A product names itself.** `Product::new("example")?` accepts a nonblank,
  single-line name. There is no list of
  products here, and no product-to-relation authority grammar — a product
  declares its own authority, in its own repository.
- **A producer states facts, never reasoning.** Builders and decoders reject
  `fact_source` on raw events. Typed provenance starts at `EntityResolved`.
  Reasoning, possible causes, impact and suggested fixes require at least
  `CausalityScored`. A reported error cause is distinct from a hypothesis.
- **`validate_fact` is the law** — what a fact *is*. What a product *may assert*
  is the product's law, elsewhere.

---

<sub>03 / STACKING</sub>

## One loop, one stack.

One loop of work forms a stack, rebuilt from two fields already on the
occurrence:

- **`causation_id`** — the parent that directly caused this occurrence.
  Follow it back and you reach the root.
- **`correlation_keys`** — the name of the stack. By convention the operation id
  rides here, so every occurrence in one loop shares the key.

<p align="center"><img src="diagrams/chain.svg" width="100%" alt="A stack of three occurrences — work.started, check.finished, session.traced — each caused by the one before it."></p>

*Fig. 02 / `Chain::stack(key, occurrences)` rebuilds the loop root-first. A cycle has no root, and stacks nothing.*

`Chain::stack(key, occurrences)` collects the occurrences carrying a key and
orders them root-first by causation. A parent outside the set marks the start
of what is known. The result is one complete path or `None`: no matches,
duplicate ids, forks, cycles and disconnected paths never yield a partial stack.

---

<sub>04 / THE BOUNDARY</sub>

## Logs are not evidence.

The `event.v1` operational log is the **log layer**: flat, bounded,
privacy-trimmed, a finite catalog — for "is the stack healthy". The
`Occurrence` is the **evidence layer**: identity, causation, provenance,
enrichment — the thing that becomes a typed `SemanticFact`.

<p align="center"><img src="diagrams/boundary.svg" width="100%" alt="Two layers: the log layer — event.v1, is the stack healthy — above the evidence layer — the Occurrence, what happened and what caused it — separated by the rule that operational logs cannot substitute for signed evidence."></p>

*Fig. 03 / The observability plan already drew the line: operational logs cannot substitute for signed evidence.*

A transition that matters is emitted as an `Occurrence`, not just logged.
An occurrence is not itself a signed statement. For statement transport the
producer places the occurrence object in the statement's `payload`, under a
schema for that envelope. The occurrence's own schema describes its `data`.
The producer validates that domain data against the destination's canonical
JSON rules before signing. Scores use integer `confidence_bps` from 0 to
10,000 (87% is 8700), including on cause references and pattern matches.
Signing, admission and storage remain outside this crate.

---

<sub>05 / THE WIRE CONTRACTS</sub>

## Work and worker messages.

- `work.v1` — `work.describe` / `current` / `observe` / `explain` / `close`: a
  work-contract tool owns specifications, work, obligations, gates, receipts
  and closure.
- `worker.v1` — `worker.describe` / `prepare` / `finalize`: a worker producer
  owns its runs, actions, tool outcomes, transcripts and run evidence; the
  protocol does not choose that producer.

Strict `Content-Length` framing, JSON-RPC envelopes, typed references, canonical
digests, and compatibility fixtures round them out.

Neither contract transports occurrences or semantic projections implicitly.
The work and worker protocols remain at 1.0; negotiation requires overlapping
version ranges, including the minor versions. Projections have their own
`protocol` marker, `"semantic-projection.v2"`, for self-declared product names.
This replaces the old numeric version object. Readers of the two projection
formats reject each other's messages. Upgrade projection producers and readers
together; the protocol no longer decides which product may assert a relation.
Errors owned by this crate now report `false-protocol` as their authority.

### Canonical bytes and digest contracts

For new JSON contracts use `digest::jcs`: [RFC 8785](https://www.rfc-editor.org/rfc/rfc8785)
key order (UTF-16 code units), string escaping and array order, restricted to
integers from −9,007,199,254,740,991 through 9,007,199,254,740,991. Decimal
and exponent forms are refused. Explicit null and an absent field differ.

Use `canonical_json_from_slice` or `sha256_from_slice` on received bytes,
**before** parsing them into a map. Duplicate keys, including escaped spellings,
are rejected at any depth. Use `canonical_json`, `sha256` or `sha256_without`
on already constructed JSON values only. These cannot recover discarded keys
or distinguish a non-finite Rust float converted to null from intentional null.

Select the encoder and hash contract explicitly. The `sha256:` prefix names the hash
algorithm, not the encoding. Existing users of the old digest helpers must use
`digest::v1` to reproduce their bytes. Gate receipt IDs and v1 execution
contexts keep their original ordering and numeric domain. Continue to call
`gate_receipt_digest` for receipts: it also selects the covered fields.

---

<sub>06 / BOUNDARIES + CLEAN-LINES</sub>

## The vocabulary, nothing else.

This crate performs no storage, no Git inspection, no process execution, no
provider calls, and no product behaviour. It has no daemon and no network. It is
the vocabulary — everything else is a product's job.

And it stays clean by law:

- **Four dependencies, no more.** `serde`, `serde_json`, `sha2`, `thiserror`.
  No clock, no id generator, no async runtime, no HTTP client. `id` and
  `timestamp` are producer-supplied strings (RFC 3339).
- **No product or platform names.** Test sources are role names; the category
  map is plain domain vocabulary.
- **No authority, no decisions.** `Product` is a transparent newtype;
  `validate_fact` is the only grammar.
- **No re-exporting the world.** The public surface is the shapes, nothing more.

---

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

The crate is released independently. Once the release tag exists, products
consume the tag, never another product's source tree:

```toml
false-protocol = { version = "0.2.0", git = "https://github.com/false-systems/false-protocol.git", tag = "v0.2.0" }
```

```bash
cargo build
cargo test
```

The `Occurrence` half was re-typed against the `semantic` half: an occurrence is
the raw event (facts only), and enrichment resolves it into a typed fact.
