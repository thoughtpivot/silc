# Silc — loops you can read, bound and replay

**[silc.thoughtpivot.com](https://silc.thoughtpivot.com)** · open source · **0.8.0** on [crates.io](https://crates.io/crates/silc)

> **Declare the loop.**
> **Silc picks the runtime.**

**Silc** (pronounced *silk*) is an open-source loop language and compiler.
Write one `.silc` file that reads the web, embeds what it read, finds what it
resembles, asks a local model, gates the answer and writes. The compiler routes
each step to the engine built for it, prints the worst case before the first
run and replays after a crash instead of doing the work twice.

**Silc picks the best runtime for the job.** That is the power of Silc.

```text
.silc intent  →  Rust compiler  →  Bun · CPython · Go workers  →  mmap IPC + UDS
```

This README mirrors the story on
[silc.thoughtpivot.com](https://silc.thoughtpivot.com). Every loop example below
compiles on **0.8.0**. Cloud compute is target syntax and lives under
[Roadmap / What's next](#roadmap--whats-next); it is **not** in 0.8.0.

---

## New in 0.8.0

The loop below used to be a promise. Now it compiles.

Silc 0.8.0 adds the steps UpstreamWatch and ArticleIngest were waiting for.
Both loops are checked into this repo as test fixtures, and CI builds them and
runs each one on CPython against a local page.

| What | Surface |
| --- | --- |
| Embed inside a loop | `loop::let` · `tensor::infer` — bind a 384-dimension MiniLM vector from any `Str`. Embeds run on the CPython embed worker, never call the model, and get their own line in the `silc build` report. |
| Find the nearest rows | `R.nearest(:to($vec))` — `loop::find` ranks a resource by cosine similarity with sqlite-vec, best first, under a hard `:max`. The rows are recorded for replay. |
| Typed page reads | `loop::read :into` — `:select` narrows the page, `:into` binds a contract, `:fields` fills the rest by selector. |
| Ask about several things | `:from($release, $seen)` — one question can read several bindings. |
| Try reads in order | `loop::fallback` — first read that passes `:accept` binds; every attempt is recorded and counted. |
| More steps inside loops | `scrape::site`, `scrape::render`, `scrape::select`, and `text::score` as recorded loop steps. |

**Not in 0.8.0 yet:** citations on `loop::ask`, and per-field gate approval (a
gate still approves the whole binding it names).

---

## One loop, start to finish

Scrape, embed, ask, gate, write. One file, one loop.

Every weekday at seven, UpstreamWatch reads each dependency's changelog, embeds
it, finds the incidents it most resembles, asks a local model whether this
release repeats one, and opens a ticket only when the risk is real. Every step
lives in the same loop. This exact file builds and runs in CI:

[`crates/silc/tests/fixtures/upstream_watch.silc`](crates/silc/tests/fixtures/upstream_watch.silc)

```silc
#!/usr/bin/env silc
# UpstreamWatch, the silc.thoughtpivot.com loop example (THO-551).
@version("0.8")

subset Emb384 of Vec[num32; 384];

contract Dependency {
    has Str $.id;
    has Str $.name;
    has Str $.changelog;
}

contract Incident {
    has Str $.id;
    has Str $.summary;
    has Emb384 $.vector_embedding;
}

contract Ticket {
    has Str $.id;
    has Str $.title;
    has Str $.risk;
}

resource Dependencies for Dependency {
    query list;
    mutation create;
}

resource Incidents for Incident {
    query list;
    query nearest;
    mutation create;
}

resource Tickets for Ticket {
    query list;
    mutation create;
}

contract Release { has Str $.version; has Str $.text; }
contract Impact  { has Str $.risk; has Str $.summary; }

loop UpstreamWatch {
  loop::flow(
    loop::schedule(:cron("0 7 * * 1-5"), :tz("America/Chicago")),
    loop::find(:as(deps), :from(Dependencies.list), :max(40)),

    loop::each(:in($deps), :as(dep), :max(40),
      loop::read(:as(release), :into(Release),
        scrape::page(:url($dep.changelog), :select("article"),
          :fields(Release.new(:version("h2"))))),

      loop::let(:as(vec),
        tensor::infer(:model("minilm-l6-v2"), :from($release.text))),
      loop::find(:as(seen), :max(5),
        :from(Incidents.nearest(:to($vec)))),

      loop::ask(:as(impact), :into(Impact), :retry(2),
        :from($release, $seen),
        :prompt("Does {$dep.name} {$release.version} repeat any of these?"),
        loop::otherwise(loop::skip(:reason("no answer that fits Impact")))),

      loop::gate(:that($impact.risk != "none"),
        :reason("only real risk reaches a person"),
        loop::otherwise(loop::skip(:reason("no risk")))),

      loop::write(:to(Tickets.create),
        :key("upgrade:{$dep.name}:{$release.version}"),
        :value(Ticket.new(:title($impact.summary),
          :risk($impact.risk))))
    ),

    loop::notify(:to("platform"), :text("Watch ran {$calendar.today}"),
      :key("watch:{$calendar.today}"))
  )
}
```

```bash
cd crates/silc/tests/fixtures
silc build upstream_watch.silc
```

`silc build` prints the worst case before the first run — for UpstreamWatch,
at most 120 model calls, 120 page reads, 40 embeds, 240 rows scanned, and 41
keyed effects. Model output reaches a ticket only through the gate.

---

## Loop engineering

Guarantees the compiler can check before the loop ever runs.

A loop that runs on its own has to be safe on a bad day. Silc's rules are not
conventions in a README; the compiler rejects a loop that breaks them.

1. **One trigger per loop.** A cron schedule with a required IANA time zone,
   Run now, or a change to a declared resource. A loop never overlaps itself.
2. **Gates fail closed.** False or unknown stops the path. Every `otherwise`
   block ends in `stop`, `fail` or `skip`; nothing falls through.
3. **Model output is gated.** A model answer can't reach a write or a notice
   until a gate passes it or a person approves it. A gate approves the whole
   binding it names.
4. **Keyed effects, receipts.** Every write and notice carries a key. The
   kernel reserves a receipt, acts, and commits in one transaction.
5. **Static bounds.** Every `find` and `each` has a max, every `ask` a bounded
   retry, every approval a deadline, and every fallback attempt counts. The
   build prints the worst case.
6. **Pinned to a plan hash.** A run finishes on the exact plan it started on,
   even if you ship a new one halfway through.
7. **Replay, not redo.** Clock, reads, nearest rows, model answers and
   approvals land in an append-only log. A crash resumes from the log;
   embeddings are recomputed, not stored.
8. **Fixed tool calls.** The loop names every tool call and its arguments. The
   model reads what the loop fetched; it never picks tools.

See [ADR-014](docs/ADR-014-loop-subject.md).

---

## Polyglot runtime

**Silc picks the best runtime for the job.** That is the power of Silc.

You write `.silc` and nothing else. The compiler reads every step, looks it up
in a closed catalog of operations, and sends it to the engine whose strengths
fit it, with a recorded reason for each choice. You never pick a language, and
you never wire one to another.

1. **Read** — parse the loop, check every type, gate and bound, list the
   operations it uses.
2. **Route** — map each operation to an engine through a strengths catalog:
   clocks, ledgers, loop reads and scores to Go; models, embeddings,
   nearest-match and browser renders to CPython; pipeline fetches and the HTTP
   edge to Bun.
3. **Synthesize** — write the workers, the IPC glue and the state tables, then
   pin the plan by content hash.
4. **Supervise** — start only the engines the loop needs and keep them alive as
   one co-located group.

| Engine | Role |
| --- | --- |
| **Go** (1.23.6) | Loop kernel: schedule, find, reads, site crawls, `text::score`, writes, event log, receipts, replay. Scrape pipelines crawl whole sites with Colly. |
| **CPython** (3.12.12) | `loop::ask` on pinned **silclm**, MiniLM embeddings via `tensor::infer`, nearest-match with sqlite-vec, `scrape::render` in headless Chromium (Playwright). |
| **Bun** (1.2.18) | Static page fetches for scrape pipelines, approvals inbox, MCP endpoint, HTTP edge. |

Engines are pinned and checksum-verified into `~/.silc/runtimes/` on first use.
Workers pass payloads through supervisor-owned mmap slots and wake each other
with small Unix-socket frames
([ADR-001](docs/ADR-001-runtime-and-ipc.md),
[ADR-004](docs/ADR-004-runtime-strengths.md)).

---

## Scraping

Scrape the web in five verbs. Silc picks the engine for every page.

Crawl a whole site, render the pages that need a browser and pull typed fields,
in one file. Silc sends the crawl to Go, the JavaScript to headless Chromium on
CPython and the quick fetches to Bun. You never name an engine.

| Verb | What | Pipeline engine | Inside a loop |
| --- | --- | --- | --- |
| `scrape::page` | Fetch one URL; `:js(false\|auto\|true)` | Bun | Go kernel |
| `scrape::site` | Crawl from a seed; `:depth`, `:same_host`, `:link_css` | Go + Colly | Go kernel, `:max` pages |
| `scrape::render` | Headless Chromium; `:wait_for`, `:timeout_ms` | CPython + Playwright | CPython + Playwright |
| `scrape::select` | Pull a field by selector; `:css`, `:as` | Bun | Go kernel, every match |
| `scrape::extract` | Shape a page into a contract; `:into(Contract)` | Pipeline worker | `loop::read :into` |

All five are in the compiler's executable set
([ADR-006](docs/ADR-006-scrape-namespace.md)). Inside a loop, every read goes
through `loop::read` and is recorded once, so a replay never refetches.

From [`examples/core/scraperApp`](examples/core/scraperApp/):

```silc
service Crawler {
    method run() {
        target_url
            ==> scrape::site(:depth(2), :same_host(true), :js(auto))
            ==> scrape::select(:css("title"), :as(title))
            ==> scrape::select(:css("article"), :as(snippet))
    }
}

processor Summarizer {
    method summarize(ScrapedPage $page) {
        $page.prompt ==> llm::complete()
    }
}
```

### Scrape, embed, store. On a schedule.

Two loops, both on 0.8.0. **ArticleIngest** reads each source page every
weekday at seven, skips the empty ones, embeds the text with MiniLM and stores
the 384-dimension vector beside it. Every write is keyed, so a retry or a crash
never stores a page twice, and `silc build` prints the worst case before it
runs.

[`crates/silc/tests/fixtures/article_ingest.silc`](crates/silc/tests/fixtures/article_ingest.silc)

```silc
#!/usr/bin/env silc
# ArticleIngest: every weekday at 07:00, scrape each source, embed it, store the vector.
@version("0.8")

subset Uri of Str where { .starts-with("http") }
subset Emb384 of Vec[num32; 384];

contract Source {
    has Str $.id;
    has Uri $.url;
}

contract Article {
    has Str $.title;
    has Str $.text;
}

contract ArticlePayload {
    has UUID $.id;
    has Uri $.url;
    has Str $.raw_content;
    has Emb384 $.vector_embedding;
    has Str $.day;
}

resource Sources for Source {
    query list;
    mutation create;
}

resource Articles for ArticlePayload {
    query list;
    mutation create;
}

loop ArticleIngest {
    loop::flow(
        loop::schedule(:cron("0 7 * * 1-5"), :tz("America/Detroit"), :catch_up("4h")),
        loop::find(:as(sources), :from(Sources.list), :max(40)),
        loop::each(:in($sources), :as(src), :max(40),
            loop::read(:as(article), :into(Article),
                scrape::page(:url($src.url), :select("article"))),
            loop::gate(
                :that($article.text != ""),
                :reason("embed only pages with readable text"),
                loop::otherwise(loop::skip(:reason("page had no text")))
            ),
            loop::let(:as(vec),
                tensor::infer(:model("minilm-l6-v2"), :from($article.text))),
            loop::write(
                :to(Articles.create),
                :key("article:{$src.url}:{$today}"),
                :value(ArticlePayload.new(
                    :url($src.url),
                    :raw_content($article.text),
                    :vector_embedding($vec),
                    :day($today)
                ))
            )
        ),
        loop::notify(
            :to("ops"),
            :text("ArticleIngest embedded {$sources.count} sources"),
            :key("articleingest:{$today}")
        )
    )
}
```

Pipeline-only scrape → embed → store (no schedule) lives in
[`examples/core/pipelineApp`](examples/core/pipelineApp/):

```bash
silc run main.silc --input-json '{"url":"https://example.com/"}'
```

---

## Built-in steps: text, tensors and models

Scraping, tensors and models are loop steps, not services. Reading the web,
embedding text, scoring it and asking a model are part of the language. Inside
a loop, the loop's guarantees cover every step it runs.

| Focus | What ships in 0.8.0 |
| --- | --- |
| **Scraping** | `scrape::page`, `site`, `render`, `select`, `extract` — recorded reads inside loops |
| **Tensors** | `tensor::infer` turns text into 384-dimension MiniLM embeddings; `nearest` finds the rows that look most alike |
| **Models** | `loop::ask` / `llm::complete` run on **silclm**, a pinned local Llama 3.2 3B Instruct model; answers must fit a typed contract |
| **Text** | `text::score` ranks text from 0 to 1 deterministically (Go kernel inside a loop) |

Every step above runs in one loop today. `text::score` also runs inside loops,
but not in the same program as `tensor::infer`.

---

## Run it two ways

A command for today. A service for every day.

| Mode | Command | What happens |
| --- | --- | --- |
| **One-shot command** | `silc main.silc` | With only manual triggers, the program runs every loop once, narrates each step on stderr, prints notices on stdout and exits. Same receipts and replay rules. |
| **Service with an inbox** | `silc main.silc` | Add a schedule and Silc serves a `/loops` inbox: pending approvals, Run now, recent runs and notices. |

Every loop is also an MCP tool. Silc synthesizes `POST /mcp`; each manual or
scheduled loop becomes a tool, covered by the plan hash and printed by
`silc build`.

---

## Quick start (0.8.0)

Install the compiler from [crates.io](https://crates.io/crates/silc)
(Rust **1.86** or newer):

```bash
cargo install --locked silc
```

To build from a checkout instead:

```bash
cargo install --path crates/silc --force
```

### Site loops (the fixtures on this page)

```bash
git clone https://github.com/thoughtpivot/silc && cd silc
cd crates/silc/tests/fixtures
silc build upstream_watch.silc
silc build article_ingest.silc
```

### Loop example

```bash
cd examples/core/mcpLoopApp
silc build main.silc
silc main.silc
```

### Scraper example

```bash
cd examples/core/scraperApp
silc main.silc
# open http://127.0.0.1:18110
```

The first build provisions the pinned engines under `~/.silc/runtimes/`. Sources
declare `@version("0.8")`; any 0.8.x compiler accepts them. Silc is pre-1.0 and
follows SemVer 0.x.

### Editor support

```bash
./editors/vscode-silc/install.sh
```

Builds `sil-lsp`, bundles a VSIX, and installs it for Cursor or VS Code. See
[`editors/vscode-silc/README.md`](editors/vscode-silc/README.md).

---

## What ships today (0.8.0)

Everything above under New in 0.8.0, the loop subject, the polyglot runtime,
scraping, text / tensors / models, run modes, and the quick start is **shipped**.

- Parse → validate → deterministic Tier 1/2 route → codegen → supervised run
- `loop Name { loop::flow(...) }` with schedule / manual / on_mutation triggers
- Fail-closed gates, keyed receipts, static bounds, pinned plans, replay
- `/loops` inbox and `POST /mcp` when a schedule (or an `app`) is present
- Compiler-owned Bun / CPython / Go under `~/.silc/runtimes/`
- Embeddings on CPU: `minilm-l6-v2` (384 normalized `num32` values) by default
- Experimental `silc assist` ([ADR-008](docs/ADR-008-recursive-silclm-assist.md))

An `app` synthesizes both surfaces: compiler-owned `ui::web` and `ui::terminal`.
Authors declare routes only. The full UI catalog is in the agent contract:
[`crates/silc/templates/AGENTS.md`](crates/silc/templates/AGENTS.md).

### Executable operations

Author-facing operations that run today:

`service::http`, `text::score`, `llm::complete`,
`scrape::page`, `scrape::site`, `scrape::select`, `scrape::render`,
`scrape::extract`, `doc::extract`, `tensor::tokenize`, `tensor::infer`.

**Boundaries**

- Broader pipeline namespaces (`http::*`, `html::*`, `numpy::*`, `pandas::*`, …)
  are stub-only: they parse/route/emit but do not execute
- IPC ABI v1 is schema-tagged JSON in mmap (not typed zero-copy views)
- No self-contained `silc bundle` deployment artifact yet
- Assist is experimental; fine-tuned assist weights are not shipped
- **Cloud compute (`compute::`) is not shipped** — see below

---

## Roadmap / What's next

Target syntax · **not in 0.8.0**. Nothing in this section compiles today; it is
the syntax Silc is building toward. The loops above compile on 0.8.0. Full
detail lives on [silc.thoughtpivot.com](https://silc.thoughtpivot.com).

### Compute (coming soon)

Run it on your laptop. The heavy parts run in the cloud.

Declare a machine in one line. You still start the program locally with
`silc main.silc`; only the heavy steps tied to that compute entry run on the
cloud machine, and every line of stdout, stderr and logs streams back to your
screen. There is no `silc deploy` step.

```silc
# Target syntax — does NOT compile on 0.8.0
compute Box {
    compute::machine(:provider(do), :size(standard), :region(us-east))
}

loop UpstreamWatch {
  loop::flow(:on(Box),
    loop::schedule(:cron("0 7 * * 1-5"), :tz("America/Chicago")),
    loop::find(:as(deps), :from(Dependencies.list), :max(40)),
    # … local reads, remote embed/ask, local gate/write …
  )
}
```

Also designed but not shipped: citations on `loop::ask`, and per-field gate
approval.

---

## Development

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace -- --test-threads=1
```

CI runs fmt, check, library tests, codegen smoke, scraper + ONNX paths, and
gcc-only coverage across Ubuntu and macOS.

### Versioning

Pre-1.0 SemVer 0.x: breaking language/compiler changes bump the minor.
`1.0.0` is reserved for a future stability milestone. Releases use
[release-plz](release-plz.toml) and Conventional Commits.

---

## Documentation

| Doc | Topic |
| --- | --- |
| [docs/SILC-LANGUAGE.md](docs/SILC-LANGUAGE.md) | Normative language surface |
| [docs/GLOSSARY.md](docs/GLOSSARY.md) | One meaning per term |
| [docs/ADR-INDEX.md](docs/ADR-INDEX.md) | Decision index |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Subject model and crate layout |
| [docs/ADR-001-runtime-and-ipc.md](docs/ADR-001-runtime-and-ipc.md) | Engines and IPC |
| [docs/ADR-004-runtime-strengths.md](docs/ADR-004-runtime-strengths.md) | Why Bun / CPython / Go |
| [docs/ADR-006-scrape-namespace.md](docs/ADR-006-scrape-namespace.md) | `scrape::*` |
| [docs/ADR-010-tensor-minilm-pipeline.md](docs/ADR-010-tensor-minilm-pipeline.md) | MiniLM embedding pipeline |
| [docs/ADR-014-loop-subject.md](docs/ADR-014-loop-subject.md) | Loop declaration |
| [docs/ADR-020-loop-scrape-and-score-steps.md](docs/ADR-020-loop-scrape-and-score-steps.md) | Loop scrape and score steps |
| [docs/SILC-IPC-ABI-v1.md](docs/SILC-IPC-ABI-v1.md) | Shared buffer ABI |
| [CHANGELOG.md](CHANGELOG.md) | Release notes |

The product site is **[silc.thoughtpivot.com](https://silc.thoughtpivot.com)**.

---

## License

Apache-2.0 — see [LICENSE](LICENSE).

Issues and roadmap live in Linear. Open a pull request against this repository
to contribute.
