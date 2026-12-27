//! Names for stones nobody has named.

const FIRST: &[&str] = &[
    "Ash", "Amber", "Bram", "Bright", "Cinder", "Clover", "Copper", "Crow", "Dawn", "Deep", "Dusk", "Elder", "Ember", "Fallow", "Fern", "Frost", "Gale", "Glimmer",
    "Gold", "Hazel", "Heather", "Hollow", "Iron", "Ivy", "Juniper", "Lantern", "Lark", "Marsh", "Mist", "Moon", "Moss", "North", "Oak", "Old", "Pine", "Quill", "Raven",
    "Red", "River", "Rook", "Rowan", "Salt", "Silver", "Storm", "Summer", "Thistle", "Thorn", "Umber", "Vale", "Whisper", "Willow", "Winter", "Wolf", "Wren",
];
const LAST: &[&str] = &[
    "barrow", "bourne", "bridge", "brook", "cairn", "cliff", "crest", "croft", "cross", "dale", "fall", "fell", "field", "ford", "gate", "glen", "grove", "harbour", "haven",
    "hearth", "helm", "hill", "hold", "holm", "keep", "ley", "march", "mere", "mill", "moor", "pass", "reach", "rest", "ridge", "run", "shade", "stead", "stone", "tor",
    "vale", "ward", "watch", "well", "wick", "wood",
];

fn mix(mut x: u64) -> u64 {
    // splitmix64
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// A well mixed number from a few others.
pub fn hash(parts: &[i64]) -> u64 {
    parts.iter().fold(0x5747_5354, |h, &p| mix(h ^ p as u64))
}

/// A name from a seed, one that `taken` does not hold already.
pub fn pick(seed: u64, taken: impl Fn(&str) -> bool) -> String {
    let mut name = String::new();
    for i in 0..64 {
        let h = mix(seed.wrapping_add(i));
        let (a, b) = (FIRST[h as usize % FIRST.len()], LAST[(h >> 32) as usize % LAST.len()]);
        name = format!("{a}{b}");
        if a.to_lowercase() != b && !taken(&name) {
            return name;
        }
    }
    (2..).map(|n| format!("{name} {n}")).find(|n| !taken(n)).unwrap()
}

/// A name a player typed: no colours or control characters, 1 to 32 letters.
pub fn clean(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.trim().chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else if !c.is_control() && !('\u{E000}'..='\u{F8FF}').contains(&c) {
            out.push(c);
        }
    }
    let out: String = out.trim().chars().take(32).collect();
    let out = out.trim().to_string();
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_not_given_twice() {
        let mut have: Vec<String> = Vec::new();
        for _ in 0..500 {
            let n = pick(7, |n| have.iter().any(|h| h == n));
            assert!(!have.contains(&n));
            have.push(n);
        }
    }

    #[test]
    fn typed_names_are_cleaned() {
        assert_eq!(clean("  §cMy §lbase\n "), Some("My base".into()));
        assert_eq!(clean("§c  "), None);
        assert_eq!(clean(&"x".repeat(80)).unwrap().len(), 32);
    }
}
