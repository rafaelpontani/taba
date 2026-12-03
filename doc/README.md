# Taba documentation

Taba: open-source messaging (queues + pub/sub over one HTTP API, one Docker image, no coordinator).

The documentation is also published as a site, built from these folders: **[rafaelpontani.github.io/taba](https://rafaelpontani.github.io/taba/)** (English) and **[rafaelpontani.github.io/taba/pt-BR](https://rafaelpontani.github.io/taba/pt-BR/)** (Português).

Choose a language:

| Language | Start here | LLM index |
|---|---|---|
| English (US) | [en-US/README.md](en-US/README.md) | [en-US/llms.txt](en-US/llms.txt) |
| Português (Brasil) | [pt-BR/README.md](pt-BR/README.md) | [pt-BR/llms.txt](pt-BR/llms.txt) |

Other languages go in sibling folders named by the language code (e.g. `es-ES/`) with their own `README.md`.

**Every language folder has the same content, file by file** (the number prefix `NN-` is the identity of a document; the rest of the name is in the language of the folder). **Every change to the documentation must be applied to all the language folders in the same change.** The rule and the details are in [en-US/24-conventions.md](en-US/24-conventions.md#documentation-in-several-languages) and in [AGENTS.md](../AGENTS.md).

Also in this folder: `diagrams/` (sources and SVGs, with one translation table per language). During development a working branch may also have `plans/` (plans still being developed); it is deleted when the plan is executed and never reaches `release` or `main` ([AGENTS.md](../AGENTS.md#development-plans-docplans)). The original design documents were removed: they live in the git history.
