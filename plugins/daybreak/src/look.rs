//! The settings of the look: `name = numbers`, one to a line.

use std::collections::BTreeMap;

/// Every setting there is, and what it is unless the owner says otherwise.
pub const DEFAULT: &str = include_str!("../look.txt");

/// Those that the server itself sees to, for both editions.
const LEAVES: &str = "leaves";
const PLANTS: &str = "plants";

/// The file an owner gets: all settings, each behind a `#`.
pub fn template() -> String {
    DEFAULT.lines().map(|l| if l.is_empty() || l.starts_with('#') { format!("{l}\n") } else { format!("# {l}\n") }).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look(BTreeMap<String, Vec<f64>>);

fn line(l: &str) -> Option<(&str, Option<Vec<f64>>)> {
    let l = l.split('#').next().unwrap_or("").trim();
    if l.is_empty() {
        return None;
    }
    let (name, value) = l.split_once('=').unwrap_or((l, ""));
    let numbers: Result<Vec<f64>, _> = value.split_whitespace().map(str::parse).collect();
    Some((name.trim(), numbers.ok().filter(|n| !n.is_empty() && n.iter().all(|x| x.is_finite() && x.abs() < 100_000.0))))
}

impl Look {
    /// The defaults with the owner's lines on top, and what is wrong with those.
    pub fn read(owner: &str) -> (Look, Vec<String>) {
        let mut look: BTreeMap<String, Vec<f64>> =
            DEFAULT.lines().filter_map(line).map(|(name, value)| (name.to_string(), value.expect("the defaults are numbers"))).collect();
        let mut wrong = Vec::new();
        for (at, l) in owner.lines().enumerate() {
            let Some((name, value)) = line(l) else { continue };
            match (look.get_mut(name), value) {
                (None, _) => wrong.push(format!("line {}: there is no setting \"{name}\"", at + 1)),
                (Some(old), Some(new)) if new.len() == old.len() => *old = new,
                (Some(old), _) => wrong.push(format!("line {}: {name} takes {} number(s)", at + 1, old.len())),
            }
        }
        (Look(look), wrong)
    }

    /// All settings of light as the companion mod takes them.
    pub fn settings(&self) -> impl Iterator<Item = (&str, String)> {
        self.0.iter().filter(|(name, _)| *name != LEAVES && *name != PLANTS).map(|(name, v)| (name.as_str(), v.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join(" ")))
    }

    /// How far leaves are pushed by the wind, on a usual day and in a storm: 1 is as far as we find right.
    pub fn leaves(&self) -> [f32; 2] {
        [0, 1].map(|i| self.0[LEAVES][i].clamp(0.0, 4.0) as f32)
    }

    /// How far it bends small plants.
    pub fn plants(&self) -> f32 {
        self.number(PLANTS).clamp(0.0, 4.0) as f32
    }

    pub fn number(&self, name: &str) -> f64 {
        self.0[name][0]
    }

    pub fn color(&self, name: &str) -> [f64; 3] {
        let v = &self.0[name];
        [v[0], v[1], v[2]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_owner_s_lines_win() {
        let (look, wrong) = Look::read("mist = 0.5 # thick\nsun.low = 1 2\nsun.lwo = 1 2 3\nwave.height = x\nmoon.color = 1 0 0");
        assert_eq!((look.number("mist"), look.color("moon.color")), (0.5, [1.0, 0.0, 0.0]));
        assert_eq!(wrong, ["line 2: sun.low takes 3 number(s)", "line 3: there is no setting \"sun.lwo\"", "line 4: wave.height takes 1 number(s)"]);
        assert_eq!(Look::read("leaves = 9 0").0.leaves(), [4.0, 0.0]);
        assert!(look.settings().all(|(name, _)| name != "leaves" && name != "plants") && look.leaves() == [1.0, 1.0]);
        assert_eq!([look.plants(), Look::read("plants = 9").0.plants(), Look::read("plants = 0").0.plants()], [1.0, 4.0, 0.0]);
        assert_eq!(Look::read(&template()), (Look::read("").0, Vec::new()), "the file an owner gets changes nothing");
    }
}
