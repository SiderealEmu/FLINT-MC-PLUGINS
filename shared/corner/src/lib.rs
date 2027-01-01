//! Who stands where in the upper corners of a player's screen.
//!
//! Bedrock shows the pictures of one corner at a time, so what two plugins draw there belongs in the same one. Maps
//! tells where a player's minimap is ([`say`]), and whoever draws there too stands beside it. (No part of Flint's API is
//! in here, so that plugins built for different versions of it can share this.)

/// Maps says: where a player's minimap is now.
pub const PLACE: &str = "maps:place";
/// Has Maps say it for everybody.
pub const ASK: &str = "maps:place?";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corner {
    Left,
    Top,
    Right,
}

/// A picture on the screen, as Flint's `ScreenPicture` counts: from the corner's side, or for `Top` its middle from the
/// screen's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub corner: Corner,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// What Maps says of a player, by their id while they are here. None: they have no minimap.
pub fn say(player: i32, place: Option<Place>) -> String {
    let Some(p) = place else { return format!("{player}|none") };
    let corner = match p.corner {
        Corner::Left => "left",
        Corner::Top => "top",
        Corner::Right => "right",
    };
    format!("{player}|{corner}|{}|{}|{}|{}", p.x, p.y, p.width, p.height)
}

pub fn read(said: &str) -> Option<(i32, Option<Place>)> {
    let mut words = said.split('|');
    let player = words.next()?.parse().ok()?;
    let corner = match words.next()? {
        "none" => return Some((player, None)),
        "left" => Corner::Left,
        "top" => Corner::Top,
        "right" => Corner::Right,
        _ => return None,
    };
    let mut number = || words.next()?.parse::<i32>().ok().filter(|n| n.abs() <= 1000);
    Some((player, Some(Place { corner, x: number()?, y: number()?, width: number()?, height: number()? })))
}

/// Effects Java shows in its second row of icons (`MobEffect.isBeneficial` is false).
const SECOND_ROW: [&str; 21] = [
    "slowness", "mining_fatigue", "instant_damage", "nausea", "blindness", "hunger", "weakness", "poison", "wither", "glowing", "levitation", "unluck", "darkness",
    "bad_omen", "wind_charged", "weaving", "oozing", "infested", "trial_omen", "raid_omen", "freezing",
];

/// How far from the side and from the top a picture stands in a corner. Both games show the icons of a player's effects
/// at the top right: Bedrock in a column down the side, so there it stands beside them; Java in two rows, 24 pixels high
/// (at 1 and at 27), and it goes below those.
pub fn away<'a>(corner: Corner, bedrock: bool, mut effects: impl Iterator<Item = &'a str>) -> (i32, u8) {
    match corner {
        Corner::Top => (0, 3),
        Corner::Left => (3, 3),
        Corner::Right if bedrock => (if effects.next().is_some() { 31 } else { 3 }, 3),
        Corner::Right => (3, effects.map(|id| if SECOND_ROW.contains(&id.trim_start_matches("minecraft:")) { 53 } else { 27 }).max().unwrap_or(3)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_clear_of_the_icons_of_effects() {
        let place = |corner, bedrock, ids: &[&str]| away(corner, bedrock, ids.iter().copied());
        assert_eq!(place(Corner::Right, false, &[]), (3, 3));
        assert_eq!(place(Corner::Right, false, &["minecraft:speed", "minecraft:night_vision"]), (3, 27));
        assert_eq!(place(Corner::Right, false, &["minecraft:poison", "minecraft:speed"]), (3, 53));
        assert_eq!([place(Corner::Left, false, &["minecraft:poison"]), place(Corner::Top, false, &["minecraft:speed"])], [(3, 3), (0, 3)]);
        assert_eq!([place(Corner::Right, true, &["minecraft:speed"]), place(Corner::Right, true, &[]), place(Corner::Left, true, &["minecraft:speed"])], [(31, 3), (3, 3), (3, 3)]);
    }

    #[test]
    fn what_is_said_is_read() {
        for corner in [Corner::Left, Corner::Top, Corner::Right] {
            let p = Some(Place { corner, x: -7, y: 53, width: 70, height: 77 });
            assert_eq!(read(&say(12, p)), Some((12, p)));
        }
        assert_eq!(read(&say(-3, None)), Some((-3, None)));
        assert!(["", "x|none", "1", "1|middle|1|1|1|1", "1|left|1|1|1", "1|left|1|1|1|99999"].iter().all(|t| read(t).is_none()));
    }
}
