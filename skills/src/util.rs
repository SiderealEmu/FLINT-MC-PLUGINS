//! Small helpers around the server's calls.

use crate::items::base;
use flint_plugin::prelude::*;

/// xorshift64*: plenty for drop chances.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// 0 up to, not including, 1.
    pub fn float(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    /// Whether something with this chance (0 to 1) happens.
    pub fn hits(&mut self, chance: f32) -> bool {
        chance > 0.0 && self.float() < chance
    }
    /// A whole number from `min` to `max`, both included.
    pub fn range(&mut self, min: u32, max: u32) -> u32 {
        if max <= min { min } else { min + (self.next() >> 33) as u32 % (max - min + 1) }
    }
}

/// Seconds since 1970.
pub fn unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn dim_key(d: Dimension) -> &'static str {
    match d {
        Dimension::Overworld => "overworld",
        Dimension::Nether => "the_nether",
        Dimension::TheEnd => "the_end",
        d => dims::id(d),
    }
}

pub fn same_pos(a: BlockPos, b: BlockPos) -> bool {
    (a.dimension, a.x, a.y, a.z) == (b.dimension, b.x, b.y, b.z)
}

/// The slot of the hotbar that is the player's hand: the one that holds `item`. Two slots
/// with the very same stack are as good as each other.
pub fn hand_slot(p: &Player, item: &ItemStack) -> Option<u8> {
    let inv = server::inventory(p.id);
    inv.iter().take(9).position(|s| {
        s.as_ref().is_some_and(|s| s.id == item.id && s.count == item.count && s.damage == item.damage && s.name == item.name && s.components == item.components)
    })
    .map(|i| i as u8)
}

/// The stack as `/loot ... mine` takes it: `minecraft:iron_pickaxe[enchantments={...}]`.
pub fn tool_text(item: Option<&ItemStack>) -> String {
    let Some(i) = item else { return "minecraft:air".into() };
    let ench: Vec<String> = i.enchantments.iter().map(|e| format!("\"{}\":{}", e.id, e.level)).collect();
    if ench.is_empty() { i.id.clone() } else { format!("{}[minecraft:enchantments={{{}}}]", i.id, ench.join(",")) }
}

/// Drops what a block would give if mined with `tool`, `times` over. The block stays.
pub fn spawn_drops(pos: BlockPos, tool: Option<&ItemStack>, times: u32) {
    let BlockPos { dimension, x, y, z } = pos;
    let line = format!(
        "execute in minecraft:{} run loot spawn {:.1} {:.1} {:.1} mine {x} {y} {z} {}",
        dim_key(dimension),
        x as f64 + 0.5,
        y as f64 + 0.3,
        z as f64 + 0.5,
        tool_text(tool)
    );
    for _ in 0..times {
        server::run_command(&line);
    }
}

pub fn drop_at(pos: BlockPos, item: &str, count: u8) {
    if count > 0 {
        let id = if item.contains(':') { item.to_string() } else { format!("minecraft:{item}") };
        let _ = server::drop_item(&ItemStack::new(&id, count), pos.center());
    }
}

/// Wears the tool in the player's hand down by up to `uses` (Unbreaking counts), and never
/// breaks it. Returns how many uses it took.
pub fn wear_hand(p: &Player, uses: u32, rng: &mut Rng) -> u32 {
    let Some(mut item) = server::get_player(p.id).and_then(|p| p.held_item) else { return uses };
    let Some(max) = crate::items::durability(&item.id) else { return uses };
    if item.components.as_deref().is_some_and(|c| c.contains("minecraft:unbreakable")) || p.game_mode == GameMode::Creative {
        return uses;
    }
    let keep = 1.0 / (item.enchantment("minecraft:unbreaking") as f32 + 1.0);
    // The game takes the last use itself, for the block the player broke.
    let spare = max.saturating_sub(item.damage + 2);
    let (mut done, mut cost) = (0, 0);
    while done < uses {
        if rng.hits(keep) {
            if cost >= spare {
                break;
            }
            cost += 1;
        }
        done += 1;
    }
    if cost > 0 {
        if let Some(slot) = hand_slot(p, &item) {
            item.damage += cost;
            let _ = server::set_slot(p.id, slot, Some(&item));
        }
    }
    done
}

pub fn sound(p: &Player, sound: &str, volume: f32, pitch: f32) {
    server::play_sound(sound, p.location, volume, pitch, Some(p.id));
}

/// A number with thin groups: 12,345.
pub fn group(n: f64) -> String {
    let s = format!("{:.0}", n.max(0.0));
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `[I;1,-2,3,4]` after `key` in SNBT, as a UUID's text: who owns a pet or shot an arrow.
pub fn uuid_in(snbt: &str, key: &str) -> Option<String> {
    let at = snbt.find(&format!("{key}:[I;")).or_else(|| snbt.find(&format!("\"{key}\":[I;")))?;
    let rest = &snbt[at..];
    let list = &rest[rest.find(";")? + 1..rest.find(']')?];
    let n: Vec<u32> = list.split(',').filter_map(|v| v.trim().parse::<i32>().ok()).map(|v| v as u32).collect();
    let [a, b, c, d] = n[..] else { return None };
    Some(format!("{a:08x}-{:04x}-{:04x}-{:04x}-{:04x}{d:08x}", b >> 16, b & 0xffff, c >> 16, c & 0xffff))
}

/// A UUID's text as the four numbers SNBT writes it as.
pub fn uuid_snbt(uuid: &str) -> Option<String> {
    let hex: String = uuid.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || !hex.is_ascii() {
        return None;
    }
    let n: Vec<String> = (0..4).map(|i| u32::from_str_radix(&hex[i * 8..i * 8 + 8], 16).map(|v| (v as i32).to_string())).collect::<Result<_, _>>().ok()?;
    Some(format!("[I;{}]", n.join(",")))
}

/// A number after `key:` in SNBT, whatever its type letter.
pub fn number_in(snbt: &str, key: &str) -> Option<f64> {
    let mut from = 0;
    while let Some(i) = snbt[from..].find(key) {
        let at = from + i;
        let end = at + key.len();
        let clean = at == 0 || !snbt.as_bytes()[at - 1].is_ascii_alphanumeric() && snbt.as_bytes()[at - 1] != b'_';
        let rest = snbt[end..].trim_start_matches('"');
        if let (true, Some(v)) = (clean, rest.strip_prefix(':')) {
            let v = v.trim_start();
            let n: String = v.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '.')).collect();
            return n.parse().ok();
        }
        from = end;
    }
    None
}

/// Whether a stack is of this vanilla item.
pub fn is(item: &Option<ItemStack>, id: &str) -> bool {
    item.as_ref().is_some_and(|i| base(&i.id) == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids_go_both_ways() {
        let u = "f7c77d99-9f15-4a66-a87d-c4a51ef30d19";
        let s = uuid_snbt(u).unwrap();
        assert_eq!(uuid_in(&format!("{{Owner:{s},Sitting:0b}}"), "Owner").as_deref(), Some(u));
        assert_eq!(uuid_in("{Sitting:0b}", "Owner"), None);
        assert_eq!(uuid_snbt("nonsense"), None);
    }

    #[test]
    fn numbers_are_found_in_snbt() {
        let s = "{cooking_total_time:200,cooking_time_spent:57,x:-3,BrewTime:399}";
        assert_eq!(number_in(s, "cooking_time_spent"), Some(57.0));
        assert_eq!(number_in(s, "BrewTime"), Some(399.0));
        assert_eq!(number_in(s, "Time"), None, "part of another key");
        assert_eq!(number_in(s, "x"), Some(-3.0));
    }

    #[test]
    fn groups_and_dice() {
        assert_eq!((group(1234567.0), group(999.0), group(0.0)), ("1,234,567".into(), "999".into(), "0".into()));
        let mut r = Rng::new(7);
        let n = (0..10000).filter(|_| r.hits(0.25)).count();
        assert!((2300..2700).contains(&n), "{n}");
        assert!((0..1000).all(|_| (2..=5).contains(&r.range(2, 5))));
        assert!(!r.hits(0.0));
    }
}
