//! The clipboard (`content/equipment/clipboard`).
//!
//! A clipboard holds a checklist: use it in the air to write up to eight entries and tick
//! them off. Sneak and use it on a block to copy the block's settings (a brass funnel's or
//! smart chute's filter, a redstone link's frequency, a smart observer's or threshold
//! switch's filter), then use it on another block of the same kind to paste them
//! (`ClipboardValueSettingsHandler`).

use crate::plugin::Create;
use crate::redstone::Gadget;
use crate::state::Key;
use flint_plugin::prelude::*;

pub const CLIPBOARD: &str = "create:clipboard";
const DATA: &str = "create_clipboard";
const LINES: usize = 8;

/// What is on a clipboard: its entries (ticked or not) and copied settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub entries: Vec<(bool, String)>,
    /// The kind of block copied from and its settings.
    pub copied: Option<(String, String)>,
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, '"' | '\\' | '~' | '^')).collect()
}

impl Sheet {
    fn encode(&self) -> String {
        let entries: Vec<String> = self.entries.iter().map(|(t, s)| format!("{}{}", if *t { "x" } else { "o" }, clean(s))).collect();
        let copied = self.copied.as_ref().map(|(k, v)| format!("{k}^{}", clean(v))).unwrap_or_default();
        format!("{}~{copied}", entries.join("\u{1f}"))
    }

    fn decode(s: &str) -> Sheet {
        let (entries, copied) = s.split_once('~').unwrap_or((s, ""));
        Sheet {
            entries: entries.split('\u{1f}').filter(|e| !e.is_empty()).map(|e| (e.starts_with('x'), e[1..].to_string())).collect(),
            copied: copied.split_once('^').map(|(k, v)| (k.to_string(), v.to_string())),
        }
    }
}

pub fn sheet_of(stack: &ItemStack) -> Sheet {
    let Some(c) = stack.components.as_deref() else { return Sheet::default() };
    let Some(at) = c.find(DATA) else { return Sheet::default() };
    let rest = &c[at + DATA.len()..];
    let Some(open) = rest.find('"') else { return Sheet::default() };
    let Some(close) = rest[open + 1..].find('"') else { return Sheet::default() };
    Sheet::decode(&rest[open + 1..open + 1 + close])
}

fn stack_with(sh: &Sheet) -> ItemStack {
    let mut s = ItemStack::new(CLIPBOARD, 1).components(&format!("{{\"minecraft:custom_data\":{{{DATA}:\"{}\"}}}}", sh.encode()));
    let mut lore: Vec<String> = sh.entries.iter().map(|(t, e)| if *t { format!("§a✔ §7§m{e}") } else { format!("§f☐ {e}") }).collect();
    if let Some((k, _)) = &sh.copied {
        lore.push(format!("§8Settings copied from {k}"));
    }
    s.lore = lore;
    s
}

fn held_slot(player: &Player) -> Option<u8> {
    let inv = server::inventory(player.id);
    let held = player.held_item.as_ref()?;
    (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == held.id && s.components == held.components))
}

fn put(player: &Player, sh: &Sheet) {
    if let Some(slot) = held_slot(player) {
        let _ = server::set_slot(player.id, slot, Some(&stack_with(sh)));
    }
}

/// The clipboard used in the air: its checklist to write and tick.
pub fn open(c: &mut Create, player: &Player) {
    let sh = player.held_item.as_ref().map(sheet_of).unwrap_or_default();
    let mut f = Form::input("Clipboard");
    for i in 0..LINES {
        let (done, text) = sh.entries.get(i).cloned().unwrap_or_default();
        f = f.text(&format!("Entry {}", i + 1), "", &text).toggle("Done", done);
    }
    if let Ok(id) = server::show_form(player.id, &f.submit("Done")) {
        c.clipboard_forms.insert(id, ());
    }
}

pub fn form(player: &Player, values: Vec<FormValue>) {
    let Some(old) = player.held_item.as_ref().filter(|s| s.id == CLIPBOARD).map(sheet_of) else { return };
    let mut entries = Vec::new();
    let mut it = values.into_iter();
    while let (Some(FormValue::Text(t)), Some(FormValue::Toggle(d))) = (it.next(), it.next()) {
        if !t.trim().is_empty() {
            entries.push((d, t.trim().to_string()));
        }
    }
    put(player, &Sheet { entries, ..old });
}

/// Writes the entries of the held clipboard (for operators).
pub fn write(player: &Player, entries: Vec<(bool, String)>) -> bool {
    let Some(old) = player.held_item.as_ref().filter(|s| s.id == CLIPBOARD).map(sheet_of) else { return false };
    put(player, &Sheet { entries: entries.into_iter().take(LINES).collect(), ..old });
    true
}

/// A block's settings the clipboard can copy.
fn settings(c: &Create, k: &Key) -> Option<(String, String)> {
    if let Some(f) = c.funnels.get(k).filter(|f| f.brass) {
        return Some(("Brass Funnel".into(), f.filter.clone().unwrap_or_default()));
    }
    if let Some(ch) = c.chutes.get(k).filter(|ch| ch.smart) {
        return Some(("Smart Chute".into(), ch.filter.clone().unwrap_or_default()));
    }
    match &c.gadgets.get(k)?.gadget {
        Gadget::Link { first, second, .. } => Some(("Redstone Link".into(), format!("{first} {second}"))),
        Gadget::Switch { filter, .. } => Some(("Threshold Switch".into(), filter.clone())),
        Gadget::Observer { filter, .. } => Some(("Smart Observer".into(), filter.clone())),
        _ => None,
    }
}

fn paste(c: &mut Create, k: &Key, kind: &str, v: &str) -> bool {
    let opt = (!v.is_empty()).then(|| v.to_string());
    match kind {
        "Brass Funnel" => {
            let Some(f) = c.funnels.get_mut(k).filter(|f| f.brass) else { return false };
            f.filter = opt;
            let f = f.clone();
            crate::funnel::save_funnel(k, &f);
        }
        "Smart Chute" => {
            let Some(ch) = c.chutes.get_mut(k).filter(|ch| ch.smart) else { return false };
            ch.filter = opt;
            let ch = ch.clone();
            crate::chute::save_chute(k, &ch);
        }
        _ => {
            let Some(t) = c.gadgets.get_mut(k) else { return false };
            match (&mut t.gadget, kind) {
                (Gadget::Link { first, second, .. }, "Redstone Link") => {
                    let before = (first.clone(), second.clone());
                    let (a, b) = v.split_once(' ').unwrap_or((v, ""));
                    *first = a.to_string();
                    *second = b.to_string();
                    crate::redstone::save(c, k);
                    crate::redstone::refresh(c, k.0, &before);
                    crate::redstone::refresh(c, k.0, &(a.to_string(), b.to_string()));
                    return true;
                }
                (Gadget::Switch { filter, .. }, "Threshold Switch") | (Gadget::Observer { filter, .. }, "Smart Observer") => {
                    *filter = v.to_string();
                }
                _ => return false,
            }
            crate::redstone::save(c, k);
        }
    }
    true
}

/// The clipboard used on a block: sneaking copies its settings, otherwise they are pasted.
/// True when the click was the clipboard's.
pub fn use_on(c: &mut Create, player: &Player, k: &Key) -> bool {
    let Some(mut sh) = player.held_item.as_ref().filter(|s| s.id == CLIPBOARD).map(sheet_of) else { return false };
    if player.sneaking {
        let Some(s) = settings(c, k) else { return false };
        player.send_action_bar(&format!("§6Clipboard§7: copied the settings of the {}", s.0));
        sh.copied = Some(s);
        put(player, &sh);
        return true;
    }
    let Some((kind, v)) = sh.copied.clone() else { return false };
    if settings(c, k).is_some_and(|s| s.0 == kind) && paste(c, k, &kind, &v) {
        player.send_action_bar(&format!("§6Clipboard§7: pasted the settings onto the {kind}"));
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets() {
        let sh = Sheet { entries: vec![(false, "Build a mill".into()), (true, "Find iron".into())], copied: Some(("Smart Chute".into(), "@w:minecraft:coal".into())) };
        assert_eq!(sheet_of(&stack_with(&sh)), sh);
        assert_eq!(Sheet::decode(""), Sheet::default());
    }
}
