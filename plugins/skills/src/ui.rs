//! What players see: experience bars, level-ups, the skill menu, the sidebar.

use crate::brewing::speed;
use crate::crafting::{arcane, mastery, scrap};
use crate::data::{Ability, Group, PERKS, Perk, PerkInfo, Skill, angler_wait, bonus_damage, chance};
use crate::plugin::{Skills, Source};
use crate::util::{group, sound};
use flint_plugin::prelude::*;
use std::collections::HashMap;

/// Ticks an experience bar stays after the last gain.
const BAR_TICKS: u64 = 60;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Skills,
    Skill(Skill),
}

#[derive(Default)]
pub struct State {
    /// The menu each player looks at.
    menus: HashMap<i32, (u32, Page)>,
}

impl State {
    pub fn forget(&mut self, id: i32) {
        self.menus.remove(&id);
    }
}

fn color(s: Skill) -> BarColor {
    match s.group() {
        Group::Combat => BarColor::Red,
        Group::Gathering => BarColor::Green,
        Group::Other => BarColor::Blue,
    }
}

fn percent(c: f32) -> String {
    let v = c * 100.0;
    if v < 10.0 && v.fract() > 0.05 { format!("{v:.1}%") } else { format!("{v:.0}%") }
}

impl Skills {
    // ----- gains -----

    /// Shows what a gain did to the skill's bar.
    pub fn ui_gain(&mut self, id: i32, s: Skill) {
        if !self.cfg.xp_bars {
            return;
        }
        let until = self.now + BAR_TICKS;
        let Some(o) = self.players.get_mut(&id).filter(|o| o.prof.bars) else { return };
        let level = o.prof.levels[s.i()];
        let part = (o.prof.xp[s.i()] / self.cfg.needed(level)).clamp(0.0, 1.0) as f32;
        match o.bars.iter_mut().find(|b| b.0 == s) {
            Some(b) => b.1 = until,
            None => o.bars.push((s, until)),
        }
        server::set_boss_bar(id, &s.key(), &BossBar::new(&format!("§f{} §e{level}", s.name()), part).color(color(s)));
    }

    /// Bars that had their time go; the sidebar follows the levels.
    pub fn ui_tick(&mut self) {
        let now = self.now;
        for (&id, o) in &mut self.players {
            o.bars.retain(|(s, until)| {
                if *until <= now {
                    server::remove_boss_bar(id, &s.key());
                }
                *until > now
            });
        }
        if now % 40 == 0 {
            let with: Vec<i32> = self.players.iter().filter(|(_, o)| o.prof.sidebar).map(|(id, _)| *id).collect();
            for id in with {
                self.show_sidebar(id);
            }
        }
    }

    pub fn leveled(&mut self, id: i32, s: Skill, before: u32, after: u32, power: u32) {
        let Some(p) = server::get_player(id) else { return };
        let n = after - before;
        p.send_message(&format!("§6{} §eleveled up to §a{after}§e!{}", s.name(), if n > 1 { format!(" §7(+{n})") } else { String::new() }));
        if self.cfg.level_sound {
            sound(&p, "minecraft:entity.player.levelup", 0.6, 1.2);
        }
        // Perks this level unlocked or made stronger.
        let (a, b) = (self.cfg.eff(before), self.cfg.eff(after));
        for i in PERKS.iter().filter(|i| i.skill == s) {
            let (was, is) = (i.perk.rank(a), i.perk.rank(b));
            if is > was {
                if was == 0 {
                    p.send_message(&format!("  §a§lUnlocked: §r§f{} §7- {}", i.name, i.about));
                    let _ = p.show_toast(&Toast::new(&format!("§6{}", i.name)).message(&format!("{} level {after}", s.name())).icon(s.icon()));
                } else {
                    p.send_message(&format!("  §a{} §7upgraded to Rank §f{is}§7.", i.name));
                }
            }
        }
        let total = self.players.get(&id).map_or(0, |o| o.prof.power());
        let every = self.cfg.announce_every;
        if every > 0 && total / every > power / every {
            server::broadcast(&format!("§6{} §ereached Power Level §a{}§e!", p.name, total / every * every));
        }
        if let Some(o) = self.players.get(&id) {
            crate::advancements::levels(&p, &self.cfg, &o.prof);
        }
        server::publish("skills:level_up", &format!("{} {} {after}", p.uuid, s.key()));
    }

    /// Messages from other plugins: `skills:add_xp` with `<uuid> <skill> <amount>`, and Creel's
    /// `creel:caught`.
    pub fn told(&mut self, topic: &str, payload: &str) {
        if topic == "creel:caught" {
            return self.fought(payload);
        }
        if topic != "skills:add_xp" {
            return;
        }
        let mut w = payload.split_whitespace();
        let (Some(uuid), Some(s), Some(xp)) = (w.next(), w.next().and_then(Skill::parse), w.next().and_then(|x| x.parse::<f64>().ok())) else { return };
        if !xp.is_finite() || xp <= 0.0 {
            return;
        }
        if let Some(p) = server::player_by_uuid(uuid) {
            self.gain(p.id, s, xp, Source::Own);
        }
    }

    // ----- the sidebar -----

    pub fn show_sidebar(&self, id: i32) {
        let Some(o) = self.players.get(&id) else { return };
        let mut best: Vec<Skill> = Skill::ALL.into_iter().filter(|s| o.prof.levels[s.i()] > 0).collect();
        best.sort_by_key(|s| std::cmp::Reverse(o.prof.levels[s.i()]));
        let mut lines: Vec<String> = best.iter().take(13).map(|s| format!("§e{}: §a{}", s.name(), o.prof.levels[s.i()])).collect();
        if lines.is_empty() {
            lines.push("§7No levels yet".into());
        }
        lines.push(format!("§6Power Level: §a{}", o.prof.power()));
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        server::set_sidebar(id, "§6§lSkills", &lines.iter().map(|l| l.to_string()).collect::<Vec<_>>());
    }

    // ----- what perks do, in numbers -----

    /// What a perk does for a player at `level` right now, and when it gets better.
    pub fn perk_now(&self, i: &PerkInfo, level: f32) -> String {
        let next = self.perk_next(i, level).map(|n| format!(" §8(next: Lv. {n})")).unwrap_or_default();
        format!("{}{next}", self.perk_does(i, level))
    }

    /// The level its next rank comes at, once it is unlocked.
    pub fn perk_next(&self, i: &PerkInfo, level: f32) -> Option<u32> {
        let r = i.perk.rank(level);
        i.ranks.get(r).filter(|_| r > 0).map(|n| self.cfg.shown(*n))
    }

    pub fn perk_does(&self, i: &PerkInfo, level: f32) -> String {
        use Perk::*;
        let r = i.perk.rank(level);
        if r == 0 {
            return format!("§8Unlocks at level {}", self.cfg.shown(i.ranks[0]));
        }
        let c = percent(chance(i.perk, level));
        let text = match i.perk {
            SuperBreaker | GigaDrill | GreenTerra | SerratedStrikes | SkullSplitter | Berserk => {
                let a = Ability::ALL.into_iter().find(|a| a.perk() == i.perk).expect("an ability");
                let mut secs = a.length(level) / 20;
                if self.cfg.max_length > 0 {
                    secs = secs.min(self.cfg.max_length as u64);
                }
                format!("{secs}s duration, {}s cooldown", self.cfg.cooldown[a.i()])
            }
            TreeFeller => format!("{}s cooldown", self.cfg.cooldown[Ability::TreeFeller.i()]),
            BlastMining => format!("+{:.0}% ore drops, {}s cooldown", r as f32 * 25.0, self.cfg.cooldown[Ability::BlastMining.i()]),
            BiggerBombs => format!("+{r} blast power"),
            DemolitionsExpertise => format!("-{}% blast damage", r * 25),
            SkillShot | PoweredShot => format!("+{}% damage (max +9)", r * 10),
            AxeMastery | Stab | Crush | Impale | SpearMastery | SteelArms | SharpenedClaws | LimitBreak(_) => format!("+{:.1} damage", bonus_damage(i.perk, level, 10.0)),
            Catalysis => format!("{:.1}x brew speed", speed(level)),
            RepairMastery => format!("+{:.0}% repair", (mastery(level) - 1.0) * 100.0),
            ArcaneForging | ArcaneSalvage => {
                let (keep, whole) = arcane(r);
                format!("{} keep, {} full level", percent(keep), percent(whole))
            }
            ScrapCollector => format!("Up to {} return", percent(scrap(r))),
            FuelEfficiency => format!("{}x burn time", r + 1),
            UnderstandingTheArt => format!("+{}% XP", r * 50),
            MasterAngler => format!("-{} bite time", percent(1.0 - angler_wait(r))),
            Archaeology | TreasureHunter | Concoctions => format!("Rank {r}/{}", i.ranks.len()),
            FishermansDiet | FarmersDiet => format!("+{:.1} hunger", r as f32 / 2.0),
            TrickShot => format!("{r} bounce{}", if r == 1 { "" } else { "s" }),
            ThickFur => "-50% damage".into(),
            ShockProof => "-83% blast damage".into(),
            IceFishing | LeafBlower | KnockOnWood | BlockCracker | BeastLore | CallOfTheWild | HolyHound | EnvironmentallyAware => "Unlocked".into(),
            _ => c,
        };
        format!("§a{text}")
    }

    /// `/mining`: a skill in chat, for players and the console alike.
    pub fn skill_page(&self, name: &str, prof: &crate::store::Profile, s: Skill) -> Vec<String> {
        let l = prof.levels[s.i()];
        let mut out = vec![
            format!("§6§l{} §r§7({name})", s.name()),
            format!("§eLevel §a{l} §7- {} / {} XP", group(prof.xp[s.i()]), group(self.cfg.needed(l))),
            format!("§7{}", s.how()),
        ];
        let level = self.cfg.eff(l);
        for i in PERKS.iter().filter(|i| i.skill == s) {
            out.push(format!("§f{}: {}", i.name, self.perk_now(i, level)));
        }
        out
    }

    // ----- the menu -----

    pub fn open_menu(&mut self, p: &Player) {
        let Some(o) = self.players.get(&p.id) else { return };
        let mut m = ItemMenu::new(&format!("§8Skills - Power {}", o.prof.power()), 6);
        // Three groups, two rows each: fighting, gathering, the rest.
        let mut row = 0;
        for g in [Group::Combat, Group::Gathering, Group::Other] {
            let skills: Vec<Skill> = Skill::ALL.into_iter().filter(|s| s.group() == g).collect();
            let start = row * 9 + (9 - skills.len() as u32) / 2;
            for (i, s) in skills.iter().enumerate() {
                m = m.item(start + i as u32, self.skill_icon(o, *s));
            }
            row += 2;
        }
        let sign = |id: &str, name: &str, on: bool| ItemStack::new(id, 1).named(&format!("§e{name}: {}", if on { "§aOn" } else { "§cOff" })).lore("§7Click to toggle");
        m = m
            .item(47, sign("minecraft:experience_bottle", "XP Bars", o.prof.bars))
            .item(48, sign("minecraft:blaze_powder", "Abilities", o.prof.abilities))
            .item(50, sign("minecraft:oak_sign", "Sidebar", o.prof.sidebar))
            .item(51, sign("minecraft:bell", "Notices", o.prof.notices))
            .item(53, ItemStack::new("minecraft:barrier", 1).named("§cClose"));
        if let Ok(n) = p.show_menu(&m) {
            self.ui.menus.insert(p.id, (n, Page::Skills));
        }
    }

    fn skill_icon(&self, o: &crate::plugin::Online, s: Skill) -> ItemStack {
        let l = o.prof.levels[s.i()];
        let (xp, need) = (o.prof.xp[s.i()], self.cfg.needed(l));
        let full = (xp / need * 20.0).clamp(0.0, 20.0) as usize;
        let item = ItemStack::new(s.icon(), 1)
            .named(&format!("§6{} §a{l}", s.name()))
            .lore(&format!("§a{}§8{}", "|".repeat(full), "|".repeat(20 - full)))
            .lore(&format!("§7{} / {} XP", group(xp), group(need)))
            .lore(&format!("§7{}", s.how()));
        if self.cfg.skill_on[s.i()] { item.lore("§eClick to view perks") } else { item.lore("§cDisabled on this server") }
    }

    fn open_skill(&mut self, p: &Player, s: Skill) {
        let Some(o) = self.players.get(&p.id) else { return };
        let level = self.cfg.eff(o.prof.levels[s.i()]);
        let mut m = ItemMenu::new(&format!("§8{}", s.name()), 3).item(4, self.skill_icon(o, s));
        for (n, i) in PERKS.iter().filter(|i| i.skill == s).enumerate() {
            let known = i.perk.rank(level) > 0;
            let ability = Ability::ALL.iter().any(|a| a.perk() == i.perk);
            let icon = if !known { "minecraft:gray_dye" } else if ability { "minecraft:blaze_powder" } else { "minecraft:lime_dye" };
            m = m.item(
                9 + n as u32,
                ItemStack::new(icon, 1).named(&format!("{}{}", if known { "§a" } else { "§7" }, i.name)).lore(&format!("§f{}", i.about)).lore(&self.perk_now(i, level)),
            );
        }
        m = m.item(26, ItemStack::new("minecraft:arrow", 1).named("§eBack"));
        if let Ok(n) = p.show_menu(&m) {
            self.ui.menus.insert(p.id, (n, Page::Skill(s)));
        }
    }

    pub fn menu_clicked(&mut self, p: &Player, menu: u32, slot: u32) {
        let Some(&(_, page)) = self.ui.menus.get(&p.id).filter(|m| m.0 == menu) else { return };
        match page {
            Page::Skill(_) if slot == 26 => self.open_menu(p),
            Page::Skill(_) => {}
            Page::Skills => {
                let mut row = 0;
                for g in [Group::Combat, Group::Gathering, Group::Other] {
                    let skills: Vec<Skill> = Skill::ALL.into_iter().filter(|s| s.group() == g).collect();
                    let start = row * 9 + (9 - skills.len() as u32) / 2;
                    if let Some(s) = slot.checked_sub(start).and_then(|i| skills.get(i as usize)) {
                        return self.open_skill(p, *s);
                    }
                    row += 2;
                }
                match slot {
                    47 => self.toggle(p, Toggle::Bars),
                    48 => self.toggle(p, Toggle::Abilities),
                    50 => self.toggle(p, Toggle::Sidebar),
                    51 => self.toggle(p, Toggle::Notices),
                    53 => return p.close_menu(),
                    _ => return,
                }
                self.open_menu(p);
            }
        }
    }

    pub fn menu_closed(&mut self, p: &Player, menu: u32) {
        if self.ui.menus.get(&p.id).is_some_and(|m| m.0 == menu) {
            self.ui.menus.remove(&p.id);
        }
    }

    pub fn toggle(&mut self, p: &Player, t: Toggle) {
        let Some(o) = self.players.get_mut(&p.id) else { return };
        let f = match t {
            Toggle::Bars => &mut o.prof.bars,
            Toggle::Abilities => &mut o.prof.abilities,
            Toggle::Sidebar => &mut o.prof.sidebar,
            Toggle::Notices => &mut o.prof.notices,
            Toggle::God => &mut o.prof.god,
        };
        *f = !*f;
        let on = *f;
        o.prof.dirty = true;
        match t {
            Toggle::Bars if !on => {
                for (s, _) in std::mem::take(&mut o.bars) {
                    p.remove_boss_bar(&s.key());
                }
            }
            Toggle::Sidebar if on => self.show_sidebar(p.id),
            Toggle::Sidebar => p.clear_sidebar(),
            _ => {}
        }
        p.send_message(&format!("§e{}: {}", t.name(), if on { "§aOn" } else { "§cOff" }));
    }
}

/// What players can turn on and off for themselves.
#[derive(Clone, Copy, PartialEq)]
pub enum Toggle {
    Bars,
    Abilities,
    Sidebar,
    Notices,
    God,
}

impl Toggle {
    pub fn name(self) -> &'static str {
        match self {
            Toggle::Bars => "XP Bars",
            Toggle::Abilities => "Abilities",
            Toggle::Sidebar => "Sidebar",
            Toggle::Notices => "Notices",
            Toggle::God => "God Mode",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percents() {
        assert_eq!((percent(0.005), percent(0.5), percent(1.0), percent(0.05)), ("0.5%".into(), "50%".into(), "100%".into(), "5%".into()));
    }

    #[test]
    fn menus_fit() {
        for s in Skill::ALL {
            assert!(PERKS.iter().filter(|i| i.skill == s).count() <= 17, "{}", s.name());
        }
        for g in [Group::Combat, Group::Gathering, Group::Other] {
            assert!(Skill::ALL.iter().filter(|s| s.group() == g).count() <= 9);
        }
    }
}
