//! The potato cannon (`content/equipment/potatoCannon`).
//!
//! Using the cannon fires the first ammunition found in the player's inventory: potatoes,
//! carrots, berries, apples, melons, pies and more, each with its own damage, speed,
//! knockback and reload time (`AllPotatoProjectileTypes`). Some plant themselves where
//! they land, some set targets alight or give them an effect, berries split into several.

use crate::plugin::Create;
use flint_plugin::prelude::*;

pub const CANNON: &str = "create:potato_cannon";

/// One kind of ammunition (`PotatoCannonProjectileType`).
#[derive(Clone, Copy, Debug)]
pub struct Ammo {
    pub items: &'static [&'static str],
    pub damage: f32,
    pub reload: u64,
    pub velocity: f64,
    pub knockback: f64,
    pub split: u32,
    /// The crop it plants on farmland it hits (`PlantCrop`), or a block it leaves on the
    /// ground (`PlaceBlockOnGround`).
    pub plants: Option<&'static str>,
    pub places: Option<&'static str>,
    /// Seconds a target burns for (`SetOnFire`).
    pub fire: u32,
    /// An effect it gives: id, amplifier, ticks.
    pub effect: Option<(&'static str, u8, i32)>,
}

const fn ammo(items: &'static [&'static str], damage: f32, reload: u64, velocity: f64, knockback: f64) -> Ammo {
    Ammo { items, damage, reload, velocity, knockback, split: 1, plants: None, places: None, fire: 0, effect: None }
}

pub const AMMO: &[Ammo] = &[
    Ammo { plants: Some("minecraft:potatoes"), ..ammo(&["minecraft:potato"], 5.0, 15, 1.25, 1.5) },
    Ammo { fire: 3, ..ammo(&["minecraft:baked_potato"], 5.0, 15, 1.25, 0.5) },
    Ammo { plants: Some("minecraft:carrots"), ..ammo(&["minecraft:carrot"], 4.0, 12, 1.45, 0.3) },
    ammo(&["minecraft:golden_carrot"], 12.0, 15, 1.45, 0.5),
    Ammo { split: 3, ..ammo(&["minecraft:sweet_berries"], 3.0, 10, 1.05, 0.1) },
    Ammo { split: 2, effect: Some(("minecraft:glowing", 0, 200)), ..ammo(&["minecraft:glow_berries"], 2.0, 10, 1.05, 0.05) },
    Ammo { split: 3, ..ammo(&["create:chocolate_glazed_berries"], 4.0, 10, 1.05, 0.2) },
    Ammo { effect: Some(("minecraft:poison", 0, 160)), ..ammo(&["minecraft:poisonous_potato"], 5.0, 15, 1.25, 0.05) },
    ammo(&["minecraft:chorus_fruit"], 3.0, 15, 1.2, 0.05),
    ammo(&["minecraft:apple"], 5.0, 10, 1.45, 0.5),
    Ammo { effect: Some(("minecraft:slowness", 1, 160)), ..ammo(&["create:honeyed_apple"], 6.0, 15, 1.35, 0.1) },
    ammo(&["minecraft:golden_apple"], 1.0, 100, 1.45, 0.05),
    ammo(&["minecraft:enchanted_golden_apple"], 1.0, 100, 1.45, 0.05),
    ammo(&["minecraft:beetroot"], 2.0, 5, 1.6, 0.1),
    ammo(&["minecraft:melon_slice"], 3.0, 8, 1.45, 0.1),
    Ammo { effect: Some(("minecraft:glowing", 0, 100)), ..ammo(&["minecraft:glistering_melon_slice"], 5.0, 8, 1.45, 0.1) },
    Ammo { places: Some("minecraft:melon"), ..ammo(&["minecraft:melon"], 8.0, 20, 0.95, 2.0) },
    Ammo { places: Some("minecraft:pumpkin"), ..ammo(&["minecraft:pumpkin"], 6.0, 15, 0.95, 2.0) },
    ammo(&["minecraft:pumpkin_pie"], 7.0, 15, 1.1, 0.05),
    ammo(&["minecraft:cake"], 8.0, 15, 1.1, 0.1),
    Ammo { fire: 12, ..ammo(&["create:blaze_cake"], 15.0, 20, 1.1, 0.3) },
    ammo(&["minecraft:cod", "minecraft:cooked_cod", "minecraft:salmon", "minecraft:cooked_salmon", "minecraft:tropical_fish"], 4.0, 10, 1.3, 0.6),
    Ammo { effect: Some(("minecraft:poison", 1, 1200)), ..ammo(&["minecraft:pufferfish"], 4.0, 10, 1.1, 0.4) },
];

/// The ammunition an item is, if any.
pub fn ammo_of(id: &str) -> Option<&'static Ammo> {
    AMMO.iter().find(|a| a.items.contains(&id))
}

/// A shot in the air: its ammunition and who fired it.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub ammo: &'static Ammo,
    pub shooter: i32,
    pub fired: u64,
    /// Which way it was fired.
    pub dir: Vec3,
}

/// The direction a player looks in.
fn look(l: &Location) -> Vec3 {
    let (yaw, pitch) = ((l.yaw as f64).to_radians(), (l.pitch as f64).to_radians());
    Vec3::new(-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos())
}

/// Fires the cannon (`PotatoCannonItem.use`): takes one of the first ammunition in the
/// inventory and shoots it where the player looks. True when the use was the cannon's.
pub fn fire(c: &mut Create, player: &Player) -> bool {
    let now = c.tick;
    if c.cannon_ready.get(&player.id).is_some_and(|t| *t > now) {
        return true;
    }
    let found = server::inventory(player.id).into_iter().flatten().find_map(|s| ammo_of(&s.id).map(|a| (s.id.clone(), a)));
    let Some((item, a)) = found else {
        player.send_action_bar("§cNo ammunition: potatoes, carrots, berries, apples...");
        return true;
    };
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, &item, 1);
    }
    c.cannon_ready.insert(player.id, now + a.reload);
    let dir = look(&player.location);
    let eye = Location { y: player.location.y + 1.62, ..player.location };
    let start = Location { x: eye.x + dir.x * 0.8, y: eye.y + dir.y * 0.8, z: eye.z + dir.z * 0.8, ..eye };
    let data = format!("{{Item:{{id:\"{item}\",count:1}}}}");
    for i in 0..a.split {
        let spread = if a.split > 1 { (i as f64 - (a.split - 1) as f64 / 2.0) * 0.08 } else { 0.0 };
        let v = Vec3::new(dir.x * a.velocity - dir.z * spread, dir.y * a.velocity, dir.z * a.velocity + dir.x * spread);
        if let Ok(id) = server::spawn_entity("minecraft:snowball", start, Some(&data)) {
            server::set_velocity(id, v);
            c.shots.insert(id, Shot { ammo: a, shooter: player.id, fired: now, dir });
        }
    }
    server::play_sound("minecraft:entity.generic.explode", eye, 0.2, 1.6, None);
    true
}

/// What a shot does where it lands (`PotatoProjectileEntity.onHit`). True when the hit was
/// one of ours.
pub fn hit(c: &mut Create, projectile: &Entity, hit: &ProjectileHit) -> bool {
    let Some(shot) = c.shots.remove(&projectile.id) else { return false };
    let a = shot.ammo;
    match hit {
        ProjectileHit::Entity(e) => {
            if a.fire > 0 {
                server::set_on_fire(e.id, a.fire * 20);
            }
            server::damage(e.id, a.damage, Some(shot.shooter));
            if let Some((id, amp, ticks)) = a.effect {
                server::add_effect(e.id, &Effect { id: id.to_string(), amplifier: amp, duration: ticks, particles: true });
            }
            let v = server::velocity(projectile.id).unwrap_or(shot.dir);
            let len = (v.x * v.x + v.z * v.z).sqrt().max(1e-6);
            let push = a.knockback * 0.6;
            let old = server::velocity(e.id).unwrap_or(Vec3::new(0.0, 0.0, 0.0));
            server::set_velocity(e.id, Vec3::new(old.x + v.x / len * push, old.y + 0.1 + push * 0.2, old.z + v.z / len * push));
        }
        ProjectileHit::Block(pos) => {
            let above = BlockPos { y: pos.y + 1, ..*pos };
            let ground = server::get_block(*pos);
            let air = crate::world::is_air(&server::get_block(above));
            if let Some(crop) = a.plants {
                if air && crate::world::id(&ground) == "minecraft:farmland" {
                    let _ = server::set_block(above, crop);
                }
            }
            if let Some(b) = a.places {
                if air {
                    let _ = server::set_block(above, b);
                }
            }
        }
    }
    true
}

/// Forgets shots that never landed.
pub fn tick(c: &mut Create) {
    if c.tick % 100 == 0 {
        let now = c.tick;
        c.shots.retain(|_, s| now - s.fired < 600);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ammunition() {
        assert_eq!(ammo_of("minecraft:potato").unwrap().damage, 5.0);
        assert_eq!(ammo_of("minecraft:sweet_berries").unwrap().split, 3);
        assert_eq!(ammo_of("minecraft:cooked_salmon").unwrap().damage, 4.0);
        assert!(ammo_of("minecraft:stone").is_none());
    }

    #[test]
    fn looking() {
        let l = Location { dimension: Dimension::Overworld, x: 0.0, y: 0.0, z: 0.0, yaw: 0.0, pitch: 0.0 };
        let d = look(&l);
        assert!((d.z - 1.0).abs() < 1e-9 && d.x.abs() < 1e-9);
        let d = look(&Location { yaw: 90.0, ..l });
        assert!((d.x + 1.0).abs() < 1e-9);
    }
}
