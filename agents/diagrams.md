# Diagrams

> Moved from [AGENTS.md](../AGENTS.md), which keeps the rules every task needs. Paths and commands are relative to the repository root.

Diagrams are generated with [Archify](https://github.com/tt-a1i/archify) from JSON. **The JSON is the source of truth**; the SVG and the HTML are generated outputs.

```
doc/diagrams/
  source/  *.json          source (English, en-US), versioned. This is what you edit.
  i18n/    <lang>.json     one translation table per extra language (pt-BR.json), versioned.
  img/<lang>/ *.svg        exported per language (en-US, pt-BR, ...), versioned. This is what the .md files embed.
  html/<lang>/ *.html      interactive, NOT versioned (only exists with --html).
  scripts/generate.sh      validates, renders and exports the SVG of every language
  scripts/translate.mjs    applies a language table to a source JSON (used by generate.sh)
  scripts/respace.mjs      recomputes the y of the messages of sequence diagrams
  scripts/export-svg.mjs   used by generate.sh (headless Chrome)
```

The documentation in `doc/pt-BR/` embeds the `pt-BR` SVGs (`![…](../diagrams/img/pt-BR/<name>.svg)`), the documentation in `doc/en-US/` and the English `README.md` embed the `en-US` ones; the table of which diagram is used where is in [doc/en-US/24-conventions.md](../doc/en-US/24-conventions.md). A spot that still needs a diagram is marked `🖼️ DIAGRAMA PLANEJADO` with its type and goal.

### Rules

- Always edit `doc/diagrams/source/<name>.json`. Never edit the SVG or the HTML: they are overwritten at every generation.
- After editing, run `doc/diagrams/scripts/generate.sh <name>` and commit the JSON **and** the SVGs of every language together. With no name, it generates all of them; `--lang <code>` limits it to one language.
- Run the commands from the repository root. The JSON `meta.output` is relative to it (`doc/diagrams/html/<name>.html`) and must not be changed.
- `--html` keeps the interactive HTML in `doc/diagrams/html/` to open in a browser. It is ignored by git (`.gitignore`).
- The `.archify/` folder is Archify's work area and is also ignored. New diagrams are born there, but only enter the repository after being copied to `doc/diagrams/source/` with a stable name (no date) and `meta.output` pointing to `doc/diagrams/html/`.
- English is the source language: `source/*.json` holds the English text. Every other language is a flat table in `doc/diagrams/i18n/<lang>.json` (`"English string": "translation"`) applied to the display keys (`title`, `label`, `sublabel`, `note`, `items`, `tag`) at generation time. A string missing from a table stays in English and `generate.sh` warns about it, so when you add or reword a string in a source JSON, add the translation to every table. If a translation does not fit (the Archify gates complain), shorten it in the table.
- **To add a language:** create `doc/diagrams/i18n/<lang>.json` (copy `pt-BR.json` and translate the values), run `generate.sh`, `node doc/diagrams/scripts/generate-hash.mjs` and `node doc/diagrams/scripts/generate-hero.mjs`, and embed `../diagrams/img/<lang>/<name>.svg` from that language's docs. Adding a documentation language also means copying a complete `doc/<lang>/` folder (see the Documentation rule in the Language section above). The legend and the Archify viewer interface are fixed in English.
- When you change the behaviour described in a `.md`, update the matching diagram (table in [doc/en-US/24-conventions.md](../doc/en-US/24-conventions.md)) and regenerate.

### Script-drawn diagrams (exception)

`ring-hash.svg`, `spread-topic.svg` and `fifo-groups.svg` do not go through Archify (it does not draw rings or matrices) and **have no JSON**: the source is `doc/diagrams/scripts/generate-hash.mjs`. Edit the script constants (nodes, ring positions, messages, matrix) and run `node doc/diagrams/scripts/generate-hash.mjs` (all languages; `--lang=<code>` for one; the strings go through the same `i18n/<lang>.json` tables); `generate.sh` does not generate them. Commit the script **and** the SVGs together. The script does not validate the layout: open the SVG (or take a Chrome capture) and check for overlapping text.

The same applies to the root README hero (`hero.svg` and `hero.gif`): the source is `doc/diagrams/scripts/generate-hero.mjs`. Edit the texts, colours and timeline (`PRODUCERS`, `CONSUMERS`, `MSGS`, `CAPTIONS`) and run `node doc/diagrams/scripts/generate-hero.mjs` (all languages; `--lang=<code>` for one; the texts come from the `i18n/<lang>.json` tables). `hero.svg` is the static frame (instant `STATIC_AT`) and `hero.gif` is what the README embeds; the GIF uses headless Chrome and `ffmpeg` (variable `FFMPEG` if it is not on the PATH). `--svg-only` generates only the SVG. Commit the script **and** both files together.

### TUI screenshots (exception)

`doc/diagrams/img/<lang>/tui-*.png` are real captures of the `taba-cli` interface, used by the READMEs and doc 20b. The source is `doc/diagrams/scripts/capture-tui.sh` (it starts Compose if needed, generates load with `tui-load.mjs` and records each screen with VHS in a container on the Compose network; Docker, Node 22 and `gh`; about 7 minutes, because the charts and the rates need history). Run it from the root (`--lang <code>` for one language) when the interface changes, open the PNGs to check them, and commit them together with the script.

### Prerequisites

- Node.js 22 or later.
- Archify installed as a Claude Code skill (`~/.claude/skills/archify`). Another location: set `ARCHIFY_BIN` to the path of `archify.mjs`.
- Chrome or Edge. Another executable: set `ARCHIFY_CHROME`.

### Editing a sequence diagram

The `messages` array defines the order; `y` is recomputed by `scripts/respace.mjs`.

1. Insert, remove or reorder messages in the array. For a new message, use any `y` (if there are `segments`, use the `y` of a neighbouring message of the same phase).
2. `node doc/diagrams/scripts/respace.mjs doc/diagrams/source/<name>.json` reassigns the `y` values (28 px step, gap between phases), rebuilds the `segments` bands and adjusts `meta.viewBox`.
3. `doc/diagrams/scripts/generate.sh <name>`.

Archify limits (the `showcase` profile) that `scripts/generate.sh` enforces:

- Messages that share horizontal space need at least 28 px between them.
- The `viewBox` aspect ratio may not be taller than about 1.55 (width/height) at a width of 1080. If `scripts/respace.mjs` warns, split the diagram in two. That is how consumption became `consumo` (delivery and ack) plus three scenarios.
- With a width above about 1085, the secondary text gets too small on screen and the check fails.

### Editing an architecture diagram (including C4)

There is no automatic respacing. Adjust the components' `pos` and `size` in the JSON, keeping:

- connected neighbours adjacent, with a gap of `6.5 px × characters + 21 px` for each connection label on the main line;
- `boundaries` only of type `region` or `security-group`;
- `meta.viewBox` omitted in new architecture diagrams.

### Diagnostics

When Archify rejects a diagram, `scripts/generate.sh` prints the codes and messages. The most common:

| Message | Fix |
|---|---|
| `less than 28px apart` | run `scripts/respace.mjs` |
| `leaving no room for the legend` | increase the `viewBox` height (`scripts/respace.mjs` already computes it) |
| `composition/viewport-height` | diagram too tall: split it |
| `composition/desktop-readability` | reduce the `viewBox` width |

Format details: `~/.claude/skills/archify/references/authoring-contract.md` and the schemas in `~/.claude/skills/archify/schemas/`.
