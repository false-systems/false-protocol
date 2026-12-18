<img src="diagrams/red-dot.svg" height="9" alt=""> <sub>FALSE PROTOCOL · FUNCTIONAL AI-NATIVE SEMANTIC EVENTS</sub>

# Shapes,<br>never decisions.

**Facts. Causation. Claims.**

The FALSE Protocol defines two shapes: the **Occurrence** — an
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
distinct from absence across a round trip. Unknown fields in the typed event
and its evidence blocks are rejected, not dropped. Put domain fields in
`data`. The event time and optional `received_at` require an RFC 3339 date,
time and offset. A cluster is optional.

A **SemanticFact** is an attributable claim. The subject, relation and object
can belong to different dictionaries. For example:

```json
{
  "subject":  {"namespace":"sdlc.v1", "kind":"check", "id":"17"},
  "relation": {"namespace":"sdlc.v1", "name":"verifies"},
  "object":   {"namespace":"platform.v1", "kind":"work", "id":"17"},
  "source":   {"product":"example", "event_sequence":9},
  "evidence": [{"namespace":"audit.v1", "kind":"report", "id":"r:42"}]
}
```

An `EntityRef` identifies an entity by **namespace, kind and local ID**. The
two entities above are distinct despite sharing an ID. A `Relation` has a
namespace and name. Namespaces, kinds and names are case-sensitive,
dot-separated segments. Each segment begins with an ASCII letter or digit;
later characters can also be `_` or `-`. IDs are opaque, nonempty strings
without whitespace or control characters.

Each claim names its source product and can cite a source entity, sequence
and evidence references. Two claims can share a subject (a fork) or object
(a join). For corrections, assign one source record per addressable claim.
A dictionary can then link the replacement record to the exact earlier
record even if several claims cite the same observation. Both claims and
the original observation stay intact.
See the [independent dictionary examples](tests/dictionaries.rs).

---

<sub>02 / THE LAW</sub>

## Shapes, never decisions.

- **Shape belongs to FALSE.** `validate_fact` checks both endpoints, the
  predicate, provenance and each citation. `Product::new("example")?` requires
  a nonblank, single-line name. New words need no registration here.
- **Meaning belongs to the dictionary.** A domain can allow a check to verify
  work and reject the reverse. Both directions have a valid shape. An
  unknown namespace can be preserved without accepting its meaning.
- **Authority belongs to the product.** A name alone grants no permission.
  Products decide who may assert each relationship in scope and whether
  the evidence is sufficient.
- **A producer states facts, never reasoning.** Builders and decoders reject
  `fact_source` on raw events. Typed provenance starts at `EntityResolved`.
  Reasoning, possible causes, impact and suggested fixes require at least
  `CausalityScored`. A reported error cause is distinct from a hypothesis.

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
An occurrence is not itself a signed statement. A product can emit events
locally or express claims about existing signed records. This crate does not
define a new admission path. Scores use integer `confidence_bps` from 0 to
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
version ranges, including the minor versions. Peers prefer the highest shared
v1 minor when their overlap ends in v1. If it extends to another major, they
select the lowest shared v1 version. Projections have their own
`protocol` marker, `"semantic-projection.v2"`, for namespaced claims and
self-declared product names. This is the unreleased v2 format; there is no
separate fixed-vocabulary v2. Prefixed work and worker IDs stay unchanged.
The projection marker replaces the old numeric version object. Readers of the
two formats reject each other's messages. Upgrade projection producers and
readers together. Do the same for enriched occurrences that carry
`fact_source.source_entity`: that optional reference now requires namespace,
kind and local ID. Earlier unnamespaced references will not decode.

The protocol no longer decides which product may assert a relation.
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

## The shared grammar.

This crate performs no storage, no Git inspection, no process execution, no
provider calls, and no product behaviour. It has no daemon and no network. It is
the grammar — domain dictionaries live with their products.

And it stays clean by law:

- **Four dependencies, no more.** `serde`, `serde_json`, `sha2`, `thiserror`.
  No clock, no id generator, no async runtime, no HTTP client. Producers
  supply the event ID and RFC 3339 timestamp.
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
