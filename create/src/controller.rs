//! The linked controller (`content/redstone/link/controller`).
//!
//! Each of the controller's six buttons (forward, back, left, right, jump, sneak) sends on a
//! redstone link frequency of two items. Using the controller on a redstone link starts
//! binding: the next button pressed takes that link's frequency. Using it in the air turns
//! it on: while it is held and on, the buttons the player presses send a full signal to the
//! receivers on their frequencies within the link range. The frequencies live on the
//! controller itself, in its custom data.

use crate::kinetics::Pos;
use crate::plugin::Create;
use crate::state::{self, Key};
use flint_plugin::prelude::*;

pub const CONTROLLER: &str = "create:linked_controller";
const DATA: &str = "create_controller";
pub const BUTTONS: [&str; 6] = ["forward", "back", "left", "right", "jump", "sneak"];

pub type Freq = (String, String);

/// A player using a controller: where they are and the frequencies they are sending on.
#[derive(Clone, Debug)]
pub struct Remote {
    pub dim: u8,
    pub at: Pos,
    pub sending: Vec<Freq>,
    /// Binding: the frequency the next button pressed takes.
    pub binding: Option<Freq>,
    pub on: bool,
}

impl Default for Remote {
    fn default() -> Remote {
        Remote { dim: 0, at: Pos::new(0, 0, 0), sending: Vec::new(), binding: None, on: false }
    }
}

/// The six frequencies on a controller.
pub fn freqs_of(stack: &ItemStack) -> Vec<Freq> {
    let mut out = vec![(String::new(), String::new()); 6];
    let Some(c) = stack.components.as_deref() else { return out };
    let Some(at) = c.find(DATA) else { return out };
    let rest = &c[at + DATA.len()..];
    let Some(open) = rest.find('"') else { return out };
    let Some(close) = rest[open + 1..].find('"') else { return out };
    for (i, pair) in rest[open + 1..open + 1 + close].split(';').enumerate().take(6) {
        let mut p = pair.split('|');
        out[i] = (p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string());
    }
    out
}

fn with_freqs(freqs: &[Freq]) -> ItemStack {
    let data: Vec<String> = freqs.iter().map(|(a, b)| format!("{a}|{b}")).collect();
    let mut s = ItemStack::new(CONTROLLER, 1).components(&format!("{{\"minecraft:custom_data\":{{{DATA}:\"{}\"}}}}", data.join(";")));
    let name = |s: &str| if s.is_empty() { "-".to_string() } else { s.trim_start_matches("minecraft:").trim_start_matches("create:").to_string() };
    s.lore = BUTTONS
        .iter()
        .zip(freqs)
        .filter(|(_, f)| !f.0.is_empty() || !f.1.is_empty())
        .map(|(b, f)| format!("§7{b}: §f{} §7+ §f{}", name(&f.0), name(&f.1)))
        .collect();
    s
}

fn held_slot(player: &Player) -> Option<u8> {
    let inv = server::inventory(player.id);
    let held = player.held_item.as_ref()?;
    (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == held.id && s.components == held.components))
}

/// Binds a button of the held controller to a frequency.
pub fn bind(player: &Player, button: usize, f: Freq) -> bool {
    let Some(stack) = player.held_item.as_ref().filter(|s| s.id == CONTROLLER) else { return false };
    let Some(slot) = held_slot(player) else { return false };
    let mut freqs = freqs_of(stack);
    if button >= 6 {
        return false;
    }
    freqs[button] = f;
    server::set_slot(player.id, slot, Some(&with_freqs(&freqs))).is_ok()
}

/// The controller used on a redstone link: binding starts (`LinkedControllerBindPacket`).
pub fn use_on_link(c: &mut Create, player: &Player, k: &Key) -> bool {
    let Some(f) = crate::redstone::frequency_of(c, k) else { return false };
    let r = c.remotes.entry(player.id).or_default();
    r.binding = Some(f);
    player.send_action_bar("§6Linked Controller§7: press the button to bind to this link");
    true
}

/// The controller used in the air: on or off (`LinkedControllerClientHandler.toggle`).
pub fn toggle(c: &mut Create, player: &Player) {
    let r = c.remotes.entry(player.id).or_default();
    r.on = !r.on;
    r.binding = None;
    player.send_action_bar(if r.on { "§6Linked Controller§7: §aon" } else { "§6Linked Controller§7: off" });
}

fn pressed(player: &Player) -> [bool; 6] {
    let k = server::held_keys(player.id);
    let k = k.as_ref();
    [
        k.is_some_and(|k| k.forward),
        k.is_some_and(|k| k.backward),
        k.is_some_and(|k| k.left),
        k.is_some_and(|k| k.right),
        k.is_some_and(|k| k.jump),
        player.sneaking,
    ]
}

/// Each tick: what the players with controllers send, and binding.
pub fn tick(c: &mut Create) {
    if c.remotes.is_empty() {
        return;
    }
    let players: Vec<Player> = server::online_players();
    let ids: Vec<i32> = c.remotes.keys().copied().collect();
    let mut touched: Vec<(u8, Freq)> = Vec::new();
    for id in ids {
        let Some(p) = players.iter().find(|p| p.id == id) else {
            if let Some(r) = c.remotes.remove(&id) {
                touched.extend(r.sending.into_iter().map(|f| (r.dim, f)));
            }
            continue;
        };
        let holding = p.held_item.as_ref().filter(|s| s.id == CONTROLLER);
        let Some(r) = c.remotes.get_mut(&id) else { continue };
        let keys = pressed(p);
        if let (Some(f), Some(_)) = (r.binding.clone(), holding) {
            if let Some(b) = keys.iter().position(|k| *k) {
                if bind(p, b, f.clone()) {
                    p.send_action_bar(&format!("§6Linked Controller§7: {} bound", BUTTONS[b]));
                }
                r.binding = None;
            }
            continue;
        }
        let now: Vec<Freq> = match holding {
            Some(stack) if r.on => {
                let freqs = freqs_of(stack);
                keys.iter().zip(freqs).filter(|(k, f)| **k && !(f.0.is_empty() && f.1.is_empty())).map(|(_, f)| f).collect()
            }
            _ => Vec::new(),
        };
        if holding.is_none() {
            r.on = false;
        }
        let k = state::key(&BlockPos { dimension: p.location.dimension, x: p.location.x.floor() as i32, y: p.location.y.floor() as i32, z: p.location.z.floor() as i32 });
        let moved = k.0 != r.dim || k.1 != r.at;
        if !now.is_empty() && now != r.sending {
            crate::advancements::note_at(p.location, "linked_controller");
        }
        if now != r.sending || (moved && !now.is_empty()) {
            for f in r.sending.iter().chain(now.iter()) {
                touched.push((r.dim, f.clone()));
                touched.push((k.0, f.clone()));
            }
            r.sending = now;
        }
        r.dim = k.0;
        r.at = k.1;
    }
    c.remotes.retain(|_, r| r.on || r.binding.is_some() || !r.sending.is_empty());
    touched.sort();
    touched.dedup();
    for (dim, f) in touched {
        crate::redstone::refresh(c, dim, &f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequencies() {
        let mut f = vec![(String::new(), String::new()); 6];
        f[4] = ("minecraft:redstone".into(), "minecraft:dirt".into());
        let s = with_freqs(&f);
        assert_eq!(freqs_of(&s), f);
        assert_eq!(s.lore, vec!["§7jump: §fredstone §7+ §fdirt".to_string()]);
    }
}
