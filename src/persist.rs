//! The file format, all numbers little-endian:
//!
//! ```text
//! "VINDEX\r\n"  version u32
//! dim, m, ef_construction, selection, seed, vectors, upper blocks, copies, entry   (u64 each)
//! vectors f32[]  attributes u32[]  levels u8[]  ground links u32[]  upper links u32[]
//! copies (node u32, id u32)[]
//! CRC-32 of everything before it, u32
//! ```

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use crate::graph::Graph;
use crate::random::level;
use crate::{Config, Error, Index, Selection};

/// Contains a line break, so that a transfer in text mode damages it visibly (like PNG).
const MAGIC: &[u8; 8] = b"VINDEX\r\n";
const VERSION: u32 = 1;
const NO_ENTRY: u64 = u64::MAX;

impl Index {
    pub fn to_bytes(&self) -> Vec<u8> {
        let copies: Vec<u32> =
            self.copies.iter().flat_map(|(node, ids)| ids.iter().flat_map(|id| [*node, *id])).collect();
        let header = [
            self.dim as u64,
            self.config.m as u64,
            self.config.ef_construction as u64,
            u64::from(self.config.selection == Selection::Closest),
            self.config.seed,
            self.len() as u64,
            (self.graph.upper.len() / self.graph.block(1)) as u64,
            copies.len() as u64 / 2,
            self.entry().map_or(NO_ENTRY, u64::from),
        ];
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend(header.iter().flat_map(|x| x.to_le_bytes()));
        out.extend(self.vectors.iter().flat_map(|x| x.to_le_bytes()));
        out.extend(self.attributes.iter().flat_map(|x| x.to_le_bytes()));
        out.extend_from_slice(&self.graph.levels);
        for links in [&self.graph.ground, &self.graph.upper, &copies] {
            out.extend(links.iter().flat_map(|x| x.to_le_bytes()));
        }
        out.extend_from_slice(&crc32(&out).to_le_bytes());
        out
    }

    /// Never panics, whatever the bytes are.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        if reader.take(8)? != MAGIC {
            return Err(Error::Damaged("it does not start like an index"));
        }
        match u32::from_le_bytes(reader.array()?) {
            VERSION => {}
            other => return Err(Error::Version(other)),
        }
        let header = Header::read(&mut reader)?;
        // The size is checked before anything is allocated: a damaged count must not ask for
        // terabytes of memory.
        if header.body_size() != Some(reader.0.len() as u128) {
            return Err(Error::Damaged("the length does not fit the header"));
        }
        let (content, checksum) = bytes.split_at(bytes.len() - 4);
        if crc32(content).to_le_bytes() != checksum {
            return Err(Error::Damaged("the checksum does not match"));
        }
        header.read_index(&mut reader)
    }

    /// Replaces the file in one step: a crash leaves the old file or the new one.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        let path = path.as_ref();
        let mut name = path.file_name().ok_or(Error::Config("the path has no file name"))?.to_owned();
        name.push(".partial");
        let partial = path.with_file_name(name);
        let mut file = File::create(&partial)?;
        file.write_all(&self.to_bytes())?;
        file.sync_all()?;
        fs::rename(&partial, path)?;
        if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
            File::open(folder)?.sync_all()?;
        }
        Ok(())
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        Index::from_bytes(&fs::read(path)?)
    }
}

struct Header {
    dim: usize,
    config: Config,
    count: usize,
    upper_blocks: usize,
    copies: usize,
    entry: u64,
}

impl Header {
    fn read(reader: &mut Reader) -> Result<Self, Error> {
        let mut next = || reader.array().map(u64::from_le_bytes);
        let mut size = || next().and_then(|x| usize::try_from(x).map_err(|_| Error::Damaged("a size is too large")));
        let (dim, m, ef_construction) = (size()?, size()?, size()?);
        let selection = match next()? {
            0 => Selection::Diverse,
            1 => Selection::Closest,
            _ => return Err(Error::Damaged("unknown selection")),
        };
        let config = Config { m, ef_construction, selection, seed: next()? };
        let mut size = || next().and_then(|x| usize::try_from(x).map_err(|_| Error::Damaged("a size is too large")));
        let (count, upper_blocks, copies) = (size()?, size()?, size()?);
        Ok(Header { dim, config, count, upper_blocks, copies, entry: next()? })
    }

    /// Bytes after the header, or `None` if that is beyond any real file.
    fn body_size(&self) -> Option<u128> {
        let (count, m) = (self.count as u128, self.config.m as u128);
        let per_vector = (self.dim as u128).checked_mul(4)?.checked_add(4 + 1)?.checked_add(m.checked_mul(8)? + 4)?;
        let upper = (self.upper_blocks as u128).checked_mul(4 * (m + 1))?;
        count.checked_mul(per_vector)?.checked_add(upper)?.checked_add(8 * self.copies as u128)?.checked_add(4)
    }

    fn read_index(&self, reader: &mut Reader) -> Result<Index, Error> {
        let mut index = Index::new(self.dim, self.config).map_err(|_| Error::Damaged("invalid settings"))?;
        let m = self.config.m;
        index.vectors = reader.numbers(self.count * self.dim)?.map(f32::from_bits).collect();
        index.attributes = reader.numbers(self.count)?.collect();
        let levels = reader.take(self.count)?.to_vec();
        let ground = reader.numbers(self.count * (2 * m + 1))?.collect();
        let upper = reader.numbers(self.upper_blocks * (m + 1))?.collect();
        let copies: Vec<u32> = reader.numbers(2 * self.copies)?.collect();

        if levels.iter().map(|level| usize::from(*level)).sum::<usize>() != self.upper_blocks {
            return Err(Error::Damaged("the levels do not fit the upper links"));
        }
        let entry = match self.entry {
            NO_ENTRY => None,
            node if node < self.count as u64 => Some(node as u32),
            _ => return Err(Error::Damaged("the entry point does not exist")),
        };
        index.graph = Graph::from_parts(m, levels, ground, upper, entry);
        for (id, attribute) in index.attributes.iter().enumerate() {
            index.by_attribute.entry(*attribute).or_default().push(id as u32);
        }
        for [node, id] in copies.as_chunks::<2>().0 {
            index.copies.entry(*node).or_default().push(*id);
        }
        index.check_structure()?;
        Ok(index)
    }
}

impl Index {
    /// A checksum shows that a file did not change by accident. These checks make sure that a
    /// file which was written wrongly cannot cause a panic later.
    fn check_structure(&self) -> Result<(), Error> {
        let count = self.len() as u32;
        if self.vectors.chunks_exact(self.dim).any(|vector| self.check_vector(vector).is_err()) {
            return Err(Error::Damaged("a vector has an invalid component"));
        }
        let top = match self.entry() {
            Some(entry) => self.level(entry),
            None if count == 0 => 0,
            None => return Err(Error::Damaged("there is no entry point")),
        };
        let mut is_copy = vec![false; self.len()];
        for (node, ids) in &self.copies {
            for id in ids {
                let fresh = *id < count && node < id && !std::mem::replace(&mut is_copy[*id as usize], true);
                if !fresh || self.vector(*node) != self.vector(*id) {
                    return Err(Error::Damaged("a copy is not equal to its node"));
                }
            }
        }
        if self.copies.keys().chain(&self.entry()).any(|node| is_copy[*node as usize]) {
            return Err(Error::Damaged("a copy is used as a node"));
        }
        for node in 0..count {
            let expected = if is_copy[node as usize] { 0 } else { level(self.config.seed, node, self.config.m) };
            if self.level(node) != expected || expected > top {
                return Err(Error::Damaged("a node has the wrong level"));
            }
            for layer in 0..=self.level(node) {
                self.check_links(node, layer, &is_copy)?;
            }
        }
        Ok(())
    }

    fn check_links(&self, node: u32, layer: usize, is_copy: &[bool]) -> Result<(), Error> {
        if self.graph.stored_length(node, layer) > self.graph.capacity(layer) {
            return Err(Error::Damaged("a link list is too long"));
        }
        let valid = |link: &u32| {
            (*link as usize) < self.len() && *link != node && !is_copy[*link as usize] && self.level(*link) >= layer
        };
        if self.neighbours(node, layer).iter().all(valid) {
            Ok(())
        } else {
            Err(Error::Damaged("a link points to a node that is not on its layer"))
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let (taken, rest) = self.0.split_at_checked(length).ok_or(Error::Damaged("it ends too early"))?;
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        Ok(self.take(N)?.try_into().expect("take returns the requested length"))
    }

    fn numbers(&mut self, count: usize) -> Result<impl Iterator<Item = u32> + 'a, Error> {
        let (numbers, _) = self.take(4 * count)?.as_chunks::<4>();
        Ok(numbers.iter().map(|bytes| u32::from_le_bytes(*bytes)))
    }
}

/// CRC-32 as in zip and PNG. Finds every change of up to 32 neighbouring bits.
fn crc32(bytes: &[u8]) -> u32 {
    static TABLE: [u32; 256] = crc32_table();
    !bytes.iter().fold(!0, |crc, byte| (crc >> 8) ^ TABLE[usize::from(crc as u8 ^ byte)])
}

const fn crc32_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut value = i as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 { (value >> 1) ^ 0xEDB8_8320 } else { value >> 1 };
            bit += 1;
        }
        table[i] = value;
        i += 1;
    }
    table
}

/// Gives a changed file a valid checksum again. For tests of the checks behind the checksum.
#[doc(hidden)]
pub fn repair_checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let checksum = crc32(&bytes[..end]);
    bytes[end..].copy_from_slice(&checksum.to_le_bytes());
}

#[cfg(test)]
mod tests {
    #[test]
    fn crc32_gives_the_published_check_value() {
        assert_eq!(super::crc32(b"123456789"), 0xCBF4_3926);
    }
}
