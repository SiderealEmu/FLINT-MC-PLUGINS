#!/usr/bin/env python3
"""Makes Emberdeep's world files (plugins/emberdeep/data/ and the list of them in src/files.rs):

    python3 tools/emberdeep/gen.py [another folder]

tall/ holds what replaces the files of the same path when the Nether is to be 192 blocks high.

Everything is drawn or computed here; nothing comes from another pack or mod.
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import biomes, common, feats, plants, structures, terrain

PICK = '''/// The files of a new Nether: 128 blocks high, or 192.
pub fn for_world(tall: bool) -> impl Iterator<Item = (&'static str, &'static [u8])> {
    let instead = |path: &str| FILES.iter().any(|(p, _)| p.strip_prefix("tall/") == Some(path));
    FILES.iter().filter_map(move |(path, bytes)| match path.strip_prefix("tall/") {
        Some(high) => tall.then_some((high, *bytes)),
        None => (!tall || !instead(path)).then_some((*path, *bytes)),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_heights_have_every_file_once() {
        for tall in [false, true] {
            let mut paths: Vec<_> = super::for_world(tall).map(|f| f.0).collect();
            paths.sort();
            let all = paths.len();
            paths.dedup();
            assert_eq!(paths.len(), all);
            assert!(paths.contains(&"minecraft/dimension/the_nether.json") && !paths.iter().any(|p| p.starts_with("tall/")));
            let (_, dimension) = super::for_world(tall).find(|f| f.0 == "minecraft/dimension/the_nether.json").unwrap();
            assert_eq!(std::str::from_utf8(dimension).unwrap().contains("nether_tall"), tall);
        }
    }
}
'''

plants.build()
biomes.build()
biomes.tags()
terrain.build(biomes.BIOMES)
structures.build()
feats.build()
home = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/emberdeep')
out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(home, 'data')
common.write_all(out)
if len(sys.argv) < 2:
    with open(os.path.join(home, 'src/files.rs'), 'w') as f:
        f.write('//! The world files, in the order of their paths. Written by tools/emberdeep/gen.py.\n\n#[rustfmt::skip]\npub static FILES: &[(&str, &[u8])] = &[\n')
        f.writelines(f'    ("{p}", include_bytes!("../data/{p}")),\n' for p in sorted(common.FILES))
        f.write('];\n\n' + PICK)
print(len(common.FILES), 'files', sum(map(len, common.FILES.values())), 'bytes')
