//! Create's machine recipes for the Compendium plugin, which the server's own recipe book
//! knows nothing about.
//!
//! The Compendium asks on `compendium:recipes?` and we answer on `compendium:recipes`, one
//! recipe a line, its parts between tabs (see plugins/compendium/README.md):
//!
//! ```text
//! <machine>\t<icon item>\t<what comes out>\t<what goes in>\t<note>
//! ```
//!
//! Fluids are not items, so a fluid that goes in is named in the note; a fluid that comes out
//! is shown as the item that holds it (a bucket or bottle), or the recipe is left out.

use crate::data;
use crate::recipes::{AsmStep, Grid, Heat, Out, Proc};

/// The most a message may hold (the Compendium reads messages of up to 64 KiB).
const MESSAGE: usize = 60 * 1024;

/// A fluid's name in a note.
fn fluid_name(id: &str) -> String {
    let name = id.split_once(':').map_or(id, |x| x.1);
    let name = name.split_once('#').map_or(name, |x| x.0);
    let mut words: Vec<String> = name.split('_').map(|w| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }).collect();
    if name == "tea" {
        words = vec!["Builder's Tea".into()];
    }
    words.join(" ")
}

/// The item that holds a fluid that comes out, where there is one.
fn fluid_item(id: &str) -> Option<&'static str> {
    Some(match id {
        "minecraft:water" => "minecraft:water_bucket",
        "minecraft:lava" => "minecraft:lava_bucket",
        "create:milk" => "minecraft:milk_bucket",
        "create:honey" => "minecraft:honey_bottle",
        "create:tea" => "create:builders_tea",
        _ => return None,
    })
}

fn chance(c: f32) -> String {
    if c >= 1.0 {
        return String::new();
    }
    let p = (c * 1000.0).round() / 10.0;
    format!("@{}", if p.fract() == 0.0 { format!("{p:.0}") } else { format!("{p}") })
}

fn thing(ids: &[&str], count: u32, c: f32) -> String {
    let n = count.clamp(1, 255);
    format!("{}{}{}", ids.join("|"), if n > 1 { format!("*{n}") } else { String::new() }, chance(c))
}

fn outs(results: &[Out]) -> Vec<String> {
    results.iter().map(|o| thing(&[o.item], o.count as u32, o.chance)).collect()
}

fn heat(h: &Heat) -> Option<&'static str> {
    match h {
        Heat::None => None,
        Heat::Heated => Some("heated"),
        Heat::Superheated => Some("superheated"),
    }
}

fn line(machine: &str, icon: &str, makes: &[String], takes: &[String], note: &str) -> Option<String> {
    (!makes.is_empty() && makes.len() <= 9 && !takes.is_empty() && takes.len() <= 9)
        .then(|| format!("{machine}\t{icon}\t{}\t{}\t{note}", makes.join(" "), takes.join(" ")))
}

fn procs(out: &mut Vec<String>, list: &[Proc], machine: &str, icon: &str, note: &str) {
    for r in list {
        out.extend(line(machine, icon, &outs(r.results), &[thing(r.inputs, 1, 1.0)], note));
    }
}

/// Every line of the answer.
pub fn lines() -> Vec<String> {
    let mut out = Vec::new();
    procs(&mut out, data::MILLING, "Millstone", "create:millstone", "");
    procs(&mut out, data::CRUSHING, "Crushing Wheels", "create:crushing_wheel", "");
    procs(&mut out, data::PRESSING, "Mechanical Press", "create:mechanical_press", "");
    procs(&mut out, data::SPLASHING, "Bulk Washing", "create:encased_fan", "an encased fan blowing through water");
    procs(&mut out, data::HAUNTING, "Bulk Haunting", "create:encased_fan", "an encased fan blowing through soul fire");
    procs(&mut out, data::CUTTING, "Mechanical Saw", "create:mechanical_saw", "");
    procs(&mut out, data::POLISHING, "Sand Paper", "create:sand_paper", "hold sand paper with the item in your other hand");

    for (list, machine, icon, base) in [
        (data::MIXING, "Mechanical Mixer", "create:mechanical_mixer", "in a basin"),
        (data::COMPACTING, "Compacting", "create:mechanical_press", "pressed in a basin"),
        (data::FILLING, "Spout", "create:spout", ""),
        (data::EMPTYING, "Item Drain", "create:item_drain", ""),
    ] {
        for r in list {
            let mut makes = outs(r.results);
            // A drain's fluid is told in the note; a mixer's is shown as what holds it.
            if machine != "Item Drain" {
                makes.extend(r.fluid_results.iter().filter_map(|(f, _)| fluid_item(f)).map(str::to_string));
                if makes.len() < r.results.len() + r.fluid_results.len() {
                    continue;
                }
            }
            if makes.is_empty() {
                continue;
            }
            let takes: Vec<String> = r.items.iter().map(|(ids, n)| thing(ids, *n as u32, 1.0)).collect();
            let mut note: Vec<String> = Vec::new();
            if !base.is_empty() {
                note.push(base.into());
            }
            note.extend(r.fluids.iter().map(|(f, mb)| format!("with {mb} mB of {}", fluid_name(f))));
            note.extend(r.fluid_results.iter().map(|(f, mb)| format!("gives {mb} mB of {}", fluid_name(f))));
            note.extend(heat(&r.heat).map(str::to_string));
            out.extend(line(machine, icon, &makes, &takes, &note.join(", ")));
        }
    }

    for r in data::SEQUENCED {
        let total: f32 = r.results.iter().map(|x| x.1).sum();
        let makes: Vec<String> = r.results.iter().map(|(i, w)| thing(&[i], 1, w / total)).collect();
        let mut takes = vec![thing(r.inputs, 1, 1.0)];
        let steps: Vec<String> = r.steps.iter().map(|s| match s {
            AsmStep::Deploy(ids) => {
                takes.push(thing(ids, r.loops, 1.0));
                "deploy".to_string()
            }
            AsmStep::Press => "press".into(),
            AsmStep::Fill(f, mb) => format!("fill with {mb} mB of {}", fluid_name(f)),
            AsmStep::Cut => "saw".into(),
        }).collect();
        let times = if r.loops > 1 { format!(", {} times", r.loops) } else { String::new() };
        out.extend(line("Sequenced Assembly", "create:deployer", &makes, &takes, &format!("{}{times}", steps.join(", then "))));
    }

    for (_, inputs, held, results, keep) in data::DEPLOYING {
        let note = if *keep { "the held item is kept" } else { "" };
        out.extend(line("Deployer", "create:deployer", &outs(results), &[thing(inputs, 1, 1.0), thing(held, 1, 1.0)], note));
    }
    for (on, used, result) in data::ITEM_APPLICATION {
        out.extend(line("Item Application", "create:deployer", &[result.to_string()], &[thing(on, 1, 1.0), thing(used, 1, 1.0)], "use the item on the block, or apply with a deployer"));
    }

    for g in data::GRID {
        let Grid::Shaped { name, width, height, cells, result, count, .. } = g else { continue };
        if !name.starts_with("mechanical_") {
            continue;
        }
        let mut counts: Vec<(u16, u32)> = Vec::new();
        for &c in cells.iter().filter(|c| **c != 0) {
            match counts.iter_mut().find(|x| x.0 == c) {
                Some(x) => x.1 += 1,
                None => counts.push((c, 1)),
            }
        }
        let takes: Vec<String> = counts.iter().map(|(c, n)| thing(data::GRID_INGREDIENTS[*c as usize - 1], *n, 1.0)).collect();
        let makes = [thing(&[result], *count as u32, 1.0)];
        out.extend(line("Mechanical Crafter", "create:mechanical_crafter", &makes, &takes, &format!("{width}x{height} Mechanical Crafters")));
    }
    out
}

/// The answer, in messages that each fit.
pub fn messages() -> Vec<String> {
    let mut msgs = vec![String::new()];
    for l in lines() {
        let last = msgs.last_mut().unwrap();
        if !last.is_empty() && last.len() + l.len() + 1 > MESSAGE {
            msgs.push(String::new());
        }
        let last = msgs.last_mut().unwrap();
        last.push_str(&l);
        last.push('\n');
    }
    msgs.retain(|m| !m.is_empty());
    msgs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_well_formed() {
        let all = lines();
        assert!(all.len() > 200, "{}", all.len());
        for l in &all {
            let p: Vec<&str> = l.split('\t').collect();
            assert_eq!(p.len(), 5, "{l}");
            for t in p[2].split_whitespace().chain(p[3].split_whitespace()) {
                let t = t.split('@').next().unwrap().split('*').next().unwrap();
                assert!(t.split('|').all(|id| id.contains(':') && !id.starts_with('#')), "{l}");
            }
        }
        assert!(all.iter().any(|l| l.starts_with("Millstone\tcreate:millstone\tminecraft:magenta_dye*2 minecraft:purple_dye*2@10")));
        assert!(all.iter().any(|l| l.starts_with("Mechanical Mixer") && l.contains("create:brass_ingot*2") && l.ends_with("heated")));
        assert!(all.iter().any(|l| l.starts_with("Sequenced Assembly\tcreate:deployer\tcreate:precision_mechanism@")));
        assert!(all.iter().any(|l| l.starts_with("Mechanical Crafter")));
        assert!(messages().iter().all(|m| m.len() <= 64 * 1024));
    }
}
