//! Pictures: the plugin carries one worn picture for each piece (drawn by
//! `tools/gen_mob_looks.py`) and makes the rest from it at start-up: other skin colours, the
//! item's icon and the picture for babies. A player's skin (a custom head) becomes a face
//! the same way.

/// A picture in memory: RGBA, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

/// The alpha the drawn pictures mark skin with (see `gen_mob_looks.py`).
const SKIN_ALPHA: u8 = 254;
/// The zombie skin the pictures are drawn in.
const DRAWN_SKIN: [u8; 3] = [92, 138, 66];

/// The biggest side of a custom head's picture.
const MAX_SIDE: u32 = 512;

impl Picture {
    pub fn new(w: usize, h: usize) -> Picture {
        Picture { w, h, px: vec![[0; 4]; w * h] }
    }

    pub fn at(&self, x: usize, y: usize) -> [u8; 4] {
        self.px[y * self.w + x]
    }

    pub fn set(&mut self, x: usize, y: usize, c: [u8; 4]) {
        self.px[y * self.w + x] = c;
    }

    pub fn decode(bytes: &[u8]) -> Result<Picture, String> {
        let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
        d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut r = d.read_info().map_err(|e| e.to_string())?;
        let (w, h) = r.info().size();
        if w > MAX_SIDE || h > MAX_SIDE {
            return Err(format!("it is {w}x{h}: at most {MAX_SIDE}x{MAX_SIDE}"));
        }
        let mut buf = vec![0; r.output_buffer_size().ok_or("it is too big")?];
        let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let buf = &buf[..info.buffer_size()];
        let px = match info.color_type {
            png::ColorType::Rgba => buf.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect(),
            png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).map(|c| [c[0], c[0], c[0], c[1]]).collect(),
            other => return Err(format!("its colours are of a kind that is not known ({other:?})")),
        };
        Ok(Picture { w: w as usize, h: h as usize, px })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let raw: Vec<u8> = self.px.iter().flatten().copied().collect();
        // Writing to memory with a size that matches cannot fail.
        if let Ok(mut w) = e.write_header() {
            let _ = w.write_image_data(&raw);
        }
        out
    }

    /// Copy a rectangle of `from` onto one of this picture, stretched to fit (nearest pixel).
    fn stretch(&mut self, from: &Picture, [sx, sy, sw, sh]: [usize; 4], [dx, dy, dw, dh]: [usize; 4]) {
        for y in 0..dh {
            for x in 0..dw {
                let (fx, fy) = (sx + (2 * x + 1) * sw / (2 * dw), sy + (2 * y + 1) * sh / (2 * dh));
                self.set(dx + x, dy + y, from.at(fx, fy));
            }
        }
    }

    /// The same, but leaving what is there where `from` is see-through.
    fn overlay(&mut self, from: &Picture, [sx, sy, sw, sh]: [usize; 4], [dx, dy, dw, dh]: [usize; 4]) {
        for y in 0..dh {
            for x in 0..dw {
                let c = from.at(sx + (2 * x + 1) * sw / (2 * dw), sy + (2 * y + 1) * sh / (2 * dh));
                if c[3] > 127 {
                    self.set(dx + x, dy + y, c);
                }
            }
        }
    }

    /// The picture with its marked skin in another colour, and the mark taken off.
    pub fn with_skin(&self, skin: Option<[u8; 3]>) -> Picture {
        let mut out = self.clone();
        for c in &mut out.px {
            if c[3] == SKIN_ALPHA {
                if let Some(skin) = skin {
                    // How light the pixel is against the drawn skin, on the new one.
                    let light = c[..3].iter().map(|v| *v as u32).sum::<u32>() as f32 / DRAWN_SKIN.iter().map(|v| *v as u32).sum::<u32>() as f32;
                    for (v, s) in c.iter_mut().zip(skin) {
                        *v = (s as f32 * light).round().min(255.0) as u8;
                    }
                }
                c[3] = 255;
            }
        }
        out
    }
}

/// Where a piece is worn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    Head,
    Chest,
    Legs,
    Feet,
}

/// A box of the body in a worn picture: its corner, width, height and depth in pixels.
#[derive(Clone, Copy)]
struct Part(usize, usize, usize, usize, usize);

const HEAD: Part = Part(0, 0, 8, 8, 8);
const HAT: Part = Part(32, 0, 8, 8, 8);
const BODY: Part = Part(16, 16, 8, 12, 4);
const ARM: Part = Part(40, 16, 4, 12, 4);
const LEG: Part = Part(0, 16, 4, 12, 4);

impl Part {
    /// Its six faces as [x, y, w, h]: right, front, left, back, top, bottom.
    fn faces(self) -> [[usize; 4]; 6] {
        let Part(u, v, w, h, d) = self;
        [[u, v + d, d, h], [u + d, v + d, w, h], [u + d + w, v + d, d, h], [u + 2 * d + w, v + d, w, h], [u + d, v, w, d], [u + d + w, v, w, d]]
    }

    /// The same box, only rows `from` to `to` of its sides.
    fn front(self) -> [usize; 4] {
        self.faces()[1]
    }
}

fn scaled(r: [usize; 4], k: usize) -> [usize; 4] {
    r.map(|v| v * k)
}

/// The picture for a baby: Java draws babies with boxes of their own (64x64, as the game's
/// `humanoid_baby` pictures). Each face of the grown-up box is squeezed onto the baby's.
pub fn baby(worn: &Picture, piece: Piece) -> Picture {
    let k = worn.w / 64;
    let mut out = Picture::new(64 * k, 64 * k);
    let mut put = |from: Part, rows: Option<(usize, usize)>, to: Part, over: bool| {
        for (i, (mut s, d)) in from.faces().into_iter().zip(to.faces()).enumerate() {
            if let (Some((y, h)), true) = (rows, i < 4) {
                s[1] += y;
                s[3] = h;
            }
            if over { out.overlay(worn, scaled(s, k), scaled(d, k)) } else { out.stretch(worn, scaled(s, k), scaled(d, k)) }
        }
    };
    match piece {
        Piece::Head => {
            // A baby's head has no outer layer: hats go straight onto it.
            put(HEAD, None, Part(0, 0, 9, 8, 8), false);
            put(HAT, None, Part(0, 0, 9, 8, 8), true);
        }
        Piece::Chest => {
            put(BODY, None, Part(0, 17, 6, 5, 3), false);
            put(ARM, None, Part(30, 25, 2, 5, 3), false);
            put(ARM, None, Part(30, 17, 2, 5, 3), false);
        }
        Piece::Legs => {
            put(BODY, Some((7, 5)), Part(0, 36, 6, 2, 3), false);
            put(LEG, None, Part(18, 24, 3, 4, 3), false);
            put(LEG, None, Part(18, 17, 3, 4, 3), false);
        }
        Piece::Feet => {
            put(LEG, Some((9, 3)), Part(0, 25, 3, 1, 3), false);
            put(LEG, Some((9, 3)), Part(0, 29, 3, 1, 3), false);
        }
    }
    out
}

/// The item's icon, 16x16: the piece seen from the front.
pub fn icon(worn: &Picture, piece: Piece) -> Picture {
    let k = worn.w / 64;
    let mut out = Picture::new(16, 16);
    let mut put = |part: Part, rows: (usize, usize), to: [usize; 4]| {
        let [x, y, w, _] = part.front();
        out.overlay(worn, scaled([x, y + rows.0, w, rows.1], k), to);
    };
    match piece {
        Piece::Head => {
            put(HEAD, (0, 8), [1, 1, 14, 14]);
            put(HAT, (0, 8), [1, 1, 14, 14]);
        }
        Piece::Chest => {
            put(ARM, (0, 12), [0, 2, 4, 12]);
            put(ARM, (0, 12), [12, 2, 4, 12]);
            put(BODY, (0, 12), [4, 2, 8, 12]);
        }
        Piece::Legs => {
            put(BODY, (7, 5), [4, 1, 8, 4]);
            put(LEG, (0, 12), [4, 4, 4, 11]);
            put(LEG, (0, 12), [8, 4, 4, 11]);
        }
        Piece::Feet => {
            put(LEG, (4, 8), [1, 3, 6, 12]);
            put(LEG, (4, 8), [9, 3, 6, 12]);
        }
    }
    out
}

/// A player skin as a worn face. The head of a skin is laid out just as a helmet is, so this
/// is the skin's top quarter (a 64x64 or an old 64x32 skin, or a bigger one of that shape).
pub fn face_of_skin(skin: &Picture) -> Result<Picture, String> {
    if skin.w < 64 || !skin.w.is_power_of_two() || (skin.h != skin.w && skin.h * 2 != skin.w) {
        return Err(format!("it is {}x{}: a skin is 64x64, 64x32, or two, four or eight times that", skin.w, skin.h));
    }
    let mut out = Picture::new(skin.w, skin.w / 2);
    for y in 0..skin.w / 4 {
        for x in 0..skin.w {
            let mut c = skin.at(x, y);
            // The game draws the head itself solid, whatever its picture says.
            c[3] = if x < skin.w / 2 || c[3] > 127 { 255 } else { 0 };
            out.set(x, y, c);
        }
    }
    // Old skins with a solid outer layer have none: the game leaves it out too.
    let hat = HAT.faces().map(|f| scaled(f, skin.w / 64));
    if hat.iter().all(|&[x, y, w, h]| (y..y + h).all(|j| (x..x + w).all(|i| out.at(i, j)[3] == 255))) {
        for [x, y, w, h] in hat {
            (y..y + h).for_each(|j| (x..x + w).for_each(|i| out.set(i, j, [0; 4])));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face() -> Picture {
        Picture::decode(include_bytes!("../assets/faces/shaggy.png")).unwrap()
    }

    #[test]
    fn pictures_survive_a_round_trip() {
        let p = face();
        assert_eq!((p.w, p.h), (64, 32));
        assert_eq!(Picture::decode(&p.encode()).unwrap(), p);
        assert!(Picture::decode(b"junk").is_err());
    }

    #[test]
    fn skin_takes_another_colour_and_hair_does_not() {
        let p = face();
        let (green, tan) = (p.with_skin(None), p.with_skin(Some([176, 155, 110])));
        let skin = p.px.iter().filter(|c| c[3] == SKIN_ALPHA).count();
        assert!(skin > 60, "the face shows skin");
        assert!(green.px.iter().chain(&tan.px).all(|c| c[3] == 0 || c[3] == 255));
        for ((a, b), c) in p.px.iter().zip(&green.px).zip(&tan.px) {
            assert_eq!(a[..3], b[..3]);
            if a[3] == SKIN_ALPHA {
                assert!(c[0] >= c[2] && c != b);
            } else {
                assert_eq!(b, c);
            }
        }
    }

    #[test]
    fn babies_and_icons_are_drawn() {
        let p = face().with_skin(None);
        let b = baby(&p, Piece::Head);
        assert_eq!((b.w, b.h), (64, 64));
        // The front of a baby's head is at (8, 8), 9 wide: solid, as the grown-up's is.
        assert!((8..16).all(|y| (8..17).all(|x| b.at(x, y)[3] == 255)));
        let i = icon(&p, Piece::Head);
        assert_eq!((i.w, i.h, i.at(0, 0)[3], i.at(8, 8)[3]), (16, 16, 0, 255));
        for piece in [Piece::Chest, Piece::Legs, Piece::Feet] {
            let mut solid = Picture::new(128, 64);
            solid.px.fill([9, 9, 9, 255]);
            assert_eq!(baby(&solid, piece).w, 128);
            assert!(icon(&solid, piece).px.iter().any(|c| c[3] == 255));
        }
    }

    #[test]
    fn skins_become_faces() {
        let mut skin = Picture::new(64, 64);
        skin.px.fill([200, 150, 120, 255]);
        let f = face_of_skin(&skin).unwrap();
        assert_eq!((f.w, f.h, f.at(10, 10)[3], f.at(45, 10)[3], f.at(20, 24)[3]), (64, 32, 255, 0, 0));
        skin.set(45, 10, [0; 4]);
        assert_eq!(face_of_skin(&skin).unwrap().at(46, 10)[3], 255, "a hat with a gap in it is a hat");
        assert!(face_of_skin(&Picture::new(16, 16)).is_err() && face_of_skin(&Picture::new(64, 48)).is_err());
    }
}
