---
title: Command lines (`taba` and `taba-cli`)
summary: The project's two CLIs — `taba` (starts the node and creates secrets) and `taba-cli` (client — topics, messages, tokens, health, drain; profiles, output, exit codes, TUI, image and build).
type: reference
status: stable
verified-on: 2026-12-24
sources: [crates/taba-node/src/cli/mod.rs, crates/taba-node/src/main.rs, crates/taba-node/src/secrets, connectors/rust/cli/src, connectors/rust/cli/Dockerfile, connectors/rust/cli/scripts, connectors/rust/cli/packaging, scripts/install-cli.sh, scripts/install-cli.ps1]
---

# Command lines

> **Do not confuse them:** there are **two** CLIs, with opposite roles.

| | **`taba`** | **`taba-cli`** |
|---|---|---|
| What it is | The **server**: the same binary starts the node | The **client**: talks to the API |
| Where it is | `crates/taba-node` (server binary) | `connectors/rust/cli` (on top of the Rust connector) |
| What it does | Starts a node; creates the secrets folder (`init`), certificates (`cert generate`) and root tokens (`token generate`) | All the commands of the client and operations APIs |
| Talks to the API? | **No** | **Yes**; it does **not** start a node nor touch the server's disk |
| Dependencies | tokio, axum, SQLite… ([05](05-dependencies.md)) | Only the connector (`rustls`) |

---

## `taba` (server)

```text
Usage: taba [--config <file.yml>]
       taba init --out <folder> [--days <n>]
       taba cert generate --days <n> [--starts-in <duration>] --out <folder>
       taba token generate
```

(The usage text printed by the binary is in Portuguese today.)

| Command | Does |
|---|---|
| `taba` (no subcommand) | **Starts the node.** Reads the configuration ([22-configuration.md](22-configuration.md)) and waits for the stop signal |
| `--config <file>` | YAML file (or `TABA_CONFIG_FILE`). Without it, uses `/etc/taba/taba.yml` **if it exists** |
| `taba init --out <folder> [--days <n>]` | Creates the **secrets folder**: the first cluster certificate (in `tls/`) and the root token (`root-token`). `--days`: validity, default **1825** |
| `taba cert generate --days <n> [--starts-in <d>] --out <folder>` | Creates **only** a certificate pair (rotation). `--days` is **required** here. `--starts-in` (`30m`, `14d`) postpones the start |
| `taba token generate` | Prints a random 256-bit secret (a standalone root token) |
| `--version`, `--help` | — |

The parameters also come from the `TABA_*` variables; **the variable wins over the file**. An unknown key in the `.yml` is **refused** (a typo does not pass silently). `main.rs` is only the command line and the signals; `SIGTERM` and `SIGINT` trigger the **drain** ([07-cluster.md](07-cluster.md)).

```bash
taba init --out ./secrets          # cluster certificate + root token
TABA_REPLICATION_FACTOR=1 TABA_STORAGE_DIR=/tmp/taba-dev/taba taba   # one node to test
```

The security of the artifacts created is in [14-security.md](14-security.md).

---

## `taba-cli` (client)

A small program that, from any terminal, does everything the API offers. It has **two roles**: **test and operate** a cluster without writing code, and be the **executable reference of the contract**: each command is a call of [16](16-client-api.md) or [17](17-operations-api.md), and what it does is what the other connectors must repeat.

- **Stateless:** each run makes one or more calls and ends. The connection lives in the **profile**.
- **No command-line library** (own argument reading) and no system dependencies: a **static binary** per platform. Only the full-screen interface (the `tui` Cargo feature, on by default) uses third-party libraries (`ratatui`, `rust-i18n`, `sys-locale`); `--no-default-features` gives the lean CLI without them, and the direct commands never put the terminal in raw mode.
- `taba-cli --version` shows the program version **and** the API contract version (`taba-cli 0.1.0 (contrato da API 1)`).

### Options of all commands

| Option | Variable | Default | Description |
|---|---|---|---|
| `--profile <name>` | `TABA_CLI_PROFILE` | the default profile (or the only one, when the file has a single profile) | Which profile to use. A nonexistent name exits with `2` |
| `-o, --output <format>` | `TABA_CLI_OUTPUT` | `json` | `json` (the response as the server gave it, indented), `table` (columns) or `raw` (only what the command delivers, e.g. the message body) |
| `-q, --quiet` | — | — | Prints nothing on success |
| `--request-id <id>` | — | generated | Goes in `X-Request-Id` |
| `--lang <code>` | `TABA_CLI_LANG` | the system's | Language of the full-screen interface (`taba-cli tui`): `en-US` or `pt-BR`. The commands stay in English |
| `--help`, `--version` | — | — | — |

There are no `--url` or `--token` in the commands: the connection is chosen by the **profile** (`--profile`) or by the `TABA_CLI_*` variables.

### Commands

**Topics** ([16](16-client-api.md)):

| Command | Route | Options |
|---|---|---|
| `topic create <name>` | `POST /topics` | `--type queue\|distributor\|stream` (**required**), `--tag k=v` (repeatable), `--prefix p` (repeatable), `--volatile`, `--idle-timeout s`, `--fifo`, `--max-message-bytes n`, `--ttl s`, `--max-deliveries n`; for a [stream](53-streams.md), `--partitions n` and `--max-bytes n` (a usage error, `2`, on another type, as `--volatile`, `--fifo`, `--idle-timeout`, `--max-deliveries` and `--prefix` on a stream) |
| `topic create <name> --or-update` | [`PUT /topics/{topic}`](16-client-api.md#create-or-update-a-topic-put-topicstopic) | The same options, as a declaration: creates the topic or brings it to the options given, and what was **left out goes back to the default** (a full replacement, unlike `update`). Another `--type`, `--fifo` or `--volatile` is `409 topic.immutable-mismatch`, unless `--recreate if-empty` (only when the queue and its dead-letter are empty, `409 topic.not-empty` otherwise) or `--recreate always` (**drops the messages**; asks for confirmation like `delete`, `--yes` skips it). The topic goes to standard output as in `create`, and `created`, `updated` or `recreated` to the error output (`updated` also when nothing changed); `--recreate` without `--or-update` is a usage error (`2`) |
| `topic list` | `GET /topics` | `--name`, `--sort`, `--limit`, `--cursor`, `--all` (walks all pages) |
| `topic get <name>` | `GET /topics/{topic}` | — |
| `topic update <name>` | `PATCH` | `--tag` (replaces the map) or `--clear-tags`, `--prefix`/`--clear-prefixes`, `--idle-timeout`, `--max-message-bytes`/`--ttl`/`--max-deliveries` (`n` or `default`); on a stream, `--partitions n` (only grows) and `--max-bytes` (`n` or `default`). Only what was given is sent |
| `topic delete <name>` | `DELETE` | `--yes` (without it, on a terminal, asks for confirmation; off a terminal, refuses with `2`). Removes **all messages**. `--if-empty` only removes a queue (and its dead-letter) with no message: otherwise `409 topic.not-empty` and the topic stays; a stream, only when no partition retains a record |
| `topic partitions <name>` | `GET /topics/{topic}/partitions` | A stream's partitions: primary, replicas, first and end offsets, and each consumer group's committed offset and lag |
| `topic reset-offsets <name>` | `PUT /topics/{topic}/offsets` | `--consumer-group g` (required) and `--to earliest\|latest\|<RFC 3339 instant>` or `--offset p=o` (repeatable). Prints the offsets the group got |

**Messages:**

| Command | Route | Options |
|---|---|---|
| `publish <topic> [body]` | `POST …/messages` | The body comes from **one** of: the argument, `--file`, `--stdin`. `--content-type`, shortcuts `--json`/`--text`, `--group-id`, `--deduplication-id`, `--id-only`, `--count n` (repeats the publication n times: light load test). **It does not validate the body** (the server answers `validation.invalid-body`). After `502`/`504` outside FIFO it **does not repeat on its own**. On a stream, `--group-id` is the key, and `--partition p`, `--header k=v` (repeatable) and `--acks quorum\|leader\|none` go with the record (`--deduplication-id` with them is a usage error) |
| `consume <topic>` | `GET …/messages` | `--max`, `--visibility`, `--wait` (up to 20), `--auto-create` (+ `--persistent`, `--idle-timeout`, `--fifo`, `--tag`; they only apply with `--auto-create`), `--ack` (confirms each message right after printing it), `--exit-empty` (code `6` if empty). With `-o raw`, only the `body`, one per line. On a stream: `--partition p` with `--offset o` or `--from earliest\|latest\|<instant>` reads one partition and moves nothing; `--consumer-group g --consumer-id c` (with `--auto-offset-reset`, `--auto-commit`) reads as a member of a group, and `--ack` commits the last record of each partition |
| `subscribe <topic>` | `GET` in a loop + `DELETE` | Continuous long polling (`--wait`, default 20), one message at a time (`--max`, default 1). `--exec <command>` runs the command (by `sh -c`; on Windows, `cmd /C`) with the body on standard input and **confirms only if it exits with `0`**. An ack that arrives late (`409`/`404`) is ignored. `--limit n`; `Ctrl+C` ends |
| `ack <topic> <id>` | `DELETE` | `--receipt <receiptToken>` (required) |
| `visibility <topic> <id>` | `PUT …/visibility` | `--receipt` and `--seconds` (required; `0` returns it immediately) |

The `receiptToken` changes at each delivery and comes in the `Message`: that is why `consume` **without `--ack`** prints the **whole** message.

**Transactions** ([55](55-transactions.md)):

| Command | Route | Options |
|---|---|---|
| `transaction commit` | `POST /transactions` | `--ack`, `--release` and `--dead-letter` `<topic>:<id>:<receiptToken>`, `--publish <topic>=<body>` (all repeatable). Everything takes effect or nothing does. When the outcome is not known, the error says how to ask |
| `transaction get <id>` | `GET /transactions/{id}` | What became of a transaction |

**Tokens** (root token only, and only with authentication on):

`token create` (`--name`, `--permission` repeatable or comma-separated, `--prefix`, `--expires-at`, `--token-only`), `token list`, `token get <id>`, `token update <id>` (`--name`, `--expires-at <date>|none`), `token revoke <id>` (`--yes`).

**Cluster, nodes and statistics** (all through the **client API**, with the profile's token; the `admin` permission where the route asks for it):

| Command | Route |
|---|---|
| `cluster status [--scope cluster\|node]` | `GET /cluster/status` (`admin`; with `-o table`: one row per node and the conditions) |
| `node list` | `GET /nodes` (any valid token): id, state, drain state and version of each node |
| `metrics [--node <id>] [--openmetrics]` | `GET /metrics` (any valid token; the node that answers) or `GET /nodes/{id}/metrics` (`admin`); the text comes out as it came |
| `stats topics`, `stats topic <name>`, `stats groups <topic>` | `GET /stats/topics*` (any valid token, whole cluster; `--scope`, `--tag`, `--condition`, `--fields`, `--group-by`, `--limit`, `--cursor`, `--all`) |
| `drain start`, `drain status`, `drain cancel` `--node <id>` | `POST/GET/DELETE /nodes/{id}/drain` (`admin`); `--node` is required, and `node list` shows the ids |

> **The CLI never calls the operations API** (`operations.port`, the `/health/*` probes, `/node/drain`): that port is for the collectors and the orchestrator **inside** the infrastructure, and `taba-cli` is always outside it. There are no `health` commands and no `ops-url` field; a `config.yml` written by an older version keeps loading (the field is ignored and dropped on the next save). Where this changes something for the person: `health cluster` became `cluster status`, `health live|ready` have no replacement (they are probes), `drain …` now names the node with `--node`, and `metrics` and `stats` need a token.

**Local** (do not call the server): `version`, `config show` (the effective configuration and **where each value came from**, without the token), `profile …`, `help [command]`.

**Update** (calls GitHub, not the server): `upgrade [version] [--check]` ([below](#install-and-upgrade)).

**Full-screen interface** (the user guide is [20b](20b-cli-ui.md)):

| Command | What it does | Options |
|---|---|---|
| `tui` | Opens the interface (Cluster, Topics with charts and messages, streams with their partitions, Tokens, Profiles and Gateways) on the same profile and token as the commands. It needs a terminal: outside one it exits with `2` and prints the help | `--no-mouse`, `--history-retention <time>` (default `1h`, at most `6h`), `--history-interval <time>` (default `5s`, at least `1s`) |

`taba-cli` with no command opens this interface when there is a terminal (the same as `taba-cli tui`); without one it prints the help. The keys, the screens, what each action needs from the token and the configuration are in [20b-cli-ui.md](20b-cli-ui.md).

### Profiles

A **profile** is a named set of connection options, to switch between clusters (local, staging, production) with one word.

**File:** a single YAML in the user's configuration folder, created on the first `profile add` (`TABA_CLI_CONFIG` changes the path). On Unix, permission `0600`.

| System | File |
|---|---|
| Windows | `%APPDATA%\taba\config.yml` |
| Linux | `$XDG_CONFIG_HOME/taba/config.yml` or `~/.config/taba/config.yml` |
| macOS | `~/Library/Application Support/taba/config.yml` |

```yaml
default: local
profiles:
  local:
    url: http://127.0.0.1:8080
    token-file: C:\taba\secrets\root-token
  homologacao:
    url: https://taba.hml.example.com
    ca-file: /etc/ssl/taba-hml-ca.pem
```

**Without configuration** the built-in default applies: `http://127.0.0.1:8080`, no token (enough for a local node in the one-node profile, with no root token).

| Field | Default | Description |
|---|---|---|
| `url` | `http://127.0.0.1:8080` | The **client API** (the client port or the load balancer) |
| `token-file` | — | Reads the token from the first line of the file. It is the way to use the `root-token` |
| `token` | — | The token in clear text. **Prefer `token-file`** |
| `ca-file` | system roots | CA (PEM) to trust. There is **no** field to turn off TLS verification |
| `output` | `json` | Default format |
| `connect-timeout` / `timeout` / `max-attempts` | `5` s / `30` s / `3` | Open the connection / ordinary call (`consume` adds the `waitTime`) / attempts, counting the first |

**Precedence of each field:** command option → **`TABA_CLI_<FIELD>` variable** → chosen profile → built-in value. **Which profile:** `--profile`, then `TABA_CLI_PROFILE`, then the file's `default`; with a single profile and no default, that profile.

**Full-screen interface:** the same file keeps two sections that are not profiles, `ui` (the language) and `history` (the chart history), and the interface picks the profile to open by the same rules as `--profile` and `TABA_CLI_PROFILE`. All of it is in [20b-cli-ui.md](20b-cli-ui.md#configure).

**Profile commands:** `profile list`, `show [name]`, `add <name> [fields] [--default]`, `set <name> [fields] [--unset field]`, `remove <name> [--yes]`, `default [name|--none]`, `path`, `session …`.

**Interactive profile screen.** `taba-cli profile` with no subcommand, **on a terminal**, opens a profile screen navigated **with the arrow keys, like a form** (list, add, change, remove, choose the default). It is a screen over the same commands and writes the same file. The Profiles tab of the full-screen interface ([20b](20b-cli-ui.md#profiles)) does the same and more (connecting with the profile), and will replace it.

```text
 Perfis do taba-cli   /home/ana/.config/taba/config.yml

   nome         url                          token-file   padrão
 ▶ local        http://127.0.0.1:8080        root-token   ●
   homologacao  https://taba.hml.exemplo.com  —            ○

 ↑↓ escolher   Enter abrir   n novo   d padrão   Del remover   q sair
```

```text
 Perfil  local

 ▸ Nome              local
   url               http://127.0.0.1:8080
   token-file        root-token
   token             (nenhum)
   ca-file           (raízes do sistema)
   output            ‹ (json) ›
   connect-timeout   (5)
   timeout           (30)
   max-attempts      (3)
   Perfil padrão     [x]

   [ Salvar ]  [ Testar conexão ]  [ Cancelar ]

 ↑↓/Tab campo   ←→ opção   Espaço marcar   Ctrl+S salvar   Esc cancelar
```

*(The screens above are illustrative and show the program's current Portuguese text, which comes from `connectors/rust/cli/src/tui`; the values are examples.)*

- **Validation on the spot:** a URL without `http://`/`https://`, a number out of range or a repeated name turn red and **Save** does not write.
- **Token in view:** `token` and `token-file` are shown and edited in clear (the file is **not encrypted**). `profile show` and `config show` do not show the token.
- **Test connection:** does `GET /topics?limit=1` with the values **not yet saved**.
- No library: ANSI and the terminal's **raw mode** (`stty` on Linux/macOS; `SetConsoleMode` on Windows 10+). `NO_COLOR` removes the colors. A terminal smaller than 60×16 shows a warning.
- **Off a terminal** (redirected input or output), `profile` does not open the screen: it prints the help and exits with `2`.

**Session profile (temporary).** A child program does not change the terminal's environment, so the command **prints** the lines the terminal must run:

```bash
eval "$(taba-cli profile session homologacao)"                                  # a saved profile
eval "$(taba-cli profile session --url http://10.0.0.5:8080 --token-file ./tok)" # temporary profile
eval "$(taba-cli profile session --clear)"                                       # back to the default
taba-cli profile session --url … --shell powershell | Invoke-Expression          # PowerShell
```

**The file belongs to the CLI:** it reads the YAML subset that it writes itself and **rewrites the whole file** at each change (through a temporary file and rename). Comments made by hand are **not preserved**.

### Output and exit codes

Success: the response goes to **standard output** (`204`s print nothing). API error: goes to **standard error**, as `code: message (requestId …)` plus the `details`; the `Retry-After` of `429` and `503` appears on a separate line.

| Code | When |
|---|---|
| `0` | Success (in `consume`, including without a message) |
| `1` | The API answered `4xx` or `5xx` |
| `2` | Wrong usage: unknown command or option, missing argument, nonexistent profile |
| `3` | Did not talk to the server (connection refused, DNS, TLS) |
| `4` | Timed out |
| `5` | Unreadable file (`--file`, `token-file`, `ca-file` or the `config.yml` itself) |
| `6` | `consume --exit-empty` and the response came empty |

### Examples (verified)

```bash
taba-cli topic create pedidos --type queue --fifo --tag time=financeiro --ttl 86400
taba-cli topic create pedidos --type queue --fifo --tag time=financeiro --ttl 86400 --or-update
echo '{"pedido": 9001}' | taba-cli publish pedidos --stdin --group-id cliente-42 --deduplication-id pedido-9001
taba-cli consume pedidos --max 5 --wait 20 --visibility 60
taba-cli consume pedidos --max 1 --ack -o raw
taba-cli ack pedidos <id> --receipt <receiptToken>
taba-cli subscribe pedidos --exec ./processa.sh
taba-cli cluster status -o table
taba-cli drain status --node 01a1…
```

### Install and upgrade

Every release has the binary of each system, x64 and arm64: `taba-cli-<version>-<target>`, where the target is `…-pc-windows-msvc.exe`, `…-apple-darwin` or `…-unknown-linux-musl`.

| System | Installer | Where it goes |
|---|---|---|
| Linux, macOS, Git Bash | `curl -fsSL https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.sh \| sh` | `/usr/bin`, by the `.deb` or `.rpm`, where the distribution has one of them; otherwise `~/.local/bin` (or `TABA_CLI_DIR`) |
| Windows (PowerShell) | `powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.ps1 \| iex"` | `%LOCALAPPDATA%\Programs\Taba`, by the `.msi`, which adds it to the user's PATH; with `TABA_CLI_DIR`, only the program, in that folder |

On Windows the installer is a `.msi` (x64 and arm64) for the current user: it asks for no administrator, appears in "Installed apps" and is removed there. It can also be downloaded from the release and opened. Git Bash uses it too.

Both scripts check the SHA256 against the release's `SHA256SUMS`. `TABA_CLI_VERSION` chooses the version; a release with no binary for the system (macOS and Windows up to v0.3.34) falls back to `cargo install` or, without cargo, to a `taba-cli` that runs the Docker image.

On Debian, Ubuntu, Fedora, RHEL, openSUSE and the distributions derived from them, the installer uses the release's `.deb` or `.rpm` (amd64 and arm64), which puts the program in `/usr/bin`. It needs root or `sudo`, which can ask for the password. On any other distribution, without root or `sudo`, or if the system refuses the package, it puts the binary in `~/.local/bin`; `TABA_CLI_PACKAGE=0` or `TABA_CLI_DIR` ask for the binary. By hand, the package is `sudo dpkg -i taba-cli_<version>_amd64.deb` or `sudo rpm -U taba-cli-<version>-1.x86_64.rpm`. There is no apt or yum repository yet, so `apt upgrade` and `dnf upgrade` do not see a new version: `taba-cli upgrade` does.

```bash
taba-cli upgrade            # the latest final release
taba-cli upgrade --check    # only says if there is a newer one
taba-cli upgrade 0.3.35     # that version (also an older one, or a candidate X.Y.Z-rc.N)
```

`upgrade` finds the latest final release on GitHub, downloads the binary of this system and architecture, checks its SHA256, runs it once (`--version`) and only then puts it in place of the current one. If anything fails, the current one stays. Without a version it never goes back. On Windows the running program cannot be deleted, so it stays aside as `taba-cli.exe.old-<n>` until the next upgrade. Exit codes: `1` no such release or no binary for the system, `2` something else takes care of the program, `3` GitHub out of reach, `5` wrong SHA256 or no permission to write in the folder.

A program that came from the `.deb` or `.rpm` is updated by the package of the new release, installed with `dpkg` or `rpm` (by `sudo` when it is not root), and one that came from the `.msi`, by the new `.msi`. What cargo or Docker installed is updated by them, and `upgrade` says how: `cargo install` and `docker pull`.

**Limits:** `upgrade` does not go through an HTTP proxy (`HTTPS_PROXY`), as the rest of `taba-cli`: behind one, use the installer. The `SHA256SUMS` comes from the same release as the binary; to check who built it, use `gh attestation verify` ([27](27-ci-cd.md)). The Windows and macOS binaries are not signed with a publisher certificate, so a file downloaded by the **browser** can be stopped by SmartScreen or Gatekeeper; the installers and `upgrade` do not mark the file as coming from the internet.

### Docker image and binaries

- **Image** (`connectors/rust/cli/Dockerfile`): minimal, **Alpine**, with only the `taba-cli` binary (static, musl), unprivileged user, `ENTRYPOINT` = `taba-cli`. Two stages; `docker buildx build --platform linux/amd64,linux/arm64`. In the root Compose it is the `taba-cli` service under the `tools` *profile*, already pointed at the nodes (`TABA_CLI_URL`, `TABA_CLI_TOKEN_FILE`).
- **Binaries** (`scripts/build.sh` and `build.ps1`): six targets — Windows (x64, arm64), static Linux musl (x64, arm64) and macOS (x64, arm64). Without an argument, builds for the machine; `--target <target>` and `--all` (those the machine can). Output in `connectors/rust/cli/dist/<target>/` with `SHA256SUMS`; `--locked`, no symbols, size-optimized. Cross-building to macOS from another system is not supported by the scripts (the CI matrix uses one *runner* of each). The Windows ones do not need the Visual C++ runtime (`+crt-static`).
- **Packages** (`scripts/package.sh <version> <amd64|arm64> <binary> <folder>`): a `.deb` and a `.rpm` with the static binary in `/usr/bin`, built by nfpm in Docker (`packaging/nfpm.yaml`); `package.sh --check <folder>` installs, runs and removes them on Debian and Fedora. They are on every release ([27](27-ci-cd.md)).
- **Windows installer** (`scripts/package.ps1 -Version <version> -Arch <x64|arm64> -Binary <exe> -Out <folder>`): a `.msi` built by WiX 5 (`packaging/taba-cli.wxs`; needs the .NET SDK); `package.ps1 -Check` installs, runs and removes it. A `.msi` has no `-rc.N`: a candidate shows the number of its final.
- **Build locally:** `cd connectors/rust && cargo build -p taba-cli`.

> **On Windows with Git Bash:** commands like `docker compose run … --entrypoint cat taba-cli /secrets/root-token` have the path converted; use `MSYS_NO_PATHCONV=1`.

## Sources and evidence

- **`taba`:** `crates/taba-node/src/cli/mod.rs` (`USAGE` and `parse`), `main.rs`, `secrets/`.
- **`taba-cli`:** `connectors/rust/cli/src/{args,commands,profile,settings,output,tui,yaml}` (the full-screen interface is in `tui/`, with the language catalogs in `connectors/rust/cli/locales/`); the command list and the options were checked against `taba-cli --help` and `taba-cli <command> --help` of the compiled binary.
- Use cases: UC-CLI (level `K`), UC-SEG; see [26a](26a-implemented-use-cases.md). Tests: `connectors/rust/cli/src/**/tests.rs`, `connectors/rust/cli/tests/commands.rs`, `upgrade.rs`, `system.rs` and `packaging.rs`.
- History: `19b-cli.md`.
