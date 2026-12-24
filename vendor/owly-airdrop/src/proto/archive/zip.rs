//! ZIP archives (`application/zip`), which Apple devices upload in place of a
//! CPIO one as soon as a file is 8 GiB or larger, more than an odc header can
//! say. Both the reader and the writer stream: the listing at the archive's
//! end is only checked for being there.
//!
//! The writer lays the archive out as macOS does: no root entry and no `./`,
//! folders and empty files stored, every other file deflated with its
//! checksum and sizes after it, and sizes and offsets kept modulo 2^32
//! instead of in ZIP64 records.

use std::fmt;

use flate2::{Compression, Crc, Decompress, FlushDecompress, Status};

use super::compress::{Deflater, GZIP_PIECE, LAST_BLOCK, Probe};
use super::cpio::{Entry, Event, MAX_NAME, MODE_DIR, MODE_FILE};

const LOCAL: [u8; 4] = *b"PK\x03\x04";
const DESCRIPTOR: [u8; 4] = *b"PK\x07\x08";
const CENTRAL: [u8; 4] = *b"PK\x01\x02";
const END: [u8; 4] = *b"PK\x05\x06";
/// ZIP64's end record and its locator. macOS writes neither.
const END64: [u8; 4] = *b"PK\x06\x06";
const END64_LOCATOR: [u8; 4] = *b"PK\x06\x07";

/// Flag bits: encrypted; checksum and sizes follow the data.
const ENCRYPTED: u16 = 1;
const STREAMED: u16 = 8;

const STORE: u16 = 0;
const DEFLATE: u16 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    BadRecord(&'static str),
    /// A valid archive, but not one that can be read as it streams in.
    Unsupported(&'static str),
    Deflate(String),
    /// The data doesn't match its checksum or sizes.
    Mismatch,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadRecord(what) => write!(f, "bad ZIP archive: {what}"),
            Error::Unsupported(what) => write!(f, "unsupported ZIP archive: {what}"),
            Error::Deflate(e) => write!(f, "bad deflate data in a ZIP archive: {e}"),
            Error::Mismatch => f.write_str("ZIP checksum mismatch"),
        }
    }
}

impl std::error::Error for Error {}

fn u16_at(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes([b[at], b[at + 1]]) as usize
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// A push-based ZIP reader: feed it bytes, get back the events a CPIO
/// archive's reader gives. A streamed file's size isn't known until its end,
/// so its [Entry] says 0.
#[derive(Debug)]
pub struct Reader {
    state: State,
    /// The record being collected.
    buf: Vec<u8>,
    inflate: Decompress,
    /// Of the current entry's data so far: checksum, and packed and unpacked
    /// sizes.
    crc: Crc,
    packed: u64,
    size: u64,
    entries: u64,
    /// The listing at the end has begun: no more entries.
    listing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Record,
    /// The current entry's data. `sums` is what its header said of it, or
    /// `None` when a descriptor after it will.
    Deflated { sums: Option<Sums> },
    Stored { left: u32, sums: Sums },
    Descriptor,
    EntryEnd,
    Done,
}

/// Checksum, and packed and unpacked sizes modulo 2^32.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sums(u32, u32, u32);

impl Default for Reader {
    fn default() -> Self {
        Self::new()
    }
}

impl Reader {
    pub fn new() -> Self {
        Reader {
            state: State::Record,
            buf: Vec::new(),
            inflate: Decompress::new(false),
            crc: Crc::new(),
            packed: 0,
            size: 0,
            entries: 0,
            listing: false,
        }
    }

    pub fn is_done(&self) -> bool {
        self.state == State::Done
    }

    /// Reads from the start of `input`, inflating into `out`, which must not
    /// be empty. Returns how many bytes were used and the event they
    /// completed, if any. `(0, None)` means more input is needed, or that the
    /// archive is over.
    pub fn feed<'a>(&mut self, input: &'a [u8], out: &'a mut [u8]) -> Result<(usize, Option<Event<'a>>), Error> {
        let mut pos = 0;
        loop {
            let rest = &input[pos..];
            match self.state {
                State::Done => return Ok((pos, None)),
                State::Record => {
                    let want = record_len(&self.buf)?;
                    pos += self.collect(rest, want);
                    if self.buf.len() < want {
                        return Ok((pos, None));
                    }
                    // What was collected may say that there's more to the record.
                    if record_len(&self.buf)? > want {
                        continue;
                    }
                    let record = std::mem::take(&mut self.buf);
                    if let Some(event) = self.record(&record)? {
                        return Ok((pos, Some(event)));
                    }
                }
                State::Deflated { sums } => {
                    let (in_before, out_before) = (self.inflate.total_in(), self.inflate.total_out());
                    let status = self
                        .inflate
                        .decompress(rest, out, FlushDecompress::None)
                        .map_err(|e| Error::Deflate(e.to_string()))?;
                    let used = (self.inflate.total_in() - in_before) as usize;
                    let produced = (self.inflate.total_out() - out_before) as usize;
                    pos += used;
                    self.packed += used as u64;
                    self.size += produced as u64;
                    self.crc.update(&out[..produced]);
                    if status == Status::StreamEnd {
                        self.state = match sums {
                            Some(sums) => self.check(sums)?,
                            None => State::Descriptor,
                        };
                    }
                    if produced > 0 {
                        return Ok((pos, Some(Event::Data(&out[..produced]))));
                    }
                    if status != Status::StreamEnd && used == 0 {
                        if rest.is_empty() {
                            return Ok((pos, None));
                        }
                        return Err(Error::Deflate("the stream stalled".into()));
                    }
                }
                State::Stored { left: 0, sums } => self.state = self.check(sums)?,
                State::Stored { left, sums } => {
                    let n = rest.len().min(left as usize);
                    if n == 0 {
                        return Ok((pos, None));
                    }
                    self.packed += n as u64;
                    self.size += n as u64;
                    self.crc.update(&rest[..n]);
                    self.state = State::Stored { left: left - n as u32, sums };
                    return Ok((pos + n, Some(Event::Data(&rest[..n]))));
                }
                State::Descriptor => {
                    // Sizes of 4 bytes, as macOS writes them whatever the file's size, or of 8.
                    let want = if self.buf.len() < 16 { 16 } else { 24 };
                    pos += self.collect(rest, want);
                    if self.buf.len() < want {
                        return Ok((pos, None));
                    }
                    let b = &self.buf;
                    if b[..4] != DESCRIPTOR {
                        return Err(Error::BadRecord("no descriptor after a file"));
                    }
                    if want == 16 {
                        let sums = Sums(u32_at(b, 4), u32_at(b, 8), u32_at(b, 12));
                        match self.check(sums) {
                            Ok(state) => self.state = state,
                            // Perhaps the longer kind, whose first half was read.
                            Err(_) => continue,
                        }
                    } else if (u64_at(b, 8), u64_at(b, 16)) == (self.packed, self.size) {
                        self.state = self.check(Sums(u32_at(b, 4), self.packed as u32, self.size as u32))?;
                    } else {
                        return Err(Error::Mismatch);
                    }
                    self.buf.clear();
                }
                State::EntryEnd => {
                    self.state = State::Record;
                    return Ok((pos, Some(Event::EntryEnd)));
                }
            }
        }
    }

    /// Takes what the record needs to be `want` bytes long from `input`.
    fn collect(&mut self, input: &[u8], want: usize) -> usize {
        let n = input.len().min(want - self.buf.len());
        self.buf.extend_from_slice(&input[..n]);
        n
    }

    /// The entry's data is complete: is it what `sums` say?
    fn check(&self, sums: Sums) -> Result<State, Error> {
        if sums == Sums(self.crc.sum(), self.packed as u32, self.size as u32) {
            Ok(State::EntryEnd)
        } else {
            Err(Error::Mismatch)
        }
    }

    /// A whole record.
    fn record(&mut self, b: &[u8]) -> Result<Option<Event<'static>>, Error> {
        match *b.first_chunk::<4>().unwrap() {
            LOCAL if !self.listing => self.entry(b).map(|e| Some(Event::Entry(e))),
            LOCAL => Err(Error::BadRecord("a file after the listing")),
            END => {
                // The count is modulo 2^16, or all ones when ZIP64's end record has it.
                let count = u16_at(b, 10) as u16;
                if count != self.entries as u16 && count != u16::MAX {
                    return Err(Error::BadRecord("its listing doesn't match its files"));
                }
                self.state = State::Done;
                Ok(Some(Event::Trailer))
            }
            _ => {
                self.listing = true;
                Ok(None)
            }
        }
    }

    /// A local header, with its name: an entry begins.
    fn entry(&mut self, b: &[u8]) -> Result<Entry, Error> {
        let (flags, method) = (u16_at(b, 6) as u16, u16_at(b, 8) as u16);
        let sums = Sums(u32_at(b, 14), u32_at(b, 18), u32_at(b, 22));
        let name = std::str::from_utf8(&b[30..30 + u16_at(b, 26)]).map_err(|_| Error::BadRecord("a name isn't UTF-8"))?;
        if flags & ENCRYPTED != 0 {
            return Err(Error::Unsupported("encrypted"));
        }
        let streamed = flags & STREAMED != 0;
        // A folder's name ends in a slash.
        let folder = name.strip_suffix('/');
        if folder.is_some() && (streamed || sums != Sums(0, 0, 0)) {
            return Err(Error::BadRecord("a folder with data"));
        }
        self.state = match method {
            DEFLATE => {
                self.inflate.reset(false);
                State::Deflated { sums: (!streamed).then_some(sums) }
            }
            // Nothing marks the end of a stored file's data but its size.
            STORE if !streamed && sums.1 == sums.2 => State::Stored { left: sums.1, sums },
            STORE => return Err(Error::Unsupported("a stored file of unknown size")),
            _ => return Err(Error::Unsupported("a compression other than deflate")),
        };
        self.crc.reset();
        (self.packed, self.size) = (0, 0);
        self.entries += 1;
        Ok(Entry {
            name: folder.unwrap_or(name).into(),
            mode: if folder.is_some() { MODE_DIR | 0o755 } else { MODE_FILE | 0o644 },
            size: if streamed { 0 } else { sums.2.into() },
            nlink: 1,
            ino: 0,
            uid: 0,
            gid: 0,
            mtime: 0,
        })
    }
}

/// How long the record that starts with `b` is, as far as `b` can tell: its
/// signature, then its fixed part, then what that says follows.
fn record_len(b: &[u8]) -> Result<usize, Error> {
    let Some(signature) = b.first_chunk::<4>() else {
        return Ok(4);
    };
    let (fixed, lengths): (usize, &[usize]) = match *signature {
        LOCAL => (30, &[26, 28]),
        CENTRAL => (46, &[28, 30, 32]),
        END => (22, &[20]),
        END64 => (12, &[]),
        END64_LOCATOR => (20, &[]),
        _ => return Err(Error::BadRecord("unknown record")),
    };
    if b.len() < fixed {
        return Ok(fixed);
    }
    if *signature == LOCAL && u16_at(b, 26) >= MAX_NAME {
        return Err(Error::BadRecord("a name is too long"));
    }
    if *signature == END64 {
        // Its fixed fields; more would be extensions nobody writes.
        return match u64_at(b, 4) {
            n @ 44..=4096 => Ok(fixed + n as usize),
            _ => Err(Error::BadRecord("bad ZIP64 record")),
        };
    }
    Ok(fixed + lengths.iter().map(|&at| u16_at(b, at)).sum::<usize>())
}

/// Most entries: the end record counts them in 16 bits.
pub const MAX_ENTRIES: usize = u16::MAX as usize;

/// macOS's extra field with a file's times (and, in a local header, its owner).
const TIMES: [u8; 2] = *b"UX";

/// Writes an archive as it streams out: [entry](Writer::entry), its
/// [data](Writer::data), [end_entry](Writer::end_entry), and so on, then
/// [finish](Writer::finish). Each returns the bytes to send so far.
pub struct Writer {
    level: Compression,
    /// Bytes returned so far: the next header's offset.
    written: u64,
    /// The listing for the end.
    listing: Vec<u8>,
    entries: usize,
    current: Option<Current>,
}

struct Current {
    name: String,
    mode: u32,
    mtime: u32,
    offset: u64,
    /// `None` for a folder or an empty file, which has no data at all.
    deflate: Option<Deflater>,
    probe: Probe,
    piece: Vec<u8>,
    crc: Crc,
    packed: u64,
    size: u64,
}

impl Writer {
    pub fn new(level: Compression) -> Self {
        Writer {
            level,
            written: 0,
            listing: Vec::new(),
            entries: 0,
            current: None,
        }
    }

    /// Starts `entry`, named as in a CPIO archive. Its root entry has no place in a ZIP one.
    pub fn entry(&mut self, entry: &Entry) -> Vec<u8> {
        let mut name = entry.name.strip_prefix("./").unwrap_or(&entry.name).to_string();
        if name == "." {
            return Vec::new();
        }
        if entry.is_dir() {
            name.push('/');
        }
        let current = Current {
            name,
            mode: entry.mode,
            mtime: entry.mtime as u32,
            offset: self.written,
            deflate: (entry.is_file() && entry.size > 0).then(|| Deflater::new(self.level)),
            probe: Probe::default(),
            piece: Vec::new(),
            crc: Crc::new(),
            packed: 0,
            size: 0,
        };
        let mut out = LOCAL.to_vec();
        current.common(&mut out, Sums(0, 0, 0));
        let owner = [entry.uid as u16, entry.gid as u16].map(u16::to_le_bytes);
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(current.name.as_bytes());
        current.times(&mut out, &owner.concat());
        self.written += out.len() as u64;
        self.current = Some(current);
        out
    }

    pub fn data(&mut self, mut data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let Some(c) = &mut self.current else { return out };
        while !data.is_empty() {
            let n = data.len().min(GZIP_PIECE - c.piece.len());
            c.piece.extend_from_slice(&data[..n]);
            data = &data[n..];
            if c.piece.len() == GZIP_PIECE {
                c.flush_piece(&mut out);
            }
        }
        self.written += out.len() as u64;
        out
    }

    pub fn end_entry(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        let Some(mut c) = self.current.take() else { return out };
        c.flush_piece(&mut out);
        let mut sums = Sums(0, 0, 0);
        if c.deflate.is_some() {
            out.extend_from_slice(&LAST_BLOCK);
            c.packed += LAST_BLOCK.len() as u64;
            sums = Sums(c.crc.sum(), c.packed as u32, c.size as u32);
            out.extend_from_slice(&DESCRIPTOR);
            sums.write(&mut out);
        }
        self.written += out.len() as u64;
        self.entries += 1;

        let l = &mut self.listing;
        l.extend_from_slice(&CENTRAL);
        // Made on Unix, which gives the mode below its meaning.
        l.extend_from_slice(&[21, 3]);
        c.common(l, sums);
        l.extend_from_slice(&12u16.to_le_bytes());
        // No comment, on the first disk, no internal attributes.
        l.extend_from_slice(&[0; 6]);
        l.extend_from_slice(&(c.mode << 16 | 0x4000).to_le_bytes());
        l.extend_from_slice(&(c.offset as u32).to_le_bytes());
        l.extend_from_slice(c.name.as_bytes());
        c.times(l, &[]);
        out
    }

    pub fn finish(self) -> Vec<u8> {
        let mut out = self.listing;
        let len = out.len() as u32;
        out.extend_from_slice(&END);
        // On the first disk, as is the listing.
        out.extend_from_slice(&[0; 4]);
        for _ in 0..2 {
            out.extend_from_slice(&(self.entries as u16).to_le_bytes());
        }
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(self.written as u32).to_le_bytes());
        out.extend_from_slice(&[0; 2]);
        out
    }
}

impl Current {
    fn flush_piece(&mut self, out: &mut Vec<u8>) {
        let Some(deflate) = &mut self.deflate else { return };
        if self.piece.is_empty() {
            return;
        }
        let before = out.len();
        self.crc.update(&self.piece);
        self.size += self.piece.len() as u64;
        deflate.piece(&self.piece, &mut self.probe, out);
        self.packed += (out.len() - before) as u64;
        self.piece.clear();
    }

    /// The fields a local header and the listing share, up to the name's length.
    fn common(&self, out: &mut Vec<u8>, sums: Sums) {
        let [version, flags, method] = if self.deflate.is_some() { [20, STREAMED, DEFLATE] } else { [10, 0, STORE] };
        // The MS-DOS time is left at its first day: "UX" has the real one.
        for field in [version, flags, method, 0, 0x21] {
            out.extend_from_slice(&field.to_le_bytes());
        }
        sums.write(out);
        out.extend_from_slice(&(self.name.len() as u16).to_le_bytes());
    }

    /// The "UX" field: accessed, modified, and `rest`.
    fn times(&self, out: &mut Vec<u8>, rest: &[u8]) {
        out.extend_from_slice(&TIMES);
        out.extend_from_slice(&(8 + rest.len() as u16).to_le_bytes());
        for _ in 0..2 {
            out.extend_from_slice(&self.mtime.to_le_bytes());
        }
        out.extend_from_slice(rest);
    }
}

impl Sums {
    fn write(self, out: &mut Vec<u8>) {
        for v in [self.0, self.1, self.2] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::cpio::tests::file;
    use super::*;

    /// Every entry of an archive fed `step` bytes at a time.
    fn read(archive: &[u8], step: usize) -> Result<Vec<(Entry, Vec<u8>)>, Error> {
        let mut reader = Reader::new();
        let mut entries: Vec<(Entry, Vec<u8>)> = Vec::new();
        let mut out = [0; 1000];
        for mut input in archive.chunks(step) {
            loop {
                let (n, event) = reader.feed(input, &mut out)?;
                input = &input[n..];
                match event {
                    Some(Event::Entry(e)) => entries.push((e, Vec::new())),
                    Some(Event::Data(d)) => entries.last_mut().unwrap().1.extend_from_slice(d),
                    Some(Event::EntryEnd | Event::Trailer) => {}
                    None if n == 0 => break,
                    None => {}
                }
            }
            assert!(input.is_empty(), "the reader takes everything but what follows the end");
        }
        if reader.is_done() { Ok(entries) } else { Err(Error::BadRecord("truncated")) }
    }

    fn write(entries: &[(Entry, Vec<u8>)], step: usize) -> Vec<u8> {
        let mut w = Writer::new(Compression::fast());
        let mut out = Vec::new();
        for (entry, data) in entries {
            out.extend(w.entry(entry));
            for piece in data.chunks(step) {
                out.extend(w.data(piece));
            }
            out.extend(w.end_entry());
        }
        out.extend(w.finish());
        out
    }

    fn dir(name: &str) -> (Entry, Vec<u8>) {
        let (mut entry, data) = file(name, b"", 0);
        entry.mode = MODE_DIR | 0o755;
        (entry, data)
    }

    fn noise(n: usize) -> Vec<u8> {
        let mut x = 0x2545_f491_4f6c_dd1du64;
        std::iter::repeat_with(|| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .take(n)
        .collect()
    }

    #[test]
    fn round_trips() {
        let text = b"compresses well, ".repeat(40_000);
        let entries = [
            dir("."),
            file("./한글 é.txt", b"hi", 1),
            dir("./folder"),
            file("./folder/video.mov", &noise(3 * GZIP_PIECE + 77), 2),
            file("./folder/empty", b"", 3),
            file("./folder/text.txt", &text, 4),
        ];
        let archive = write(&entries, 1 << 16);
        assert_eq!(write(&entries, 999), archive);
        assert!(archive.len() < 3 * GZIP_PIECE + text.len() / 2, "the text shrinks, the video doesn't grow");
        for step in [1, 7, 1000, archive.len()] {
            let got = read(&archive, step).unwrap();
            // No root entry, and names without "./".
            assert_eq!(got.len(), entries.len() - 1);
            for ((e, data), (want, wanted)) in got.iter().zip(&entries[1..]) {
                assert_eq!(e.name, want.name[2..]);
                assert_eq!((e.is_dir(), e.is_file()), (want.is_dir(), want.is_file()));
                assert!(data == wanted, "{}", e.name);
            }
        }
        if let Some(path) = std::env::var_os("OWLY_DUMP_ZIP") {
            std::fs::write(path, &archive).unwrap();
        }
    }

    #[test]
    fn damage_and_truncation_are_refused() {
        let archive = write(&[file("./a", b"some words, and some more words", 1), file("./b", b"", 2)], 64);
        for cut in 0..archive.len() {
            assert!(read(&archive[..cut], 16).is_err(), "cut at {cut}");
        }
        // The descriptor's checksum and sizes.
        let at = archive.windows(4).position(|w| w == DESCRIPTOR).unwrap();
        for i in at + 4..at + 16 {
            let mut bad = archive.clone();
            bad[i] ^= 1;
            assert_eq!(read(&bad, 64), Err(Error::Mismatch));
        }
        assert!(read(b"070707 is a CPIO archive", 64).is_err());
        // A listing of other files.
        let mut bad = archive.clone();
        let n = bad.len();
        bad[n - 12] = 9;
        assert!(read(&bad, 64).is_err());
    }

    #[test]
    fn sizes_can_be_before_the_data_or_zip64() {
        let (data, name) = (b"stored as it is", b"x");
        let mut crc = Crc::new();
        crc.update(data);
        let len = (data.len() as u32).to_le_bytes();
        let mut stored = LOCAL.to_vec();
        stored.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0]);
        for field in [crc.sum().to_le_bytes(), len, len, [1, 0, 0, 0]] {
            stored.extend_from_slice(&field);
        }
        stored.extend_from_slice(name);
        stored.extend_from_slice(data);
        let mut end = END.to_vec();
        end.extend_from_slice(&[0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        stored.extend_from_slice(&end);
        assert_eq!(read(&stored, 5).unwrap()[0].1, data);

        // A descriptor with sizes of 8 bytes, and ZIP64's records at the end.
        let mut long = write(&[file("./x", data, 1)], 64);
        let at = long.windows(4).position(|w| w == DESCRIPTOR).unwrap();
        let sizes = [8, 12].map(|i| u64::from(u32_at(&long, at + i)).to_le_bytes()).concat();
        long.splice(at + 8..at + 16, sizes);
        let at = long.windows(4).position(|w| w == END).unwrap();
        let mut end64 = END64.to_vec();
        end64.extend_from_slice(&44u64.to_le_bytes());
        end64.extend_from_slice(&[0; 44]);
        end64.extend_from_slice(&END64_LOCATOR);
        end64.extend_from_slice(&[0; 16]);
        long.splice(at..at, end64);
        assert_eq!(read(&long, 3).unwrap()[0].1, data);
    }

    #[test]
    fn what_cant_be_streamed_is_refused() {
        let archive = write(&[file("./a", b"abc", 1)], 64);
        for (at, value, what) in [
            (6, 9, "encrypted"),
            (8, 0, "a stored file of unknown size"),
            (8, 12, "a compression other than deflate"),
        ] {
            let mut bad = archive.clone();
            bad[at] = value;
            assert_eq!(read(&bad, 64), Err(Error::Unsupported(what)));
        }
        let mut folder = write(&[file("./a", b"abc", 1)], 64);
        folder[30] = b'/';
        assert_eq!(read(&folder, 64), Err(Error::BadRecord("a folder with data")));
    }
}
