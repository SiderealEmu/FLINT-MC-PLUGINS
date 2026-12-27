//! What Flint does not keep with a moving structure: a ship's name, her trim, her power and
//! the water in her. The structure itself is saved with the world, so a ship is never lost,
//! whatever becomes of this.

use crate::hull::Cell;
use crate::power::Power;
use crate::sea::Trim;
use flint_plugin::{storage, warn};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub name: String,
    pub trim: Trim,
    pub power: Power,
    pub wet: HashSet<Cell>,
}

fn key(uuid: &str) -> String {
    format!("ship/{uuid}")
}

impl Saved {
    fn write(&self) -> String {
        let mut wet: Vec<&Cell> = self.wet.iter().collect();
        wet.sort_unstable();
        let wet: Vec<String> = wet.iter().map(|c| format!("{},{},{}", c[0], c[1], c[2])).collect();
        format!(
            "{}\n{:.2} {}\n{}\n{}",
            self.name.replace('\n', " "),
            self.trim.ballast,
            self.trim.hold.map_or("-".to_string(), |h| format!("{h:.2}")),
            self.power.write(),
            wet.join(";")
        )
    }

    fn read(text: &str) -> Option<Saved> {
        let mut l = text.split('\n');
        let name = l.next()?.to_string();
        let (ballast, hold) = l.next()?.split_once(' ')?;
        let power = Power::saved(l.next()?).unwrap_or_default();
        let wet = l
            .next()
            .unwrap_or("")
            .split(';')
            .filter_map(|c| {
                let n: Vec<i32> = c.split(',').filter_map(|v| v.parse().ok()).collect();
                (n.len() == 3).then(|| [n[0], n[1], n[2]])
            })
            .collect();
        Some(Saved { name, trim: Trim { ballast: ballast.parse().ok()?, hold: hold.parse().ok() }, power, wet })
    }
}

pub fn save(uuid: &str, s: &Saved) {
    if let Err(e) = storage::set(&key(uuid), s.write()) {
        warn!("{} cannot be saved: {e}", s.name);
    }
}

pub fn load(uuid: &str) -> Option<Saved> {
    Saved::read(&storage::get(&key(uuid))?)
}

pub fn forget(uuid: &str) {
    storage::delete(&key(uuid));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_are_kept_as_they_are() {
        let mut s = Saved { name: "Sea Pig".into(), ..Saved::default() };
        assert_eq!(Saved::read(&s.write()), Some(s.clone()));
        s.trim = Trim { ballast: 12.5, hold: Some(41.25) };
        s.wet = HashSet::from([[1, -2, 3], [0, 0, 0]]);
        s.power.burners = 1;
        s.power.fuel = 77.0;
        assert_eq!(Saved::read(&s.write()), Some(s));
    }
}
