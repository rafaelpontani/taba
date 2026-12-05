//! The Kafka wire format (doc 39, "Kafka"): a frame is a 4-byte big-endian size and the message; a request starts with
//! its header (`api_key`, `api_version`, `correlation_id`, `client_id`), a response with the `correlation_id`.
//!
//! [`Reader`] reads the primitive types of the protocol (fixed integers, varints, strings, bytes and arrays, in the
//! classic and in the compact encoding of the "flexible" versions, and the tagged fields, which are skipped) and never
//! panics: truncated or malformed input is a [`CodecError`]. [`Writer`] writes them. Every API of the gateway reads its
//! request and writes its response with these two, field by field, gated by the version (`apis`).

use std::fmt;

/// Input that cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    /// The message ends before the field.
    Truncated,
    /// A length or value that is not valid (`what` says which).
    Invalid(&'static str),
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodecError::Truncated => f.write_str("truncated message"),
            CodecError::Invalid(what) => write!(f, "invalid {what}"),
        }
    }
}

impl std::error::Error for CodecError {}

pub type Result<T> = std::result::Result<T, CodecError>;

/// The largest array the gateway reads: a longer one is refused before anything is allocated.
pub const MAX_ARRAY: usize = 100_000;

/// Reads the fields of one message, in order.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// What was not read yet.
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or(CodecError::Truncated)?;
        let slice = self.data.get(self.pos..end).ok_or(CodecError::Truncated)?;
        self.pos = end;
        Ok(slice)
    }

    fn fixed<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    pub fn i8(&mut self) -> Result<i8> {
        Ok(i8::from_be_bytes(self.fixed()?))
    }

    pub fn bool(&mut self) -> Result<bool> {
        Ok(self.i8()? != 0)
    }

    pub fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_be_bytes(self.fixed()?))
    }

    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.fixed()?))
    }

    pub fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_be_bytes(self.fixed()?))
    }

    pub fn uuid(&mut self) -> Result<[u8; 16]> {
        self.fixed()
    }

    /// An unsigned varint (at most 5 bytes).
    pub fn uvarint(&mut self) -> Result<u32> {
        let mut value: u32 = 0;
        for i in 0..5 {
            let byte = self.fixed::<1>()?[0];
            value |= u32::from(byte & 0x7f) << (7 * i);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(CodecError::Invalid("varint"))
    }

    /// A length of the classic encoding: an `i16` or `i32`, where `-1` is null.
    fn length(&mut self, wide: bool) -> Result<Option<usize>> {
        let n = if wide {
            i64::from(self.i32()?)
        } else {
            i64::from(self.i16()?)
        };
        match n {
            -1 => Ok(None),
            n if n < 0 => Err(CodecError::Invalid("length")),
            n => Ok(Some(
                usize::try_from(n).map_err(|_| CodecError::Invalid("length"))?,
            )),
        }
    }

    /// A length of the compact encoding: the varint is the length plus one, and `0` is null.
    fn compact_length(&mut self) -> Result<Option<usize>> {
        match self.uvarint()? {
            0 => Ok(None),
            n => Ok(Some(n as usize - 1)),
        }
    }

    fn text(bytes: &[u8]) -> Result<String> {
        String::from_utf8(bytes.to_vec()).map_err(|_| CodecError::Invalid("string"))
    }

    pub fn nullable_string(&mut self, compact: bool) -> Result<Option<String>> {
        let length = if compact {
            self.compact_length()?
        } else {
            self.length(false)?
        };
        length.map(|n| Self::text(self.take(n)?)).transpose()
    }

    pub fn string(&mut self, compact: bool) -> Result<String> {
        self.nullable_string(compact)?
            .ok_or(CodecError::Invalid("null string"))
    }

    pub fn nullable_bytes(&mut self, compact: bool) -> Result<Option<&'a [u8]>> {
        let length = if compact {
            self.compact_length()?
        } else {
            self.length(true)?
        };
        length.map(|n| self.take(n)).transpose()
    }

    pub fn bytes(&mut self, compact: bool) -> Result<&'a [u8]> {
        Ok(self.nullable_bytes(compact)?.unwrap_or_default())
    }

    /// The length of an array; `None` is a null array. A length above [`MAX_ARRAY`] or above what is left (every
    /// element has at least one byte) is refused.
    pub fn array_len(&mut self, compact: bool) -> Result<Option<usize>> {
        let n = if compact {
            self.compact_length()?
        } else {
            self.length(true)?
        };
        if let Some(n) = n
            && (n > MAX_ARRAY || n > self.remaining())
        {
            return Err(CodecError::Invalid("array length"));
        }
        Ok(n)
    }

    /// Reads an array with `item`; a null array is empty.
    pub fn array<T>(
        &mut self,
        compact: bool,
        mut item: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        let n = self.array_len(compact)?.unwrap_or(0);
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(item(self)?);
        }
        Ok(out)
    }

    /// Skips the tagged fields of a flexible version (none of them is read by the gateway).
    pub fn tagged_fields(&mut self) -> Result<()> {
        let count = self.uvarint()?;
        for _ in 0..count {
            self.uvarint()?;
            let size = self.uvarint()? as usize;
            self.take(size)?;
        }
        Ok(())
    }

    /// The tagged fields, only in a flexible version.
    pub fn tags_if(&mut self, flexible: bool) -> Result<()> {
        if flexible {
            self.tagged_fields()
        } else {
            Ok(())
        }
    }
}

/// Writes the fields of one message, in order.
#[derive(Debug, Default, Clone)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn i8(&mut self, v: i8) -> &mut Self {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn bool(&mut self, v: bool) -> &mut Self {
        self.i8(i8::from(v))
    }

    pub fn i16(&mut self, v: i16) -> &mut Self {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn i32(&mut self, v: i32) -> &mut Self {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn i64(&mut self, v: i64) -> &mut Self {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn uuid(&mut self, v: &[u8; 16]) -> &mut Self {
        self.buf.extend_from_slice(v);
        self
    }

    pub fn uvarint(&mut self, mut v: u32) -> &mut Self {
        while v >= 0x80 {
            self.buf.push((v as u8) | 0x80);
            v >>= 7;
        }
        self.buf.push(v as u8);
        self
    }

    fn len(&mut self, n: Option<usize>, compact: bool, wide: bool) -> &mut Self {
        match (n, compact) {
            (None, true) => self.uvarint(0),
            (Some(n), true) => self.uvarint(u32::try_from(n + 1).unwrap_or(u32::MAX)),
            (None, false) if wide => self.i32(-1),
            (None, false) => self.i16(-1),
            (Some(n), false) if wide => self.i32(i32::try_from(n).unwrap_or(i32::MAX)),
            (Some(n), false) => self.i16(i16::try_from(n).unwrap_or(i16::MAX)),
        }
    }

    pub fn nullable_string(&mut self, v: Option<&str>, compact: bool) -> &mut Self {
        self.len(v.map(str::len), compact, false);
        if let Some(v) = v {
            self.buf.extend_from_slice(v.as_bytes());
        }
        self
    }

    pub fn string(&mut self, v: &str, compact: bool) -> &mut Self {
        self.nullable_string(Some(v), compact)
    }

    pub fn nullable_bytes(&mut self, v: Option<&[u8]>, compact: bool) -> &mut Self {
        self.len(v.map(<[u8]>::len), compact, true);
        if let Some(v) = v {
            self.buf.extend_from_slice(v);
        }
        self
    }

    pub fn bytes(&mut self, v: &[u8], compact: bool) -> &mut Self {
        self.nullable_bytes(Some(v), compact)
    }

    pub fn array_len(&mut self, n: usize, compact: bool) -> &mut Self {
        self.len(Some(n), compact, true)
    }

    pub fn null_array(&mut self, compact: bool) -> &mut Self {
        self.len(None, compact, true)
    }

    /// Writes an array with `item`.
    pub fn array<T>(
        &mut self,
        items: &[T],
        compact: bool,
        mut item: impl FnMut(&mut Self, &T),
    ) -> &mut Self {
        self.array_len(items.len(), compact);
        for value in items {
            item(self, value);
        }
        self
    }

    /// No tagged fields, in a flexible version.
    pub fn tags_if(&mut self, flexible: bool) -> &mut Self {
        if flexible {
            self.uvarint(0);
        }
        self
    }

    pub fn raw(&mut self, bytes: &[u8]) -> &mut Self {
        self.buf.extend_from_slice(bytes);
        self
    }
}

/// The header of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestHeader {
    pub api_key: i16,
    pub api_version: i16,
    pub correlation_id: i32,
    pub client_id: Option<String>,
}

impl RequestHeader {
    /// Reads the header of a request: version 1 (`client_id`), and version 2 (its tagged fields too) when the API
    /// version is flexible (`flexible`, which needs the key and version just read).
    pub fn read(r: &mut Reader<'_>, flexible: impl Fn(i16, i16) -> bool) -> Result<Self> {
        let api_key = r.i16()?;
        let api_version = r.i16()?;
        let correlation_id = r.i32()?;
        let client_id = r.nullable_string(false)?;
        if flexible(api_key, api_version) {
            r.tagged_fields()?;
        }
        Ok(Self {
            api_key,
            api_version,
            correlation_id,
            client_id,
        })
    }
}

/// The size of the next frame in `buf`, when its 4 bytes are there: `Ok(None)` waits for more, a size that is negative
/// or above `max` is an error (the connection is closed: the stream cannot be read any further).
pub fn frame_size(buf: &[u8], max: usize) -> Result<Option<usize>> {
    let Some(head) = buf.get(..4) else {
        return Ok(None);
    };
    let size = i32::from_be_bytes([head[0], head[1], head[2], head[3]]);
    let size = usize::try_from(size).map_err(|_| CodecError::Invalid("frame size"))?;
    if size > max {
        return Err(CodecError::Invalid("frame size"));
    }
    Ok(Some(size))
}

/// The whole frame of a response: the size, the `correlation_id`, the tagged fields of a flexible response header and
/// the body.
pub fn response_frame(correlation_id: i32, flexible_header: bool, body: &[u8]) -> Vec<u8> {
    let header = if flexible_header { 5 } else { 4 };
    let size = header + body.len();
    let mut out = Vec::with_capacity(4 + size);
    out.extend_from_slice(&i32::try_from(size).unwrap_or(i32::MAX).to_be_bytes());
    out.extend_from_slice(&correlation_id.to_be_bytes());
    if flexible_header {
        out.push(0);
    }
    out.extend_from_slice(body);
    out
}

#[cfg(test)]
mod tests;
