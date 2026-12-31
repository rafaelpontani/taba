---
title: Full-screen interface of taba-cli (TUI)
summary: How to use the full-screen interface of `taba-cli` as it is today — how to open it, the options and configuration, the screens (Cluster, Topics with charts and messages, streams with partitions and the lag of the groups, Tokens, Profiles, Gateways, Transactions), how to put a transaction together, every key, what each action asks of the token and what does not exist yet.
type: guide
status: partial
verified-on: 2026-12-31
sources: [connectors/rust/cli/src/tui, doc/diagrams/scripts/capture-tui.sh, connectors/rust/cli/src/commands/tui.rs, connectors/rust/cli/src/settings, connectors/rust/cli/locales, connectors/rust/cli/tests, doc/en-US/20-cli.md, doc/en-US/14-security.md]
---

# Full-screen interface of `taba-cli` (TUI)

> **Status: 🟨 partial.** Ready: **Cluster**, **Topics** (queues, streams and distributors: list, forms, charts, messages and the partitions of a stream), **Tokens**, **Profiles** and **Gateways** (reading and charts). Missing: listening to messages in a loop, repeating a publication, sorting the messages read, reading a stream as a consumer group and the Configuration tab of a topic (see [Not built yet](#not-built-yet)). The one-line commands are in [20-cli.md](20-cli.md).

`taba-cli tui` opens a full-screen terminal interface to **watch and operate** a cluster: see the health of the nodes, drain them, create and delete topics, see the charts of a queue, publish and read messages, manage tokens and switch profiles. It uses the **same profile, the same token and the same routes** as the commands ([20-cli.md](20-cli.md)); it **creates nothing on the server**, and everything it does can also be done with the commands.

## Open

```bash
taba-cli                                  # on a terminal, opens the interface
taba-cli tui --profile staging            # with a specific profile
taba-cli tui --lang en-US --history-retention 30m
```

| Option | Variable | Default | What it does |
|---|---|---|---|
| `--profile <name>` | `TABA_CLI_PROFILE` | the default profile | Which profile to use. It fixes the choice: the profile picker does not open |
| `--lang <code>` | `TABA_CLI_LANG` | the system's | Language: `en-US` or `pt-BR` |
| `--no-mouse` | — | mouse on | Does not capture the mouse (the scroll wheel) |
| `--history-retention <time>` | — | `1h` (at most `6h`) | How much chart history to keep |
| `--history-interval <time>` | — | `5s` (at least `1s`) | How often to measure for the charts |
| — | `NO_COLOR` | — | When set and not empty, takes the colors away |
| — | `TABA_CLI_ASCII` | — | With `1`, swaps icons and bars for ASCII (also applies when the locale is not UTF-8) |

- **It needs a terminal** (input and output). Outside one, `taba-cli tui` prints the help and exits with `2`; `taba-cli` with no command does the same.
- **Minimum size: 60 columns by 16 lines.** Below that a notice replaces the screen; resizing brings it back by itself. The interface is designed for 80×24 or more.
- The interface is the `tui` Cargo feature, **on by default** in the binaries and in the Docker image. A build with `--no-default-features` does not have it and `tui` answers with a usage error.
- The direct commands (`topic list`, `publish`…) **never** put the terminal in raw mode: only `tui` does.

## Configure

The interface reads the same `config.yml` as the profiles ([20-cli.md](20-cli.md#profiles)). Besides the profiles, it keeps two sections that are only its own:

```yaml
ui:
  language: en-US
history:
  retention: 1h
  interval: 5s
```

| Key | Written by | Default | What it does |
|---|---|---|---|
| `ui.language` | the `l` key | the system's language | The chosen language, remembered for the next time |
| `history.retention` | you | `1h` | How much chart history to keep (`90`, `90s`, `5m`, `1h`; at most `6h`) |
| `history.interval` | you | `5s` | The interval between measurements (minimum `1s`) |

- **Language**, the first that exists: `--lang` → `TABA_CLI_LANG` → `ui.language` → the system's language (`LC_ALL`, `LC_MESSAGES`, `LANG`; on Windows, the interface language) → `en-US`. `pt`, `pt_BR` and `pt-BR.UTF-8` count as `pt-BR`. The `l` key switches at once and writes `ui.language`. Labels, hints and notices are translated; keys, routes, JSON fields, error codes and condition names are **not**, and the server's `message` appears as it sent it.
- **History:** the measurements are good **only during the session** (memory; nothing goes to disk). A chart opened early says how many minutes there are. For long history use Prometheus ([13-observability.md](13-observability.md)). The command-line option wins over the key in the file.
- **Which profile opens:** `--profile`, `TABA_CLI_PROFILE` or `TABA_CLI_URL` fix the choice. With none of them and **more than one** profile, a box opens to choose, with the default profile (●) already selected: `Enter` connects and `Esc` takes the default. With **one** profile it takes it without asking. With **no profile**, it opens the form of the first one (already marked as the default); `Esc` skips it and uses the built-in address (`http://127.0.0.1:8080`, no token). Nothing is read from the server before the choice. The `o` key opens the same box on any screen, and there `Esc` only closes it.
- **The token** comes from the profile (`token-file` or `token`). Nearly everything the interface shows and does about the cluster needs the **root token** or `admin` (table below); with an ordinary token it shows the list of nodes and says what is missing.

### What each action asks of the token

The interface enables or disables each action **before** calling, and an action that cannot run appears dimmed **with the reason**; the one who decides is always the server ([14-security.md](14-security.md)). `manage` and `admin` **include** `create`, `publish` and `consume`.

| Action | Minimum token |
|---|---|
| See the list of nodes, the topics and the statistics (within the token's prefixes) | any valid token |
| Create a topic | `create` |
| Edit, delete or **empty** a topic | `manage` over the topic |
| Publish a message | `publish` |
| Read, acknowledge and give back messages | `consume` |
| Begin a transaction | `publish` or `consume` (each item asks for its own) |
| The Tokens tab; conditions, detail, charts, drain, return and backup of nodes; the **Gateways tab**; the transactions of the whole cluster | `admin` (or the root token) |
| Stop the cluster; create, change or revoke an `admin` token | the root token |

## The screen

```text
 taba-cli · local · http://127.0.0.1:8080        ● healthy          14:32 UTC
 [1 Cluster]  2 Topics   3 Tokens   4 Profiles   5 Gateways   6 Transactions
┌──────────────────────────────────────────────────────────────────────────┐
│                       the content of the focused tab                     │
└──────────────────────────────────────────────────────────────────────────┘
 Enter actions · / filter · n new · h help · q quit              ⟳ 2s  en-US
```

*(Illustrative: the real drawing changes with the tab and the width.)*

- **Status line:** the profile, the URL, the cluster's **worst condition** (always a word **and** an icon, never color alone) and the clock (UTC). When a node did not answer the read, the badge **incomplete: node X did not answer** appears; the interface never adds nodes up on its own.
- **Tabs:** Cluster, Topics, Tokens, Profiles, Gateways and Transactions (`1` to `6`). **There is no messages tab**: a message always belongs to a topic, so messages are opened from the Topics tab.
- **Open transaction:** while there is one, a line under the tabs says what it has and how long its messages are still held, on every tab ([Transactions](#transactions)).
- **Filter:** while a list is filtered, a line under the tabs has the text and how many items it leaves ([The filter](#the-filter)).
- **Footer:** the keys of the focused screen, the refresh state (`⟳ 2s`, paused, or **stale** with the time of the last good data) and the language. At 80 columns some hints are cut off; `h` shows them all.
- **Offline, `401`, `403`, `429` or `503`:** the frame shows `✖ offline` (or what is missing) **without erasing the last good data**, tries again at growing intervals (up to 30 s) and obeys `Retry-After`. It never hangs.
- **Scrolling:** everything scrolls (arrows, `PgUp`/`PgDn`, `Home`/`End` and the mouse wheel); the scrollbar only shows when the content overflows. The mouse is optional: **every action has a key**. Only the wheel is used (clicking does nothing).
- **Refresh:** the Cluster every 2 s and the Gateways every 5 s; the topic and token lists every 5–10 s; paused while a form or box is open.

## Keys

Arrows and Vim keys do the same (`↑↓` and `k j`). The letters are mnemonic and **the same in both languages**. A lowercase letter is the ordinary action; uppercase is the critical or the "all" one. `h` (or `?`, `F1`) shows the full list for the focused screen, and `:` opens the **command palette**, which finds any action by name (in the current language or in English) and runs it.

| Keys | Action |
|---|---|
| `1` to `6` · `[` `]` · `Alt+←` `Alt+→` | Go to a tab · previous / next |
| `Tab` · `Shift+Tab` | Next / previous panel |
| `↑ ↓` `k j` · `PgUp PgDn` `Ctrl+u Ctrl+d` · `Home End` | Move · scroll · first / last (`g G` too, where `g` is not another action) |
| `Enter` | On a list: opens the **action menu** of the selected item (inside a box: confirms) |
| `Esc` | Closes or cancels; goes up a level (from the full screen of a chart to the list of charts, then to the topic) |
| `/` · `s` `S` | Filter the list as you type ([The filter](#the-filter)) · sort / reverse |
| `r` · `p` | Refresh now · pause or resume the refresh |
| `l` · `o` | Language · switch profile |
| `T` | Begin a transaction, or review the open one |
| `h` `?` `F1` · `:` | Help · command palette |
| `Ctrl+s` | Send the open form |
| `q` `Ctrl+c` | Quit (asks if a form was changed) |

| Screen | Own keys |
|---|---|
| **Cluster** | `Enter` actions of the node · `i` detail · `d` drain · `u` return · `b` backup flush of this node · `B` flush of all · `S` stop the cluster · `m` charts of the cluster |
| **Topics** | `Enter` actions of the topic · `n` new · `e` edit · `Del` `d` delete · `v` show or hide the dead-letter queues · `i` summary · `g` charts · `x` messages · `t` partitions (a stream) |
| **Messages** (of a topic) | `Enter` open the message · `p` publish · `r` read · `a` acknowledge (ack) · `A` acknowledge all · `v` give back to the queue · `D` to the dead-letter (only in a transaction) · `P` empty the queue · `Esc` back to the list |
| **Messages** (of a stream) | `↑ ↓` scroll (down reads the older records) · `← →` partition · `Space` live or still · `Home` the newest · `End` the oldest · `Enter` open the record · `p` publish · `r` read the partition again from the newest · `/` go to an offset, a key or a moment · `f` find · `n` next found · `c` group of reference · `R` move a group · `Esc` back to the list |
| **Partitions** (of a stream) | `↑ ↓` choose the partition · `Enter` read its records · `Esc` back to the list |
| **Charts** (node, topic or gateways) | `↑ ↓ Home End` choose the chart · `Enter` full screen · `+` `-` window · `Space` freeze · `z` scale · `e` export CSV |
| **Tokens** | `Enter` actions of the token · `n` new · `e` edit · `c` clone · `Del` `x` revoke |
| **Profiles** | `Enter` actions of the profile · `c` connect · `n` new · `e` edit · `d` make default · `Del` `x` remove · `t` test the connection |
| **Gateways** | `Enter` the numbers of the selected protocol · `g` the charts of the flow of that node |
| **Transactions** | `Enter` what became of the selected one · `Space` live or still · `f` open one by its `id` |
| **Review of a transaction** (`T`) | `Enter` commit · `Del` `x` take the item out · `e` hold the messages for 120 s more · `d` discard · `Esc` keep adding |

### The filter

`/` filters the list of **any tab**, always the same way (D397):

- **Each key already filters.** There is no box and no `Enter` to wait for: the line under the tabs shows the text and how many items are left (`/ pay  12 of 340`). Deleting it all shows everything again.
- **The arrows go through the list while you type**, and so do `PgUp`, `PgDn`, `Home` and `End`. `Enter` keeps the filter and gives the letters back to the shortcuts; `/` goes on from the same text.
- **It stays on while you move around**: open a queue and come back, or go to another tab and return. Each tab has its own text, and connecting with another profile starts without any.
- **`Esc` clears it**, and the cursor stays on the item it was on.

Several words have to be all there, in any order and in any case: `pay eu` finds `shop-payments-eu`. What is searched: the name of a topic or token; the name and the address of a profile; the id of a node; the node and the protocol of a gateway; the id, the origin, the state and the topics of a transaction. In the messages of a topic, `/` and `f` are other keys ([Messages](#messages-of-a-topic)).

**Long names.** A name that does not fit its column is cut in the middle, so both the start and the end show (`company-p…r-bank-17`), and **the selected row shows it whole**, in as many lines as it needs (D398). It holds for topics, tokens and profiles.

**Forms.** `Tab` and `Shift+Tab` (or `↑ ↓` between fields) move through the fields, `Space` ticks a box, `←` `→` change an option, `Ctrl+s` sends and `Esc` cancels. The server's error (`code: message`) appears **inside** the form, which stays open. A block paste works in any text field (and so does AltGr, like `/` and `@` on an ABNT2 keyboard).

**Confirmations.** An action that deletes or interrupts asks for confirmation and the default button is **Cancel**. For *stop the cluster*, *delete a topic* and *empty the queue* the person **types the name** (of the cluster or of the topic).

### The action menu

`Enter` on a row of Topics, Tokens, Profiles or the list of nodes opens a menu of what can be done **with that item**, with the name of the target in each entry (for example *Edit the topic*, *Delete the topic*, *Publish a message*, *Read messages*) so a topic is not confused with a message. `↑ ↓` choose, `Enter` runs, `Esc` closes. An entry that cannot run now appears dimmed, and the line under the menu gives the reason. The shortcut keys of each screen still work straight from the list.

| Item | Menu entries |
|---|---|
| Topic | Summary · Charts · Publish a message · Read messages · Empty the queue · Edit · Delete |
| Stream | Summary · Partitions of the stream · Charts · Publish a message · Read messages · Edit · Delete (nothing to empty) |
| Node | Detail · Charts · Drain · Return · Flush this node · Flush all · Stop the cluster |
| Token | Edit · Clone · Revoke |
| Profile | Connect · Edit · Make default · Test · Remove |

## Cluster

![The Cluster tab on a four-node cluster under load: no conditions, the table of nodes and the three charts of the selected node](../diagrams/img/en-US/tui-cluster.png)

The Cluster tab shows, from top to bottom, the active **conditions** of the cluster (the worst first, with icon and word; with none, a "healthy" line; `Enter` on a condition explains what it means and what to do), the **table of nodes** and, below, **three charts of the selected node** (memory, messages in memory and requests in flight). `Tab` switches between the conditions and the nodes.

- **Table of nodes:** id (start…end, because the ids of nodes created together begin alike), state, drain, memory as a bar with %, messages on disk, blocks being synchronized and requests in flight; from 100 columns, also free disk and `429` rejections. An unreachable node turns red and says so; a node with no memory limit (development mode) shows "no limit".
- **Node detail** (`i`): id, state, drain, version, start and uptime; memory against the limit (yellow at 80 %, red at 95 %); messages in memory and on disk; the node's signals (channels, quorum, blocks being synchronized, below replication, frozen nodes); and the **S3 backup**, only when configured (reachable, pending, last success, segments).
- **Drain** (`d`): shows what happens and follows `pendingMessages` until `drained`. A node in drain or drained offers **return** (`u`); it comes back as a new node. A **single-node** cluster in drain refuses everything, including its own return (`503 cluster.node-draining`): a server limit (PRB-061).
- **Backup flush** (`b` one node, `B` all): shows a report per node (complete or not, pending, timed out). Without S3 configured the server answers `422 backup.not-configured` and the interface says so.
- **Stop the cluster** (`S`): asks for the **cluster name typed**. The nodes become `drained` and stay running as processes; stopping them is up to the orchestrator.
- **Charts of the cluster** (`m`): a **list of six indicators on the left** (memory against the limit, ready messages, messages on disk, requests in flight, `429` rejections, channel RTT), each with its current value; the chart of the indicator under the cursor is drawn beside it. `↑ ↓` choose, `Enter` gives it the **full screen** and `Esc` goes back (first from the full screen, then from the charts).
- **With an ordinary token** the tab shows only the list of nodes and replaces the rest with a notice that the token must be `admin` or the root.

![The detail of a node (i): storage, signals and the S3 backup](../diagrams/img/en-US/tui-node.png)

## Topics

![The Topics tab: queues, a distributor and a FIFO queue with depth, publish and consume rates, and the three charts of the selected queue](../diagrams/img/en-US/tui-topics.png)

The list shows the name, the type (`queue`, `fifo queue`, `volatile queue`, `stream`, `distributor`, `dead-letter`), the depth, the publish and consume rates, the age of the oldest and the state (icon and the worst condition, untranslated). Dead-letter queues stay hidden until `v` and, when shown, appear dimmed and with no limits in the detail, since they follow the source queue; a distributor shows "—" where there is no queue. `/` [filters](#the-filter) and `s` sorts (name, newest, oldest, depth). The list reads pages of 200, up to 5 000 topics. If the statistics fail, the table shows the topics without numbers and says "numbers unavailable".

Under the table sit **three charts of the selected topic**, side by side, with the current values in the title (the ones that fit): messages, flow and age of a queue; [lag of the groups, flow and end of each partition](#charts-of-a-stream) of a stream. Under a distributor, which keeps nothing, the summary appears. They use the same reading as the topic charts, one per interval and only while the list is shown.

![The list with the stream clicks selected and its three charts under it: the lag of the groups, the flow per second and the largest end of the partitions](../diagrams/img/en-US/tui-stream-strip.png)

- **Create** (`n`): name, **type** (an option of three, `queue`, `stream` or `distributor`, changed with `←` `→` or `Space`), FIFO, volatile, idle timeout, maximum message bytes, ttl, maximum deliveries, **partitions**, **maximum bytes per partition**, tags (`key=value`) and prefixes. Fields that do not apply to the chosen type are locked **and emptied** at each change of type, so what is shown is what is sent: a stream has partitions (1 to 1000; empty is the server's default), bytes per partition, ttl and maximum message bytes, and no FIFO, volatile, idle timeout, deliveries or prefixes. Validation happens on send; the rest is the server's.
- **Edit** (`e`): type, FIFO and volatile appear **locked** with the reason ("does not change later"), and so do the fields of the other types. Only what changed goes to the server, and the limits accept a number or `default` (back to the node's default). In a stream the **partitions only grow**: a smaller number is refused in the form before sending; the bytes per partition and the ttl can be changed, as with `taba-cli topic update`.
- **Delete** (`Del` or `d`): asks for the topic name typed and warns that the messages (and the dead-letter queue) are lost.
- **Summary** (`i`): in a box, the name, the id, the creation, the tags and the limits; a stream shows `(stream, N partitions)` and its limits as message · ttl · partition.
- **Charts of the topic** (`g`): a screen headed `Topics › name · Charts`. On the left, the list of three indicators, each with its current value; beside it, the chart of the one under the cursor; `Enter` gives it the full screen.
  - **Messages:** visible and invisible.
  - **Flow** per second: in (published), out (delivered) and deleted (ack).
  - **Age** of the oldest in the queue and of the **three largest groups** (the noisy groups).
- A distributor has no queue: it has no queue charts and the keys that depend on one are refused with the reason.
- A stream has [its own charts](#charts-of-a-stream) and a [Partitions](#partitions-of-a-stream) screen.

![The flow chart of a queue in full screen: messages in, out and acknowledged per second](../diagrams/img/en-US/tui-queue-chart.png)

## Messages of a topic

`x` on the list (or *Read messages* and *Publish a message* of the menu) opens the screen `Topics › name · Messages`. At the top are the queue counters (visible, invisible, depth, the oldest); below, the table of what **you read** on this screen.

> **The API does not list the messages of a queue.** The table shows only what the interface read on request, and the counters at the top are the truth about the queue. **Opening the screen, choosing a topic or refreshing never reads the queue:** reading is *delivering* (it counts a delivery and makes the message invisible to other consumers), so it only happens when you ask.

- **Read** (`r`): opens a form with **how many messages** (default 10) and the **invisibility time** (default 30 s); `Enter` moves from one field to the next and sends on the last. Each reading **replaces the list** with what it brought (the first row is selected; if nothing came, the list is empty and a line says so). Rows from an earlier reading disappear, and a still-held message from them can no longer be acknowledged from here (the receipt was in the row): it goes back to the queue when the time runs out.
- **The table:** time, id, group, deliveries, state (`invisible 27s`, `visible again`, `deleted`), size and a snippet of the body.
- **Open a message** (`Enter`): a box with the state, the group, the type, the size, the deliveries, the time of reading and the body. While the hold lasts, the remaining seconds appear live and there are two actions: `v` **changes the invisibility time** (a form with 30 s; `0` gives the message back to the queue) and `d` (or `Del`, or `a`) **deletes** it (ack). When the time **runs out** with the message open, the box warns that the receipt no longer works and that the message **can no longer be changed or deleted from here** (the queue delivers it again), and those keys are dimmed. `Esc`, `Enter` or `q` close the box.
- **How the body is shown:** by default, **exactly as it was sent** (the original bytes may be needed). `f` shows it **formatted** when it is valid JSON (re-indented with two spaces) or simple YAML (maps and texts; lists and other YAML stay as sent); a body that is neither says so and is shown as sent. `b` shows the bytes **as base64** (lines of 76). Pressing the key in use goes back to *as sent*, and the border of the body names the way in use. Each row keeps the first 1 MiB of the body (256 KiB in a stream) for these views; a larger body says it was cut.
- **Reading a long body** (D399): `↑` `↓`, `PgUp` `PgDn`, `Home` `End` and the wheel scroll it, and the border says which lines are on the screen (`↑↓ 12–23 of 245`). `/` **finds a text in the body**: each key highlights every match, in any case, and goes to the first; `↑` `↓` while typing, or `n` and `N` after `Enter`, go to the next and the previous one. `Esc` while typing clears it. A message opened from a search of the list (`f`) is already on the text.
- **Publish** (`p`): the body is a **multi-line editor** (numbered lines; `Enter` breaks the line, arrows move, `↑` on the first line and `↓` on the last go to the neighboring field, a paste keeps the lines), the content type, the **Body is base64** box, the group id and the deduplication id (a FIFO queue uses both). With the box ticked, the typed text is read as base64 and what is sent is the **decoded bytes**; text that is not base64 is refused in the form. `Ctrl+s` sends, and the result (the message id, or the refusal) stays on a line under the table.
- **Acknowledge and give back:** `a` acknowledges (deletes) the selected message, `A` all that are still held, `v` gives the selected one back to the queue. The receipt is only good while the message is held.
- **Empty the queue** (`P`): asks for the topic name typed, says how many messages are lost and that **every node** will be told. At the end it shows how many were removed, or the failure `503 cluster.prune-incomplete` with the nodes that did not finish (repeating is safe). Messages published during the emptying are not covered.
- The keys are refused, with the reason, on a **distributor** and on a **dead-letter** queue (nothing is published to it) and when the token lacks the permission (`publish`, `consume` or `manage`).

### Messages of a stream

A stream **keeps** its records: reading one delivers nothing and moves nothing ([53-streams.md](53-streams.md)). So on a stream the screen **browses** the partitions without being asked, newest first:

![The messages of the clicks stream with analytics as the group of reference: the partitions with its lag in each one, the records newest first with the time they were published, their key and headers, and pending on the ones the group has not processed](../diagrams/img/en-US/tui-stream.png)

- **On the left, the partitions**, each with the records it keeps; `←` `→` choose one. On the right, its records, **the newest on top**. Opening the screen (`x`, *Read messages* of the menu, or `Enter` on a row of the [Partitions](#partitions-of-a-stream) screen) shows the last 100 records of the partition, read from `GET /topics/{topic}/messages?partition=&offset=` with the end the reading of `/partitions` gave.
- **Scrolling down reads the older records**, 100 at a time, when the cursor comes near the bottom, until the first record the partition keeps; `End` goes straight to the oldest and `Home` back to the newest. The view keeps at most 1000 rows and drops the far end.
- **Live** (`Space`): the screen opens **still**, on the records of that moment, so nothing moves while you scroll. `Space` goes to the newest and follows them: at each reading of the partitions (the interval of the chart history), what was appended comes in **on top**. On the top row the cursor follows the newest; lower down it stays on its record. `Space` again stops. The line above the table says the partition, its offsets and the ones shown, and the title of the table says whether it is live or still.
- **Publish** (`p`) opens *Publish a record*: the body (the same multi-line editor), the content type, the **Body is base64** box, the **key** (it picks the partition), the **partition** (`0` to partitions − 1; empty uses the key's) and the **headers**. The headers are a multi-line area, **one `name=value` per line** (`name: value` too; the first `=` or `:` separates the name, so the value may have `=`; blank lines and lines starting with `#` are skipped), with the count beside the label. As the server does, an empty name, a name starting with `taba.` (reserved) and a repeated name are refused, and the error names the line and puts the cursor on it. The result line says the partition and the offset the record took.
- **`r`** (read) reads the partition under the cursor again from its newest records, as the other topics read on `r`; **go to** (`/`) opens *Read a partition*: the **partition**, a **key** (it goes to the partition of the key, computed as the server does, murmur2 like Kafka's Java client, over the partition typed), **from** and how many (1 to 1000). **From** is an offset, `earliest`, `latest` or a **moment**: an RFC 3339 instant (`2026-12-07T14:05:00Z`), a date (its start, UTC), a time of today (`14:05`, UTC, as the rows show it) or a time ago (`15m`, `2h`, `1d`); a moment is read with `from=<instant>`, the first record published at it or after. Its records replace the rows (newest on top), the view is still there, and the cursor is on the record the read started at. A **key filters** the rows: only its records are shown, newest on top, and the older ones are read as in **Find**; a read without a key shows every record. Scrolling goes on from them, and after a read the form offers the same partition and the `nextOffset` (D346).
- **The table** shows, for each record, **the time it was published** (`publishedAt`, UTC; not the time it was read, D344), the **position** (`partition:offset`), the **key**, the number of headers and the state `kept`; opening a record shows the partition, the offset, the key, the headers, the full date of publication and the time it was read.
- **Find** (`f`) is a **filter** on a stream: a text looked for, in any case, in the key, the headers, the body, the id and the position. The rows become **only the records that have it** (newest on top), the view **stops following the end**, and the **older records are read** a page at a time until there are 50 rows below the cursor, up to 1000 records read per round and down to the first record kept. `n`, or `↓` on the last rows, reads further back. The title of the table says the text and how many records were read; the status line, how many have it. Another text starts over on the newest records; `←` `→` take the filter to the other partition. **`Esc`** (the footer shows *clear filter*), `Space`, `Home` or an empty text **end the filter**, and the next `Esc` closes the screen: every record again, from the newest (`Space` also follows them). On a **queue** it does not filter (the messages held stay in the list): it goes to the next row with the text, from the cursor down, `n` to the one after, and the rows that have it are highlighted (D346).
- **Group of reference** (`c`): a consumer group of the stream shown **as a reference**, one after the other in name order and then none. The line above the table says where it is in the partition (committed offset and lag), the list of partitions shows its **lag in each partition**, and each record shows `pending` (offset ≥ the committed offset: the group has not processed it) or `processed`. **Nothing is read as the group**: a member would take partitions from the real consumers and commit (D345). The groups are the ones of the last reading of `/partitions`.
- **Move a group** (`R`, `manage`): *Move a consumer group* asks for the group (the group of reference, or the first one) and **to**: `earliest`, `latest` or a moment move it in **every** partition; an offset (the one under the cursor is offered) moves it only in the **partition being browsed**. Then the **name of the group is typed** to confirm, as when emptying a queue, and `PUT /topics/{topic}/offsets` is sent. Its members lose their leases and read from the new position at their next read. The result line says where it is in each partition, the group becomes the group of reference and the partitions are read again (D347).
- Acknowledging, giving back, changing the invisibility and emptying (`a`, `A`, `v`, `P`) are refused with the reason: there is nothing to acknowledge.

## Partitions of a stream

`t` on the list (or *Partitions of the stream* of the menu) opens the screen `Topics › name · Partitions`, read from `GET /topics/{topic}/partitions` at the interval of the chart history. On a queue or a distributor the key is refused with the reason.

![The partitions of the clicks stream: primary, replicas, start, end and records kept of each partition, and the total lag of each consumer group with its committed offset and lag in the partition under the cursor](../diagrams/img/en-US/tui-stream-partitions.png)

- **The table**: one row per partition with the partition, the primary, the replicas, the start, the end and the records kept (end − start). Above it, a line with the number of partitions, the records kept and the consumer groups.
- **The consumer groups**: for each group, the **total lag** over all partitions (largest first) and the committed offset and the lag of the **partition under the cursor**. `↑ ↓` choose the partition and `Enter` reads its records ([Messages of a stream](#messages-of-a-stream)). Lag is the confirmed end minus the group's committed offset.
- **Each partition is read from its primary**, so this is not one node's view. A partition whose primary did not answer comes without offsets and groups: its row is marked (yellow, `—`) and a line under the table names it and warns that the totals are low.

### Charts of a stream

`g` on a stream opens its three charts, fed by the **same reading** of `/partitions` as the Partitions screen (a stream never reads the queue statistics):

![The charts of the clicks stream: the lag of the consumer groups, the records appended per second and the end of each partition](../diagrams/img/en-US/tui-stream-charts.png)

| Chart | What it shows |
|---|---|
| **Lag of the groups** | the **largest** lag, and one line per followed group (the total over the partitions): the largest when they appeared, at most three, as in the age chart of a queue |
| **Flow per second** | as in a queue, what comes in and what goes out: **in**, the records appended, and **out**, one line per group followed, with the records it processed (how much its committed offset moved). It is measured between two consecutive readings, counting only the partitions that answered in both; an offset that went back (a change of primary, a group that was moved) counts 0, never a negative rate, and a group moved forward counts as if it had processed what it skipped |
| **End of each partition** | one line per partition (at most 8 drawn), to see uneven partitions; the list shows the largest end |

- A reading in which a partition did not answer leaves a **gap** in its line, and the points are marked partial: the note under the chart says that some samples come from incomplete readings.
- The window, the freeze, the scale and the CSV export are those of every chart. The three are also in the strip under the [list of topics](#topics), where the last one shows only the largest end; `g` goes on from what the strip already sampled.

## Tokens

A table with name, id, permissions, prefixes and expiry; the **secret is never in the list**. An expired token appears in red and one that expires within 7 days, in yellow. `/` [filters](#the-filter) and `s` sorts (newest, oldest, name, id).

- **Create** (`n`): name, the permissions (`publish`, `consume`, `create`, `manage`, `admin`), prefixes and expiry. `admin` has no prefixes and only the root token can tick it. The expiry accepts empty or `none` (no deadline), `30d` `12h` `90m` (from now), a date (`2027-01-31`, start of the day in UTC) or an RFC 3339 instant.
- **The secret appears once**, in a popup: `c` copies it (OSC 52, if the terminal allows) and `s` writes it to `taba-token-<id>.txt` in the current folder (`0600` on Unix, never over an existing file). After 30 s, or when the window loses focus, it is hidden (dots), and `c` still copies it. Closing without copying or saving asks for a second `Esc`. It never goes to a log, an error or the footer notice.
- **Edit** (`e`): only the name and the expiry; permissions and prefixes appear locked with the reason (to change them, **clone**).
- **Clone** (`c`): opens *Create* already filled. In the secret popup, the box **Revoke the old one on close** (`r`) starts **unticked**.
- **Revoke** (`Del` or `x`): a confirmation that starts on **Cancel**; it applies on every node.
- Without the root token or `admin`, the tab explains the `403` and which token is in use, instead of showing an empty list; without authentication on the server, it says there are no tokens.

## Profiles

The list shows the profiles of `config.yml`, with the default (●) and the one in use. `Enter` opens the menu; `c` **connects**: the next calls go to the profile's server, the histories and the screens start over, and a reply still coming from the old server is discarded.

- **New** (`n`) and **edit** (`e`): name, `url`, `token-file`, `token`, `ca-file` and the default-profile box; the other fields of the profile (`output` and the timeouts) are kept as they are. `Ctrl+t` tests the values **not yet saved**.
- **Default** (`d`), **remove** (`Del` or `x`, with a confirmation on **Cancel**) and **test** (`t`, which does `GET /topics?limit=1`).
- Saving only changes `default` and `profiles` in the file: `ui` and `history` stay as they are. The file is rewritten whole and **comments made by hand are not preserved**.
- A token typed in the form goes to the file **as typed** (`config.yml` is not encrypted) and the screen never draws it (it shows as dots); the form recommends the `token-file`.
- The command `taba-cli profile`, with no subcommand, still opens the old profile screen ([20-cli.md](20-cli.md#profiles)); the Profiles tab replaces it.

## Gateways

The tab shows what each **gateway** ([39-gateway.md](39-gateway.md)) of each node is doing: the two AWS ports (SQS and SNS), AMQP and Kafka, each off by default. One row per **node and protocol**, read from `GET /nodes/{nodeId}/gateways` (one call per node, **per node**: a client connected to node A does not show up on node B).

![The Gateways tab on a four-node cluster with SQS, SNS, AMQP and Kafka on: one row per node and protocol with the state, the port, the connections, the requests and the errors](../diagrams/img/en-US/tui-gateways.png)

| Column | What it is |
|---|---|
| **Node** | the node that owns that port (the `*` marks the one in use); the id appears only on the first row of each node |
| **Protocol** | `SQS`, `SNS`, `AMQP` or `KAFKA` |
| **State** | `on` or `off`, which comes from the configuration of the node (`gateway.<protocol>.enabled`) |
| **Port** | the port the node is **listening on** (SQS and SNS share theirs); empty while the gateway is off |
| **Conn** | long connections open right now (AMQP and Kafka; SQS and SNS serve one call per connection) |
| **Req** | calls the gateway made to the client API |
| **Errors** | how many of those calls failed (red when it is not zero) |

- **`Enter`** on a row opens the full numbers of that protocol on that node: besides what the table shows, the connections **accepted** (total), **closed** and **refused**. `Esc`, `Enter` or `q` close it.
- **Off is not a failure.** A gateway that is off shows `off`, with no port and with zeros — it is a decision of the configuration, not a read that failed. A gateway that is on and was never used also shows zeros, and that is the truth.
- **A node that does not answer** is not read (the interface does not even call it) and is named **under the table**, as in the Cluster tab; one that stopped answering after having answered keeps the last numbers, with the incomplete-read seal.
- **The messages per protocol are not counted yet** (PRB-162): the route does not return `messagesIn`/`messagesOut`, and neither the table nor the charts invent zeros for them. The numbers of the same gateway on **another** node are others; adding them up is yours to do.
- The `taba.gateway.*` metrics of Prometheus and OTLP count the same ([13-observability.md](13-observability.md)), for whoever wants history and alerts.

### Charts of the flow

**`g`** on a row opens the charts of the **node that row belongs to**, one line per protocol (`SQS`, `SNS`, `AMQP`, `KAFKA`), each with its own marker and color in the legend:

| Chart | What it shows |
|---|---|
| **Connections** | the long connections open right now (AMQP and Kafka; SQS and SNS serve one call per connection) |
| **Requests per second** | the calls the gateway made to the client API, from two consecutive readings |
| **Errors per second** | how many of those calls failed, from two consecutive readings |

- The lines are the protocols **of that node**: a client connected to node A does not show up on node B. A protocol that is off is still a line, at zero.
- A counter that goes **down** is a node that restarted: the chart leaves a gap there and never draws a negative rate.
- The history is only what was **sampled since the charts were opened** (every 5 s, the same interval as the Cluster charts), and the note under the chart says how much was collected. For longer history and for alerts, use `GET /metrics`.
- The window, the freeze, the scale and the CSV export are the ones of every chart ([below](#charts-window-scale-and-export)); a node that never answered has nothing to chart, and `g` says so in the footer.
- The reading of the node can fail after having answered: the charts keep the last numbers, with the **incomplete read** seal on the line above them.

## Transactions

A transaction does several things together: **either all of them happen, or none does** ([55-transactions.md](55-transactions.md)). Using the interface without them does not change; `T`, on any tab, begins one.

### Put one together

1. **`T` begins it.** The box says what a transaction is and the steps; `Esc` closes the box and the transaction stays open, in a line under the tabs.
2. **Receive.** Open a queue (`2`, then `x`) and read with `r`. With a transaction open the form suggests holding the messages for 120 s, to give you time.
3. **Decide what to do with each one.** `a` acknowledges, `v` gives back, `D` sends to the dead-letter, `A` acknowledges all the others. Nothing is sent: the row shows what **will** happen. Another key replaces the first, and the same key takes the message out.
4. **Publish.** `p`, in as many topics as you want. The form has the box **In the transaction**, already ticked; clear it to publish at once, outside the transaction.
5. **`T` again, and `Enter`.** The review lists everything, and `Enter` commits it in one call. A box then says where each message went.

![The review of an open transaction: a message received to acknowledge and the publications, before the commit](../diagrams/img/en-US/tui-transaction-review.png)

![The transaction committed: its id and where each message went](../diagrams/img/en-US/tui-transaction-committed.png)

To **show in a class** that it is all or nothing: leave the queue of destination open in another terminal while you publish (nobody sees the message), commit (it appears), and then repeat letting the hold of a received message run out while another consumer takes it: the commit is aborted and nothing is published.

| What happens | What the interface does |
|---|---|
| **Aborted**: a message was no longer yours | The transaction stays open, with the item marked. `Del` takes it out and `Enter` sends the rest, as another transaction |
| **Refused**: a topic that does not exist, a permission | The same, and it does not count as a transaction |
| **No answer** | It is not known whether it was applied, so nothing in it can change: `Enter` repeats it with the same `id`, and nothing is done twice |
| **Still being applied** (`202`) | It is decided; the interface asks until it ends |
| The hold of a message is over | The line and the review say so. `e` holds for longer the ones that are still yours |

### The tab

![The Transactions tab: how many were committed and aborted, the chart per second and the last transactions of the cluster](../diagrams/img/en-US/tui-transactions.png)

`6` shows how many were committed and aborted since the nodes started, the two per second on a chart, and the last transactions of the cluster, whoever sent them: a program (`Taba`), RabbitMQ, Kafka or you. What is in progress is on top. **The list stays still**, as it was when you opened the tab: `r` reads it again, and `Space` follows the cluster live, until `Space` again.

`Enter` opens one and shows **what is in it**: what the state means, each message received and what was done to it, the consumer groups moved and where each publication went. In an aborted one, what would have been done, with the item that did not pass marked and why. `↑ ↓` go through the items. The body of the messages shows only in the ones of this session.

![An aborted transaction, open: the reason, the message received that did not pass, marked, and the publications that did not happen](../diagrams/img/en-US/tui-transaction-detail.png)

`f` opens one by its `id`, the one a program logged, and `/` [filters](#the-filter) the list. Without `admin` the tab has only the ones of this session, and `f` opens the ones your token sent.

### Limits

- The transaction being put together is **only in the memory of the interface**: quitting or switching profile loses it. Nothing was done, and the messages go back to their queues when their hold ends.
- There is one at a time.
- It does not move the offsets of a consumer group: use `POST /transactions` or a connector.
- The detail of a Kafka transaction has only what the list has: Kafka does not say what is in it.

## Charts: window, scale and export

They apply to the charts of the node, of the cluster, of the topic and of the gateways.

| Key | What it does |
|---|---|
| `+` · `-` | Larger · smaller window (1, 5, 15, 30 or 60 min, never above the retention) |
| `Space` | Freezes the chart (and resumes) |
| `z` | Automatic scale, or from zero |
| `e` | Exports the visible series as CSV: opens a popup with the file name (`taba-<node>-<series>.csv`, `taba-<topic>-charts.csv` or `taba-<node>-gateways.csv`) and **never writes over an existing file** |
| `Enter` · `Esc` | Full screen · leave it |

Each line has a name in the legend **and** its own marker, not just color. The title shows the current value. Rates come from counters: a counter that goes down (a restarted node) is a restart, never a negative rate. A partial reading (`partial`) is kept marked as such. The history is only what was sampled since the interface opened.

## Not built yet

| What | Situation |
|---|---|
| **Listening** to a queue (long polling with auto-ack) | Not done: today you only read on request (`r`). For a continuous loop use `taba-cli subscribe` |
| **Repeating** a publication *n* times | Not done: use `taba-cli publish --count` |
| **Sorting** the messages read, and the charts of the selection | Not done. Finding a text is done (`f`, [Messages of a stream](#messages-of-a-stream)) |
| The **Configuration** tab of a topic | Not done. The groups of a stream are in its [Partitions](#partitions-of-a-stream) screen; the noisy groups of a queue appear in the age chart |
| Reading a stream **as a consumer group** (leases, generation, commit) | Not done (D333, D345, PRB-160): the interface reads a partition from an offset and shows a group only as a reference (`c`); it can move a group (`R`). Use `taba-cli consume --consumer-group` |
| A header value **with a line break** | Not representable in the headers area, one header per line (PRB-159); use `taba-cli publish` |
| Filtering topics by **tag** and by **condition** | Not done; only the name |
| Mouse click; a narrow layout designed for under 80 columns | Only the mouse wheel; under 80 columns some hints are cut off |
| **Starting** or **killing** the process of a node | Out of scope: it belongs to the orchestrator |

## Common problems

| Symptom | Cause and way out |
|---|---|
| `taba-cli tui` prints the help and exits with `2` | There is no terminal (input or output redirected); run it on a terminal |
| "I need at least 60 columns by 16 lines" | Enlarge the window; the screen comes back by itself |
| The Cluster tab only lists the nodes and asks for the root token | The profile's token is neither `admin` nor root; use `o` for another profile |
| A key appears dimmed with a reason on the line below | The token lacks the permission, the node is not in a state that accepts the action |
| Strange symbols instead of icons and bars | `TABA_CLI_ASCII=1` |
| No colors | `NO_COLOR` is set |
| "incomplete: node X did not answer" | A node did not answer in 5 s; the numbers are those of the other nodes |
| `D` says that only a transaction sends to the dead-letter | `T` begins one |
| The open message says it can no longer be changed | The invisibility time ran out; read again (`r`) |
| Timeouts and network failures | The footer shows `stale` and the time of the last good data; the interface tries again by itself |

## Sources and evidence

- Code: `connectors/rust/cli/src/tui` (one module per folder, with `tests.rs` beside it), `src/commands/tui.rs`, `src/settings` and the language catalogs in `connectors/rust/cli/locales/{en-US,pt-BR}.yml` (a test checks that both have the same keys).
- Tests: `cargo test -p taba-cli` (unit tests of the core, screen snapshots at 80×24 and 120×40 in both languages in `tests/snapshots/`, `tests/commands.rs`, `tests/packaging.rs` and, optionally, `tests/live_node.rs` against a real node with `TABA_LIVE_URL`). The images are of the interface on a real terminal, against a four-node cluster on Compose (`doc/diagrams/scripts/capture-tui.sh`): the script puts a transaction together, reviews and commits it. Not everything the interface does was exercised that way.
- The permissions: [14-security.md](14-security.md). The routes: [16-client-api.md](16-client-api.md) and [17-operations-api.md](17-operations-api.md). The commands and the profiles: [20-cli.md](20-cli.md).
