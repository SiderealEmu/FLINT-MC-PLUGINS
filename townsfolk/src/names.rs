//! What people are called: one list of names for each part of the world.

use crate::rng::Rng;
use crate::towns::pick;

type Names = (&'static [&'static str], &'static [&'static str]);

/// Names of women and of men.
#[rustfmt::skip]
fn of(style: &str) -> Names {
    match style {
        "oakstead" | "amberfield" => (
            &["Agnes", "Beth", "Clara", "Dora", "Edith", "Flora", "Hazel", "Ivy", "Joan", "Mabel", "Nell", "Rose", "Tilly", "Winnie", "Maud", "Peg"],
            &["Alfie", "Barnaby", "Colin", "Dunstan", "Edwin", "Frank", "George", "Harry", "Jack", "Ned", "Oliver", "Percy", "Ralph", "Sam", "Tom", "Walter"]),
        "timberfall" | "highcairn" => (
            &["Ailsa", "Bridie", "Catriona", "Elspeth", "Fiona", "Greer", "Isla", "Kirsty", "Mairi", "Morag", "Nessa", "Rhona", "Sorcha", "Una"],
            &["Angus", "Brodie", "Callum", "Duncan", "Ewan", "Fergus", "Gregor", "Hamish", "Iain", "Lachlan", "Malcolm", "Rory", "Struan", "Tavish"]),
        "petalbrook" => (
            &["Aiko", "Chiyo", "Emi", "Fumiko", "Hana", "Kaori", "Mei", "Naoko", "Rin", "Sayuri", "Tomoe", "Yuna"],
            &["Akira", "Daichi", "Goro", "Hiro", "Isamu", "Jiro", "Kenji", "Makoto", "Noboru", "Ren", "Shiro", "Taro"]),
        "longhall" | "frosthold" => (
            &["Astrid", "Bodil", "Dagny", "Embla", "Freydis", "Gudrun", "Helga", "Inga", "Liv", "Ragna", "Sigrid", "Solveig", "Thora", "Ylva"],
            &["Arne", "Bjarke", "Einar", "Frode", "Gunnar", "Halvard", "Ivar", "Knut", "Leif", "Njal", "Orm", "Sten", "Torsten", "Ulf"]),
        "sunmarket" => (
            &["Amira", "Dalia", "Farah", "Hanan", "Iman", "Layla", "Mariam", "Nadia", "Rana", "Salma", "Yasmin", "Zaynab"],
            &["Adil", "Basim", "Faris", "Hakim", "Idris", "Jamal", "Karim", "Nabil", "Omar", "Rashid", "Tariq", "Yusuf"]),
        "redgrass" => (
            &["Abeni", "Adjoa", "Chipo", "Dalila", "Eshe", "Imani", "Kamaria", "Makena", "Nia", "Safiya", "Thandi", "Zola"],
            &["Baraka", "Chidi", "Dakarai", "Jabari", "Kofi", "Kwame", "Mosi", "Obi", "Sekou", "Tendai", "Tau", "Zuberi"]),
        "claimstake" => (
            &["Belle", "Clementine", "Dolly", "Etta", "Fanny", "Josie", "Lottie", "Mae", "Pearl", "Ruby", "Sadie", "Temperance"],
            &["Amos", "Buck", "Clem", "Dusty", "Earl", "Ezra", "Hank", "Jeb", "Levi", "Otis", "Silas", "Virgil"]),
        "canopy" => (
            &["Citlali", "Ixchel", "Leilani", "Malia", "Moana", "Nalani", "Quilla", "Suyana", "Xoco", "Yara"],
            &["Amaru", "Kai", "Keanu", "Manco", "Nahuel", "Rumi", "Tupac", "Tlaloc", "Yupan", "Zolin"]),
        "mirefoot" | "capholm" => (
            &["Bramble", "Clover", "Dilly", "Fenna", "Juniper", "Marsh Annie", "Minnow", "Olla", "Posy", "Sedge", "Tansy", "Wren"],
            &["Alder", "Bartle", "Crickett", "Dob", "Fen", "Hob", "Moss", "Newt", "Oswin", "Rushton", "Toby", "Wat"]),
        "duskmere" | "palewatch" => (
            &["Adela", "Beatrix", "Cordelia", "Drusilla", "Esther", "Lenore", "Marguerite", "Ophelia", "Perpetua", "Sabine", "Verity", "Wilhelmina"],
            &["Ambrose", "Balthasar", "Casimir", "Dorian", "Edgar", "Florian", "Gideon", "Lucian", "Matthias", "Quentin", "Sebastian", "Thaddeus"]),
        "saltquay" | "driftmoor" => (
            &["Annick", "Coralie", "Delphine", "Enora", "Gaelle", "Loïse", "Marina", "Morwenna", "Nolwenn", "Rozenn", "Tamsin", "Yvette"],
            &["Alban", "Corentin", "Denzil", "Erwan", "Jago", "Jory", "Loïc", "Mawes", "Perran", "Ronan", "Tanguy", "Yann"]),
        _ => (
            &["Berta", "Dagna", "Edda", "Gerda", "Hilde", "Irmgard", "Kunna", "Olga", "Runa", "Tilda", "Ulla", "Wanda"],
            &["Alrik", "Borin", "Dietmar", "Egon", "Gotthard", "Horst", "Konrad", "Ludo", "Otto", "Ruprecht", "Volker", "Wolfram"]),
    }
}

pub fn name(style: &str, look: &str, rng: &mut Rng) -> &'static str {
    let (women, men) = of(style);
    let woman = match look {
        "woman" => true,
        // They wear beards.
        "man" | "worker" | "elder" => false,
        _ => rng.next() % 2 == 0,
    };
    pick(if woman { women } else { men }, rng)
}

/// Guards belong to no village by their kind; any kind that has them will do.
pub fn guard(kind: &str, rng: &mut Rng) -> &'static str {
    let style = match kind {
        "north" => "longhall",
        "desert" => "sunmarket",
        "wild" => "redgrass",
        "deep" => "deepdelve",
        _ => "oakstead",
    };
    name(style, if rng.next() % 3 == 0 { "woman" } else { "man" }, rng)
}

/// How the trades are called in talk.
pub fn trade(profession: &str) -> Option<&'static str> {
    Some(match profession.trim_start_matches("minecraft:") {
        "armorer" => "armorer",
        "butcher" => "butcher",
        "cartographer" => "mapmaker",
        "cleric" => "healer",
        "farmer" => "farmer",
        "fisherman" => "fisher",
        "fletcher" => "fletcher",
        "leatherworker" => "tanner",
        "librarian" => "librarian",
        "mason" => "mason",
        "shepherd" => "weaver",
        "toolsmith" => "toolsmith",
        "weaponsmith" => "weaponsmith",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::STYLES;

    #[test]
    fn everybody_gets_a_name() {
        let mut rng = Rng::new(3);
        for s in STYLES {
            let (w, m) = of(s.id);
            assert!(w.len() >= 10 && m.len() >= 10);
            for look in ["man", "woman", "worker", "farmer", "scholar", "elder"] {
                assert!(!name(s.id, look, &mut rng).is_empty());
            }
        }
        assert_eq!(trade("minecraft:shepherd"), Some("weaver"));
        assert_eq!(trade("none"), None);
    }
}
