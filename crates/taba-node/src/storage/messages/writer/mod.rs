//! The write queue of each topic database (D192): the hot writes (publish, deliver, ack and the pairs of the `expiry`
//! table) go into a queue, and the first call that waits becomes the **leader**: it takes everything in the queue,
//! writes it in a single transaction and wakes the others (group commit). Whoever arrives while it writes waits for the
//! next round, which takes what piled up in the meantime. There is no fixed thread: whoever waits is whoever writes.
//!
//! **Reading what was not written yet:** each `id` with a write in the queue has its last form in a map (the whole row,
//! only the metadata, or "removed"), and each `id` with an `expiry` pair in the queue, its last pair (or "deleted").
//! The reads by `id` look there before the database. The pages and the nearest `expiry` do not wait for the queue: they
//! read the database in a snapshot taken with the queue stopped ([`TopicDisk::read_pending`]) and apply what is pending
//! on top. The other reads by range (counts, age, blocks) wait for the queue to drain.
//!
//! **Writes detached from the caller:** [`Written::detach`] hands the writes of a scope to a background thread
//! (`taba-flush`) that waits for the commit and logs a failure; the caller answers without waiting. Only the delivery
//! uses it (D193): losing a delivery's counter in a process crash gives the message back with the counter it had
//! before.
//!
//! **Deferred scope:** inside [`MessageStore::deferred`](super::MessageStore::deferred) the writes only go into the
//! queue and the wait comes later: the engine releases the topic lock before waiting for the commit, and other calls of
//! the same topic join the same commit.
//!
//! **Reads and checkpoint off the write connection:** the reads use read-only connections (the WAL lets reads run in
//! parallel with the write), and the checkpoint runs on a background thread with its own connection, called by the
//! leader every [`CHECKPOINT_BYTES`] written.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::ops::Bound;
use std::sync::atomic::Ordering;
use std::sync::{Arc, MutexGuard};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use super::excluded::RECORD_FROM_ROW;
use super::{MessageMeta, Scope, TopicDisk, to_io};

/// How much is written (estimated from the bodies and a fixed cost per operation) between two background checkpoints.
const CHECKPOINT_BYTES: u64 = 32 * 1024 * 1024;
/// The estimated fixed cost of each operation in the WAL (row, indexes).
const OP_BYTES: u64 = 256;
/// Read-only connections kept per topic; the extra ones close when they come back.
const READERS_KEPT: usize = 8;
/// The page cache of each read connection (negative form of `PRAGMA cache_size`, KiB): 8 MB.
const READER_CACHE_KIB: i64 = -8 * 1024;
/// How many sequences behind the last round the queue remembers failures, for whoever is still going to wait for them.
const FAILURES_KEPT: u64 = 1 << 20;

/// A write in the queue.
#[derive(Debug)]
pub(super) enum Op {
    /// The whole message: the row and the body.
    Put { meta: MessageMeta, body: Arc<[u8]> },
    /// The fields a delivery changes: counter, deadline and `receiptToken`.
    Delivery(MessageMeta),
    /// The row and the body go; with `excluded_at`, the exclusion goes to the log in the same transaction.
    Remove {
        id: String,
        excluded_at: Option<u64>,
    },
    /// The pairs of the `expiry` table, in order: `true` writes, `false` deletes.
    Expiry(Vec<(bool, u64, String)>),
    /// A piece of the cleanup of the excluded log: up to `TRIM_CHUNK` rows with an instant before `before_ms`. It goes
    /// through the queue to take its turn among the publishes: taking the connection directly, the cleanup took it
    /// again before the writer (the `Mutex` is not fair) and the publishes waited for the whole cleanup (PRB-090).
    TrimExcluded { before_ms: i64 },
}

/// What a read by `id` sees of a write that is still in the queue.
#[derive(Debug, Clone)]
pub(super) enum Pending {
    Row {
        meta: MessageMeta,
        body: Arc<[u8]>,
    },
    /// Only the metadata changed: the body is the one in the database.
    Meta(MessageMeta),
    Gone,
}

#[derive(Debug, Default)]
pub(super) struct Queue {
    ops: Vec<(u64, Op)>,
    /// The last sequence given.
    next: u64,
    /// The last sequence that already went through a round (written or failed).
    done: u64,
    /// A leader is writing.
    writing: bool,
    /// The failures of the last rounds: `(sequence, error)`.
    failures: VecDeque<(u64, io::Error)>,
    /// The last form of each `id` with a write in the queue: `(sequence, form)`, in `id` order (the pages read by
    /// range).
    overlay: BTreeMap<String, (u64, Pending)>,
    /// The last `expiry` pair of each `id` with a pair in the queue: `(sequence, deadline)`, `None` when it was
    /// deleted.
    expiry: BTreeMap<String, (u64, Option<u64>)>,
    /// The detached writes ([`Written::detach`]) the background thread is still going to wait for.
    detached: Vec<u64>,
    /// What was written since the last checkpoint.
    since_checkpoint: u64,
}

/// What is in the queue in a range of `id`, copied at the instant the read took the database snapshot.
#[derive(Debug, Default)]
pub(super) struct PendingView {
    pub(super) rows: BTreeMap<String, Pending>,
    /// The `expiry` pair of each `id` with a pair in the queue: `Some(deadline)` written, `None` deleted.
    pub(super) expiry: BTreeMap<String, Option<u64>>,
    /// With a capped copy ([`TopicDisk::read_pending`]), the last `id` copied when the queue had more beyond it: the
    /// copy is only valid up to it (inclusive), and the reader does not go past it.
    pub(super) edge: Option<String>,
}

impl PendingView {
    pub(super) fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.expiry.is_empty()
    }
}

impl Queue {
    fn failure_of(&self, seqs: &[u64]) -> Option<io::Error> {
        self.failures
            .iter()
            .find(|(seq, _)| seqs.contains(seq))
            .map(|(_, e)| copy_error(e))
    }
}

/// A copy of the error that keeps the SQLite code (`storage::is_fatal` looks at it).
fn copy_error(e: &io::Error) -> io::Error {
    match e
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rusqlite::Error>())
    {
        Some(rusqlite::Error::SqliteFailure(code, message)) => {
            to_io(rusqlite::Error::SqliteFailure(*code, message.clone()))
        }
        _ => io::Error::new(e.kind(), e.to_string()),
    }
}

/// The first `n` `id`s of `map` in the range, in the direction of the read.
fn first_in<'a, V>(
    map: &'a BTreeMap<String, V>,
    range: (Bound<&str>, Bound<&str>),
    desc: bool,
    n: usize,
) -> Vec<(&'a String, &'a V)> {
    let entries = map.range::<str, _>(range);
    if desc {
        entries.rev().take(n).collect()
    } else {
        entries.take(n).collect()
    }
}

/// The writes in a database's queue above which [`Written::detach_unless_full`] waits for the commit instead of letting
/// it go.
const DETACH_MAX_QUEUED: usize = 8192;

/// The write sequences of a deferred scope, per database.
type Tickets = Vec<(Arc<TopicDisk>, Vec<u64>)>;

thread_local! {
    /// The writes made inside a deferred scope of this thread, per database: `None` outside a scope.
    static DEFERRED: RefCell<Option<Tickets>> = const { RefCell::new(None) };
}

/// The writes of a deferred scope that may still be in the queue: [`wait`](Self::wait) waits for their commit. Dropped
/// without waiting, it waits all the same (and only logs an error).
#[derive(Debug, Default)]
#[must_use = "the writes are only guaranteed after wait()"]
pub struct Written(Tickets);

impl Written {
    pub fn wait(mut self) -> io::Result<()> {
        let mut first_error = None;
        for (disk, seqs) in std::mem::take(&mut self.0) {
            if let Err(e) = disk.wait(&seqs) {
                first_error.get_or_insert(e);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    /// Does not wait: a background thread waits for the commit and logs a failure (see the top of the module).
    pub fn detach(mut self) {
        for (disk, seqs) in std::mem::take(&mut self.0) {
            disk.flush_later(seqs);
        }
    }

    /// Like [`detach`](Self::detach), but waits for the commit on the database whose queue went past
    /// [`DETACH_MAX_QUEUED`] writes: whoever writes faster than the disk takes them waits for its turn, and the queue
    /// (with the bodies) does not grow without limit.
    pub fn detach_unless_full(mut self) -> io::Result<()> {
        let mut first_error = None;
        for (disk, seqs) in std::mem::take(&mut self.0) {
            if disk.queue().ops.len() > DETACH_MAX_QUEUED {
                if let Err(e) = disk.wait(&seqs) {
                    first_error.get_or_insert(e);
                }
            } else {
                disk.flush_later(seqs);
            }
        }
        first_error.map_or(Ok(()), Err)
    }
}

impl Drop for Written {
    fn drop(&mut self) {
        for (disk, seqs) in std::mem::take(&mut self.0) {
            if let Err(e) = disk.wait(&seqs) {
                tracing::error!(error = %e, "failed to write a deferred batch of the topic");
            }
        }
    }
}

/// Runs `work` in a deferred scope (see the top of the module). Inside another scope, `work` just runs: the writes join
/// the outer one.
pub(super) fn deferred<R>(work: impl FnOnce() -> R) -> (R, Written) {
    if DEFERRED.with(|d| d.borrow().is_some()) {
        return (work(), Written::default());
    }
    /// Closes the scope even if `work` panics (and waits for what was left in the queue).
    struct Close;
    impl Drop for Close {
        fn drop(&mut self) {
            if let Some(left) = DEFERRED.with(|d| d.borrow_mut().take()) {
                drop(Written(left));
            }
        }
    }
    DEFERRED.with(|d| *d.borrow_mut() = Some(Vec::new()));
    let close = Close;
    let result = work();
    let written = Written(DEFERRED.with(|d| d.borrow_mut().take()).unwrap_or_default());
    drop(close);
    (result, written)
}

impl TopicDisk {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Puts the write in the queue and, outside a deferred scope, waits for its commit.
    pub(super) fn submit(self: &Arc<Self>, op: Op) -> io::Result<()> {
        let seq = self.enqueue(op);
        let deferred = DEFERRED.with(|d| {
            let mut d = d.borrow_mut();
            let Some(list) = d.as_mut() else {
                return false;
            };
            match list.iter_mut().find(|(disk, _)| Arc::ptr_eq(disk, self)) {
                Some((_, seqs)) => seqs.push(seq),
                None => list.push((self.clone(), vec![seq])),
            }
            true
        });
        if deferred { Ok(()) } else { self.wait(&[seq]) }
    }

    fn enqueue(&self, op: Op) -> u64 {
        let mut queue = self.queue();
        queue.next += 1;
        let seq = queue.next;
        let pending = match &op {
            Op::Put { meta, body } => Some((
                meta.id.clone(),
                Pending::Row {
                    meta: meta.clone(),
                    body: body.clone(),
                },
            )),
            Op::Delivery(meta) => {
                let pending = match queue.overlay.get(&meta.id) {
                    Some((_, Pending::Row { body, .. })) => Pending::Row {
                        meta: meta.clone(),
                        body: body.clone(),
                    },
                    // A change to a row that is already gone changes nothing.
                    Some((_, Pending::Gone)) => Pending::Gone,
                    _ => Pending::Meta(meta.clone()),
                };
                Some((meta.id.clone(), pending))
            }
            Op::Remove { id, .. } => Some((id.clone(), Pending::Gone)),
            Op::Expiry(pairs) => {
                for (put, until, id) in pairs {
                    if *put {
                        queue.expiry.insert(id.clone(), (seq, Some(*until)));
                    } else if queue
                        .expiry
                        .get(id)
                        .is_none_or(|(_, last)| *last == Some(*until))
                    {
                        // Deleting an old pair after writing the new one does not delete the new one.
                        queue.expiry.insert(id.clone(), (seq, None));
                    }
                }
                None
            }
            Op::TrimExcluded { .. } => None,
        };
        if let Some((id, pending)) = pending {
            queue.overlay.insert(id, (seq, pending));
        }
        queue.ops.push((seq, op));
        seq
    }

    /// The form of `id` that is still in the queue, if any.
    pub(super) fn pending(&self, id: &str) -> Option<Pending> {
        let queue = self.queue();
        if queue.overlay.is_empty() {
            return None;
        }
        queue.overlay.get(id).map(|(_, pending)| pending.clone())
    }

    /// The `expiry` pair of `id` that is still in the queue: `Some(Some(deadline))` written, `Some(None)` deleted.
    pub(super) fn pending_expiry(&self, id: &str) -> Option<Option<u64>> {
        let queue = self.queue();
        queue.expiry.get(id).map(|(_, until)| *until)
    }

    /// Reads with a read-only connection without waiting for the queue: with the queue stopped, it takes the database
    /// snapshot and copies what is pending in the `(low, high)` range of `id`. The database is never ahead of the copy
    /// for an `id` that is in it (nothing enters the queue between the two), and `work` applies the copy on top of what
    /// it reads.
    ///
    /// With `cap`, it copies only the first `cap` `id`s of each map in the direction of the read (from `low` up, or
    /// from `high` down with `desc`), and [`PendingView::edge`] says how far the copy is valid: a page reads few rows,
    /// and copying the whole queue at every page was the largest cost of consuming with the backlog on disk.
    pub(super) fn read_pending<R>(
        &self,
        (low, high): (Bound<&str>, Bound<&str>),
        desc: bool,
        cap: Option<usize>,
        work: impl FnOnce(&Connection, &PendingView) -> rusqlite::Result<R>,
    ) -> io::Result<R> {
        self.read(|conn| {
            let queue = self.queue();
            if queue.overlay.is_empty() && queue.expiry.is_empty() {
                drop(queue);
                return work(conn, &PendingView::default());
            }
            conn.execute_batch("BEGIN")?;
            /// Closes the read transaction on any exit.
            struct End<'c>(&'c Connection);
            impl Drop for End<'_> {
                fn drop(&mut self) {
                    let _ = self.0.execute_batch("COMMIT");
                }
            }
            let _end = End(conn);
            // The first read of the transaction takes the WAL snapshot.
            conn.query_row("SELECT 1 FROM sqlite_master LIMIT 1", [], |_| Ok(()))
                .optional()?;
            let range = (low, high);
            let take = cap.map_or(usize::MAX, |cap| cap.max(1));
            let rows = first_in(&queue.overlay, range, desc, take.saturating_add(1));
            let expiry = first_in(&queue.expiry, range, desc, take.saturating_add(1));
            // The edge is the last `id` copied from the map that runs out first, in the direction of the read.
            let edge = [
                (rows.len() > take).then(|| rows[take - 1].0),
                (expiry.len() > take).then(|| expiry[take - 1].0),
            ]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .reduce(|a, b| if desc == (a > b) { a } else { b });
            let within =
                |id: &str| edge.is_none_or(|edge| if desc { id >= edge } else { id <= edge });
            let view = PendingView {
                rows: rows
                    .into_iter()
                    .filter(|(id, _)| within(id))
                    .map(|(id, (_, pending))| (id.clone(), pending.clone()))
                    .collect(),
                expiry: expiry
                    .into_iter()
                    .filter(|(id, _)| within(id))
                    .map(|(id, (_, until))| (id.clone(), *until))
                    .collect(),
                edge: edge.map(str::to_owned),
            };
            drop(queue);
            work(conn, &view)
        })
    }

    /// Hands the writes `seqs` to the background thread that waits for their commit ([`Written::detach`]).
    fn flush_later(self: &Arc<Self>, seqs: Vec<u64>) {
        self.queue().detached.extend(seqs);
        if self.flushing.swap(true, Ordering::AcqRel) {
            return;
        }
        let disk = self.clone();
        let spawned = std::thread::Builder::new()
            .name("taba-flush".into())
            .spawn(move || disk.flush_detached());
        if spawned.is_err() {
            // With no thread, the caller waits.
            self.flushing.store(false, Ordering::Release);
            let seqs = std::mem::take(&mut self.queue().detached);
            if let Err(e) = self.wait(&seqs) {
                tracing::error!(error = %e, "failed to write a delivery to the topic database");
            }
        }
    }

    fn flush_detached(self: &Arc<Self>) {
        loop {
            let seqs = std::mem::take(&mut self.queue().detached);
            if seqs.is_empty() {
                self.flushing.store(false, Ordering::Release);
                // Whoever detached writes between the copy and the mark did not find the thread: it goes on.
                if self.queue().detached.is_empty() || self.flushing.swap(true, Ordering::AcqRel) {
                    return;
                }
                continue;
            }
            if let Err(e) = self.wait(&seqs) {
                tracing::error!(error = %e, "failed to write a delivery to the topic database");
            }
        }
    }

    /// Waits for everything in the queue so far to reach the database (written or failed). For the reads by range and
    /// for the writes that do not go through the queue.
    pub(super) fn flush(self: &Arc<Self>) {
        let last = {
            let queue = self.queue();
            if queue.ops.is_empty() && !queue.writing {
                return;
            }
            queue.next
        };
        let _ = self.wait_until(last, &[]);
    }

    /// Waits for the writes `seqs` to reach the database; the error is the one of the first that failed.
    pub(super) fn wait(self: &Arc<Self>, seqs: &[u64]) -> io::Result<()> {
        match seqs.iter().max() {
            Some(&last) => self.wait_until(last, seqs),
            None => Ok(()),
        }
    }

    fn wait_until(self: &Arc<Self>, last: u64, seqs: &[u64]) -> io::Result<()> {
        let mut queue = self.queue();
        loop {
            if queue.done >= last {
                return queue.failure_of(seqs).map_or(Ok(()), Err);
            }
            if queue.writing {
                queue = self.turn.wait(queue).unwrap_or_else(|e| e.into_inner());
                continue;
            }
            queue.writing = true;
            let ops = std::mem::take(&mut queue.ops);
            drop(queue);
            let round = Round {
                disk: self,
                seqs: ops.iter().map(|(seq, _)| *seq).collect(),
            };
            let outcome = self.write(ops);
            queue = round.finish(outcome);
        }
    }

    /// Writes a round in one transaction. Returns the last sequence, the failures and how much was written.
    fn write(&self, ops: Vec<(u64, Op)>) -> Outcome {
        let last = ops.last().map_or(0, |(seq, _)| *seq);
        let mut outcome = Outcome {
            last,
            failures: Vec::new(),
            bytes: 0,
            legacy: Vec::new(),
        };
        let mut conn = self.conn();
        let mut open = conn.execute_batch("BEGIN").is_ok();
        // The sequences written since the last BEGIN: if the transaction fails, they all fail.
        let mut in_tx: Vec<u64> = Vec::new();
        for (seq, op) in ops {
            outcome.bytes += OP_BYTES
                + match &op {
                    Op::Put { body, .. } => body.len() as u64,
                    _ => 0,
                };
            if let Op::Remove { id, .. } = &op
                && self.legacy_files
            {
                outcome.legacy.push(id.clone());
            }
            match self.apply(&mut conn, op) {
                Ok(()) => in_tx.push(seq),
                Err(e) => {
                    // A disk error can undo the whole transaction: what was in it failed too.
                    if open && conn.is_autocommit() {
                        for done in in_tx.drain(..) {
                            outcome.failures.push((done, copy_error(&e)));
                        }
                        open = conn.execute_batch("BEGIN").is_ok();
                    }
                    outcome.failures.push((seq, e));
                }
            }
            if !open {
                in_tx.clear();
            }
        }
        if open && let Err(e) = conn.execute_batch("COMMIT") {
            let e = to_io(e);
            let _ = conn.execute_batch("ROLLBACK");
            for seq in in_tx {
                outcome.failures.push((seq, copy_error(&e)));
            }
            outcome.legacy.clear();
        }
        outcome
    }

    fn apply(&self, conn: &mut Connection, op: Op) -> io::Result<()> {
        match op {
            Op::Put { meta, body } => self.insert_row(conn, &meta, &body),
            Op::Delivery(meta) => conn
                .prepare_cached(
                    "UPDATE messages SET delivery_count = ?2, invisible_until = ?3, \
                     receipt_token = ?4 WHERE id = ?1",
                )
                .and_then(|mut stmt| {
                    stmt.execute(params![
                        meta.id,
                        meta.delivery_count,
                        meta.invisible_until_ms as i64,
                        meta.receipt_token
                    ])
                })
                .map(|_| ())
                .map_err(to_io),
            Op::Remove { id, excluded_at } => {
                let tx = Scope::begin(conn).map_err(to_io)?;
                if let Some(at_ms) = excluded_at {
                    tx.prepare_cached(RECORD_FROM_ROW)
                        .and_then(|mut stmt| stmt.execute(params![id, at_ms as i64]))
                        .map_err(to_io)?;
                }
                tx.prepare_cached("DELETE FROM messages WHERE id = ?1")
                    .and_then(|mut stmt| stmt.execute(params![id]))
                    .map_err(to_io)?;
                self.drop_body(&tx, &id)?;
                tx.commit().map_err(to_io)
            }
            Op::Expiry(ops) => {
                if ops.iter().any(|(put, _, _)| *put) {
                    self.may_hold_expiry.store(true, Ordering::SeqCst);
                }
                let tx = Scope::begin(conn).map_err(to_io)?;
                for (put, until, id) in ops {
                    let sql = if put {
                        "INSERT OR REPLACE INTO expiry (invisible_until, id) VALUES (?1, ?2)"
                    } else {
                        "DELETE FROM expiry WHERE invisible_until = ?1 AND id = ?2"
                    };
                    tx.prepare_cached(sql)
                        .and_then(|mut stmt| stmt.execute(params![until as i64, id]))
                        .map_err(to_io)?;
                }
                tx.commit().map_err(to_io)
            }
            Op::TrimExcluded { before_ms } => conn
                .prepare_cached(
                    "DELETE FROM excluded WHERE id IN \
                     (SELECT id FROM excluded WHERE at_ms < ?1 LIMIT ?2)",
                )
                .and_then(|mut stmt| stmt.execute(params![before_ms, super::excluded::TRIM_CHUNK]))
                .map(|_| ())
                .map_err(to_io),
        }
    }

    /// Reads with a read-only connection (one of the topic's pool, or a new one).
    pub(super) fn read<R>(
        &self,
        work: impl FnOnce(&Connection) -> rusqlite::Result<R>,
    ) -> io::Result<R> {
        let taken = self.readers.lock().unwrap_or_else(|e| e.into_inner()).pop();
        let conn = match taken {
            Some(conn) => conn,
            None => self.open_reader()?,
        };
        let result = work(&conn).map_err(to_io);
        let mut readers = self.readers.lock().unwrap_or_else(|e| e.into_inner());
        if readers.len() < READERS_KEPT {
            readers.push(conn);
        }
        result
    }

    /// Opened for reading and writing, but with `query_only`: if it is the last connection of the database to close, it
    /// can still copy the WAL and delete it (a `SQLITE_OPEN_READ_ONLY` would leave the WAL and the `-shm` in the
    /// folder).
    fn open_reader(&self) -> io::Result<Connection> {
        let conn = Connection::open_with_flags(
            self.dir.join(super::TOPIC_DB_FILE),
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_URI,
        )
        .map_err(to_io)?;
        conn.pragma_update(None, "query_only", true)
            .map_err(to_io)?;
        conn.pragma_update(None, "cache_size", READER_CACHE_KIB)
            .map_err(to_io)?;
        Ok(conn)
    }

    /// Copies the WAL into the database file on a background thread, without blocking the writer (`PASSIVE`).
    fn checkpoint_later(self: &Arc<Self>) {
        if self.checkpointing.swap(true, Ordering::AcqRel) {
            return;
        }
        let disk = self.clone();
        let spawned = std::thread::Builder::new()
            .name("taba-checkpoint".into())
            .spawn(move || {
                if !disk.dropped.load(Ordering::Acquire) {
                    let done = Connection::open(disk.dir.join(super::TOPIC_DB_FILE))
                        .and_then(|conn| conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE)"));
                    if let Err(e) = done {
                        tracing::warn!(error = %e, "failed to checkpoint the topic database");
                    }
                }
                disk.checkpointing.store(false, Ordering::Release);
            });
        if spawned.is_err() {
            self.checkpointing.store(false, Ordering::Release);
        }
    }
}

/// The result of a round.
struct Outcome {
    last: u64,
    failures: Vec<(u64, io::Error)>,
    bytes: u64,
    /// The body files of the old layout to delete after the commit.
    legacy: Vec<String>,
}

/// A leader's round: when it ends, it gives up the turn and wakes whoever waits. If the write panics, the writes it
/// took count as failed.
struct Round<'a> {
    disk: &'a Arc<TopicDisk>,
    seqs: Vec<u64>,
}

impl<'a> Round<'a> {
    fn finish(mut self, outcome: Outcome) -> MutexGuard<'a, Queue> {
        let disk = self.disk;
        self.seqs.clear();
        drop(self);
        for id in &outcome.legacy {
            if let Err(e) = disk.drop_legacy_file(id) {
                tracing::warn!(error = %e, "failed to remove a legacy body file");
            }
        }
        let mut queue = disk.queue();
        let Outcome {
            last,
            failures,
            bytes,
            ..
        } = outcome;
        queue.done = queue.done.max(last);
        queue.failures.extend(failures);
        let done = queue.done;
        while queue
            .failures
            .front()
            .is_some_and(|(seq, _)| *seq + FAILURES_KEPT < done)
        {
            queue.failures.pop_front();
        }
        queue.overlay.retain(|_, (seq, _)| *seq > done);
        queue.expiry.retain(|_, (seq, _)| *seq > done);
        queue.since_checkpoint += bytes;
        if queue.since_checkpoint >= CHECKPOINT_BYTES {
            queue.since_checkpoint = 0;
            disk.checkpoint_later();
        }
        queue.writing = false;
        disk.turn.notify_all();
        queue
    }
}

impl Drop for Round<'_> {
    fn drop(&mut self) {
        if self.seqs.is_empty() {
            return;
        }
        let mut queue = self.disk.queue();
        for &seq in &self.seqs {
            queue
                .failures
                .push_back((seq, io::Error::other("the write of the batch panicked")));
            queue.done = queue.done.max(seq);
        }
        let done = queue.done;
        queue.overlay.retain(|_, (seq, _)| *seq > done);
        queue.expiry.retain(|_, (seq, _)| *seq > done);
        queue.writing = false;
        self.disk.turn.notify_all();
    }
}

#[cfg(test)]
mod tests;
