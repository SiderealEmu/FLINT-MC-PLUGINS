//! What Distant Horizons and a server say to each other: messages of its protocol 17, on the
//! channel `distant_horizons:msg`. Every message is the protocol's number, the message's number and
//! its fields, all with the highest byte first. A text is its length in two bytes and UTF-8.

use std::iter::once_with;

pub const CHANNEL: &str = "distant_horizons:msg";
pub const PROTOCOL: i16 = 17;

/// A section of the mod's map: 64 by 64 blocks at level 6, twice as wide for each level above.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Section {
    pub level: u8,
    pub x: i32,
    pub z: i32,
}

/// The level at which a section holds single blocks.
pub const BLOCKS: u8 = 6;

impl Section {
    /// The mod packs it into one number: 8 bits of level, 28 of x, 28 of z.
    pub fn unpack(n: i64) -> Section {
        Section { level: n as u8, x: (n << 28 >> 36) as i32, z: (n >> 36) as i32 }
    }

    /// The section one level up that this one is a quarter of.
    pub fn wider(self) -> Section {
        Section { level: self.level + 1, x: self.x >> 1, z: self.z >> 1 }
    }

    pub fn pack(self) -> i64 {
        self.level as i64 | (self.x as i64 & 0xfff_ffff) << 8 | (self.z as i64) << 36
    }

    /// How far away its farthest corner is.
    pub fn reaches(self, x: f64, z: f64) -> f64 {
        let wide = (1i64 << self.level) as f64;
        let off = |at: f64, n: i32| (n as f64 * wide - at).abs().max((n + 1) as f64 * wide - at);
        off(x, self.x).hypot(off(z, self.z))
    }

    /// How many blocks lie between a place and its nearest edge, along the longer axis.
    pub fn distance(self, x: f64, z: f64) -> f64 {
        let wide = (1i64 << self.level.min(40)) as f64;
        let off = |at: f64, n: i32| (n as f64 * wide - at).max(at - (n as f64 + 1.0) * wide).max(0.0);
        off(x, self.x).max(off(z, self.z))
    }
}

/// What a client says.
#[derive(Debug, PartialEq)]
pub enum Said {
    /// It is in this dimension and wants to know which of its saved maps that is.
    WhichLevel(String),
    /// Its settings; it asks for nothing until it gets the server's.
    Settings,
    /// It wants a section. `known`: only if it changed since then, in milliseconds.
    Wants { request: i32, level: String, section: Section, known: Option<i64> },
    /// It does not want that any more.
    Cancel(i32),
    /// Something this plugin has no use for.
    Other,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?))
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }
    fn i64(&mut self) -> Option<i64> {
        Some(i64::from_be_bytes(self.take(8)?.try_into().ok()?))
    }
    fn text(&mut self) -> Option<String> {
        let n = self.u16()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
}

/// Reads what a client sent. An error names what is wrong with it.
pub fn read(data: &[u8]) -> Result<Said, String> {
    let mut r = Reader(data);
    let version = r.u16().ok_or("an empty message")? as i16;
    if version != PROTOCOL {
        return Err(format!("it speaks version {version} of its protocol, this plugin {PROTOCOL}"));
    }
    let mut said = || {
        Some(match r.u16()? {
            3 => Said::WhichLevel(r.text()?),
            4 => Said::Settings,
            5 => Said::Cancel(r.i32()?),
            7 => {
                let (request, level, section) = (r.i32()?, r.text()?, Section::unpack(r.i64()?));
                Said::Wants { request, level, section, known: if r.take(1)? == [0] { None } else { Some(r.i64()?) } }
            }
            _ => Said::Other,
        })
    };
    said().ok_or_else(|| "a message that breaks off".into())
}

struct Writer(Vec<u8>);

impl Writer {
    fn new(message: u16) -> Writer {
        Writer::with_room(message, 0)
    }
    /// The same, with room for so many bytes of fields.
    fn with_room(message: u16, bytes: usize) -> Writer {
        Writer(Vec::with_capacity(4 + bytes)).u16(PROTOCOL as u16).u16(message)
    }
    fn bytes(mut self, b: &[u8]) -> Self {
        self.0.extend_from_slice(b);
        self
    }
    fn u16(self, n: u16) -> Self {
        self.bytes(&n.to_be_bytes())
    }
    fn i32(self, n: i32) -> Self {
        self.bytes(&n.to_be_bytes())
    }
    fn i64(self, n: i64) -> Self {
        self.bytes(&n.to_be_bytes())
    }
    fn flag(self, b: bool) -> Self {
        self.bytes(&[b as u8])
    }
    fn text(self, s: &str) -> Self {
        self.u16(s.len() as u16).bytes(s.as_bytes())
    }
}

/// Which map of the client's this dimension is: `world` is this server's world, letters, digits,
/// `-` and `_`. `now` in milliseconds.
pub fn level(dimension: &str, world: &str, now: i64) -> Vec<u8> {
    Writer::new(2).text(dimension).text(world).text(&level_key(dimension, world)).i64(now).0
}

/// How the client names the dimension when it asks for its land.
pub fn level_key(dimension: &str, world: &str) -> String {
    format!("{world}@{dimension}")
}

/// How many sections a second a client may ask about whether they changed.
const CHECKS: i32 = 50;

/// What the server allows: land up to `distance` chunks away, so many requests at a time.
pub fn settings(distance: i32, requests: i32, kilobytes: i32) -> Vec<u8> {
    Writer::new(4)
        .bytes(&[2]) // land is sent as whole chunks
        .i32(distance)
        .i32(0) // no border round a centre
        .i32(0)
        .i32(0)
        .i32(requests)
        .flag(true) // changes are sent as they happen
        .i32(distance)
        .flag(true) // and the client asks what changed since it was last here,
        .i32(distance)
        .i32(CHECKS)
        .i32(kilobytes)
        .0
}

/// Why there is no land for a request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum No {
    TooMany = 0,
    TooFar = 1,
    Never = 2,
    /// Ask for the four smaller sections instead.
    Split = 3,
}

pub fn refuse(request: i32, no: No, why: &str) -> Vec<u8> {
    Writer::new(6).i32(request).i32(no as i32).text(why).0
}

/// "It is as you know it."
pub fn unchanged(request: i32) -> Vec<u8> {
    Writer::new(8).i32(request).flag(false).0
}

/// The largest piece of a section in one message (one may have 1 MiB).
const PIECE: usize = 1_000_000;

/// The land of a section: its pieces, then the answer that names them. `buffer` is any number not
/// in use. (Each is written only when it is its turn, as they are large.)
pub fn land(request: i32, buffer: i32, land: &[u8]) -> impl Iterator<Item = Vec<u8>> {
    // (No beacons.)
    pieces(buffer, land).chain(once_with(move || Writer::new(8).i32(request).flag(true).i32(buffer).i32(0).0))
}

/// The land of a section nobody asked for, because it changed. `level`: see `level_key`.
pub fn news(level: &str, buffer: i32, land: &[u8]) -> impl Iterator<Item = Vec<u8>> {
    pieces(buffer, land).chain(once_with(move || Writer::new(9).text(level).i32(buffer).i32(0).0))
}

fn pieces(buffer: i32, land: &[u8]) -> impl Iterator<Item = Vec<u8>> {
    land.chunks(PIECE)
        .enumerate()
        .map(move |(i, piece)| Writer::with_room(10, piece.len() + 9).i32(buffer).i32(piece.len() as i32).bytes(piece).flag(i == 0).0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_pack_and_unpack() {
        for (x, z) in [(0, 0), (-1, 5), (7, -9), (-460_000, 460_000)] {
            let s = Section { level: 6, x, z };
            assert_eq!(Section::unpack(s.pack()), s);
        }
        assert_eq!(Section { level: 6, x: 1, z: 0 }.pack(), 6 | 1 << 8);
        assert_eq!(Section { level: 6, x: 0, z: 1 }.pack(), 6 | 1 << 36);
    }

    #[test]
    fn distance_is_to_the_nearest_edge() {
        assert_eq!(Section { level: 6, x: 0, z: 0 }.reaches(4.0, 19.0), 75.0);
        assert_eq!(Section { level: 6, x: -1, z: 0 }.reaches(-4.0, 19.0), 75.0);
        let s = Section { level: 6, x: 1, z: -1 };
        assert_eq!(s.distance(70.0, -3.0), 0.0);
        assert_eq!(s.distance(0.0, -3.0), 64.0);
        assert_eq!(s.distance(138.0, 5.0), 10.0);
    }

    #[test]
    fn a_request_is_read() {
        let s = Section { level: 6, x: 3, z: -4 };
        let m = Writer::new(7).i32(9).text("w@minecraft:overworld").i64(s.pack()).flag(false).0;
        assert_eq!(read(&m), Ok(Said::Wants { request: 9, level: "w@minecraft:overworld".into(), section: s, known: None }));
        let m = Writer::new(7).i32(9).text("w").i64(s.pack()).flag(true).i64(77).0;
        assert_eq!(read(&m), Ok(Said::Wants { request: 9, level: "w".into(), section: s, known: Some(77) }));
        assert!(read(&m[..m.len() - 3]).is_err());
        assert!(read(&[0, 16, 0, 3]).unwrap_err().contains("version 16"));
        assert!(read(&[]).is_err());
    }

    #[test]
    fn land_goes_out_in_pieces() {
        let bytes = vec![1; PIECE + 10];
        let parts: Vec<_> = land(5, 77, &bytes).collect();
        assert_eq!(parts.len(), 3);
        assert_eq!((parts[0].last(), parts[1].last()), (Some(&1), Some(&0)));
        assert_eq!(&parts[2], &[0, 17, 0, 8, 0, 0, 0, 5, 1, 0, 0, 0, 77, 0, 0, 0, 0]);
        assert_eq!(news("w", 77, &[1]).last().unwrap(), [0, 17, 0, 9, 0, 1, b'w', 0, 0, 0, 77, 0, 0, 0, 0]);
    }
}
