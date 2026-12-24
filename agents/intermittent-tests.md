# Intermittent tests and known issues

> Moved from [AGENTS.md](../AGENTS.md), which keeps the rules every task needs. Paths and commands are relative to the repository root.

A test that fails only sometimes (usually on the slow CI runners) is recorded in the known issues, in both languages, in the same change. The index is **36** ([doc/en-US/36-known-issues.md](../doc/en-US/36-known-issues.md) / [doc/pt-BR/36-problemas-conhecidos.md](../doc/pt-BR/36-problemas-conhecidos.md)): the table of the open issues, where the open and the fixed are, and the pattern every section follows. The sections live in two files per language: **36a** holds the open ones (`Open` or `Reopened`: [doc/en-US/36a-known-issues.md](../doc/en-US/36a-known-issues.md) / [doc/pt-BR/36a-problemas-conhecidos.md](../doc/pt-BR/36a-problemas-conhecidos.md)) and **36f** the fixed ones, kept as history and for when one comes back ([doc/en-US/36f-known-issues.md](../doc/en-US/36f-known-issues.md) / [doc/pt-BR/36f-problemas-conhecidos.md](../doc/pt-BR/36f-problemas-conhecidos.md)).

- **One section per test or issue, with a code and a title.** The title starts with the next free code `KI-NNN` (`## KI-029: A ...`), the one after the highest of **both** files; codes are never reused, and a reopened issue keeps its code. Right after the title: the **status** (`Open`, `Fixed` or `Reopened`), the date **found** and the date **fixed**; then the fields (test, symptom, cause, next step or fix, verification) and a **History** table (date, event) with every occurrence and attempt, following the pattern written in 36. The table of the open issues is in 36 and the one of the fixed issues at the top of 36f; each is kept in sync with its sections.
- **Sections are never deleted; they move between the two files.** A new issue goes to 36a (one found and fixed in the same change goes straight to 36f). When fixed, set the status to `Fixed`, fill the fixed date, add the history row (what changed and how it was verified) and **move the section from 36a to 36f, and its row from the table of 36 to the one of 36f**. If the problem **comes back**, do not open a new section: move it back to 36a, set the status to `Reopened`, clear the fixed date and add the history row for the new occurrence; when it is solved again, add another row, set `Fixed` again with the new date and move it to 36f (the row goes with it each time). Links to a section point to the file it is in at the time (`36a-known-issues.md#ki-...` or `36f-known-issues.md#ki-...`): moving a section updates them.
- **Ignoring a test (`#[ignore = "..."]`)** is a last resort: it needs a section in the known issues first, and the reason points to it. Removing the `#[ignore]` goes in the same change as the fix and its verification (repeated runs under parallel load, noting how many).
- Do not hide an intermittent failure by raising a timeout or retrying without understanding the cause; if the cause is not identified, say so in the section ("Cause: not identified") and record the next step.

### A test that goes silent: locks taken twice and lock-order inversions

Lesson of [KI-006, a channel accept that locked the peers twice](../doc/en-US/36f-known-issues.md#ki-006-a-channel-accept-that-locked-the-peers-twice) (2026-10-26): a `std::sync::Mutex` is not reentrant, a guard lives until the end of its block, and the guard of a **temporary in the scrutinee of a `match`, `if let`, `while let` or `for`** lives until the end of the whole block. Calling, inside it, anything that locks the same `Mutex` blocks the thread on itself, with no error and no log.

**How to recognise it**

- A test (or a CI job) that stays at "has been running for over 60 seconds" and the **log stops** at some point, not even a timeout that should log (`drain.timeout`, `waited 30 s`, a call timeout). Waiting prints something; a stuck runtime prints nothing.
- It passes alone and in sequence, and hangs rarely and **only under load** (slow runner, several test processes at once). The last test of a binary hanging alone is typical: the others finished and none of them was disturbing it.
- On the `current_thread` runtime of `#[tokio::test]`, one blocked lock stops the timers too, so the test never fails by itself. On the production runtime it loses a worker and holds the lock for good: the node stays alive and stops answering the cluster.
- The tests involved cut and restore the network (`isolate`/`restore`, `partition`/`heal`), drain nodes, or open channels at the same time as a membership change: the paths where an event arrives for something the node does not have yet.

**What to do (in this order)**

1. Do not raise the timeout. Run **`docker/hang-hunt.sh <test-file> [test name filter...]`** (needs Docker, about 6 minutes the first time). In a Linux container it starts the test binary in 8 processes at once, round after round, **with the detailed node logs on** (`TABA_TEST_LOG`, which only this script and the runs where you set it turn on; CI stays quiet), and stops at the first problem: a failing run keeps its log, and a run still going after 70 s is a hang whose **stack of every thread** is taken with `gdb` before it is killed. Everything goes to `target/hang-hunt/` (`run_*.log`, `stack_*.txt`, `progress.txt`). `ROUNDS`, `PAR`, `HANG_AFTER` and the others are in the header of the script.
2. Read where the log in `run_*.log` ends (a `drain started` with nothing after it, a channel that went down and never came back) and then the stack: a frame of our own function under `Mutex::lock` is a lock taken twice; two threads in each other's locks is an inversion. By hand, without the script: `TABA_TEST_LOG='taba_node=trace,hyper=warn,hyper_util=warn'` with `-- --nocapture`, and `gdb -p <pid> -batch -ex "thread apply all bt 40"` in a container started with `--cap-add=SYS_PTRACE` ([doc/en-US/25-testing.md](../doc/en-US/25-testing.md#investigating-a-test-that-hangs-or-fails-only-sometimes)).
3. Do not leave the detailed logs on in the repository's normal runs or in CI: they exist to investigate, and they would bury the failures the next time.
4. Fix it by taking the value out first (`let known = self.lock().get(k).cloned();` then `match known`) or by releasing the guard (`drop`, a smaller block) before the call. Two locks are always taken in the same order (peers map, then the peer's state; tables lock, then the peer's lock never the other way).
5. Add a test that **fails without the fix and does not hang**: run the call on its own `std::thread` and wait with `recv_timeout`, as in `tests/channel.rs::a_channel_from_a_node_the_peers_do_not_know_yet_is_refused_without_blocking_the_node`. Repeat the run that used to hang under the same load and write down how many runs passed.
6. Record it in the known issues, in both languages (cause, how it was found, fix, test, verification), and add what it taught to the "Lessons learned" of 36a.

**Look for the same mistake elsewhere** (do this after every fix of this kind, and when you add code that locks):

- `cargo clippy --all-targets -- -D warnings`: `clippy::significant_drop_in_scrutinee` is on for the workspace (D179) and finds a guard in a scrutinee. For a wider net, `cargo clippy --all-targets -- -W clippy::significant_drop_tightening` lists guards held longer than needed.
- Free helper functions that return a guard (`lock(&self.x)` in `cluster/backup` and `cluster/sync`) are not found by a text search for `.lock()`; the lint finds them.
- A guard bound with `let guard = …;` and kept while calling a method of the same type that locks the same `Mutex` (directly or through another method): the lint does not find it, review it by hand. In `Channels` the maps are `peers` (`Channels::lock`) and each peer's state (`Peer::lock`).
- A guard held across a call that takes **another** lock: write down the order and check that no other path takes them the other way (the 2026-10-18 inversion, `build_batch` against `ready_peers`).
- A guard held across a call to a closure or a hook (`on_down`, `disk_probe`): the closure may call back into the type.
- A guard held across an `.await` is already caught by `clippy::await_holding_lock`.

### A test that waits 30 s for something that never arrives: lost deliveries

Lesson of [KI-007, a definition offered to a node that was still joining](../doc/en-US/36f-known-issues.md#ki-007-a-definition-offered-to-a-node-that-was-still-joining) (2026-10-26). Unlike a silent test, the node is alive and the log keeps moving: the test ends with `waited 30 s for: <state>` and one node simply never got something that the others have.

**How to recognise it**

- `waited 30 s` (or any timeout) on a check of **one or all nodes** having a definition, a membership change, a state, a message; passes alone, fails about 1 time in 100 or more under load, and on the slower runner (arm64).
- The tests are of **joins at the same time** (cold start, several nodes returning together, a node joining while another one offers or changes something): the paths where a node is in the table but is not yet a peer of the channel, or is still synchronizing.
- The state is delivered through a **frame of the channel** (`broadcast`, `announce_*`, `relay`) and nothing else. A frame only reaches the peers that exist at that instant, and a node that registers a few milliseconds later never gets it.

**What to do**

1. Run `docker/hang-hunt.sh <test-file> [filter...]` (above) until it keeps a failing run. A failure, not only a hang, stops it and keeps the log.
2. If the log has no line about the suspect path, add temporary `tracing::info!` lines with a word to search (`HUNT`) at each step (what is offered, to whom it is sent, what each node learns and with which version), run the hunt again, **remove the lines** (`git checkout -- <files>`; check with `grep -rn HUNT crates`) and keep the captured log under `target/`.
3. Put the events of the failing cluster in order (the node ids tell the clusters apart when two tests share the log): who sent, to whom, who was in the list of peers, who registered in the table and when. A `broadcast` whose `peers` list lacks a node that registered a few milliseconds later is the signature.
4. The fix is a **second delivery path** for whoever is not there yet, the same that a change decided by an owner has: a `definition-apply` to every member of the table (`spread`), which a synchronizing node records with the events; never the lock of the key held while the others are called (two nodes doing the same would wait for each other).
5. A test that fails without the fix (here, the `definition-apply` calls of the in-memory network) and the same hunt with the fix, noting how many runs passed.

**Look for the same mistake elsewhere:** every caller of `Signals::announce_*`, `Channels::broadcast` and `Definitions::relay` that is the **only** way a new state reaches the cluster. Checked on 2026-10-26: `coordinate` and the heir (`handle_apply` with `relay`) also spread; `offer` did not (fixed); the node states (`announce_draining`, `announce_active`, `announce_failed`) are repeated by the heartbeat; the membership has its own two-phase commit. A new `announce_*` needs the same answer: which second path covers a node that is not a peer yet.
