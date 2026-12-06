//! The log of **excluded** messages (doc 07, section 10.3): the `excluded` table of each topic's database,
//! one row per message that left the topic dead (ack, `ttl`, prune, or sent to the dead-letter), with the
//! ring position (the block is found by it) and the instant. The row is written **in the same transaction**
//! that deletes the message, so a crash leaves both or neither, and with `storage.db.synchronous=NORMAL` it
//! costs no extra fsync.
//!
//! The log has a limit of size and age; the oldest rows go first. The **start of the continuous recording**
//! (`excluded_since`) is the instant from which the node guarantees to have every exclusion: it begins when
//! the log is created and only moves forward when a row is discarded by a limit (a cluster without exclusions
//! for three days covers the three days).

use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MessageMeta, MessageStore, Op, Scope, TopicDisk, position_from_db, position_to_db, to_io,
    write_tombstone,
};
use crate::storage::state::NodeStateStore;

/// Default limits of the log (doc 07, section 10.3): 100 MB and 24 hours.
pub const DEFAULT_MAX_BYTES: u64 = 100 * 1024 * 1024;
pub const DEFAULT_MAX_AGE_MS: u64 = 24 * 60 * 60 * 1000;

/// How many exclusions of messages that were only in memory wait before the writer is called to write them in one
/// transaction (the sweep writes the rest every second). One transaction per ack cost about 100 µs. The size is what
/// makes the rows share pages: the index by position is random, so a transaction of 256 rows wrote about one page
/// (4 KB) of the WAL per row and its checkpoints; with thousands of rows the pages repeat (D191). The writer takes
/// everything that waits, so under load the transactions grow and each row costs less.
const BATCH: usize = 8192;

/// Above this many waiting rows the ack writes them itself: the writer fell behind or its writes are failing, and
/// the queue must not grow without end (about 5 MB per topic).
const INLINE_ABOVE: usize = 8 * BATCH;

/// An exclusion waiting to be written: `(id, position as the database stores it, instant)`.
pub(super) type PendingExclusion = (String, i64, i64);

/// What a row weighs besides the `id`, for the size limit (position, instant and the table's own cost).
const ROW_OVERHEAD: i64 = 24;

/// Rows a trim deletes per operation of the write queue (`Op::TrimExcluded`): the chunks take their turn among the
/// publications, so a publication waits at most for one of them.
pub(super) const TRIM_CHUNK: i64 = 4096;

/// Records, from the message's own row, the exclusion (`?1` is the `id`, `?2` the instant).
pub(super) const RECORD_FROM_ROW: &str = "INSERT OR IGNORE INTO excluded (id, position, at_ms) \
     SELECT id, position, ?2 FROM messages WHERE id = ?1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExcludedLimits {
    pub max_bytes: u64,
    pub max_age_ms: u64,
}

impl Default for ExcludedLimits {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_BYTES,
            max_age_ms: DEFAULT_MAX_AGE_MS,
        }
    }
}

/// A row of the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcludedRow {
    pub id: String,
    pub position: u64,
    pub at_ms: u64,
}

/// The log's node-level state: the limits and the start of the continuous recording.
#[derive(Debug, Default)]
pub(super) struct ExcludedLog {
    limits: ExcludedLimits,
    /// Where `since` is kept between starts; without it (tests) it lives only in memory.
    state: Option<NodeStateStore>,
    since: Mutex<Option<u64>>,
    /// The queue of the writer thread, created on the first full batch. It ends when the store goes away.
    writer: Mutex<Option<Sender<Weak<TopicDisk>>>>,
}

impl ExcludedLog {
    pub(super) fn new(limits: ExcludedLimits, state: Option<NodeStateStore>) -> Self {
        Self {
            limits,
            state,
            since: Mutex::new(None),
            writer: Mutex::new(None),
        }
    }

    fn since(&self) -> std::sync::MutexGuard<'_, Option<u64>> {
        self.since.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Hands the disk to the writer thread, which writes its waiting exclusions out of the ack: the transaction runs
    /// outside the lock of the topic, so the acks do not wait for it. `false` when there is no writer (the thread
    /// could not start): then the caller writes.
    fn queue(&self, disk: &Arc<TopicDisk>) -> bool {
        if disk.flush_queued.swap(true, Ordering::AcqRel) {
            return true;
        }
        let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        if writer.is_none() {
            let (sender, receiver) = mpsc::channel();
            let started = std::thread::Builder::new()
                .name("taba-excluded".into())
                .spawn(move || write_in_background(receiver));
            if started.is_ok() {
                *writer = Some(sender);
            }
        }
        let sent = writer
            .as_ref()
            .is_some_and(|sender| sender.send(Arc::downgrade(disk)).is_ok());
        if !sent {
            disk.flush_queued.store(false, Ordering::Release);
        }
        sent
    }
}

/// The writer thread: writes the waiting exclusions of each disk it is handed, until the store goes away. A write
/// that fails leaves the rows waiting for the next try (the sweep, the next batch, a read of the log).
fn write_in_background(disks: Receiver<Weak<TopicDisk>>) {
    while let Ok(disk) = disks.recv() {
        let Some(disk) = disk.upgrade() else {
            continue;
        };
        // Cleared before writing: what arrives during the write calls the writer again.
        disk.flush_queued.store(false, Ordering::Release);
        if disk.dropped.load(Ordering::Acquire) {
            continue;
        }
        if let Err(e) = disk.flush_exclusions() {
            tracing::error!(error = %e, "failed to write the log of excluded messages");
        }
    }
}

/// The start of the recording after incorporating the log of a **past life** (doc 07, section 10.3): the
/// old interval `[past_since, past_end]` and the current one `[own_since, ...)` must meet, with no hole;
/// then the start goes back to the old one. If the node was down for longer than the sources remember, it
/// stays where it is.
pub fn merged_since(own_since: u64, past_since: u64, past_end: u64) -> u64 {
    if past_end >= own_since {
        own_since.min(past_since)
    } else {
        own_since
    }
}

fn ranges_filter(
    ranges: &[(u64, u64)],
    from: Option<&str>,
    to: Option<&str>,
) -> (String, Vec<Value>) {
    let mut args: Vec<Value> = Vec::new();
    let mut sql = String::from("(");
    for (i, (low, high)) in ranges.iter().enumerate() {
        if i > 0 {
            sql.push_str(" OR ");
        }
        sql.push_str("position BETWEEN ? AND ?");
        args.push(Value::Integer(position_to_db(*low)));
        args.push(Value::Integer(position_to_db(*high)));
    }
    sql.push(')');
    if let Some(from) = from {
        sql.push_str(" AND id >= ?");
        args.push(Value::Text(from.to_owned()));
    }
    if let Some(to) = to {
        sql.push_str(" AND id <= ?");
        args.push(Value::Text(to.to_owned()));
    }
    (sql, args)
}

impl TopicDisk {
    /// The connection with everything recorded so far written to the log: a read of the `excluded` table
    /// takes it, so what was acked before the read is always seen. The rows are taken while the connection is
    /// held, so a read never overtakes a write that is under way.
    /// The write queue drains first: the removal that records the exclusion may be in it (D192).
    fn conn_with_exclusions(self: &Arc<Self>) -> io::Result<MutexGuard<'_, Connection>> {
        let mut conn = self.exclusive();
        self.write_pending_exclusions(&mut conn)?;
        Ok(conn)
    }

    /// Writes the exclusions waiting in memory (those of messages that were only in memory: nothing of them is in
    /// the write queue).
    fn flush_exclusions(&self) -> io::Result<()> {
        let mut conn = self.conn();
        self.write_pending_exclusions(&mut conn)
    }

    fn write_pending_exclusions(&self, conn: &mut Connection) -> io::Result<()> {
        let rows = std::mem::take(
            &mut *self
                .pending_excluded
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
        );
        if rows.is_empty() {
            return Ok(());
        }
        let written = (|| {
            let tx = Scope::begin(&mut *conn)?;
            {
                let mut insert = tx.prepare_cached(
                    "INSERT OR IGNORE INTO excluded (id, position, at_ms) VALUES (?1, ?2, ?3)",
                )?;
                for (id, position, at_ms) in &rows {
                    insert.execute(params![id, position, at_ms])?;
                }
            }
            tx.commit()
        })();
        if let Err(e) = written {
            // Nothing is lost: they wait for the next try, before the ones that came meanwhile.
            let mut pending = self
                .pending_excluded
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let newer = std::mem::replace(&mut *pending, rows);
            pending.extend(newer);
            return Err(to_io(e));
        }
        Ok(())
    }
}

impl MessageStore {
    /// Writes the exclusions that wait in memory, of every topic. The sweep calls it every second at most, and the
    /// node when it stops, so a crash loses at most the last second of the exclusions of messages that were only
    /// in memory (the other owners of the block recorded theirs).
    pub fn flush_excluded(&self) -> io::Result<()> {
        let disks: Vec<Arc<TopicDisk>> = self
            .topics
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .flatten()
            .cloned()
            .collect();
        let mut first_error = None;
        for disk in disks {
            if let Err(e) = disk.flush_exclusions() {
                first_error.get_or_insert(e);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    /// Sets the limits of the log and where the start of the recording is kept (`_node.db`).
    pub fn with_excluded(mut self, limits: ExcludedLimits, state: Option<NodeStateStore>) -> Self {
        self.excluded = ExcludedLog::new(limits, state);
        self
    }

    pub fn excluded_limits(&self) -> ExcludedLimits {
        self.excluded.limits
    }

    /// Removes the message like `remove`, recording the exclusion in the same transaction. A message that is
    /// not on disk records nothing (`record_excluded` is for the one that was only in memory).
    pub fn remove_excluded(&self, topic: &str, id: &str, at_ms: u64) -> io::Result<()> {
        let Some(disk) = self.disk(topic, false)? else {
            return Ok(());
        };
        disk.submit(Op::Remove {
            id: id.to_owned(),
            excluded_at: Some(at_ms),
        })
    }

    /// Records the exclusion of a message that was not on disk (it was only in memory). The row waits in memory
    /// and is written with the others in one transaction (by the writer thread once `BATCH` of them wait, by the
    /// next sweep, by a read of the log or by the stop of the node): a transaction for each ack was almost all of the
    /// cost of an ack, and a transaction inside the ack held the lock of the topic while it ran.
    pub fn record_excluded(
        &self,
        topic: &str,
        id: &str,
        position: u64,
        at_ms: u64,
    ) -> io::Result<()> {
        let disk = self.disk(topic, true)?.expect("created");
        let waiting = {
            let mut pending = disk
                .pending_excluded
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            pending.push((id.to_owned(), position_to_db(position), at_ms as i64));
            pending.len()
        };
        if waiting >= INLINE_ABOVE || (waiting >= BATCH && !self.excluded.queue(&disk)) {
            disk.flush_exclusions()?;
        }
        Ok(())
    }

    /// The FIFO queue's ack like `tombstone`, recording the exclusion in the same transaction.
    pub fn tombstone_excluded(
        &self,
        topic: &str,
        meta: &MessageMeta,
        delete_at_ms: u64,
        at_ms: u64,
    ) -> io::Result<()> {
        let disk = self.disk(topic, true)?.expect("created");
        {
            let mut conn = disk.exclusive();
            let tx = Scope::begin(&mut conn).map_err(to_io)?;
            write_tombstone(&tx, meta, delete_at_ms)?;
            tx.execute(
                "INSERT OR IGNORE INTO excluded (id, position, at_ms) VALUES (?1, ?2, ?3)",
                params![meta.id, position_to_db(meta.position), at_ms as i64],
            )
            .map_err(to_io)?;
            disk.drop_body(&tx, &meta.id)?;
            tx.commit().map_err(to_io)?;
        }
        disk.drop_legacy_file(&meta.id)
    }

    /// Writes rows that came from elsewhere (the synchronization of a block, or the log of a past life).
    /// The oldest instant of each `id` stays.
    pub fn import_excluded(&self, topic: &str, rows: &[ExcludedRow]) -> io::Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let disk = self.disk(topic, true)?.expect("created");
        let mut conn = disk.conn_with_exclusions()?;
        let tx = Scope::begin(&mut conn).map_err(to_io)?;
        for row in rows {
            // (not an upsert: the table is called `excluded`, like the pseudo-table of `ON CONFLICT`)
            tx.execute(
                "INSERT OR IGNORE INTO excluded (id, position, at_ms) VALUES (?1, ?2, ?3)",
                params![row.id, position_to_db(row.position), row.at_ms as i64],
            )
            .map_err(to_io)?;
            tx.execute(
                "UPDATE excluded SET at_ms = MIN(at_ms, ?2) WHERE id = ?1",
                params![row.id, row.at_ms as i64],
            )
            .map_err(to_io)?;
        }
        tx.commit().map_err(to_io)
    }

    /// Is the message in the topic's log of excluded?
    pub fn is_excluded(&self, topic: &str, id: &str) -> io::Result<bool> {
        let Some(disk) = self.disk(topic, false)? else {
            return Ok(false);
        };
        let found: Option<i64> = disk
            .conn_with_exclusions()?
            .query_row("SELECT 1 FROM excluded WHERE id = ?1", params![id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(to_io)?;
        Ok(found.is_some())
    }

    /// The topic's rows whose position falls in any of the `ranges` (a block), with `id` between `from` and
    /// `to` (inclusive), in `id` order, at most `limit`.
    pub fn excluded_rows(
        &self,
        topic: &str,
        ranges: &[(u64, u64)],
        from: Option<&str>,
        to: Option<&str>,
        limit: usize,
    ) -> io::Result<Vec<ExcludedRow>> {
        let Some(disk) = self.disk(topic, false)? else {
            return Ok(Vec::new());
        };
        if ranges.is_empty() {
            return Ok(Vec::new());
        }
        let (filter, mut args) = ranges_filter(ranges, from, to);
        let sql = format!(
            "SELECT id, position, at_ms FROM excluded WHERE {filter} ORDER BY id LIMIT ? + 0"
        );
        args.push(Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)));
        let conn = disk.conn_with_exclusions()?;
        // The index by position only exists where blocks are read (the resync); without it every ack would pay a
        // random insert. Created once; after that it is only a query of the schema.
        conn.execute_batch("CREATE INDEX IF NOT EXISTS excluded_position ON excluded (position)")
            .map_err(to_io)?;
        let mut stmt = conn.prepare(&sql).map_err(to_io)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(args), |row| {
                Ok(ExcludedRow {
                    id: row.get(0)?,
                    position: position_from_db(row.get::<_, i64>(1)?),
                    at_ms: row.get::<_, i64>(2)?.max(0) as u64,
                })
            })
            .map_err(to_io)?;
        rows.collect::<Result<_, _>>().map_err(to_io)
    }

    /// Every row of the topic's log, in `id` order.
    pub fn excluded_all(&self, topic: &str) -> io::Result<Vec<ExcludedRow>> {
        self.excluded_rows(topic, &[(0, u64::MAX)], None, None, usize::MAX >> 1)
    }

    /// The estimated size of the log (all topics), the same measure the size limit uses.
    pub fn excluded_bytes(&self) -> io::Result<u64> {
        let mut total = 0u64;
        for topic in self.topics_on_disk()? {
            total += self.excluded_bytes_since(&topic, 0)?;
        }
        Ok(total)
    }

    fn excluded_bytes_since(&self, topic: &str, from_ms: i64) -> io::Result<u64> {
        let Some(disk) = self.disk(topic, false)? else {
            return Ok(0);
        };
        let bytes: i64 = disk
            .conn_with_exclusions()?
            .query_row(
                "SELECT COALESCE(SUM(length(id) + ?1), 0) FROM excluded WHERE at_ms >= ?2",
                params![ROW_OVERHEAD, from_ms],
                |row| row.get(0),
            )
            .map_err(to_io)?;
        Ok(bytes.max(0) as u64)
    }

    /// Drops what the limits do not allow: the rows older than the age limit, and the oldest ones until the log
    /// fits the size limit. When a row is discarded, the start of the recording moves forward to the instant of
    /// the newest one discarded. Returns how many rows it dropped.
    ///
    /// The log at its size limit is trimmed every 30 s, hundreds of thousands of rows at a time under load, and on
    /// every owner of the blocks at once. So the measure reads by the read connections of each topic, in one pass
    /// over the index by instant, and the delete goes in chunks of `TRIM_CHUNK` rows through the write queue of the
    /// topic, each taking its turn among the publications: a trim that held the connection for the whole job (a
    /// bisection with about 27 sums over the table, then one `DELETE` of every row) stopped the publications of the
    /// three nodes for seconds (PRB-090).
    pub fn trim_excluded(&self, now_ms: u64) -> io::Result<u64> {
        self.trim_excluded_paced(now_ms, Duration::ZERO)
    }

    /// `trim_excluded` with a `pause` after each chunk: the node spreads the delete over the interval between two
    /// trims, so the writes of a trim (the deleted pages, their WAL and its fsync) do not come in one burst. On three
    /// nodes sharing a disk the burst of hundreds of thousands of rows froze the three for a second (PRB-090).
    pub fn trim_excluded_paced(&self, now_ms: u64, pause: Duration) -> io::Result<u64> {
        self.trim_excluded_with(now_ms, &mut || {
            if !pause.is_zero() {
                std::thread::sleep(pause);
            }
        })
    }

    /// The trim itself, calling `after_chunk` between two chunks, with nothing of the topic held.
    fn trim_excluded_with(&self, now_ms: u64, after_chunk: &mut dyn FnMut()) -> io::Result<u64> {
        let limits = self.excluded.limits;
        let topics = self.topics_on_disk()?;
        // The exclusions that wait (in memory and in the write queue) count too.
        for topic in &topics {
            if let Some(disk) = self.disk(topic, false)? {
                drop(disk.conn_with_exclusions()?);
            }
        }
        let age_cutoff = now_ms.saturating_sub(limits.max_age_ms) as i64;
        let cutoff = match self.size_cutoff(&topics, age_cutoff, limits.max_bytes)? {
            Some(by_size) => by_size.max(age_cutoff),
            None => age_cutoff,
        };
        let mut newest_dropped = 0u64;
        let removed =
            self.drop_excluded_before(&topics, cutoff, after_chunk, &mut newest_dropped)?;
        if newest_dropped > 0 {
            self.advance_excluded_since(newest_dropped)?;
        }
        Ok(removed)
    }

    /// The smallest instant from which the rows (only those from `from_ms` on) fit `max_bytes`, over every topic,
    /// or `None` when they all fit. Two reads of the index by instant: the bytes per second, then the bytes per
    /// millisecond of the one second where the limit falls.
    fn size_cutoff(
        &self,
        topics: &[String],
        from_ms: i64,
        max_bytes: u64,
    ) -> io::Result<Option<i64>> {
        let per_second = self.excluded_histogram(
            topics,
            "SELECT at_ms / 1000, SUM(length(id) + ?1) FROM excluded WHERE at_ms >= ?2 GROUP BY 1",
            from_ms,
            i64::MAX,
        )?;
        let mut kept = 0u64;
        let Some(second) = per_second.iter().rev().find_map(|(&second, &bytes)| {
            kept += bytes;
            (kept > max_bytes).then(|| {
                kept -= bytes;
                second
            })
        }) else {
            return Ok(None);
        };
        let per_ms = self.excluded_histogram(
            topics,
            "SELECT at_ms, SUM(length(id) + ?1) FROM excluded WHERE at_ms >= ?2 AND at_ms < ?3 GROUP BY 1",
            from_ms.max(second * 1000),
            second * 1000 + 1000,
        )?;
        for (&at_ms, &bytes) in per_ms.iter().rev() {
            if kept + bytes > max_bytes {
                return Ok(Some(at_ms + 1));
            }
            kept += bytes;
        }
        Ok(Some(second * 1000))
    }

    /// The sum of the bytes of the rows by the key of `sql` (`?1` the weight of a row besides its `id`, `?2` and,
    /// when the query has it, `?3` the bounds of the instant), over every topic.
    fn excluded_histogram(
        &self,
        topics: &[String],
        sql: &str,
        from_ms: i64,
        until_ms: i64,
    ) -> io::Result<BTreeMap<i64, u64>> {
        let mut sums: BTreeMap<i64, u64> = BTreeMap::new();
        for topic in topics {
            let Some(disk) = self.disk(topic, false)? else {
                continue;
            };
            disk.read(|conn| {
                let mut stmt = conn.prepare(sql)?;
                let bounds = [ROW_OVERHEAD, from_ms, until_ms];
                let args = &bounds[..stmt.parameter_count()];
                let mut rows = stmt.query(rusqlite::params_from_iter(args))?;
                while let Some(row) = rows.next()? {
                    *sums.entry(row.get(0)?).or_default() += row.get::<_, i64>(1)?.max(0) as u64;
                }
                Ok(())
            })?;
        }
        Ok(sums)
    }

    fn drop_excluded_before(
        &self,
        topics: &[String],
        before_ms: i64,
        after_chunk: &mut dyn FnMut(),
        newest_dropped: &mut u64,
    ) -> io::Result<u64> {
        let mut removed = 0;
        for topic in topics {
            let Some(disk) = self.disk(topic, false)? else {
                continue;
            };
            let (newest, count): (Option<i64>, i64) = disk.read(|conn| {
                conn.query_row(
                    "SELECT MAX(at_ms), COUNT(*) FROM excluded WHERE at_ms < ?1",
                    params![before_ms],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
            })?;
            let Some(newest) = newest else { continue };
            *newest_dropped = (*newest_dropped).max(newest.max(0) as u64);
            // One chunk per operation of the write queue, until none is left.
            for _ in 0..(count + TRIM_CHUNK - 1) / TRIM_CHUNK {
                disk.submit(Op::TrimExcluded { before_ms })?;
                after_chunk();
            }
            removed += count.max(0) as u64;
        }
        Ok(removed)
    }

    /// The start of the continuous recording (ms): when the log was created, moved forward by every row
    /// discarded by a limit. The first call of a log that does not have one yet fixes it at `now_ms`.
    pub fn excluded_since(&self, now_ms: u64) -> io::Result<u64> {
        let mut cached = self.excluded.since();
        if let Some(since) = *cached {
            return Ok(since);
        }
        let stored = match &self.excluded.state {
            Some(state) => state.excluded_since()?,
            None => None,
        };
        let since = match stored {
            Some(since) => since,
            None => {
                if let Some(state) = &self.excluded.state {
                    state.set_excluded_since(now_ms)?;
                }
                now_ms
            }
        };
        *cached = Some(since);
        Ok(since)
    }

    /// The sources of the first synchronization tell from when they record: a node that has not inherited yet
    /// (a new one, or one that set its old disk aside) takes the **latest** of their dates, which is what the
    /// rows it received cover; after that, the date only moves forward. Returns whether it inherited now.
    pub fn inherit_excluded_since(&self, sources_ms: u64) -> io::Result<bool> {
        let Some(state) = &self.excluded.state else {
            self.set_excluded_since(sources_ms)?;
            return Ok(true);
        };
        if state.excluded_inherited()? {
            return Ok(false);
        }
        self.set_excluded_since(sources_ms)?;
        state.set_excluded_inherited(true)?;
        Ok(true)
    }

    /// A new life of the disk: the next synchronization inherits the date again.
    pub fn forget_excluded_inheritance(&self) -> io::Result<()> {
        match &self.excluded.state {
            Some(state) => state.set_excluded_inherited(false),
            None => Ok(()),
        }
    }

    /// Moves the start forward (never back).
    pub fn advance_excluded_since(&self, ms: u64) -> io::Result<()> {
        let current = self.excluded_since(ms)?;
        if ms > current {
            self.set_excluded_since(ms)?;
        }
        Ok(())
    }

    /// Sets the start of the recording, going back or forward: for a log that was just created or that
    /// inherited the date of its sources (doc 07, section 10.3).
    pub fn set_excluded_since(&self, ms: u64) -> io::Result<()> {
        if let Some(state) = &self.excluded.state {
            state.set_excluded_since(ms)?;
        }
        *self.excluded.since() = Some(ms);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
