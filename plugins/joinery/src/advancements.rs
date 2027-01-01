//! What the advancements tab says of it.

use crate::pieces::Kind;
use feats::Feat;

pub fn feats() -> Vec<Feat> {
    vec![
        Feat::tab("joinery:oak_chair", "Joinery", "Make yourself at home"),
        Feat::new("seat", "root", "joinery:oak_stool", "Take a Seat", "Sit down on a chair, a stool or a sofa"),
        Feat::new("set", "seat", "joinery:spruce_table", "Dinner Is Served", "Put food on a table"),
        Feat::new("long", "set", "joinery:dark_oak_table", "Room for Everyone", "Join six tables in a row"),
        Feat::new("showcase", "root", "joinery:birch_display_shelf", "Showcase", "Fill a display shelf with four different things"),
        Feat::new("dye", "seat", "joinery:red_sofa", "Change of Scenery", "Dye a sofa"),
        Feat::new("dark", "root", "joinery:table_lamp", "Lights Out", "Switch off a lamp"),
        Feat::new("every", "root", "joinery:cherry_cabinet", "Interior Designer", "Place one of every kind of furniture").steps(Kind::ALL.iter().map(|k| k.name())).challenge(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(feats::problems(&super::feats()), Vec::<String>::new());
    }
}
