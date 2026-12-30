//! What one player knows and wears, and how it is written down.

use crate::things::{Charm, Kind, SPELLS, Set, Spell, THINGS, index, of, of_spell};

/// How many things of a circle must be known before the next one opens.
pub const ENOUGH: usize = 4;
/// How many great foes the third and the fourth circle ask for.
pub const GREAT: [u32; 2] = [1, 3];
pub const SLOTS: usize = 4;

/// Kept from one day to the next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    /// One bit for each of `THINGS`.
    learnt: u64,
    pub great: u32,
    pub nether: bool,
    pub end: bool,
    /// What is in the pouch.
    pub pouch: [Option<Charm>; SLOTS],
    pub spell: usize,
    /// The game time from which the phoenix ash works again.
    pub phoenix: u64,
}

impl Known {
    pub fn knows(&self, thing: usize) -> bool {
        self.learnt >> thing & 1 == 1
    }

    pub fn learn(&mut self, thing: usize) {
        self.learnt |= 1 << thing;
    }

    pub fn knows_spell(&self, s: Spell) -> bool {
        self.knows(of_spell(s))
    }

    /// How many things of a circle they know.
    pub fn count(&self, circle: u8) -> usize {
        (0..THINGS.len()).filter(|i| THINGS[*i].circle == circle && self.knows(*i)).count()
    }

    /// The highest circle that is open to them.
    pub fn circle(&self) -> u8 {
        let mut c = 1;
        while c < 4 && self.asks(c + 1).iter().all(|a| a.2) {
            c += 1;
        }
        c
    }

    /// What a circle asks for: in words, how far they are, and whether that is enough.
    pub fn asks(&self, circle: u8) -> Vec<(&'static str, String, bool)> {
        let below = |c: u8| {
            let n = self.count(c);
            (["", "Learn 4 things of the first circle", "Learn 4 things of the second circle", "Learn 4 things of the third circle"][c as usize], format!("{} of {ENOUGH}", n.min(ENOUGH)), n >= ENOUGH)
        };
        let yes = |b: bool| if b { "done" } else { "not yet" }.to_string();
        let foes = |n: u32, text| (text, format!("{} of {n}", self.great.min(n)), self.great >= n);
        match circle {
            2 => vec![below(1), ("Set foot in the Nether", yes(self.nether), self.nether)],
            3 => vec![below(2), foes(GREAT[0], "Slay a great foe, such as a boss")],
            4 => vec![below(3), foes(GREAT[1], "Slay three great foes"), ("Set foot in the End", yes(self.end), self.end)],
            _ => Vec::new(),
        }
    }

    pub fn wears(&self, c: Charm) -> bool {
        self.pouch.contains(&Some(c))
    }

    pub fn spell(&self) -> Spell {
        SPELLS[self.spell % SPELLS.len()]
    }

    /// Turns to the next spell they know.
    pub fn next_spell(&mut self) -> Spell {
        for n in 1..=SPELLS.len() {
            let at = (self.spell + n) % SPELLS.len();
            if self.knows_spell(SPELLS[at]) {
                self.spell = at;
                break;
            }
        }
        self.spell()
    }

    pub fn write(&self) -> String {
        let names = |all: Vec<&str>| all.join(",");
        let learnt = names((0..THINGS.len()).filter(|i| self.knows(*i)).map(|i| THINGS[i].id).collect());
        let pouch = names(self.pouch.iter().map(|c| c.map_or("-", |c| THINGS[of(Kind::Charm(c))].id)).collect());
        format!("learnt={learnt};great={};nether={};end={};pouch={pouch};spell={};phoenix={}", self.great, self.nether as u8, self.end as u8, self.spell, self.phoenix)
    }

    /// What cannot be read (a talisman that is no more) is left out.
    pub fn read(text: &str) -> Known {
        let mut k = Known::default();
        for (name, value) in text.split(';').filter_map(|p| p.split_once('=')) {
            match name {
                "learnt" => value.split(',').filter_map(index).for_each(|i| k.learn(i)),
                "great" => k.great = value.parse().unwrap_or(0),
                "nether" => k.nether = value == "1",
                "end" => k.end = value == "1",
                "pouch" => {
                    for (slot, id) in value.split(',').enumerate().take(SLOTS) {
                        if let Some(Kind::Charm(c)) = index(id).map(|i| THINGS[i].kind) {
                            k.pouch[slot] = Some(c);
                        }
                    }
                }
                "spell" => k.spell = value.parse().unwrap_or(0),
                "phoenix" => k.phoenix = value.parse().unwrap_or(0),
                _ => {}
            }
        }
        k
    }
}

/// The set somebody wears all of: `worn` are the ids of what is on their feet, legs, chest and head.
pub fn whole_set(worn: &[Option<String>]) -> Option<Set> {
    let first = crate::things::set_of(worn.first()?.as_deref()?)?;
    (worn.len() == 4 && worn.iter().all(|w| w.as_deref().and_then(crate::things::set_of) == Some(first))).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again() {
        let mut k = Known { great: 2, nether: true, spell: 3, phoenix: 77, ..Known::default() };
        k.learn(0);
        k.learn(26);
        k.pouch[1] = Some(Charm::Lens);
        assert_eq!(Known::read(&k.write()), k);
        assert_eq!(Known::read(""), Known::default());
        assert_eq!(Known::read("learnt=gone,roamer;pouch=gone,-").count(1), 1);
    }

    #[test]
    fn circles_open_one_after_the_other() {
        let mut k = Known::default();
        assert_eq!(k.circle(), 1);
        (0..4).for_each(|i| k.learn(i));
        assert_eq!(k.circle(), 1);
        k.nether = true;
        assert_eq!(k.circle(), 2);
        // Great foes and the End alone open nothing.
        (k.great, k.end) = (3, true);
        assert_eq!(k.circle(), 2);
        (6..10).for_each(|i| k.learn(i));
        assert_eq!(k.circle(), 3);
        (14..18).for_each(|i| k.learn(i));
        assert_eq!(k.circle(), 4);
    }

    #[test]
    fn each_circle_has_enough_to_learn() {
        for c in 1..=4 {
            assert!(THINGS.iter().filter(|t| t.circle == c).count() > ENOUGH - (c == 4) as usize);
        }
    }

    #[test]
    fn spells_turn_only_to_known_ones() {
        let mut k = Known::default();
        k.learn(of(Kind::Staff));
        assert_eq!(k.next_spell(), Spell::Spark);
        k.learn(of(Kind::Spell(Spell::Lift)));
        assert_eq!(k.next_spell(), Spell::Lift);
        assert_eq!(k.next_spell(), Spell::Spark);
    }

    #[test]
    fn a_set_is_four_pieces_of_one() {
        let w = |ids: [&str; 4]| ids.map(|i| Some(format!("regalia:{i}")));
        assert_eq!(whole_set(&w(["gale_boots", "gale_leggings", "gale_chestplate", "gale_helmet"])), Some(Set::Gale));
        assert_eq!(whole_set(&w(["gale_boots", "gale_leggings", "gale_chestplate", "briar_helmet"])), None);
        assert_eq!(whole_set(&[]), None);
    }
}
