# AGENTS.md

Repository of the Taba messaging system: the server (a single Rust crate in `crates/`, the node and the cluster), the connectors (`connectors/`: the Rust client and `taba-cli`, and the C# client), the Helm chart (`deploy/helm/taba/`) and the documentation (`doc/`, one folder per language, starting at [doc/README.md](doc/README.md)). The structure, the code rules and the module map are in [doc/en-US/04-architecture.md](doc/en-US/04-architecture.md) and [doc/en-US/24-conventions.md](doc/en-US/24-conventions.md); what is still planned is in [doc/en-US/32-roadmap.md](doc/en-US/32-roadmap.md).

## Taba is in production

Taba is released and people run it. Every version is published to Docker Hub and GHCR (images and the Helm chart), crates.io (`taba-client`, `taba-cli`), nuget.org (`Taba.Client*`) and as a GitHub Release. **Published versions are permanent**: crates.io and nuget.org do not delete versions, GitHub Releases are immutable and version tags are protected. So:

- Treat every change as a change to a running system. The client and operations APIs, the configuration keys, the on-disk formats (SQLite databases, `storage.dir` layout), the S3 backup layout and the connectors' public API are contracts. Keep them compatible; when a change cannot be, mark it as breaking (`feat!:` or a `BREAKING CHANGE:` footer) and describe the upgrade in the documentation of both languages.
- A behaviour change without a test is not done. A change that touches the cluster, the channel between nodes, Compose or the connectors is also checked with `docker/validate.sh` before it is merged; `release.yml` runs it again on the images of every version before the tag, and a version that fails it is not published.
- Known limits are documented, not hidden: a limit you find goes to the technical document of the feature, and work it calls for to the roadmap ([below](#what-stays-open-bugs-limits-and-future-work)), in the same change.

## Workflow: branches, pull requests and releases

Work on a branch created from `release` (`feat/...`, `fix/...`, `docs/...`, `ci/...`) and open the pull request **to `release`**, merged with a **merge commit** (no squash, no rebase). Merging a `feat`, `fix` or `perf` publishes a candidate (`vX.Y.Z-rc.N`); the pull request `release → main` publishes the final version; then `main` is merged back into `release`. There is no direct fix on `main`.

**Read [agents/workflow.md](agents/workflow.md) before you prepare a pull request or a release, or change a dependency, a Dockerfile, a workflow or a decoder of external input.** Before every pull request to `release` or `main`, `.github/scripts/pinned-deps.sh` and `.github/scripts/vulnerabilities.sh` must end with no warning and no finding. Every download is pinned by hash, and a new decoder of external input gets its fuzz target in the same change.

**Commit type and version:** a change that does not break the signature of the APIs (client and operations APIs, connectors' public API, configuration keys, on-disk formats) is a `fix:` or a `perf:`, which raises the **patch** number (`0.1.1` → `0.1.2`). Only a change that breaks a signature is marked `feat!:` (or has a `BREAKING CHANGE:` footer), which raises the **minor** number while the project is in `0.x` (rule `breaking → minor` in [doc/en-US/27-ci-cd.md](doc/en-US/27-ci-cd.md)). Do not use a plain `feat:` to describe additive, compatible work; use `fix:` or `perf:`. Changes that must not publish a version are `docs:`, `test:`, `chore:`, `ci:` or `refactor:`.

**What's new (release notes), in the same change:** a pull request with a `fix:` or `perf:` commit adds what it brings, for a user, under `## Next version` of [doc/en-US/54-whats-new.md](doc/en-US/54-whats-new.md) and `## Próxima versão` of [doc/pt-BR/54-novidades.md](doc/pt-BR/54-novidades.md): a `### headline` and a few bullets on what the user gains, promotional but faithful (only what exists and is tested), with links to the technical documents. The "Release vX.Y.Z" pull request moves that text to `## vX.Y.Z (YYYY-MM-DD)` in both files and leaves "Next version" with only `_Nothing yet._` / `_Nada ainda._`; the `release-notes` job of `ci.yml` fails it otherwise. The `finalize` job of `release.yml` writes the English section at the top of the GitHub Release, above the list of commits ([doc/en-US/27-ci-cd.md](doc/en-US/27-ci-cd.md#release-notes), D368).

**An agent never creates commits.** It leaves every change in the working tree (staged or not) for the developer to review; the developer commits. Not even when a task seems finished, and not even a "small" or documentation-only change. When it needs to propose a message, it writes it in the reply (with the commit type that decides whether a merge publishes a version) and does not run `git commit`.

**What an agent does not do on its own** (only when the maintainer asks, in that conversation): push to `main` or `release`, merge a pull request, create, move or push tags (a pushed tag that points to an old commit runs that commit's old `release.yml`), create Releases, run `release.yml` by hand with `dry_run=false`, or change repository settings, rulesets, environments, secrets, variables or registry settings. Pick the commit type with care: it decides whether a merge publishes a permanent version.

External contributions need the CLA ([CONTRIBUTING.md](CONTRIBUTING.md)); vulnerabilities are reported privately ([SECURITY.md](SECURITY.md)).

## Where to read first

- **Current documentation (Brazilian Portuguese and US English, with the same content):** [doc/pt-BR/README.md](doc/pt-BR/README.md) and [doc/en-US/README.md](doc/en-US/README.md), written *after* the code and checked against it. Machine-readable indexes are [doc/pt-BR/llms.txt](doc/pt-BR/llms.txt) and [doc/en-US/llms.txt](doc/en-US/llms.txt). Every file there starts with metadata (`resumo`, `status`, `verificado-em`, `fontes` in `pt-BR`; `summary`, `status`, `verified-on`, `sources` in `en-US`) and ends with "Fontes e provas" / "Sources and evidence" (the code paths and `UC-…` cases that back it up).
- The original pre-code design documents were removed (they are in the git history); where old comments in the code cite "doc 05, section 7" and similar, the matching text is in the language folders.
- To look up code, prefer the module map in [doc/en-US/04-architecture.md](doc/en-US/04-architecture.md) and the `//!` comment at the top of each `mod.rs`.

## Code

A Cargo workspace with a single crate, `crates/taba-node` (the `taba_node` library plus the `taba` binary). `main.rs` is only the command line and the signals; everything else lives in the library so integration tests can start real nodes.

```
cargo build
cargo test                                   # unit (in the modules) and integration (crates/taba-node/tests/)
cargo clippy --all-targets -- -D warnings
cargo fmt --all
cargo test --test uc_coverage -- --nocapture # scoreboard of the use cases that have a test
docker/validate.sh                           # end to end, about 5 minutes: cluster, channel, Compose or connectors changed
```

- **Tests:** unit tests live in a `tests.rs` next to the module (`#[cfg(test)] mod tests;`), not inside the code; integration tests in `crates/taba-node/tests/` use `TestNode` and `TestCluster` (`tests/common/`). Each test cites its use cases on a `/// UC: UC-XXX-NNN` line right above the `#[test]`.
- **Waiting in a test:** never sleep for a fixed time, and never poll a fixed number of times. Wait for a signal (a state, a diagnostic event, a watch, the long polling); a timeout is only the safety net ([how](doc/en-US/25-testing.md#waiting-for-a-signal-not-for-a-time), D246).
- **Errors:** every API error is an `ErrorCode` from `core/error.rs`; a new code needs its line in [doc/en-US/19-errors-and-limits.md](doc/en-US/19-errors-and-limits.md) and its case in the test table.
- **Configuration:** a new parameter goes in the table of `crates/taba-node/src/config/params/mod.rs` **and** in `Config` ([doc/en-US/22-configuration.md](doc/en-US/22-configuration.md)).
- **OpenAPI:** after changing a route, a parameter or a response, run `cargo run -q -- openapi client > openapi/client.json` and `cargo run -q -- openapi monitoring > openapi/monitoring.json`. The cluster API is internal and is never documented there.
- **Windows:** if linking fails under Git Bash, use `cargo +stable-x86_64-pc-windows-gnu ...`; Docker commands that take a container path need `MSYS_NO_PATHCONV=1`; "access denied" from `cargo test` is a `taba.exe` still running; "no space on device" and `LNK1180`/`LNK1201` are a full `target/`.

**Read the matching item of [agents/code.md](agents/code.md) before you work on** Docker or Compose, the Helm chart (`deploy/helm/`), any connector (`connectors/`), a gateway (SQS/SNS, AMQP, Kafka) or its contract tests, the OMB driver, the Terraform or Pulumi provider, `bench/`, the documentation site or the tutorials (`site/`), or a new HTTP route. It says which command tests each one and what must change together (all the drivers of a contract, the generated `docs/` and SDKs, both languages).

## Development plans (`doc/plans/`)

`doc/` is permanent and describes the code **as it is**, never as it should be. `doc/plans/` is the only exception: it holds plans that are **still being developed** (what to do, in which order, what is still open), one Markdown file per plan, with no language folders and none of the metadata the language folders need.

- A plan lives **only on the working branch** (`feat/...`, `fix/...`). It **never** reaches `release` or `main`: the `Development plans` job of `ci.yml` fails a pull request that still has files in `doc/plans/`.
- When the plan is executed, **delete its file** in the same change. What it decided and implemented goes to the permanent documentation of both languages (technical `.md`, decisions, roadmap, use cases), following the rules below.
- A plan that is abandoned is also deleted; an open question it raised becomes a roadmap task.
- `verificar.mjs` and `verificar-idiomas.mjs` do not read this folder.

## Decisions and the roadmap

There is no register of open questions: something open is either a bug (fixed with its test), a limit (written in the technical document) or a task in the roadmap. Two registers live in the language folders and are **maintained by hand, in both languages, in the same commit** as the change: [doc/en-US/30-decisions.md](doc/en-US/30-decisions.md) / [doc/pt-BR/30-decisoes.md](doc/pt-BR/30-decisoes.md) keep **everything already decided**, and the roadmap [doc/en-US/32-roadmap.md](doc/en-US/32-roadmap.md) / [doc/pt-BR/32-roadmap.md](doc/pt-BR/32-roadmap.md) keeps **only the work still to do**, each task with its code.

- Never leave in the roadmap a task about something already decided or done: it goes to the decisions, on its own row, with its code and the link to where the definition is.
- A partially done task: the decided part goes to the decisions (with the same code, e.g. D13.1), and the roadmap keeps only what is missing.
- When finishing a roadmap task: record the decision in the technical document, the default value in the configuration doc (22), the row in the decisions, and **delete** the task from the roadmap. A finished `PRB` goes to the "Resolved problems" table of the decisions. Codes are never reused; the next free ones follow the highest already used in the decisions and the roadmap.

## When you finish an implementation

There is no chronological log of the implementation: the history is git, with commit messages that say what changed and why. In the same change as the code:

1. **Fix the technical `.md`** when the code decided something the document did not say or contradicts it. The design lives in the documents, and the code is checked against them. Update the matching file **in every language folder** (the file whose "fontes"/"sources" metadata names the code you changed), and run `node doc/pt-BR/scripts/verificar.mjs` (links, metadata, configuration keys, error codes, routes, metrics and use-case codes against the code) and `node doc/pt-BR/scripts/verificar-idiomas.mjs` (parity between the language folders). Run them **before every commit that touches `doc/`**: `verificar.mjs` also checks that the metadata block of every language folder is valid YAML (a `resumo`/`summary` with `: ` and no quotes breaks the GitHub page and the VS Code preview); `node doc/pt-BR/scripts/metadados.mjs --corrigir` quotes those values.
2. A **firm decision** goes to the decisions; a **limit** to the technical `.md`; **future work** or an open **design choice** to the roadmap (sections above and below).
3. **New or changed use cases** go in as a card (`### UC-XXX-NNN`) in the catalogue of both languages: [26a](doc/en-US/26a-implemented-use-cases.md) if a test covers it, [26b](doc/en-US/26b-planned-use-cases.md) if not (with the reason in the card). Each test cites them with `/// UC: UC-XXX-NNN`, and the test is added to the card; a case that gets its first test moves from 26b to 26a.
4. **A new module** goes in the module map of [doc/en-US/04-architecture.md](doc/en-US/04-architecture.md), and its `mod.rs` starts with a `//!` comment saying what it does and which document holds the design.

## What stays open: bugs, limits and future work

Every implementation that finds something open records it **in the same change**, with no loose notes:

- **Bug** (a wrong behaviour a test can show): write an event-driven test that reproduces it (never one that waits for a time). If it fails, the bug is confirmed: fix it, and the test proves the fix; what the fix decided goes to the decisions. If it passes, there was no bug: keep the test as proof and drop the item.
- **Limit** of a feature (a behaviour that stays as it is): written in its technical document, in its limits section.
- **Future work** (improvement, measurement, calibration) or a **design choice** still to make: a task in the roadmap with the next free code (`PRB-NNN` for a problem or limit with a proposal, `D…` for a design choice), the effect and the proposal. When finished, it goes to the decisions ("Resolved problems" for a `PRB`).
- A deviation from the document is fixed in the technical `.md` itself; if it depends on a decision, it becomes a `D` question.

## Intermittent tests and known issues

**Read [agents/intermittent-tests.md](agents/intermittent-tests.md) when a test fails only sometimes, hangs, or ends with `waited 30 s for`, and when you add code that takes a lock or a new way of sending state to the cluster.** It has the method, the pattern of the known issues ([doc/en-US/36-known-issues.md](doc/en-US/36-known-issues.md)) and the checks to run.

- Record it in the known issues, in both languages, in the same change: open in 36a, fixed in 36f. Sections are never deleted and `KI-NNN` codes are never reused.
- Do not raise a timeout or retry to hide it. Reproduce it with `docker/hang-hunt.sh <test-file> [filter...]`; if the cause is not found, write "Cause: not identified" and the next step.
- `#[ignore = "..."]` is a last resort and needs its section in the known issues first.
- A `std::sync::Mutex` is not reentrant, and a guard in the scrutinee of a `match`, `if let`, `while let` or `for` lives until the end of the block: take the value out first. Two locks are always taken in the same order.

## Use cases

The use cases that guide the tests are the cards of [26a](doc/en-US/26a-implemented-use-cases.md) and [26b](doc/en-US/26b-planned-use-cases.md), each with a `UC-<AREA>-<NNN>` code that the tests cite on a `/// UC: UC-MSG-003` line. The method is explained in [doc/en-US/26-use-cases.md](doc/en-US/26-use-cases.md).

- Codes are **not reused**: a case that ceases to exist stays as `(retirado)`; a new case gets the next free number in the area.
- When you change the behaviour described in a technical `.md`, update the matching use cases **in the same commit**.
- A case only counts as covered with at least one test that cites it, at the level written on the card.

## Language

- **Documentation:** one folder per language under `doc/`, named by the language code: `doc/pt-BR/` (Brazilian Portuguese) and `doc/en-US/` (US English). A folder holds the same files as the others: the number prefix (`NN-`) is the identity of a document and the rest of the name is in the language of the folder (`22-configuracao.md` in `pt-BR`, `22-configuration.md` in `en-US`). **Every change to the documentation must be applied to ALL the language folders in the same change** (content, metadata date, "Sources and evidence" and links); if you cannot translate one, say so in the commit message and record a `PRB-NNN` task in the roadmap naming the file, never leave a folder silently behind. What is an identifier or output of the program (routes, keys, error codes, JSON fields, `UC-…` codes, the text the server returns today) stays as it is in every language. **The repository root files (`README.md`, this `AGENTS.md`) are in English (en-US)**; `README-pt-BR.md` is the Portuguese version of the README (a language in the file name).
- **Package READMEs** (the ones crates.io and nuget.org show: `connectors/rust/client/README.md`, `connectors/rust/cli/README.md`, `connectors/csharp/README.md`) are in English and link the **en-US** documentation, with the other languages in a note right below: `> Other languages: [Português (Brasil)](…/doc/pt-BR/…) · [all languages](…/doc/README.md)`. Their links are **absolute** (`https://github.com/rafaelpontani/taba/blob/main/…`): relative ones break outside the repository. They cite sections by anchor, never by number ("section 18.10.3"). A change to them only reaches the registries with the next published version.
- **Code:** names of variables, functions, types, modules, fields, tests, configuration keys, routes, error codes and events in **English**, to ease international collaboration. No identifier in Portuguese, not even in tests.
- **Comments and user-facing messages** (API errors, logs, command-line help): in **English** too. All code, including the text of a log line, is in English.
- On-disk names (SQLite tables and columns, `_topic.db`, `${topic}` in folders, `state` keys) are also in English, in the documents and in the code.

## Diagrams

Diagrams are generated from `doc/diagrams/source/<name>.json`, the source of truth. Never edit the SVG or the HTML. When you change a behaviour that a diagram shows, edit its JSON (and `i18n/<lang>.json` for new text), run `doc/diagrams/scripts/generate.sh <name>` from the root, and leave the JSON and the SVGs of every language in the same change. Some images are drawn by scripts or captured from the TUI instead.

**Read [agents/diagrams.md](agents/diagrams.md) before you create or edit any of them.**
