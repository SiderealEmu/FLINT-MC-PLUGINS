//! Display links and display boards (`content/redstone/displayLink`,
//! `content/trains/display`).
//!
//! A display link sits on a source block and sends what it reads there to a target: a
//! display board, a row of nixie tubes or a sign. Use the link's item on the target first,
//! then place the link on the source. It sends every second, unless it has a redstone
//! signal. Use the link with an empty hand to choose what it reads (the source's speed,
//! stress, fill level, items, the time on a clockwork bearing, a nixie row's text, a
//! depot's item, or text of your own) and which line of the target it writes to.
//!
//! Display boards facing the same way join into one board; each row of blocks is a line,
//! four characters to a block.

use crate::kinetics::{Dir, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const LINK: &str = "create:display_link";
pub const BOARD: &str = "create:display_board";
const TAG: &str = "create_board";
const SEP: char = '\u{1f}';
/// Characters a board block shows on a line.
const PER_BLOCK: usize = 4;
const REFRESH: u64 = 20;

#[derive(Clone, Debug, Default)]
pub struct Link {
    /// The side the source is on (the block it was placed against).
    pub src: Option<Dir>,
    pub target: Option<Pos>,
    pub mode: String,
    pub text: String,
    pub line: u8,
    pub sent: Vec<String>,
}

fn save_link(c: &Create, k: &Key) {
    if let Some(l) = c.links.get(k) {
        let t = l.target.map(|p| format!("{},{},{}", p.x, p.y, p.z)).unwrap_or_default();
        let src = l.src.map(|d| d.name()).unwrap_or("");
        save_thing(k, "display_link", format!("{t}{SEP}{}{SEP}{}{SEP}{}{SEP}{src}", l.mode, l.line, l.text));
    }
}

pub fn load_link(c: &mut Create, k: Key, data: &str) {
    let p: Vec<&str> = data.split(SEP).collect();
    let target = p.first().and_then(|t| {
        let n: Vec<i32> = t.split(',').filter_map(|v| v.parse().ok()).collect();
        (n.len() == 3).then(|| Pos::new(n[0], n[1], n[2]))
    });
    c.links.insert(
        k,
        Link {
            target,
            mode: p.get(1).unwrap_or(&"").to_string(),
            line: p.get(2).and_then(|v| v.parse().ok()).unwrap_or(0),
            text: p.get(3).unwrap_or(&"").to_string(),
            src: p.get(4).and_then(|d| Dir::from_name(d)),
            sent: Vec::new(),
        },
    );
}

pub fn load_board(c: &mut Create, k: Key, data: &str) {
    c.board_text.insert(k, data.split(SEP).map(|s| s.to_string()).collect());
    c.boards_dirty.insert(k);
}

fn save_board(c: &Create, k: &Key) {
    if let Some(lines) = c.board_text.get(k) {
        save_thing(k, "board", lines.join(&SEP.to_string()));
    }
}

fn facing_of(s: &str) -> Option<Dir> {
    world::prop(s, "facing").and_then(Dir::from_name)
}

/// The way "right" runs along a row, for someone facing the board's front (as nixies).
fn right(f: Dir) -> Dir {
    f.ccw()
}

/// The board a block is part of: its top left block, width and height.
pub fn board_of(dim: u8, p: Pos) -> Option<(Pos, i32, i32, Dir)> {
    let s = crate::contraption::block(dim, p);
    if world::id(&s) != BOARD {
        return None;
    }
    let f = facing_of(&s)?;
    let r = right(f);
    let same = |q: Pos| {
        let s = crate::contraption::block(dim, q);
        world::id(&s) == BOARD && facing_of(&s) == Some(f)
    };
    let mut seen = HashSet::from([p]);
    let mut todo = vec![p];
    while let Some(q) = todo.pop() {
        if seen.len() > 256 {
            break;
        }
        for d in [Dir::Up, Dir::Down, r, r.opposite()] {
            let n = q.offset(d);
            if !seen.contains(&n) && same(n) {
                seen.insert(n);
                todo.push(n);
            }
        }
    }
    let (rx, _, rz) = r.normal();
    let along = |q: &Pos| q.x * rx + q.z * rz;
    let top = seen.iter().map(|q| q.y).max()?;
    let bottom = seen.iter().map(|q| q.y).min()?;
    let left = seen.iter().map(along).min()?;
    let right_end = seen.iter().map(along).max()?;
    let origin = *seen.iter().find(|q| q.y == top && along(q) == left).or_else(|| seen.iter().find(|q| q.y == top))?;
    Some((origin, right_end - left + 1, top - bottom + 1, f))
}

fn yaw(f: Dir) -> f32 {
    match f {
        Dir::South => 0.0,
        Dir::West => 90.0,
        Dir::North => 180.0,
        _ => -90.0,
    }
}

/// Text displays left near a board's rows from before.
fn clear_rows(dim: u8, origin: Pos, w: i32, h: i32, f: Dir) {
    let r = right(f);
    for row in 0..h {
        for i in 0..w {
            let (x, _, z) = r.normal();
            let p = origin.add(x * i, -row, z * i);
            for e in server::entities_near(state::block_pos(&(dim, p)).center(), 1.2) {
                if e.kind == "minecraft:text_display" && server::entity_data(e.id).is_some_and(|d| d.contains(TAG)) {
                    server::remove_entity(e.id);
                }
            }
        }
    }
}

/// Shows a board's lines in front of it.
fn render(c: &mut Create, dim: u8, origin: Pos) {
    let Some((o, w, h, f)) = board_of(dim, origin) else { return };
    if let Some(ids) = c.board_shown.remove(&(dim, o)) {
        for id in ids {
            server::remove_entity(id);
        }
    }
    clear_rows(dim, o, w, h, f);
    let lines = c.board_text.get(&(dim, o)).cloned().unwrap_or_default();
    let r = right(f);
    let (rx, _, rz) = r.normal();
    let (fx, _, fz) = f.normal();
    let mut ids = Vec::new();
    for row in 0..h {
        let text: String = lines.get(row as usize).map(|s| s.chars().take(w as usize * PER_BLOCK).collect()).unwrap_or_default();
        let base = state::block_pos(&(dim, o.add(0, -row, 0))).center();
        let half = (w - 1) as f64 / 2.0;
        let at = base.offset(rx as f64 * half + fx as f64 * 0.51, -0.21, rz as f64 * half + fz as f64 * 0.51);
        let esc = text.replace('\\', "\\\\").replace('"', "\\\"");
        let data = format!(
            "{{text:{{text:\"{esc}\",color:\"#F4E8C8\"}},billboard:\"fixed\",background:-16777216,line_width:{},Rotation:[{}f,0f],transformation:{{left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f],translation:[0f,0f,0f],scale:[1.6f,1.6f,1.6f]}},brightness:{{sky:15,block:15}},Tags:[\"{TAG}\"]}}",
            w * 30,
            yaw(f)
        );
        if let Ok(id) = server::spawn_entity("minecraft:text_display", at, Some(&data)) {
            ids.push(id);
        }
    }
    c.board_shown.insert((dim, o), ids);
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if o == LINK && n != LINK {
        c.links.remove(&k);
        delete_thing(&k);
    }
    if n == LINK && !c.links.contains_key(&k) {
        c.links.insert(k, Link::default());
        save_link(c, &k);
    }
    if o == BOARD || n == BOARD {
        // The boards around it change shape: show them again.
        if o == BOARD && n != BOARD {
            if let Some(ids) = c.board_shown.remove(&k) {
                for id in ids {
                    server::remove_entity(id);
                }
            }
            for e in server::entities_near(pos.center(), 1.2) {
                if e.kind == "minecraft:text_display" && server::entity_data(e.id).is_some_and(|d| d.contains(TAG)) {
                    server::remove_entity(e.id);
                }
            }
            if c.board_text.remove(&k).is_some() {
                delete_thing(&k);
            }
        }
        for d in Dir::ALL {
            c.boards_dirty.insert((k.0, k.1.offset(d)));
        }
        c.boards_dirty.insert(k);
    }
}

/// A player uses the link's item on a block: a target is chosen for the link they place
/// next. True when it was a target.
pub fn choose(c: &mut Create, player: &Player, pos: BlockPos) -> bool {
    let s = server::get_block(pos);
    let id = world::id(&s);
    let ok = id == BOARD || id == crate::nixie::NIXIE || id.ends_with("_sign");
    if !ok {
        return false;
    }
    c.link_choice.insert(player.id, state::key(&pos));
    server::send_action_bar(player.id, "§6Display Link§7: target chosen; now place the link on the block to read");
    true
}

/// A link is placed against a block (its source): it takes the target its player chose.
pub fn placed(c: &mut Create, player: &Player, pos: BlockPos, face: Dir) {
    let k = state::key(&pos);
    let target = c.link_choice.remove(&player.id).filter(|t| t.0 == k.0 && (t.1.x - k.1.x).abs() <= 64 && (t.1.z - k.1.z).abs() <= 64);
    let l = c.links.entry(k).or_default();
    l.target = target.map(|t| t.1);
    l.src = Some(face.opposite());
    if target.is_none() {
        server::send_action_bar(player.id, "§6Display Link§7: §cno target (use the link on a board, nixie tube or sign first)");
    }
    save_link(c, &k);
}

/// The block a link reads: the one it was placed against (or behind its face).
fn source(k: &Key, l: &Link) -> Option<Key> {
    let d = l.src.or_else(|| facing_of(&crate::contraption::block(k.0, k.1)).map(|f| f.opposite()))?;
    Some((k.0, k.1.offset(d)))
}

/// What a source can tell, by name, most particular first.
pub fn modes(c: &Create, src: &Key) -> Vec<&'static str> {
    let mut out = Vec::new();
    let id = world::id(&crate::contraption::block(src.0, src.1)).to_string();
    if c.parts.contains_key(src) {
        if id == crate::bearing::CLOCKWORK {
            out.push("Time of day");
        }
        out.push("Rotation speed");
        if c.stress.contains_key(src) {
            out.push("Stress");
        }
    }
    if c.tank_of.get(src).is_some_and(|t| crate::steam::describe_boiler(c, t).is_some()) {
        out.push("Boiler status");
    }
    if crate::redstone::level(c, src, "").is_some() {
        out.push("Fill level");
        if !c.tank_of.contains_key(src) {
            out.push("Item list");
        }
    }
    if c.nixies.contains_key(src) {
        out.push("Nixie text");
    }
    if c.depots.contains_key(src) {
        out.push("Item on depot");
    }
    if c.stations.contains_key(src) {
        out.push("Train timetable");
    }
    // `ScoreboardDisplaySource`: a command block shows the best scores of the objective
    // named in the link's text.
    if id.ends_with("command_block") {
        out.push("Scoreboard");
    }
    out.push("Custom text");
    out
}

/// A count as Create's displays write it: 1234 as 1.2k.
fn short(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}m", n as f64 / 1e6)
    } else if n >= 10_000 {
        format!("{:.1}k", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

fn name(id: &str) -> String {
    let n = id.split(':').nth(1).unwrap_or(id).replace('_', " ");
    n.split(' ').map(|w| { let mut ch = w.chars(); ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ")
}

/// Twelve-hour clock time (`TimeOfDayDisplaySource`).
pub fn clock(time: u32) -> String {
    let day = time % 24000;
    let hours = (day / 1000 + 6) % 24;
    let minutes = (day % 1000) * 60 / 1000;
    let h12 = if hours % 12 == 0 { 12 } else { hours % 12 };
    format!("{h12}:{minutes:02} {}", if hours < 12 { "AM" } else { "PM" })
}

/// What the link reads now: one line or several.
fn read(c: &Create, src: &Key, l: &Link) -> Vec<String> {
    let all = modes(c, src);
    let mode = if all.contains(&l.mode.as_str()) { l.mode.as_str() } else { all[0] };
    match mode {
        "Time of day" => vec![clock(server::time_of_day())],
        "Rotation speed" => vec![format!("{} RPM", c.speed_at(src).abs().round() as i64)],
        "Stress" => {
            let (cap, used) = c.stress.get(src).copied().unwrap_or((0.0, 0.0));
            vec![format!("{} / {} SU", short(used as i64), short(cap as i64))]
        }
        "Fill level" => {
            let (cur, max) = crate::redstone::level(c, src, "").unwrap_or((0, 0));
            let unit = if c.tank_of.contains_key(src) { "B" } else { "" };
            vec![format!("{}{unit} / {}{unit}", short(cur), short(max))]
        }
        "Item list" => {
            let mut counts: Vec<(String, i64)> = Vec::new();
            let mut add = |id: &str, n: i64| match counts.iter_mut().find(|(i, _)| i == id) {
                Some(e) => e.1 += n,
                None => counts.push((id.to_string(), n)),
            };
            if let Some(v) = c.vault_of.get(src).and_then(|ck| c.vaults.get(ck)) {
                for s in &v.stacks {
                    add(&s.id, s.count as i64);
                }
            } else if let Some(slots) = server::container(state::block_pos(src)) {
                for s in slots.iter().flatten() {
                    add(&crate::assembly::id_of(s), s.count as i64);
                }
            }
            counts.sort_by(|a, b| b.1.cmp(&a.1));
            counts.into_iter().map(|(id, n)| format!("{} {}", short(n), name(&id))).collect()
        }
        "Nixie text" => vec![c.nixies.get(src).and_then(|t| t.text.clone()).unwrap_or_else(|| c.nixies.get(src).map(crate::nixie::shown).unwrap_or_default())],
        "Boiler status" => {
            // `BoilerDisplaySource`: the boiler's level, its parts, and what it gives.
            let text = c.tank_of.get(src).and_then(|t| crate::steam::describe_boiler(c, t)).unwrap_or_default();
            let mut plain = String::new();
            let mut skip = false;
            for ch in text.chars() {
                if skip {
                    skip = false;
                } else if ch == '§' {
                    skip = true;
                } else {
                    plain.push(ch);
                }
            }
            plain.split(" | ").map(|s| s.trim().to_string()).collect()
        }
        "Train timetable" => {
            let rows = crate::train::timetable(c, src).unwrap_or_default();
            if rows.iter().any(|r| !r.ends_with("Now")) {
                crate::advancements::note(src, "display_board_0");
            }
            if rows.is_empty() { vec!["No trains".to_string()] } else { rows }
        }
        "Scoreboard" => {
            let objective = l.text.trim();
            let mut scores = if objective.is_empty() { Vec::new() } else { server::scores(objective) };
            scores.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            if scores.is_empty() {
                vec![if objective.is_empty() { "No objective".to_string() } else { format!("No scores for {objective}") }]
            } else {
                scores.into_iter().take(16).map(|(who, n)| format!("{who}: {n}")).collect()
            }
        }
        "Item on depot" => vec![c.depots.get(src).and_then(|d| d.held.as_ref()).map(|s| name(&s.id)).unwrap_or_default()],
        _ => vec![l.text.clone()],
    }
}

/// Sends lines to the target.
fn write(c: &mut Create, dim: u8, target: Pos, line: usize, lines: &[String]) {
    if lines.iter().any(|l| !l.is_empty()) {
        crate::advancements::note(&(dim, target), "display_link");
    }
    let s = crate::contraption::block(dim, target);
    let id = world::id(&s).to_string();
    if id == BOARD {
        let Some((o, _, h, _)) = board_of(dim, target) else { return };
        let text = c.board_text.entry((dim, o)).or_default();
        let mut changed = false;
        for (i, l) in lines.iter().enumerate() {
            let at = line + i;
            if at >= h as usize {
                break;
            }
            while text.len() <= at {
                text.push(String::new());
            }
            if text[at] != *l {
                text[at] = l.clone();
                changed = true;
            }
        }
        if changed {
            save_board(c, &(dim, o));
            render(c, dim, o);
        }
    } else if id == crate::nixie::NIXIE {
        crate::nixie::set_row_text(c, (dim, target), lines.first().map(|s| s.as_str()).unwrap_or(""));
    } else if id.ends_with("_sign") {
        let mut m: Vec<String> = (0..4).map(|i| lines.get(i.max(line) - line).filter(|_| i >= line).cloned().unwrap_or_default()).collect();
        for s in m.iter_mut() {
            *s = s.replace('\\', "\\\\").replace('"', "\\\"");
        }
        let data = format!("{{front_text:{{messages:[\"{}\",\"{}\",\"{}\",\"{}\"]}}}}", m[0], m[1], m[2], m[3]);
        let _ = server::merge_block_data(state::block_pos(&(dim, target)), &data);
    }
}

pub fn tick(c: &mut Create) {
    for k in std::mem::take(&mut c.boards_dirty) {
        if world::loaded(&k) && world::id(&crate::contraption::block(k.0, k.1)) == BOARD {
            if let Some((o, ..)) = board_of(k.0, k.1) {
                render(c, k.0, o);
            }
        }
    }
    if c.tick % REFRESH != 0 {
        return;
    }
    let keys: Vec<Key> = c.links.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let Some(l) = c.links.get(&k).cloned() else { continue };
        let Some(target) = l.target else { continue };
        // A redstone signal holds it (`DisplayLinkBlock.POWERED`).
        if server::redstone_power(state::block_pos(&k)) > 0 {
            continue;
        }
        let Some(src) = source(&k, &l) else { continue };
        let lines = read(c, &src, &l);
        if lines != l.sent || c.tick % (REFRESH * 5) == 0 {
            write(c, k.0, target, l.line as usize, &lines);
            if let Some(ll) = c.links.get_mut(&k) {
                ll.sent = lines;
            }
        }
    }
}

/// Empty hand on a link: what to read, and the line to write.
pub fn form(c: &Create, player: &Player, k: &Key) -> Option<u32> {
    let l = c.links.get(k)?;
    let src = source(k, l)?;
    let all = modes(c, &src);
    let at = all.iter().position(|m| *m == l.mode).unwrap_or(0) as u32;
    let form = Form::input("Display Link")
        .label(&format!("Reads the {} behind it.", name(world::id(&crate::contraption::block(src.0, src.1)))))
        .dropdown("Show", &all, at)
        .text("Custom text", "Text to show", &l.text)
        .slider("Line of the target", 1.0, 16.0, 1.0, l.line as f32 + 1.0)
        .submit("Done");
    panels::show_form(player, &form).ok()
}

pub fn set_text(c: &mut Create, k: Key, text: &str) -> bool {
    let Some(l) = c.links.get_mut(&k) else { return false };
    l.text = text.chars().take(64).collect();
    l.sent.clear();
    save_link(c, &k);
    true
}

pub fn set_form(c: &mut Create, k: Key, values: Vec<FormValue>) {
    let Some(src) = c.links.get(&k).and_then(|l| source(&k, l)) else { return };
    let all = modes(c, &src);
    let Some(l) = c.links.get_mut(&k) else { return };
    for v in values {
        match v {
            FormValue::Choice(i) => l.mode = all.get(i as usize).unwrap_or(&"Custom text").to_string(),
            FormValue::Text(t) => l.text = t.chars().take(64).collect(),
            FormValue::Number(n) => l.line = (n.round() as i32 - 1).clamp(0, 15) as u8,
            _ => {}
        }
    }
    l.sent.clear();
    save_link(c, &k);
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    if let Some(l) = c.links.get(k) {
        let t = l.target.map(|p| format!("{} {} {}", p.x, p.y, p.z)).unwrap_or_else(|| "nothing".into());
        let mode = if l.mode.is_empty() { "the first thing it can" } else { l.mode.as_str() };
        return Some(format!("§6Display Link§7: shows §f{mode} §7on §f{t} §7line §f{} §7| sent §f{}", l.line + 1, l.sent.join(" / ")));
    }
    let (o, w, h, _) = board_of(k.0, k.1)?;
    let lines = c.board_text.get(&(k.0, o)).cloned().unwrap_or_default();
    Some(format!("§6Display Board§7: {w} by {h} | §f{}", lines.join(" / ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_and_counts() {
        assert_eq!(clock(0), "6:00 AM");
        assert_eq!(clock(6000), "12:00 PM");
        assert_eq!(clock(9500), "3:30 PM");
        assert_eq!(clock(18000), "12:00 AM");
        assert_eq!(short(1234), "1234");
        assert_eq!(short(12345), "12.3k");
        assert_eq!(name("minecraft:oak_planks"), "Oak Planks");
    }
}
