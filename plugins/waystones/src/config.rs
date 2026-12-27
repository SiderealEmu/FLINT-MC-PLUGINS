//! The server owner's settings: `plugins/waystones/config.toml`.

pub const DEFAULT: &str = r#"# Waystones settings. Restart the server or type /waystones reload to apply them.

# ----- what a trip costs -----
# Trips from waystones, sharestones, portstones, warp stones, portals and tether feathers
# cost experience by distance. Scrolls, warp plates and trips to global waystones are free.
costs = true
# "points" or "levels".
cost_unit = "points"
# One point (or level) for every this many blocks.
blocks_per_cost = 100
# The most a trip costs.
max_cost = 27
# What a trip to another dimension costs, however far.
dimension_cost = 27

# ----- where one may go -----
cross_dimension = true
# Dimensions nobody can travel to or from: "nether", "end", "overworld", separated by commas.
blocked_dimensions = ""

# ----- items -----
# How long a warp stone, scroll or feather takes to work, in ticks (20 a second).
warmup_ticks = 32
cancel_on_damage = true
cancel_on_move = true
# Trips a warp stone lasts (0: it never wears out) and seconds between them.
warp_stone_uses = 128
warp_stone_cooldown = 0
tether_cooldown = 60
# How long a portal scroll's portal stays open.
portal_seconds = 300
# How long the way back to where you died stays open (memorial charm).
memorial_minutes = 30

# ----- who comes along -----
bring_leashed = true
bring_pets = false
companion_radius = 10

# ----- warp plates -----
# How long one stands on a plate before it works, in ticks.
plate_ticks = 16
# Mobs and dropped items use plates too.
plates_take_entities = true

# ----- stones in the world -----
# New chunks may hold a waystone: one in this many chunks (0: none).
wild_chance = 625
village_waystones = true

# ----- protection -----
# Only its owner (and players with waystones.admin) can break a waystone.
protect = true
# Players can break the stones the world made.
break_natural = false
# The most waystones and sharestones one player may have standing (0: no limit).
max_per_player = 0
"#;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub costs: bool,
    pub levels: bool,
    pub blocks_per_cost: i32,
    pub max_cost: i32,
    pub dimension_cost: i32,
    pub cross_dimension: bool,
    pub blocked: Vec<u8>,
    pub warmup_ticks: u32,
    pub cancel_on_damage: bool,
    pub cancel_on_move: bool,
    pub warp_stone_uses: i32,
    pub warp_stone_cooldown: u32,
    pub tether_cooldown: u32,
    pub portal_seconds: u32,
    pub memorial_minutes: u32,
    pub bring_leashed: bool,
    pub bring_pets: bool,
    pub companion_radius: i32,
    pub plate_ticks: u32,
    pub plates_take_entities: bool,
    pub wild_chance: u32,
    pub village_waystones: bool,
    pub protect: bool,
    pub break_natural: bool,
    pub max_per_player: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            costs: true,
            levels: false,
            blocks_per_cost: 100,
            max_cost: 27,
            dimension_cost: 27,
            cross_dimension: true,
            blocked: Vec::new(),
            warmup_ticks: 32,
            cancel_on_damage: true,
            cancel_on_move: true,
            warp_stone_uses: 128,
            warp_stone_cooldown: 0,
            tether_cooldown: 60,
            portal_seconds: 300,
            memorial_minutes: 30,
            bring_leashed: true,
            bring_pets: false,
            companion_radius: 10,
            plate_ticks: 16,
            plates_take_entities: true,
            wild_chance: 625,
            village_waystones: true,
            protect: true,
            break_natural: false,
            max_per_player: 0,
        }
    }
}

fn number<T: std::str::FromStr>(v: &str, to: &mut T) -> Result<(), String> {
    *to = v.parse().map_err(|_| format!("\"{v}\" is not a number it takes"))?;
    Ok(())
}

fn flag(v: &str, to: &mut bool) -> Result<(), String> {
    *to = match v {
        "true" => true,
        "false" => false,
        _ => return Err(format!("\"{v}\" is neither true nor false")),
    };
    Ok(())
}

impl Config {
    /// Reads the settings; a line that is wrong keeps its default and is reported.
    pub fn parse(text: &str) -> (Config, Vec<String>) {
        let mut c = Config::default();
        let mut problems = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                problems.push(format!("line {}: not `name = value`", n + 1));
                continue;
            };
            if let Err(e) = c.set(key.trim(), value.trim().trim_matches('"').trim()) {
                problems.push(format!("line {} ({}): {e}", n + 1, key.trim()));
            }
        }
        c.blocks_per_cost = c.blocks_per_cost.max(1);
        c.max_cost = c.max_cost.max(0);
        c.dimension_cost = c.dimension_cost.max(0);
        c.companion_radius = c.companion_radius.clamp(1, 32);
        c.plate_ticks = c.plate_ticks.max(2);
        (c, problems)
    }

    fn set(&mut self, key: &str, v: &str) -> Result<(), String> {
        match key {
            "costs" => flag(v, &mut self.costs),
            "cost_unit" => match v {
                "points" => Ok(self.levels = false),
                "levels" => Ok(self.levels = true),
                _ => Err("it is \"points\" or \"levels\"".into()),
            },
            "blocks_per_cost" => number(v, &mut self.blocks_per_cost),
            "max_cost" => number(v, &mut self.max_cost),
            "dimension_cost" => number(v, &mut self.dimension_cost),
            "cross_dimension" => flag(v, &mut self.cross_dimension),
            "blocked_dimensions" => {
                self.blocked.clear();
                for d in v.split(',').map(str::trim).filter(|d| !d.is_empty()) {
                    self.blocked.push(match d.trim_start_matches("minecraft:") {
                        "overworld" => 0,
                        "nether" | "the_nether" => 1,
                        "end" | "the_end" => 2,
                        _ => return Err(format!("unknown dimension \"{d}\"")),
                    });
                }
                Ok(())
            }
            "warmup_ticks" => number(v, &mut self.warmup_ticks),
            "cancel_on_damage" => flag(v, &mut self.cancel_on_damage),
            "cancel_on_move" => flag(v, &mut self.cancel_on_move),
            "warp_stone_uses" => number(v, &mut self.warp_stone_uses),
            "warp_stone_cooldown" => number(v, &mut self.warp_stone_cooldown),
            "tether_cooldown" => number(v, &mut self.tether_cooldown),
            "portal_seconds" => number(v, &mut self.portal_seconds),
            "memorial_minutes" => number(v, &mut self.memorial_minutes),
            "bring_leashed" => flag(v, &mut self.bring_leashed),
            "bring_pets" => flag(v, &mut self.bring_pets),
            "companion_radius" => number(v, &mut self.companion_radius),
            "plate_ticks" => number(v, &mut self.plate_ticks),
            "plates_take_entities" => flag(v, &mut self.plates_take_entities),
            "wild_chance" => number(v, &mut self.wild_chance),
            "village_waystones" => flag(v, &mut self.village_waystones),
            "protect" => flag(v, &mut self.protect),
            "break_natural" => flag(v, &mut self.break_natural),
            "max_per_player" => number(v, &mut self.max_per_player),
            _ => Err("no such setting".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_is_the_default() {
        assert_eq!(Config::parse(DEFAULT), (Config::default(), Vec::new()));
    }

    #[test]
    fn wrong_lines_keep_their_defaults() {
        let (c, problems) = Config::parse("max_cost = lots\nblocked_dimensions = \"nether, end\"\ncost_unit = \"levels\"\nnope = 1\nhm");
        assert_eq!((c.max_cost, c.blocked, c.levels), (27, vec![1, 2], true));
        assert_eq!(problems.len(), 3);
    }
}
