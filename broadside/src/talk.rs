//! The captain's screen: news, wares, favours.

use crate::fleet::Fleet;
use crate::folk::{NEWS, Side};
use crate::rng::Rng;
use crate::sail;
use crate::ships::Class;
use crate::vessel::Foe;
use crate::{advancements, loot};
use flint_plugin::prelude::*;
use panels::{Body, Card, Panel, Panels, Press, Tone};
use std::collections::HashMap;

/// What a navy ship takes for sailing with somebody, and for how long she does.
const ESCORT: u32 = 6;
const ESCORT_TICKS: u64 = 12_000;
/// What an ensign is worth, in emeralds.
const REWARD: u8 = 10;

/// What is for sale: the item, how many, its name, the price in emeralds, and whether only traders have it.
pub struct Ware(pub &'static str, pub u8, pub &'static str, pub u8, pub bool);

pub const WARES: &[Ware] = &[
    Ware("powderkeg:paper_cartridge", 16, "Paper Cartridges", 2, false),
    Ware("powderkeg:scatter_cartridge", 12, "Scatter Cartridges", 2, false),
    Ware("powderkeg:round_shot", 8, "Round Shot", 3, false),
    Ware("powderkeg:grape_shot", 8, "Grape Shot", 3, false),
    Ware("powderkeg:shell", 4, "Shells", 4, false),
    Ware("powderkeg:pistol", 1, "Flintlock Pistol", 9, false),
    Ware("powderkeg:musket", 1, "Musket", 14, false),
    Ware("powderkeg:blunderbuss", 1, "Blunderbuss", 13, true),
    Ware("powderkeg:powder_keg", 1, "Powder Keg", 4, true),
    Ware("powderkeg:cannon", 1, "Cannon", 24, true),
    Ware("tidewright:canvas", 16, "Canvas", 4, true),
    Ware("tidewright:black_canvas", 8, "Black Canvas", 4, true),
    Ware("tidewright:helm", 1, "Ship's Helm", 5, true),
    Ware("tidewright:rudder", 1, "Rudder", 3, true),
    Ware("minecraft:bread", 8, "Ship's Bread", 2, false),
    Ware("minecraft:cooked_salmon", 8, "Salmon", 3, true),
    Ware("minecraft:golden_carrot", 6, "Golden Carrots", 5, true),
    Ware("minecraft:spyglass", 1, "Spyglass", 5, true),
    Ware("minecraft:name_tag", 1, "Name Tag", 8, true),
    Ware("minecraft:lantern", 4, "Lanterns", 2, true),
    Ware("minecraft:saddle", 1, "Saddle", 7, true),
    Ware("minecraft:cocoa_beans", 12, "Cocoa Beans", 3, true),
    Ware("minecraft:glow_ink_sac", 6, "Glow Ink", 4, true),
    Ware("broadside:flare", 1, "Signal Rocket", 8, false),
];

/// What a ship has with her: places in `WARES`.
pub fn wares(rng: &mut Rng, class: &Class, powder: bool) -> Vec<usize> {
    let trader = class.shy;
    let mut all: Vec<usize> = (0..WARES.len()).filter(|i| (trader || !WARES[*i].4) && (powder || !WARES[*i].0.starts_with("powderkeg:"))).collect();
    while all.len() > if trader { 9 } else { 4 } {
        all.remove(rng.below(all.len()));
    }
    all
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    News,
    Wares,
    Buy(usize),
    Escort,
    Dismiss,
    Ensign,
    Back,
}

#[derive(Default)]
pub struct Talk {
    panels: Panels,
    /// The ship each player speaks to, and what their buttons do.
    open: HashMap<i32, (i32, Vec<Act>)>,
}

fn count(p: &Player, item: &str) -> u32 {
    server::inventory(p.id).iter().flatten().filter(|i| i.id == item).map(|i| i.count as u32).sum()
}

fn gives(p: &Player, item: &ItemStack) {
    if p.give_stack(item).is_err() {
        let _ = server::drop_item(item, p.location);
    }
}

impl Talk {
    /// A player speaks to the captain of a ship (by her structure).
    pub fn begin(&mut self, fleet: &mut Fleet, p: &Player, ship: i32) {
        let hello = {
            let Some(v) = fleet.ships.iter().find(|v| v.id == ship) else { return };
            if v.helped_by.contains(&p.uuid) {
                "You came at the right time back there. What can we do for you?"
            } else if v.class.shy {
                "Welcome aboard! Mind the merchandise."
            } else {
                "Navy business. Be quick, and don't lean on that."
            }
        };
        advancements::give(p, "captain");
        advancements::did(&p.uuid, "hailed");
        self.front(fleet, p, ship, hello);
    }

    fn show(&mut self, p: &Player, ship: i32, title: &str, note: &str, rows: Vec<(Act, Card)>) {
        let (acts, cards) = rows.into_iter().unzip();
        let mut panel = Panel::new(title, Body::Rows(cards));
        panel.note = note.to_string();
        panel.right = format!("{} emeralds", count(p, "minecraft:emerald"));
        match self.panels.show(p, panel) {
            Ok(()) => _ = self.open.insert(p.id, (ship, acts)),
            Err(e) => flint_plugin::warn!("the captain's screen can't be shown: {e}"),
        }
    }

    fn front(&mut self, fleet: &Fleet, p: &Player, ship: i32, says: &str) {
        let Some(v) = fleet.ships.iter().find(|v| v.id == ship) else { return };
        let mut rows = vec![
            (Act::News, Card::new("flint_panels:compass", "Any news?").value("What they have seen out here")),
            (Act::Wares, Card::new("broadside:coin", "What have you got to sell?").value(&format!("{} things aboard", v.wares.len()))),
        ];
        if !v.class.shy {
            rows.push(if v.follows.is_some_and(|f| f.0 == p.id) {
                (Act::Dismiss, Card::new("broadside:flag", "We'll manage from here").value("They sail with you now"))
            } else {
                (Act::Escort, Card::new("broadside:flag", "Sail with me").value(&format!("{ESCORT} emeralds, for ten minutes")))
            });
        }
        let n = count(p, "broadside:ensign");
        if n > 0 {
            rows.push((Act::Ensign, Card::new("broadside:pale", "I took this flag from the Pale Fleet").tone(Tone::Gold).value(&format!("You have {n}"))));
        }
        self.show(p, ship, &v.name, says, rows);
    }

    fn shop(&mut self, fleet: &Fleet, p: &Player, ship: i32, says: &str) {
        let Some(v) = fleet.ships.iter().find(|v| v.id == ship) else { return };
        let money = count(p, "minecraft:emerald");
        let mut rows: Vec<(Act, Card)> = v
            .wares
            .iter()
            .map(|i| {
                let w = &WARES[*i];
                let many = if w.1 > 1 { format!("{} {}", w.1, w.2) } else { w.2.to_string() };
                let card = Card::new("broadside:coin", &many).item(w.0).value(&format!("{} emeralds", w.3));
                (Act::Buy(*i), if money >= w.3 as u32 { card } else { card.tone(Tone::Dark) })
            })
            .collect();
        rows.push((Act::Back, Card::new("flint_panels:left", "Something else")));
        self.show(p, ship, &v.name, says, rows);
    }

    pub fn clicked(&mut self, p: &Player, menu: u32, slot: u32) -> Option<Press> {
        self.panels.clicked(p, menu, slot)
    }
    pub fn closed(&mut self, p: &Player, menu: u32) -> Option<Press> {
        self.panels.closed(p, menu)
    }
    pub fn answered(&mut self, p: &Player, form: u32, response: &FormResponse) -> Option<Press> {
        self.panels.answered(p, form, response)
    }

    pub fn pressed(&mut self, fleet: &mut Fleet, p: &Player, press: Press) {
        let Some((ship, acts)) = self.open.remove(&p.id) else { return };
        let Press::Card(n) = press else { return self.panels.close(p) };
        let Some(i) = fleet.ships.iter().position(|v| v.id == ship) else { return self.panels.close(p) };
        let v = &fleet.ships[i];
        // The ship may have sailed on, or been hit, in the meantime.
        if v.captain().is_none() || v.distance(&p.location) > 24.0 || fleet.is_angry(&p.uuid) {
            p.send_action_bar("§7The captain is not listening any more.");
            return self.panels.close(p);
        }
        match acts.get(n) {
            Some(Act::News) => {
                let says = news(fleet, i, p);
                self.front(fleet, p, ship, &says);
            }
            Some(Act::Wares) => self.shop(fleet, p, ship, "Have a look."),
            Some(Act::Back) => self.front(fleet, p, ship, "What else?"),
            Some(Act::Buy(w)) => {
                let w = &WARES[*w];
                let says = if count(p, "minecraft:emerald") < w.3 as u32 {
                    "That's not enough. I counted twice."
                } else if server::take_item(p.id, "minecraft:emerald", w.3 as u32) < w.3 as u32 {
                    "Something went wrong with the purse."
                } else {
                    gives(p, &ItemStack::new(w.0, w.1));
                    server::play_sound("minecraft:entity.villager.yes", p.location, 0.8, 1.0, Some(p.id));
                    "A pleasure."
                };
                self.shop(fleet, p, ship, says);
            }
            Some(Act::Escort) => {
                let free = v.helped_by.contains(&p.uuid);
                let says = if v.follows.is_some_and(|f| f.0 != p.id) {
                    "We already sail with somebody else."
                } else if !free && server::take_item(p.id, "minecraft:emerald", if count(p, "minecraft:emerald") < ESCORT { 0 } else { ESCORT }) < ESCORT {
                    "The navy is not a charity. Six emeralds."
                } else {
                    fleet.ships[i].follows = Some((p.id, fleet.now + ESCORT_TICKS));
                    advancements::give(p, "escort");
                    advancements::did(&p.uuid, "escorted");
                    "Lead on, we'll keep up."
                };
                self.front(fleet, p, ship, says);
            }
            Some(Act::Dismiss) => {
                fleet.ships[i].follows = None;
                self.front(fleet, p, ship, "Fair winds, then.");
            }
            Some(Act::Ensign) => {
                let says = if server::take_item(p.id, "broadside:ensign", 1) == 0 {
                    "What flag?"
                } else {
                    gives(p, &ItemStack::new("minecraft:emerald", REWARD));
                    gives(p, &ItemStack::new("broadside:flare", 1));
                    advancements::give(p, "reward");
                    advancements::did(&p.uuid, "ensign");
                    server::play_sound("minecraft:entity.player.levelup", p.location, 0.7, 1.2, Some(p.id));
                    if fleet.powder && fleet.rng.chance(0.2) {
                        let gun = fleet.rng.pick(&loot::FAMOUS).copied().unwrap_or(loot::FAMOUS[0]);
                        gives(p, &ItemStack::new(gun, 1));
                        "Ha! I know that one. This belonged to its captain. Have it, and ten emeralds."
                    } else {
                        "Ten emeralds, and a rocket. Light it when you need us."
                    }
                };
                self.front(fleet, p, ship, says);
            }
            None => self.panels.close(p),
        }
    }

    pub fn forget(&mut self, p: i32) {
        self.panels.forget(p);
        self.open.remove(&p);
    }
}

/// The nearest ship of the other side, if there is one, or something wise.
fn news(fleet: &mut Fleet, i: usize, p: &Player) -> String {
    let v = &fleet.ships[i];
    let me = v.frame.flat();
    if let Some(Foe::Ship(_)) = v.foe {
        return "News? They're SHOOTING at us!".into();
    }
    let bad = fleet.ships.iter().filter(|o| o.class.side == Side::Bad && o.sails() && o.frame.dimension == p.location.dimension);
    if let Some(o) = bad.min_by(|a, b| sail::distance(a.frame.flat(), me).total_cmp(&sail::distance(b.frame.flat(), me))) {
        return format!("Black sails to the {}, about {:.0} blocks off.", sail::compass(sail::bearing(me, o.frame.flat())), (sail::distance(o.frame.flat(), me) / 10.0).round() * 10.0);
    }
    fleet.rng.pick(NEWS).copied().unwrap_or(NEWS[0]).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ships::class;

    #[test]
    fn everybody_has_something_to_sell() {
        let mut rng = Rng::new(1);
        for _ in 0..100 {
            assert_eq!(wares(&mut rng, class("trader").unwrap(), true).len(), 9);
            let w = wares(&mut rng, class("cutter").unwrap(), false);
            assert!(!w.is_empty() && w.iter().all(|i| !WARES[*i].4 && !WARES[*i].0.starts_with("powderkeg")), "{w:?}");
        }
    }
}
