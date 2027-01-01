//! The pictures and models, made by `tools/gen_haversack.py`, which writes this list too.

/// The cloth of each colour: by the dye that makes it.
pub static CLOTH: &[(&str, &[u8])] = &[
    ("plain", include_bytes!("../assets/cloth_plain.png")),
    ("white", include_bytes!("../assets/cloth_white.png")),
    ("orange", include_bytes!("../assets/cloth_orange.png")),
    ("magenta", include_bytes!("../assets/cloth_magenta.png")),
    ("light_blue", include_bytes!("../assets/cloth_light_blue.png")),
    ("yellow", include_bytes!("../assets/cloth_yellow.png")),
    ("lime", include_bytes!("../assets/cloth_lime.png")),
    ("pink", include_bytes!("../assets/cloth_pink.png")),
    ("gray", include_bytes!("../assets/cloth_gray.png")),
    ("light_gray", include_bytes!("../assets/cloth_light_gray.png")),
    ("cyan", include_bytes!("../assets/cloth_cyan.png")),
    ("purple", include_bytes!("../assets/cloth_purple.png")),
    ("blue", include_bytes!("../assets/cloth_blue.png")),
    ("brown", include_bytes!("../assets/cloth_brown.png")),
    ("green", include_bytes!("../assets/cloth_green.png")),
    ("red", include_bytes!("../assets/cloth_red.png")),
    ("black", include_bytes!("../assets/cloth_black.png")),
];

pub const CLOTH_MODEL: &str = include_str!("../assets/cloth.json");
/// The straps round the shoulders, in the picture of the tier.
pub const STRAPS_MODEL: &str = include_str!("../assets/straps.json");

/// A model and its pictures, by the names its faces have for them.
pub type Frame = (&'static str, &'static [(&'static str, &'static [u8])]);

/// What holds the pack of each tier together.
pub static FRAMES: &[Frame] = &[
    (
        include_str!("../assets/frame_leather.json"),
        &[
            ("metal", include_bytes!("../assets/metal_leather.png")),
            ("strap", include_bytes!("../assets/strap_leather.png")),
        ],
    ),
    (
        include_str!("../assets/frame_iron.json"),
        &[
            ("metal", include_bytes!("../assets/metal_iron.png")),
            ("strap", include_bytes!("../assets/strap_iron.png")),
        ],
    ),
    (
        include_str!("../assets/frame_diamond.json"),
        &[
            ("metal", include_bytes!("../assets/metal_diamond.png")),
            ("roll", include_bytes!("../assets/roll_diamond.png")),
            ("strap", include_bytes!("../assets/strap_diamond.png")),
        ],
    ),
    (
        include_str!("../assets/frame_netherite.json"),
        &[
            ("glow", include_bytes!("../assets/glow.png")),
            ("metal", include_bytes!("../assets/metal_netherite.png")),
            ("roll", include_bytes!("../assets/roll_netherite.png")),
            ("strap", include_bytes!("../assets/strap_netherite.png")),
        ],
    ),
];

/// What the items look like.
pub static ICONS: &[(&str, &[u8])] = &[
    ("leather_backpack", include_bytes!("../assets/leather_backpack.png")),
    ("iron_backpack", include_bytes!("../assets/iron_backpack.png")),
    ("diamond_backpack", include_bytes!("../assets/diamond_backpack.png")),
    ("netherite_backpack", include_bytes!("../assets/netherite_backpack.png")),
    ("magnet", include_bytes!("../assets/magnet.png")),
    ("collector", include_bytes!("../assets/collector.png")),
    ("strap", include_bytes!("../assets/strap.png")),
    ("lunch_box", include_bytes!("../assets/lunch_box.png")),
    ("workbench", include_bytes!("../assets/workbench.png")),
];

pub fn icon(name: &str) -> &'static [u8] {
    ICONS.iter().find(|i| i.0 == name).map_or(&[], |i| i.1)
}
