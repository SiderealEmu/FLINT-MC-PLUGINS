//! What is made of the land already drawn, or of the world itself, on another core: the zoomed
//! out tiles and the 3D ones. It takes longer than all else, and nobody in the game waits for it.

use crate::config::DIMENSIONS;
use crate::files::{write_changed, write_new};
use crate::mesh;
use crate::render::{Layer, NETHER, Place, TILES_AT, TileKey, ZOOMS, div, mesh_file, tile_file};
use crate::scan::Chunk;
use crate::tile::Tile;
use flint_plugin::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// Flat and zoomed out tiles a job has just written, so that it need not read them again.
pub type Made = HashMap<TileKey, Tile>;

/// What one job makes.
#[derive(Clone, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Far {
    /// Zoomed out tiles to put together again: which quarters. Those farther out follow by themselves.
    pub zooms: Vec<(TileKey, u8)>,
    /// 3D tiles, by the flat tile they are in: a bit for each of the 4 by 4.
    pub meshes: Vec<(Place, u16)>,
    /// Those beside land that changed: to be made again if they are there.
    pub beside: Vec<(Place, u16)>,
}

/// The tile one zoom farther out that a tile is a part of, and the bit of its quarter there.
pub fn parent((dim, layer, zoom, x, z): TileKey) -> Option<(TileKey, u8)> {
    (zoom + 1 < ZOOMS).then(|| ((dim, layer, zoom + 1, div(x, 2), div(z, 2)), 1 << ((z & 1) * 2 + (x & 1))))
}

impl Far {
    pub fn is_empty(&self) -> bool {
        self.zooms.is_empty() && self.meshes.is_empty() && self.beside.is_empty()
    }

    /// Make the files; the paths of those that changed.
    pub fn make(self, made: Made) -> Vec<String> {
        let mut new = put_together(TILES_AT, self.zooms, made);
        let mut todo: BTreeMap<Place, u16> = self.meshes.into_iter().collect();
        for (at, mask) in self.beside {
            *todo.entry(at).or_default() |= those_there(TILES_AT, at, mask);
        }
        for (at, mask) in todo {
            meshes(at, mask, &mut new);
        }
        new
    }
}

/// Zoomed out tiles from the files of the closer ones, up to the farthest.
fn put_together(root: &str, zooms: Vec<(TileKey, u8)>, mut made: Made) -> Vec<String> {
    let path = |k| format!("{root}{}", tile_file(k));
    let read = |k| Tile::decode(&std::fs::read(path(k)).ok()?);
    // Closer levels first, so each is put together once.
    let order = |(dim, layer, zoom, x, z): TileKey| (zoom, dim, layer, x, z);
    let mut todo: BTreeMap<(u8, u8, Layer, i32, i32), u8> = zooms.into_iter().map(|(k, q)| (order(k), q)).collect();
    let mut new = Vec::new();
    while let Some(((zoom, dim, layer, x, z), quarters)) = todo.pop_first() {
        let k = (dim, layer, zoom, x, z);
        // Nobody asks for those still closer again.
        made.retain(|k, _| k.2 + 1 >= zoom);
        let old = read(k);
        let mut changed = old.is_none();
        let mut tile = old.unwrap_or_default();
        for (qx, qz) in (0..4).filter(|q| quarters >> q & 1 == 1).map(|q| (q & 1, q >> 1)) {
            let closer = (dim, layer, zoom - 1, x * 2 + qx, z * 2 + qz);
            let on_disk = if made.contains_key(&closer) { None } else { read(closer) };
            if let Some(t) = made.get(&closer).or(on_disk.as_ref()) {
                changed |= tile.put_quarter(qx as usize, qz as usize, t);
            }
        }
        if changed {
            if let Some(path) = write_changed(&path(k), &tile) {
                new.push(path);
                made.insert(k, tile);
            }
            if let Some((k, quarter)) = parent(k) {
                *todo.entry(order(k)).or_default() |= quarter;
            }
        }
    }
    new
}

/// The place of a 3D tile in a flat one, by its bit.
fn mesh_at(at: Place, i: i32) -> (i32, i32) {
    (at.1 * 4 + i % 4, at.2 * 4 + i / 4)
}

/// Which of these 3D tiles have a file.
fn those_there(root: &str, at: Place, mask: u16) -> u16 {
    let there = |i: &i32| {
        let (x, z) = mesh_at(at, *i);
        std::fs::exists(format!("{root}{}", mesh_file(at.0, x, z))).unwrap_or(false)
    };
    (0..16).filter(|i| mask >> i & 1 == 1).filter(there).fold(0, |m, i| m | 1 << i)
}

/// The 3D tiles in a flat tile.
fn meshes(at: Place, mask: u16, new: &mut Vec<String>) {
    let dim = at.0;
    let mut chunks: HashMap<(i32, i32), Option<Rc<Chunk>>> = HashMap::new();
    for i in (0..16).filter(|i| mask >> i & 1 == 1) {
        let (mx, mz) = mesh_at(at, i);
        // Row by row: what lies behind is not needed again.
        chunks.retain(|(_, z), _| *z >= mz * 2 - 1);
        let around: mesh::Around = std::array::from_fn(|i| {
            let (x, z) = (mx * 2 - 1 + i as i32 % 4, mz * 2 - 1 + i as i32 / 4);
            let read = || server::read_chunk(ChunkPos { dimension: DIMENSIONS[dim as usize].0, x, z }).map(|d| Rc::new(Chunk::new(d)));
            chunks.entry((x, z)).or_insert_with(read).clone()
        });
        if let Some(data) = mesh::build(&around, dim == NETHER) {
            new.extend(write_new(&format!("{TILES_AT}{}", mesh_file(dim, mx, mz)), &data));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Cut, tests::chunk};
    use crate::tile::Part;

    #[test]
    fn a_3d_tile_beside_is_made_again_if_it_is_there() {
        let dir = std::env::temp_dir().join(format!("maps-beside-{}", std::process::id()));
        let root = format!("{}/", dir.to_str().unwrap());
        // The second in the last row of the flat tile at -1 -1.
        write_new(&format!("{root}{}", mesh_file(0, -3, -1)), &[1]).unwrap();
        assert_eq!((those_there(&root, (0, -1, -1), u16::MAX), those_there(&root, (0, -1, -1), 1), those_there(&root, (0, 0, 0), u16::MAX)), (1 << 13, 0, 0));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_new_tile_shows_at_every_zoom() {
        let dir = std::env::temp_dir().join(format!("maps-far-{}", std::process::id()));
        let root = format!("{}/", dir.to_str().unwrap());
        let c = chunk(|_, y, _| if y < 4 { "minecraft:stone" } else { "minecraft:air" });
        let mut t = Tile::default();
        t.put(0, 0, &Part::new(&c, &c.columns(Cut::Top)));
        let k = (0, Layer::Surface, 0, -1, 2);
        write_new(&format!("{root}{}", tile_file(k)), &t.encode()).unwrap();
        let up = parent(k).unwrap();
        assert_eq!(up, ((0, Layer::Surface, 1, -1, 1), 2));
        let new = put_together(&root, vec![up], Made::new());
        assert_eq!(new.len(), ZOOMS as usize - 1);
        assert!(new[4].ends_with("/surface/5/-1_0.fmt"), "{}", new[4]);
        let far = Tile::decode(&std::fs::read(&new[0]).unwrap()).unwrap();
        assert_eq!((far.cells[64].block, far.cells[63].block, far.blocks.as_slice()), (1, 0, &[String::new(), "stone".into()][..]));
        assert!(put_together(&root, vec![up], Made::new()).is_empty(), "nothing is new");
        // From memory the same comes of it as from the files.
        let files = || new.iter().map(|f| std::fs::read(f).unwrap()).collect::<Vec<_>>();
        let before = files();
        new.iter().for_each(|f| std::fs::remove_file(f).unwrap());
        std::fs::remove_file(format!("{root}{}", tile_file(k))).unwrap();
        assert_eq!(put_together(&root, vec![up], [(k, t)].into()), new);
        assert!(before == files());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
