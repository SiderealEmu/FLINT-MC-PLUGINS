//! What `build.rs` made of [`list`](crate::list) when the plugin was built. Drawing the rock
//! formations takes a while, and a server gives a plugin little time to start.

pub struct Named {
    pub id: &'static str,
    /// The vanilla biome it is most like.
    pub like: &'static str,
    pub cave: bool,
}

include!(concat!(env!("OUT_DIR"), "/names.rs"));

/// Path, 1 for a file to merge, and contents, each with its length in front.
static FILES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/files.bin"));

pub struct Made {
    pub path: &'static str,
    pub merge: bool,
    pub contents: &'static [u8],
}

pub fn files() -> impl Iterator<Item = Made> {
    let mut rest = FILES;
    std::iter::from_fn(move || {
        let mut part = || {
            let (n, after) = rest.split_first_chunk::<4>()?;
            let (part, after) = after.split_at(u32::from_le_bytes(*n) as usize);
            rest = after;
            Some(part)
        };
        let path = std::str::from_utf8(part()?).expect("a path");
        Some(Made { path, merge: part()? == [1], contents: part()? })
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn everything_is_in() {
        let all = crate::list::all();
        let built = crate::pack::build(&all);
        let made: Vec<_> = super::files().map(|f| crate::pack::File { path: f.path.into(), merge: f.merge, contents: f.contents.into() }).collect();
        assert!(built == made);
        assert!(all.iter().map(|b| b.id).eq(super::BIOMES.iter().map(|b| b.id)));
    }
}
