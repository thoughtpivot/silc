# ThoughtPivot Silc Architecture

Silc's **authoring surface is intent-oriented** (see
[intent-vs-subjects.md](intent-vs-subjects.md)). This repository uses
**subject-based architecture** for the compiler's semantic core. Code is
organized around durable language concepts instead of allowing compiler phases
to become the owners of the model.

Silc 0.8.0 implements subjects, lexing, parsing, deterministic routing,
runnable Bun/Python/Go codegen, supervisor-owned mmap + UDS IPC, generic
SQLite resources, dual-surface component applications synthesized from `app`
routes ([ADR-009](ADR-009-compiler-synthesized-runtime.md)), fused `scrape::*`
workers (Bun fetch, Go Colly, CPython Playwright — ADR-006), and a closed
MiniLM embedding pipeline ([ADR-010](ADR-010-tensor-minilm-pipeline.md)).
Broader stub namespaces still emit inspectable stubs.

Runtime and IPC direction is fixed by
[ADR-001](ADR-001-runtime-and-ipc.md): Silc emits TypeScript for Bun and uses a
ThoughtPivot-owned shared-memory ABI rather than requiring Apache Arrow.
Engine strength catalogs that justify Go / CPython / Bun routing are in
[ADR-004](ADR-004-runtime-strengths.md).

Surface syntax is Raku-inspired
([ADR-002](ADR-002-silc-surface-syntax.md)): Silc is an independent intent
language; `.silc` is the only accepted extension. `.raku` and `.sil` are not
supported. Pipeline feeds: [ADR-007](ADR-007-pipeline-feeds.md). Local LLM
chat: [ADR-005](ADR-005-local-llm-complete.md). Recursive authoring assist
(`silc assist` / `sil-rlm`): [ADR-008](ADR-008-recursive-silclm-assist.md).
Decision index: [ADR-INDEX.md](ADR-INDEX.md).

The normative language surface lives in [SILC-LANGUAGE.md](SILC-LANGUAGE.md)
and the vocabulary in [GLOSSARY.md](GLOSSARY.md). The exhaustive 0.8.0 authoring
and UI API contract (language constructs, executable operations, and the
dual-surface primitive catalog) lives in
[`crates/silc/templates/AGENTS.md`](../crates/silc/templates/AGENTS.md)
and [ADR-003](ADR-003-declarative-ui.md). The root README covers the loop story
and lists executable operations; it does not carry the UI catalog. Compiler sources
(`UI_COMPONENT_CATALOG`, `GAME_NODE_CATALOG`, `LOOP_NODE_CATALOG`,
`registry::executable_ops()`) remain authoritative; documentation conformance tests fail on
drift, including on hard-coded catalog counts in prose.

## Compiler pipeline vocabulary

Silc names the pipeline it actually has. There is no MidIR today.

- **Frontend** — lex, parse, validate, build the executable graph, and resolve
  targets (`sil-lexer`, `sil-parser`, `sil-core`, `sil-router`).
- **Codegen** — project that validated model into target source strings
  (`sil-codegen`: templates and adapters).
- **Emit** — write codegen output into `{workdir}/.runtime/` (and related
  manifests). The public `emit` entrypoint covers both codegen and emit.
- **Lower** — reserved for real desugar / AST→adapter transforms. Today that is
  dual-surface UI in
  [`crates/sil-codegen/src/ui_lower.rs`](../crates/sil-codegen/src/ui_lower.rs).
  Worker and contract template instantiation is codegen/emit, not lowering.

Author-facing docs may still say the compiler **synthesizes** the runtime
([ADR-009](ADR-009-compiler-synthesized-runtime.md)); internals use the stages
above.

## The subject boundary

A Silc subject is a durable semantic concept that has shared types, owns
invariants, and participates in several workflows. The initial subjects are:

| Subject | Owns |
| --- | --- |
| `Contract` | Schemas, fields, annotations, type compatibility, and memory-layout invariants |
| `Module` | Services, processors, and tasks with `==>` pipelines (author `sink` was removed in 0.4.0; the `Sink` kind survives only as internal legacy, see ADR-009) |
| `Component` | Typed options, reactive state, slots, events, handlers, queries, and render templates |
| `Resource` | Typed query/mutation methods and persistent collection semantics |
| `App` | Explicit routes and dual-surface application entrypoints |
| `Game` | One WebGPU scene tree from the closed `game::*` catalog (ADR-012) |
| `Loop` | Scheduled, approval-gated work from the closed `loop::*` catalog (ADR-014) |
| `Constraint` | Typed execution limits, preferences, normalization, and validation |
| `Pipeline` | Ordered intent steps, value flow, step compatibility, and references |
| `Target` | Runtime capabilities and the resolved Go/Python/Bun assignment (Bun executes emitted TypeScript) |

These subjects live together in `sil-core`, with one Rust module per subject:

```text
crates/sil-core/src/
├── contract.rs        # Contract, Subset, Field
├── component.rs       # Component, UiNode, handlers, queries
├── ui.rs              # UI_COMPONENT_CATALOG + template validation
├── resource.rs
├── app.rs
├── game.rs            # Game + GAME_NODE_CATALOG
├── loops.rs           # Loop + LOOP_NODE_CATALOG + loop validation
├── module.rs
├── pipeline.rs
├── operation.rs       # KNOWN_NAMESPACES, graph classification
├── registry.rs        # executable_ops(), is_executable, COMPATIBILITY
├── scrape_catalog.rs  # scrape::* option values
├── model_catalog.rs   # silclm / MiniLM pinned model ids
├── constraint.rs
├── expr.rs
├── types.rs
├── target.rs
├── program.rs         # Program aggregate + validate()
└── lib.rs
```

This is the compiler equivalent of placing a subject's shared types and
behavior at the subject level. As each subject grows, related submodules may be
nested beneath it, but canonical types and invariants stay at the subject root.

## Subjects versus boundary services

Not every named compiler concept is a subject. A phase is a boundary service
when it transforms or coordinates subjects without owning their definitions:

| Boundary | Responsibility |
| --- | --- |
| `sil-lexer` | Convert source text into syntax tokens |
| `sil-parser` | Construct `sil-core` subjects from syntax |
| `sil-router` | Resolve a module's `Target` from subject data |
| `sil-codegen` | Project validated subjects into target source |
| `sil-ipc` | Implement the cross-runtime transport boundary |
| `sil-training` | Prompt banking and compiler-backed candidate validation |
| `sil-rlm` | Closed-tool recursive assist loop ([ADR-008](ADR-008-recursive-silclm-assist.md)); not a language subject |
| `sil-ide` / `sil-lsp` | Editor semantics and the language server; read catalogs, never redefine them |
| `silc` | Keep CLI composition thin and orchestrate the workflow |

This distinction prevents phase-owned duplicate models such as parser
contracts, router contracts, and codegen contracts. Boundary crates depend
inward on `sil-core`; `sil-core` does not depend on them.

```text
Silc source  (workdir/myprogram.silc)
    │
    ▼
sil-lexer ──► sil-parser
                  │ constructs
                  ▼
             sil-core subjects
             ├── Contract
             ├── Component
             ├── Resource
             ├── App
             ├── Game
             ├── Loop
             ├── Module
             ├── Constraint
             ├── Pipeline
             └── Target
                  │
          validates and exposes
                  ▼
             sil-router
                  │ resolves Target
                  ▼
             sil-codegen  (codegen + emit; UI via ui_lower)
                  │
                  ▼
        {workdir}/.runtime/
          ├── go/
          ├── python/
          └── typescript/  # executed by Bun
                  │
                  ▼
               sil-ipc (+ supervisor boot)
```

## Ownership rules

1. **Canonical types have one subject owner.** `Contract` field types belong to
   the Contract subject, not copies in parser, router, or emitter crates.
2. **Invariants live with the subject.** Contract layout checks, constraint
   normalization, and pipeline compatibility are semantic behavior, not CLI or
   codegen behavior.
3. **Boundaries translate; subjects decide.** The parser translates syntax,
   codegen translates semantics, and IPC translates transport. Semantic
   validity is decided by `sil-core`.
4. **Cross-subject access is explicit.** Rust paths should name the owner, for
   example `sil_core::contract::Contract` and
   `sil_core::pipeline::Pipeline`.
5. **Sub-workflows remain under their subject.** If Contract gains Silc buffer
   layout projection/encoding or Pipeline gains graph analysis, those modules
   begin beneath their subject rather than as detached top-level utility crates.
6. **Shared means truly domain-neutral.** Source spans, diagnostics, and stable
   IDs may become common primitives. A folder named `utils` must not become an
   ownership escape hatch.
7. **No cyclic subject ownership.** Relationships use IDs/references or
   explicit coordinating services; subjects do not hide bidirectional global
   state.

## Applying the model to routing, codegen, and IPC

### Semantic router

Routing is an application service, while `Target` is the durable subject. The
router reads `Module`, `Constraint`, and `Pipeline`, then records a
`Target` decision with provenance:

1. module kind traits and hard constraints;
2. namespace evidence from pipeline steps;
3. deterministic fallback.

Routing policy stays in `sil-router`; target identity, capabilities, and
resolved assignment types stay in `sil-core::target`. Provenance strings cite
the strength catalog in [ADR-004](ADR-004-runtime-strengths.md).

### Code generation

Generators are adapters grouped by target (`go`, `python`, `typescript`).
The TypeScript adapter emits source for Bun, which is the runtime engine.
They consume one validated semantic model and must not define parallel AST
types. Reusable semantics that express Silc meaning belong to the owning
subject; target-specific rendering belongs to `sil-codegen`.

### Declarative UI

UI intent lives in `component …` render templates and the `ui`
primitive catalog. Authors never emit HTML, CSS, React, Tailwind, OpenTUI, or
package manifests. Components own typed options, local state, slots, emitted
events, handlers, and resource query bindings. `app …` maps routes to
components; dual-surface web and terminal serving is **synthesized** by the
compiler ([ADR-009](ADR-009-compiler-synthesized-runtime.md)). Authors do not
write `method serve()`, `ui::web`, or `ui::terminal` as program operations.

**Game subject (web-only surface, polyglot spine).** Real-time WebGPU programs
declare `game Name { scene::scene(...) }` with the closed `game::*` catalog
([ADR-012](ADR-012-webgpu-game-subject.md)). The catalog synthesizes Godot-style
trees/signals, Unity prefabs/data, and Unreal mode/pawn/controller on a Silc
kernel with Babylon as the WebGPU adapter. They synthesize a browser WebGPU
surface only — ADR-009 dual-surface parity applies to `app`, not `game` — but
still use Silc’s Bun (host + HTTP), CPython (compile-time `game_bake.json`), and
Go (SQLite saves/runs/events) engines. A program must not mix `game` with `app`
/ UI resources in v1.

**Loop subject (scheduled work beside an app).** `loop Name { loop::flow(...) }`
declares work that runs on its own: a cron schedule, Run now, or a resource
mutation starts a run of steps from the closed `loop::*` catalog
([ADR-014](ADR-014-loop-subject.md)). The compiler checks bounds, effect keys,
fail-closed gates, and that model output is gated or approved before an effect,
then lowers each loop to a content-addressed plan. A compiler-owned Go loop
kernel runs the plan with receipts and an append-only event log so runs resume
by replay. `loop::ask` reaches silclm in CPython through an `ASK` control
frame, `loop::read(:op("mcp::call"))` calls MCP tools over streamable HTTP, and
Bun serves a synthesized `/loops` inbox on both surfaces. The same web host also
exposes a synthesized `POST /mcp` server (tools from resources and
schedule/manual loops; auth via `SILC_MCP_TOKEN`) so agents can attach without
speaking the compiler-owned REST routes.

**Embeddings.** When an app or loop program embeds a contract field
(`tensor::tokenize ==> tensor::infer`) or a loop has an embedding step
(`loop::let(:as(vec), tensor::infer(...))`), the supervisor starts a CPython
embed worker on a Unix socket. Bun and the Go loop kernel call it on writes,
and the kernel calls it for each embedding step. Vectors
live in the app database, and `query nearest` ranks rows by cosine with
sqlite-vec. The loop event log never stores vectors; replay recomputes them
([ADR-010](ADR-010-tensor-minilm-pipeline.md) amendment).

Codegen consumes one component graph and emits equal web and terminal adapters.
Web lowers to compiler-owned React/Tailwind templates. Terminal lowers to a
compiler-owned **OpenTUI** app that renders the same routes, state, events, and
primitives — OpenTUI is the primary terminal surface when a TTY is available.
A TCP telnet CLI remains a remote/headless fallback only; it is not the main
terminal UI. Every catalog primitive declares both surfaces. There is no
separate component-source standard library or resolver; out-of-box capability
lives in the compiler catalog and templates, while author components stay in
application source. See [ADR-003-declarative-ui.md](ADR-003-declarative-ui.md).

### IPC

IPC is both a runtime boundary and a significant technical subsystem. Contract
owns logical schema and layout requirements. `sil-codegen` renders and emits
accessors from validated Contracts. `sil-ipc` owns the versioned Silc Shared
Buffer ABI, mmap/shared-memory allocation, process-safe handles, lifecycle
rules, and UDS signaling. Large payloads remain mapped while small control
frames identify `{ segment_id, offset, len, schema_id }`. This avoids letting
transport details leak into every semantic subject while preserving Contract as
the source of truth.

Apache Arrow is not required by the runtime. A future export adapter may expose
Silc buffers as Arrow for external analytical tools.

## Crate map

| Crate | Role |
| --- | --- |
| `silc` | Thin compiler CLI and workflow composition |
| `sil-core` | Subject-owned semantic model and invariants |
| `sil-lexer` | Lexical boundary |
| `sil-parser` | Syntax-to-subject adapter |
| `sil-router` | Target-resolution service |
| `sil-codegen` | Go/Python/Bun-TypeScript output adapters |
| `sil-ipc` | Silc shared-memory ABI and UDS runtime boundary |
| `sil-rlm` | Recursive assist loop for `silc assist` |
| `sil-training` | Training / benchmark harness |
| `sil-ide` | Editor semantics shared by hover/resolve: symbol docs, catalog lookups |
| `sil-lsp` | Language server binary over `sil-ide` (bundled by `editors/vscode-silc`) |

## Project layout and execution

`silc` is the compile-and-run entrypoint (CLI or shebang
`#!/usr/bin/env silc`). Runnable 0.8.0 programs execute under the Rust supervisor;
other programs emit inspectable stubs.

| Concept | Meaning |
| --- | --- |
| Entry file | A `.silc` program |
| Workdir | Directory that contains the entry file |
| `.runtime/` | Generated output under the workdir only |

**Invocation**

- `silc init` / `silc init <path>` — scaffold project files, provision Silc-owned
  Bun/CPython/Go into `~/.silc/runtimes/`, and write `.silc/runtimes.lock.json`
- `silc build <entry>` — compile only
- `silc <entry>` — compile; run when the program is runnable in 0.8.0
- `silc run <entry> --input-json '<json>'` / `--input <file.json>` — execute a
  one-shot pipeline-only program (ADR-010)
- `silc assist "<task>"` — experimental recursive authoring help (ADR-008)
- shebang `#!/usr/bin/env silc` still works

The first runnable build provisions checksum-verified Bun/CPython/Go into
`~/.silc/runtimes/` and writes compiler-owned `.silc/runtimes.lock.json`.
Engines are never copied into the workdir. `.runtime/` holds per-app workers,
IPC, and SQLite only. There is no user/AI runtime configuration surface.

Bare `init` is the subcommand; `init.silc` still compiles as a path.

**`.runtime` contract**

- Path: `{workdir}/.runtime/`
- Contents: generated Go / Python / TypeScript-for-Bun (including React UI assets
  for `ui::web`), IPC slots/run metadata, and application data
- First run builds this tree (slower); later runs reuse it when still valid
- Gitignored; inspectable for debugging; not the authoring surface
- User programs never emit into this repository’s `runtime/` directory
- Frontend dependency installs and bundles are compiler-owned (Silc Bun only)

**Repo `runtime/` vs project `.runtime/`**

| Path | Role |
| --- | --- |
| `runtime/{go,python,typescript}/` in this repo | Future **compiler-shipped harness templates**; `typescript` is executed by Bun |
| `{workdir}/.runtime/` | Per-program **generated codegen** produced when `silc` runs |

Compiler-owned embedding bundles live under
`~/.silc/models/<catalog-id>/`. The MiniLM pipeline adapter
([ADR-010](ADR-010-tensor-minilm-pipeline.md)) verifies pinned ONNX/tokenizer
artifacts, runs CPU-only attention-mask mean pooling and L2 normalization in
CPython, and persists the generic JSON record through a synthesized Go sink
([ADR-009](ADR-009-compiler-synthesized-runtime.md)). Default IPC pools are
512 × 16 KiB; pipeline-only graphs use 64 KiB payload slots while retaining
ABI/protocol v1 ([SILC-IPC-ABI-v1.md](SILC-IPC-ABI-v1.md)).

## Growth test

Before adding a crate or top-level module, ask:

- Is this a durable Silc concept with shared types and owned invariants? Put it
  in `sil-core` as a subject.
- Is it translating across a boundary or coordinating subjects? Keep it as a
  boundary service.
- Is it target-specific behavior? Keep it beneath the corresponding adapter.
- Is it merely reused code? First identify the subject that should own it.

This adapts subject-based thinking to compiler architecture without copying
frontend file conventions: ownership and cohesion transfer; UI-specific
splitting does not.

## Future work

- Expand expression and subject type inference beyond the 0.8.0 grammar
- Generalize executable target adapters beyond the current operation registry
- Deepen OpenTUI terminal fidelity (dialogs, dense tables, chat polish) while preserving surface parity
- Add typed field views atop the implemented mmap/UDS ABI
- Add program-level crash recovery and deployment bundles
- Unify the three catalog spec families (`ComponentSpec`, `GameNodeSpec`,
  `LoopNodeSpec`) behind one node model and derive routing from a typed
  operation registry (see [GLOSSARY.md](GLOSSARY.md) for the target vocabulary)

See [`examples/README.md`](../examples/README.md) for the standalone example
apps. Stub routing fixtures
used by compiler tests live under `crates/*/tests/fixtures/`.
