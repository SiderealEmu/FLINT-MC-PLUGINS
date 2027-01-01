//! What one angler has caught, and the records of the server.

use crate::fish::{FISH, index};
use crate::gear::{Bait, Fitted, PARTS, part};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Caught {
    pub count: u32,
    /// The longest, in centimetres.
    pub best: u16,
}

/// Which bait goes on the hook.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Choice {
    /// The first one in the inventory.
    #[default]
    First,
    Only(Bait),
    None,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Log {
    /// By the fish's place in [`FISH`].
    pub fish: HashMap<usize, Caught>,
    pub fitted: Fitted,
    pub bait: Choice,
    pub trophies: u32,
    /// How many fights there were: who is new gets told what to do.
    pub fights: u32,
    /// How many of [`GIFTS`] they have had.
    pub gifts: usize,
}

/// What a catch was to the log.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct News {
    pub first: bool,
    /// Longer than all before.
    pub longer: bool,
}

/// How many kinds one needs for a gift, and what it is.
pub const GIFTS: [(usize, &str); 5] = [(10, "creel:silk_line"), (25, "creel:iron_reel"), (40, "creel:golden_hook"), (60, "creel:steel_line"), (80, "minecraft:fishing_rod")];

impl Log {
    pub fn kinds(&self) -> usize {
        self.fish.len()
    }

    pub fn add(&mut self, fish: usize, cm: u16) -> News {
        let c = self.fish.entry(fish).or_default();
        let news = News { first: c.count == 0, longer: c.count > 0 && cm > c.best };
        c.count += 1;
        c.best = c.best.max(cm);
        if FISH[fish].is_trophy(cm) {
            self.trophies += 1;
        }
        news
    }

    /// The gifts that are due now, each once.
    pub fn due(&mut self) -> Vec<&'static str> {
        let mut out = Vec::new();
        while let Some(g) = GIFTS.get(self.gifts).filter(|g| self.kinds() >= g.0) {
            out.push(g.1);
            self.gifts += 1;
        }
        out
    }

    pub fn write(&self) -> String {
        let mut fish: Vec<_> = self.fish.iter().collect();
        fish.sort_by_key(|f| f.0);
        let fish: Vec<String> = fish.iter().map(|(i, c)| format!("{}:{}:{}", FISH[**i].id, c.count, c.best)).collect();
        let fitted: Vec<&str> = self.fitted.iter().map(|p| p.map_or("-", |p| PARTS[p].id)).collect();
        let bait = match self.bait {
            Choice::First => "first",
            Choice::None => "none",
            Choice::Only(b) => b.id(),
        };
        format!("fish={};fitted={};bait={bait};trophies={};fights={};gifts={}", fish.join(","), fitted.join(","), self.trophies, self.fights, self.gifts)
    }

    /// What cannot be read (a fish that is no more) is left out.
    pub fn read(text: &str) -> Log {
        let mut l = Log::default();
        for (name, value) in text.split(';').filter_map(|p| p.split_once('=')) {
            let number = || value.parse().unwrap_or(0);
            match name {
                "fish" => {
                    for f in value.split(',') {
                        let mut w = f.split(':');
                        if let (Some(i), Some(Ok(count)), Some(Ok(best))) = (w.next().and_then(index), w.next().map(str::parse), w.next().map(str::parse)) {
                            l.fish.insert(i, Caught { count, best });
                        }
                    }
                }
                "fitted" => {
                    for (slot, id) in value.split(',').enumerate().take(3) {
                        l.fitted[slot] = part(id).filter(|p| PARTS[*p].place as usize == slot);
                    }
                }
                "bait" => {
                    l.bait = match value {
                        "first" => Choice::First,
                        "none" => Choice::None,
                        b => Bait::of(&format!("creel:{b}")).map_or(Choice::First, Choice::Only),
                    }
                }
                "trophies" => l.trophies = number(),
                "fights" => l.fights = number(),
                "gifts" => l.gifts = number() as usize,
                _ => {}
            }
        }
        l
    }
}

/// The longest of each kind that anybody has caught here, and who it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Records(HashMap<usize, (u16, String)>);

impl Records {
    pub fn of(&self, fish: usize) -> Option<&(u16, String)> {
        self.0.get(&fish)
    }
    /// Whether this one is the longest now. Who was alone with a kind beats nobody.
    pub fn add(&mut self, fish: usize, cm: u16, who: &str) -> Option<(u16, String)> {
        let was = self.0.get(&fish).cloned();
        if was.as_ref().is_some_and(|w| w.0 >= cm) {
            return None;
        }
        self.0.insert(fish, (cm, who.to_string()));
        was
    }
    pub fn all(&self) -> Vec<(usize, u16, &str)> {
        let mut v: Vec<_> = self.0.iter().map(|(i, (cm, who))| (*i, *cm, who.as_str())).collect();
        v.sort_by_key(|r| r.0);
        v
    }
    pub fn write(&self) -> String {
        self.all().iter().map(|(i, cm, who)| format!("{}:{cm}:{who}", FISH[*i].id)).collect::<Vec<_>>().join(",")
    }
    pub fn read(text: &str) -> Records {
        let one = |r: &str| {
            let mut w = r.splitn(3, ':');
            Some((index(w.next()?)?, (w.next()?.parse().ok()?, w.next()?.to_string())))
        };
        Records(text.split(',').filter_map(one).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again() {
        let mut l = Log { fights: 3, bait: Choice::Only(Bait::Grub), fitted: [part("silk_line"), None, part("golden_hook")], ..Log::default() };
        let pike = index("pike").unwrap();
        assert_eq!(l.add(pike, 80), News { first: true, longer: false });
        assert_eq!(l.add(pike, 128), News { first: false, longer: true });
        assert_eq!(l.add(pike, 90), News::default());
        l.add(0, 12);
        assert_eq!((l.fish[&pike], l.trophies, l.kinds()), (Caught { count: 3, best: 128 }, 1, 2));
        assert_eq!(Log::read(&l.write()), l);
        assert_eq!(Log::read(""), Log::default());
        assert_eq!(Log::read("fish=gone:1:2,pike:x:1,dace:1:20;fitted=golden_hook,-,-").kinds(), 1);
        assert_eq!(Log::read("fitted=golden_hook,-,-").fitted, [None; 3]);
    }

    #[test]
    fn gifts_come_once() {
        let mut l = Log::default();
        (0..9).for_each(|i| _ = l.add(i, 20));
        assert!(l.due().is_empty());
        l.add(9, 20);
        assert_eq!(l.due(), ["creel:silk_line"]);
        assert!(l.due().is_empty());
        (0..FISH.len()).for_each(|i| _ = l.add(i, 20));
        assert_eq!(l.due().len(), 4);
        assert_eq!(GIFTS[4].0, FISH.len());
    }

    #[test]
    fn records_are_beaten() {
        let mut r = Records::default();
        assert_eq!(r.add(3, 50, "Ann"), None);
        assert_eq!(r.add(3, 40, "Bo"), None);
        assert_eq!(r.add(3, 60, "Bo"), Some((50, "Ann".into())));
        assert_eq!(r.of(3), Some(&(60, "Bo".into())));
        r.add(1, 9, "Cy");
        assert_eq!(Records::read(&r.write()), r);
    }
}
