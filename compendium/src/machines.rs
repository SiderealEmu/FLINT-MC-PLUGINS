//! Recipes that other plugins tell of: what their machines make, which the server knows
//! nothing about.
//!
//! The book asks on the topic `compendium:recipes?` once the server runs, and plugins answer
//! on `compendium:recipes` with one recipe a line, its parts between tabs:
//!
//! ```text
//! <machine>\t<icon item>\t<what comes out>\t<what goes in>\t<note>
//! Millstone\tcreate:millstone\tcreate:wheat_flour*1 minecraft:wheat_seeds*1@25\tminecraft:wheat\t
//! ```
//!
//! Things are apart by spaces. `*2` is how many, `@25` the chance in percent, and `|` stands
//! between things of which any one will do. The note may be left out. A plugin can answer in
//! several messages; an answer adds to what the plugin said since the last question.

/// Something that comes out of a machine, or goes in.
#[derive(Debug, Clone, PartialEq)]
pub struct Thing {
    /// The items that will do (one, for what comes out).
    pub ids: Vec<String>,
    pub count: u8,
    /// In percent.
    pub chance: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub machine: String,
    pub icon: String,
    pub makes: Vec<Thing>,
    pub takes: Vec<Thing>,
    pub note: String,
}

fn thing(text: &str) -> Option<Thing> {
    let (text, chance) = match text.split_once('@') {
        Some((t, c)) => (t, Some(c.parse::<f32>().ok().filter(|c| (0.0..=100.0).contains(c))?)),
        None => (text, None),
    };
    let (ids, count) = match text.split_once('*') {
        Some((t, n)) => (t, n.parse::<u8>().ok().filter(|n| *n > 0)?),
        None => (text, 1),
    };
    let ids: Vec<String> = ids.split('|').map(str::to_string).collect();
    ids.iter().all(|id| id.contains(':')).then_some(Thing { ids, count, chance })
}

/// One line of an answer. None when it cannot be read.
pub fn read(line: &str) -> Option<Made> {
    let parts: Vec<&str> = line.split('\t').collect();
    let (&[machine, icon, makes, takes], note) = (parts.get(..4)?, parts.get(4)) else { return None };
    let all = |text: &str| text.split_whitespace().map(thing).collect::<Option<Vec<_>>>().filter(|v| !v.is_empty() && v.len() <= 9);
    let made = Made { machine: machine.trim().into(), icon: icon.trim().into(), makes: all(makes)?, takes: all(takes)?, note: note.unwrap_or(&"").trim().into() };
    (!made.machine.is_empty() && made.icon.contains(':')).then_some(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read() {
        let m = read("Millstone\tcreate:millstone\tcreate:wheat_flour*2 minecraft:wheat_seeds@25\tminecraft:wheat|minecraft:rye\tslow").unwrap();
        assert_eq!((m.machine.as_str(), m.icon.as_str(), m.note.as_str()), ("Millstone", "create:millstone", "slow"));
        assert_eq!((m.makes[0].count, m.makes[0].chance), (2, None));
        assert_eq!((m.makes[1].count, m.makes[1].chance), (1, Some(25.0)));
        assert_eq!(m.takes[0].ids, ["minecraft:wheat", "minecraft:rye"]);
        assert!(read("Press\tcreate:press\tcreate:sheet\tminecraft:iron_ingot").is_some());
        for bad in ["", "a\tb:c\td:e", "Press\tcreate:press\t\tminecraft:iron_ingot", "P\tc:p\tsheet\ta:b", "P\tc:p\ta:b*0\ta:b", "P\tc:p\ta:b@900\ta:b"] {
            assert!(read(bad).is_none(), "{bad}");
        }
    }
}
