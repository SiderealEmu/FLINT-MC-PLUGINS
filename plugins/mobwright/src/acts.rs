//! What mobs can do: the table of all acts with what can be said of each, and one act as somebody wrote it
//! down. The file format, the screens and the README's list all follow this table. Nothing here talks to
//! the server; `fight` does.

use toml::{Table, Value};

/// Something that can be said of an act.
#[derive(Debug, PartialEq)]
pub enum Field {
    /// A number: its key, its name on the screen, from, to, a step of the slider, and what it usually is.
    Num(&'static str, &'static str, f64, f64, f64, f64),
    /// Words: their key, their name on the screen, what they usually are (empty: they have to be said).
    Word(&'static str, &'static str, &'static str),
}

impl Field {
    pub fn key(&self) -> &'static str {
        match self {
            Field::Num(k, ..) | Field::Word(k, ..) => k,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Act {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub fields: &'static [Field],
}

use Field::{Num, Word};

const WARN: &str = "Warning (seconds)";
const HARM: &str = "Damage (2 is a heart)";
const WIDE: &str = "Reach (blocks)";
const LONG: &str = "Lasts (seconds)";

pub static ACTS: &[Act] = &[
    Act { id: "leap", name: "Leap", about: "Jumps at its target", fields: &[Num("power", "How far", 0.5, 3.0, 0.1, 1.2)] },
    Act { id: "charge", name: "Charge", about: "Rushes ahead and knocks over who stands there", fields: &[Num("amount", HARM, 0.0, 40.0, 1.0, 8.0), Num("warn", WARN, 0.0, 4.0, 0.1, 0.8)] },
    Act {
        id: "slam",
        name: "Slam",
        about: "Hits the ground: a ring shows how far it reaches",
        fields: &[Num("amount", HARM, 0.0, 60.0, 1.0, 8.0), Num("radius", WIDE, 2.0, 16.0, 1.0, 5.0), Num("lift", "Throws players up", 0.0, 2.0, 0.1, 0.7), Num("warn", WARN, 0.0, 5.0, 0.1, 1.2)],
    },
    Act { id: "fireball", name: "Fireballs", about: "Throws fire", fields: &[Num("count", "How many", 1.0, 9.0, 1.0, 1.0), Num("speed", "How fast", 0.2, 3.0, 0.1, 0.9), Word("what", "What it throws", "small_fireball")] },
    Act { id: "arrows", name: "Fan of arrows", about: "Shoots several arrows at once", fields: &[Num("count", "How many", 1.0, 15.0, 1.0, 5.0), Num("amount", HARM, 0.0, 30.0, 1.0, 4.0)] },
    Act {
        id: "frost",
        name: "Frost",
        about: "Cold bursts out of it, hurts and slows",
        fields: &[Num("amount", HARM, 0.0, 40.0, 1.0, 3.0), Num("radius", WIDE, 2.0, 16.0, 1.0, 5.0), Num("seconds", LONG, 1.0, 30.0, 1.0, 5.0), Num("warn", WARN, 0.0, 5.0, 0.1, 1.0)],
    },
    Act {
        id: "flames",
        name: "Flames",
        about: "Fire bursts out of it and sets players alight",
        fields: &[Num("amount", HARM, 0.0, 40.0, 1.0, 3.0), Num("radius", WIDE, 2.0, 16.0, 1.0, 5.0), Num("seconds", LONG, 1.0, 30.0, 1.0, 5.0), Num("warn", WARN, 0.0, 5.0, 0.1, 1.0)],
    },
    Act {
        id: "cloud",
        name: "Cloud",
        about: "Leaves a cloud under its target's feet",
        fields: &[Word("effect", "Its effect", "poison"), Num("level", "How strong", 1.0, 5.0, 1.0, 1.0), Num("radius", WIDE, 1.0, 8.0, 1.0, 3.0), Num("seconds", LONG, 1.0, 30.0, 1.0, 6.0)],
    },
    Act {
        id: "lightning",
        name: "Lightning",
        about: "Strikes where players stand. Burns nothing",
        fields: &[Num("amount", HARM, 0.0, 40.0, 1.0, 6.0), Num("count", "How many players", 1.0, 10.0, 1.0, 1.0), Num("warn", WARN, 0.0, 5.0, 0.1, 1.3)],
    },
    Act {
        id: "meteors",
        name: "Meteors",
        about: "Blasts rain down around it. They break nothing",
        fields: &[Num("count", "How many", 1.0, 16.0, 1.0, 6.0), Num("amount", HARM, 0.0, 40.0, 1.0, 8.0), Num("radius", WIDE, 4.0, 24.0, 1.0, 12.0), Num("warn", WARN, 0.5, 5.0, 0.1, 1.6)],
    },
    Act {
        id: "beam",
        name: "Beam",
        about: "A line shows where it aims, then all who stand there are hit",
        fields: &[Num("amount", HARM, 0.0, 60.0, 1.0, 9.0), Num("length", WIDE, 4.0, 32.0, 1.0, 18.0), Num("warn", WARN, 0.2, 5.0, 0.1, 1.0)],
    },
    Act { id: "pull", name: "Pull", about: "Drags everybody near to itself", fields: &[Num("power", "How hard", 0.2, 3.0, 0.1, 1.0), Num("radius", WIDE, 3.0, 32.0, 1.0, 16.0)] },
    Act { id: "push", name: "Push", about: "Throws everybody near away from itself", fields: &[Num("power", "How hard", 0.2, 3.0, 0.1, 1.2), Num("radius", WIDE, 2.0, 16.0, 1.0, 5.0)] },
    Act { id: "blink", name: "Blink", about: "Is behind its target all of a sudden", fields: &[] },
    Act {
        id: "summon",
        name: "Summon",
        about: "Calls others to help: the game's mobs or yours",
        fields: &[Word("mob", "Which mob", "zombie"), Num("count", "How many", 1.0, 10.0, 1.0, 2.0), Num("most", "At most at a time", 1.0, 24.0, 1.0, 4.0)],
    },
    Act { id: "heal", name: "Heal", about: "Gets some of its health back", fields: &[Num("percent", "How much (percent)", 1.0, 100.0, 1.0, 10.0)] },
    Act { id: "shield", name: "Shield", about: "Is hurt less for a while, or not at all", fields: &[Num("seconds", LONG, 1.0, 30.0, 1.0, 4.0), Num("percent", "Keeps off (percent)", 10.0, 100.0, 5.0, 100.0)] },
    Act { id: "rage", name: "Rage", about: "Is faster and stronger for a while", fields: &[Num("seconds", LONG, 1.0, 60.0, 1.0, 8.0), Num("level", "How strong", 1.0, 4.0, 1.0, 1.0)] },
    Act {
        id: "effect",
        name: "Effect",
        about: "Gives an effect to its target, to all near, or to itself",
        fields: &[Word("effect", "Which effect", "slowness"), Word("who", "Who: target, near, self", "target"), Num("level", "How strong", 1.0, 5.0, 1.0, 1.0), Num("seconds", LONG, 1.0, 60.0, 1.0, 5.0), Num("radius", WIDE, 2.0, 32.0, 1.0, 8.0)],
    },
    Act { id: "say", name: "Say", about: "Says something to all near", fields: &[Word("text", "What it says", ""), Num("radius", WIDE, 4.0, 128.0, 4.0, 32.0)] },
    Act { id: "title", name: "Title", about: "Large words on the screens of all near", fields: &[Word("text", "The words", ""), Num("radius", WIDE, 4.0, 128.0, 4.0, 32.0)] },
    Act { id: "sound", name: "Sound", about: "Makes a sound", fields: &[Word("sound", "Which sound", "entity.ravager.roar"), Num("volume", "How loud", 0.1, 4.0, 0.1, 1.0), Num("pitch", "How high", 0.5, 2.0, 0.1, 1.0)] },
    Act { id: "particles", name: "Particles", about: "Something flies around it", fields: &[Word("particle", "Which", "soul_fire_flame"), Num("count", "How many", 1.0, 200.0, 5.0, 30.0)] },
    Act { id: "animation", name: "Movement", about: "Plays a movement of its own shape", fields: &[Word("movement", "Its name", "")] },
    Act { id: "command", name: "Command", about: "The server runs a command. Only in the file", fields: &[Word("line", "The command", "")] },
];

pub fn act(id: &str) -> Option<&'static Act> {
    ACTS.iter().find(|a| a.id == id)
}

/// One act with what was said of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub act: &'static Act,
    /// Seconds after the one before it.
    pub after: f64,
    nums: Vec<(&'static str, f64)>,
    words: Vec<(&'static str, String)>,
}

pub fn number(v: &Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

impl Step {
    pub fn read(t: Table) -> Result<Step, String> {
        let id = t.get("do").and_then(Value::as_str).ok_or("an ability needs `do`, what it does")?.to_string();
        let act = act(&id).ok_or_else(|| format!("there is nothing called \"{id}\" to do. There are: {}", ACTS.iter().map(|a| a.id).collect::<Vec<_>>().join(", ")))?;
        let mut s = Step { act, after: 0.0, nums: Vec::new(), words: Vec::new() };
        for (key, v) in t {
            if key == "do" {
                continue;
            }
            if key == "after" {
                s.after = number(&v).filter(|n| (0.0..=60.0).contains(n)).ok_or("`after` is a number of seconds, up to 60")?;
                continue;
            }
            match act.fields.iter().find(|f| f.key() == key) {
                Some(Num(k, _, from, to, ..)) => match number(&v).filter(|n| (*from..=*to).contains(n)) {
                    Some(n) => s.nums.push((k, n)),
                    None => return Err(format!("`{key}` of {id} is a number from {from} to {to}")),
                },
                Some(Word(k, ..)) => match v.as_str().filter(|w| !w.trim().is_empty() && w.chars().count() <= 256) {
                    Some(w) => s.words.push((k, w.to_string())),
                    None => return Err(format!("`{key}` of {id} is a text in quotes, up to 256 letters")),
                },
                None => {
                    let known: Vec<&str> = act.fields.iter().map(Field::key).chain(["after"]).collect();
                    return Err(format!("{id} knows no `{key}`. It knows: {}", known.join(", ")));
                }
            }
        }
        if let Some(k) = act.fields.iter().find_map(|f| matches!(f, Word(k, _, "") if s.word(k).is_empty()).then_some(f.key())) {
            return Err(format!("{id} needs `{k}`"));
        }
        if s.act.id == "effect" && !matches!(s.word("who"), "target" | "near" | "self") {
            return Err("`who` of effect is \"target\", \"near\" or \"self\"".into());
        }
        Ok(s)
    }

    pub fn num(&self, key: &str) -> f64 {
        let said = self.nums.iter().find(|n| n.0 == key).map(|n| n.1);
        said.or_else(|| self.act.fields.iter().find_map(|f| if let Num(k, .., usual) = f { (*k == key).then_some(*usual) } else { None })).unwrap_or(0.0)
    }

    pub fn word(&self, key: &str) -> &str {
        let said = self.words.iter().find(|n| n.0 == key).map(|n| n.1.as_str());
        said.or_else(|| self.act.fields.iter().find_map(|f| if let Word(k, _, usual) = f { (*k == key).then_some(*usual) } else { None })).unwrap_or("")
    }

    pub fn ticks(&self, key: &str) -> u64 {
        (self.num(key) * 20.0).round() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(t: &str) -> Result<Step, String> {
        Step::read(toml::from_str(t).unwrap())
    }

    #[test]
    fn what_is_not_said_is_as_usual() {
        let s = read("do = \"slam\"\nradius = 7").unwrap();
        assert_eq!((s.num("radius"), s.num("amount"), s.ticks("warn")), (7.0, 8.0, 24));
        assert_eq!(read("do = \"cloud\"").unwrap().word("effect"), "poison");
    }

    #[test]
    fn mistakes_are_named() {
        for (text, says) in [
            ("radius = 7", "needs `do`"),
            ("do = \"slma\"", "slma"),
            ("do = \"slam\"\nradios = 7", "knows no `radios`"),
            ("do = \"slam\"\nradius = 700", "from 2 to 16"),
            ("do = \"say\"", "needs `text`"),
            ("do = \"effect\"\nwho = \"me\"", "\"near\""),
        ] {
            assert!(read(text).unwrap_err().contains(says), "{text}");
        }
    }

    #[test]
    fn the_table_is_sound() {
        for a in ACTS {
            for f in a.fields {
                if let Num(k, _, from, to, step, usual) = f {
                    assert!(from < to && from <= usual && usual <= to && *step > 0.0, "{} {k}", a.id);
                }
            }
        }
    }

    #[test]
    fn the_manual_has_every_act() {
        let manual = include_str!("../README.md");
        for a in ACTS {
            let row = manual.lines().find(|l| l.starts_with(&format!("| `{}` |", a.id))).unwrap_or_else(|| panic!("{} is not in it", a.id));
            for f in a.fields {
                let (Field::Num(key, ..) | Field::Word(key, ..)) = f;
                assert!(row.contains(&format!("`{key}`")), "{}: {key}", a.id);
            }
        }
    }

    /// A row of the workshop has room for so much on Java.
    #[test]
    fn labels_are_short() {
        for a in ACTS {
            for f in a.fields {
                let (Field::Num(_, label, ..) | Field::Word(_, label, _)) = f;
                assert!(label.chars().count() <= 26, "{label}");
            }
        }
    }
}
