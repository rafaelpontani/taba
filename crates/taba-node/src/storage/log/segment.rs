//! One segment of a partition: `<base offset, 20 digits>.log` with the batches one after another, `.index` (sparse:
//! relative offset → byte, 8 bytes an entry, one every `index_interval` bytes) and `.timeindex` (largest timestamp so
//! far → relative offset, 12 bytes an entry). The same files and the same sparse index as Kafka.
//!
//! The indexes of a closed segment are loaded the first time someone reads it, not when the node starts: a partition
//! keeps hundreds of segments and most are never read again. The active segment's indexes live in memory and are
//! appended to their files as they grow.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use super::batch::{self, BatchHeader, Batches};

pub(super) const LOG_EXT: &str = "log";
pub(super) const INDEX_EXT: &str = "index";
pub(super) const TIME_INDEX_EXT: &str = "timeindex";

/// `<base offset, 20 digits>.<ext>` inside the partition folder.
pub(super) fn file_name(base: u64, ext: &str) -> String {
    format!("{base:020}.{ext}")
}

/// Reads `buf.len()` bytes (or fewer at the end of the file) at `position` without moving a shared cursor: many
/// readers share the same handle.
pub(super) fn read_at(file: &File, buf: &mut [u8], position: u64) -> io::Result<usize> {
    let mut done = 0;
    while done < buf.len() {
        #[cfg(unix)]
        let n =
            std::os::unix::fs::FileExt::read_at(file, &mut buf[done..], position + done as u64)?;
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_read(
            file,
            &mut buf[done..],
            position + done as u64,
        )?;
        if n == 0 {
            break;
        }
        done += n;
    }
    Ok(done)
}

/// The indexes of a segment in memory.
#[derive(Debug, Default, Clone)]
pub(super) struct SegmentIndex {
    /// (offset relative to the base, byte position of the batch that starts there), increasing.
    pub offsets: Vec<(u32, u32)>,
    /// (largest timestamp up to that batch, its relative offset), increasing in both.
    pub times: Vec<(i64, u32)>,
}

impl SegmentIndex {
    /// The byte position of the last indexed batch at or before `relative`.
    pub fn position_for(&self, relative: u32) -> u32 {
        match self.offsets.partition_point(|(o, _)| *o <= relative) {
            0 => 0,
            i => self.offsets[i - 1].1,
        }
    }

    /// The relative offset of the last indexed batch whose largest timestamp so far is below `timestamp` (where the
    /// search for the first record at or after `timestamp` starts).
    pub fn offset_before_time(&self, timestamp: i64) -> u32 {
        match self.times.partition_point(|(t, _)| *t < timestamp) {
            0 => 0,
            i => self.times[i - 1].1,
        }
    }

    fn encode_offsets(entries: &[(u32, u32)]) -> Vec<u8> {
        let mut out = Vec::with_capacity(entries.len() * 8);
        for (o, p) in entries {
            out.extend_from_slice(&o.to_be_bytes());
            out.extend_from_slice(&p.to_be_bytes());
        }
        out
    }

    fn encode_times(entries: &[(i64, u32)]) -> Vec<u8> {
        let mut out = Vec::with_capacity(entries.len() * 12);
        for (t, o) in entries {
            out.extend_from_slice(&t.to_be_bytes());
            out.extend_from_slice(&o.to_be_bytes());
        }
        out
    }

    /// Reads both files; `None` if one is missing or does not decode (the caller rebuilds from the log).
    fn load(dir: &Path, base: u64) -> Option<Self> {
        let offsets = fs::read(dir.join(file_name(base, INDEX_EXT))).ok()?;
        let times = fs::read(dir.join(file_name(base, TIME_INDEX_EXT))).ok()?;
        if offsets.len() % 8 != 0 || times.len() % 12 != 0 {
            return None;
        }
        let offsets: Vec<(u32, u32)> = offsets
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| {
                (
                    u32::from_be_bytes([c[0], c[1], c[2], c[3]]),
                    u32::from_be_bytes([c[4], c[5], c[6], c[7]]),
                )
            })
            .collect();
        let times: Vec<(i64, u32)> = times
            .as_chunks::<12>()
            .0
            .iter()
            .map(|c| {
                let mut t = [0u8; 8];
                t.copy_from_slice(&c[..8]);
                (
                    i64::from_be_bytes(t),
                    u32::from_be_bytes([c[8], c[9], c[10], c[11]]),
                )
            })
            .collect();
        let sorted = offsets
            .windows(2)
            .all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1)
            && times
                .windows(2)
                .all(|w| w[0].0 <= w[1].0 && w[0].1 <= w[1].1);
        sorted.then_some(Self { offsets, times })
    }
}

/// What a scan of a segment's log found.
pub(super) struct Scan {
    /// Bytes of whole, valid batches from the start.
    pub valid_bytes: u64,
    /// The offset after the last valid batch (the base when there is none).
    pub end: u64,
    pub max_timestamp: i64,
    pub index: SegmentIndex,
    /// The first invalid batch: its position and why. `None` if the file ends on a batch boundary.
    pub invalid: Option<(u64, String)>,
}

/// One segment. The read handle is shared by every reader (`read_at`); the active segment's writer has its own.
#[derive(Debug)]
pub(super) struct Segment {
    pub base: u64,
    dir: PathBuf,
    file: File,
    /// Bytes visible to readers: everything up to here is whole batches.
    size: AtomicU64,
    /// The offset after this segment's last batch.
    end: AtomicU64,
    /// Largest record timestamp (`i64::MIN` while empty).
    max_timestamp: AtomicI64,
    index: RwLock<Option<SegmentIndex>>,
}

impl Segment {
    pub fn open(
        dir: &Path,
        base: u64,
        size: u64,
        end: u64,
        max_timestamp: i64,
        index: Option<SegmentIndex>,
    ) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .open(dir.join(file_name(base, LOG_EXT)))?;
        Ok(Self {
            base,
            dir: dir.to_path_buf(),
            file,
            size: AtomicU64::new(size),
            end: AtomicU64::new(end),
            max_timestamp: AtomicI64::new(max_timestamp),
            index: RwLock::new(index),
        })
    }

    pub fn size(&self) -> u64 {
        self.size.load(Ordering::Acquire)
    }

    pub fn end(&self) -> u64 {
        self.end.load(Ordering::Acquire)
    }

    pub fn max_timestamp(&self) -> i64 {
        self.max_timestamp.load(Ordering::Acquire)
    }

    /// Makes appended bytes visible: called by the writer after the bytes are in the file.
    pub fn published(&self, size: u64, end: u64, max_timestamp: i64) {
        self.max_timestamp
            .fetch_max(max_timestamp, Ordering::AcqRel);
        self.end.store(end, Ordering::Release);
        self.size.store(size, Ordering::Release);
    }

    /// Cuts what readers see back to `size` and `end` (truncation).
    pub fn cut(&self, size: u64, end: u64) {
        self.size.store(size, Ordering::Release);
        self.end.store(end, Ordering::Release);
    }

    pub fn read_at(&self, buf: &mut [u8], position: u64) -> io::Result<usize> {
        read_at(&self.file, buf, position)
    }

    /// Runs `f` with the indexes, loading them first if this is a closed segment read for the first time.
    pub fn with_index<T>(&self, f: impl FnOnce(&SegmentIndex) -> T) -> io::Result<T> {
        if let Some(index) = self
            .index
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            return Ok(f(index));
        }
        let loaded = match SegmentIndex::load(&self.dir, self.base) {
            Some(index) => index,
            None => scan(&self.dir, self.base, u64::MAX, &ScanOptions::default())?.index,
        };
        let mut slot = self.index.write().unwrap_or_else(|e| e.into_inner());
        let index = slot.get_or_insert(loaded);
        Ok(f(index))
    }

    /// Adds index entries (the active segment's writer).
    pub fn push_index(&self, offset: Option<(u32, u32)>, time: Option<(i64, u32)>) {
        let mut slot = self.index.write().unwrap_or_else(|e| e.into_inner());
        let index = slot.get_or_insert_with(SegmentIndex::default);
        if let Some(entry) = offset {
            index.offsets.push(entry);
        }
        if let Some(entry) = time {
            index.times.push(entry);
        }
    }

    /// Replaces the indexes (truncation).
    pub fn set_index(&self, index: SegmentIndex) {
        *self.index.write().unwrap_or_else(|e| e.into_inner()) = Some(index);
    }

    /// The position of the first batch whose last offset is at or after `offset`, starting from the sparse index;
    /// `None` when `offset` is past this segment's end.
    pub fn locate(&self, offset: u64) -> io::Result<Option<(u64, BatchHeader)>> {
        if offset >= self.end() {
            return Ok(None);
        }
        let relative = u32::try_from(offset.saturating_sub(self.base)).unwrap_or(u32::MAX);
        let mut position = u64::from(self.with_index(|i| i.position_for(relative))?);
        let size = self.size();
        let mut header = [0u8; batch::HEADER_LEN];
        while position < size {
            if self.read_at(&mut header, position)? < batch::HEADER_LEN {
                break;
            }
            let parsed = batch::parse_header(&header)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            if parsed.last_offset() as u64 >= offset {
                return Ok(Some((position, parsed)));
            }
            position += parsed.size as u64;
        }
        Ok(None)
    }
}

/// How to scan a segment.
#[derive(Debug, Default)]
pub(super) struct ScanOptions {
    /// Check every batch's CRC (the segments after the recovery point).
    pub check_crc: bool,
    pub index_interval: u64,
}

/// Reads a segment's log from the start, batch by batch, rebuilding its indexes. Stops at the first invalid or
/// incomplete batch (reported in `invalid`) or at `limit` bytes.
pub(super) fn scan(dir: &Path, base: u64, limit: u64, options: &ScanOptions) -> io::Result<Scan> {
    let mut file = File::open(dir.join(file_name(base, LOG_EXT)))?;
    let interval = if options.index_interval == 0 {
        4096
    } else {
        options.index_interval
    };
    let mut out = Scan {
        valid_bytes: 0,
        end: base,
        max_timestamp: i64::MIN,
        index: SegmentIndex::default(),
        invalid: None,
    };
    let mut buf: Vec<u8> = Vec::with_capacity(1 << 20);
    let mut chunk = vec![0u8; 1 << 20];
    let mut since_index = u64::MAX;
    let mut eof = false;
    loop {
        if !eof && buf.len() < (1 << 20) {
            let n = file.read(&mut chunk)?;
            if n == 0 {
                eof = true;
            } else {
                buf.extend_from_slice(&chunk[..n]);
                continue;
            }
        }
        let mut batches = Batches::new(&buf);
        let mut consumed = 0usize;
        let mut stop = None;
        for item in batches.by_ref() {
            let (header, bytes) = match item {
                Ok(found) => found,
                Err(e) => {
                    stop = Some(e.to_string());
                    break;
                }
            };
            if options.check_crc
                && let Err(e) = batch::validate_stored(bytes, &header)
            {
                stop = Some(e.to_string());
                break;
            }
            if header.base_offset < 0
                || (header.base_offset as u64) < out.end && out.valid_bytes > 0
            {
                stop = Some(format!("offset {} goes backwards", header.base_offset));
                break;
            }
            if out.valid_bytes + header.size as u64 > limit {
                stop = Some(String::new());
                break;
            }
            let relative = (header.base_offset as u64).saturating_sub(base) as u32;
            if since_index >= interval {
                out.index.offsets.push((relative, out.valid_bytes as u32));
                since_index = 0;
            }
            if header.max_timestamp > out.max_timestamp {
                out.max_timestamp = header.max_timestamp;
                out.index.times.push((header.max_timestamp, relative));
            }
            since_index += header.size as u64;
            out.valid_bytes += header.size as u64;
            out.end = header.last_offset() as u64 + 1;
            consumed += header.size;
        }
        let rest_len = batches.remaining().len();
        if let Some(why) = stop {
            if !why.is_empty() {
                out.invalid = Some((out.valid_bytes, why));
            }
            return Ok(out);
        }
        buf.drain(..consumed);
        if eof {
            if rest_len > 0 {
                out.invalid = Some((out.valid_bytes, "incomplete batch at the end".to_owned()));
            }
            return Ok(out);
        }
        if consumed == 0 && buf.len() >= (1 << 20) {
            // A batch bigger than the buffer: grow the buffer until it is whole.
            let n = file.read(&mut chunk)?;
            if n == 0 {
                eof = true;
            } else {
                buf.extend_from_slice(&chunk[..n]);
            }
        }
    }
}

/// The write side of the active segment.
#[derive(Debug)]
pub(super) struct SegmentWriter {
    log: File,
    index: File,
    time_index: File,
    /// Bytes in the log file.
    pub size: u64,
    /// Bytes since the last offset-index entry.
    pub since_index: u64,
    /// Largest timestamp so far (for the time index).
    pub max_timestamp: i64,
    /// When the first batch went in (roll by age); `None` while empty.
    pub first_append_ms: Option<u64>,
}

impl SegmentWriter {
    /// Opens (creating if needed) the files of the segment at `base`, positioned at `size` (bytes already valid).
    pub fn open(
        dir: &Path,
        base: u64,
        size: u64,
        index: &SegmentIndex,
        max_timestamp: i64,
    ) -> io::Result<Self> {
        let mut log = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(file_name(base, LOG_EXT)))?;
        log.set_len(size)?;
        log.seek(SeekFrom::Start(size))?;
        let mut writer = Self {
            log,
            index: Self::open_index(dir, base, INDEX_EXT)?,
            time_index: Self::open_index(dir, base, TIME_INDEX_EXT)?,
            size,
            since_index: u64::MAX,
            max_timestamp,
            first_append_ms: None,
        };
        writer.rewrite_indexes(index)?;
        if let Some((_, position)) = index.offsets.last() {
            writer.since_index = size - u64::from(*position);
        }
        Ok(writer)
    }

    fn open_index(dir: &Path, base: u64, ext: &str) -> io::Result<File> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(file_name(base, ext)))
    }

    /// Writes the index files to match `index` exactly (after a scan or a truncation).
    pub fn rewrite_indexes(&mut self, index: &SegmentIndex) -> io::Result<()> {
        let offsets = SegmentIndex::encode_offsets(&index.offsets);
        self.index.set_len(0)?;
        self.index.seek(SeekFrom::Start(0))?;
        self.index.write_all(&offsets)?;
        let times = SegmentIndex::encode_times(&index.times);
        self.time_index.set_len(0)?;
        self.time_index.seek(SeekFrom::Start(0))?;
        self.time_index.write_all(&times)
    }

    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        if let Err(e) = self.log.write_all(bytes) {
            // A partial write must not stay in the file: the next batch would land after garbage.
            let _ = self.log.set_len(self.size);
            let _ = self.log.seek(SeekFrom::Start(self.size));
            return Err(e);
        }
        self.size += bytes.len() as u64;
        Ok(())
    }

    pub fn append_offset_entry(&mut self, entry: (u32, u32)) -> io::Result<()> {
        self.index
            .write_all(&SegmentIndex::encode_offsets(&[entry]))
    }

    pub fn append_time_entry(&mut self, entry: (i64, u32)) -> io::Result<()> {
        self.time_index
            .write_all(&SegmentIndex::encode_times(&[entry]))
    }

    /// Cuts the log at `size` bytes.
    pub fn truncate(&mut self, size: u64) -> io::Result<()> {
        self.log.set_len(size)?;
        self.log.seek(SeekFrom::Start(size))?;
        self.size = size;
        Ok(())
    }

    /// `fsync` of the three files.
    pub fn sync(&self) -> io::Result<()> {
        self.log.sync_data()?;
        self.index.sync_data()?;
        self.time_index.sync_data()
    }
}

/// Deletes the three files of a segment (missing ones are fine).
pub(super) fn delete_files(dir: &Path, base: u64) -> io::Result<()> {
    for ext in [LOG_EXT, INDEX_EXT, TIME_INDEX_EXT] {
        match fs::remove_file(dir.join(file_name(base, ext))) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Deletes the two index files of a segment (missing ones are fine).
pub(super) fn delete_indexes(dir: &Path, base: u64) -> io::Result<()> {
    for ext in [INDEX_EXT, TIME_INDEX_EXT] {
        match fs::remove_file(dir.join(file_name(base, ext))) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// The bases of the segments in a partition folder, increasing.
pub(super) fn list_bases(dir: &Path) -> io::Result<Vec<u64>> {
    let mut bases = Vec::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        let Some(name) = name.to_str() else { continue };
        if let Some(stem) = name.strip_suffix(".log")
            && stem.len() == 20
            && let Ok(base) = stem.parse::<u64>()
        {
            bases.push(base);
        }
    }
    bases.sort_unstable();
    Ok(bases)
}
