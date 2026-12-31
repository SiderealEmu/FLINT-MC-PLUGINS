//! The weather itself, apart from any world: storms that form, drift and fade, and the wind. All
//! of it goes by seconds of its own clock, so it can be tried without a server.

use serde::{Deserialize, Serialize};

/// The land as the weather sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Climate {
    Mild,
    Wet,
    Cold,
    Dry,
    Sea,
}

/// What a biome is like, by its name. Plugins' biomes are called much like the game's.
pub fn climate(biome: &str) -> Climate {
    let name = biome.rsplit_once(':').map_or(biome, |(_, n)| n);
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    if has(&["frozen", "snow", "ice", "icy", "frost", "glacier", "glacial", "arctic", "tundra", "siberian", "jagged_peaks"]) || name == "grove" {
        Climate::Cold
    } else if has(&["ocean", "sea", "reef", "kelp"]) {
        Climate::Sea
    } else if has(&["desert", "badlands", "savanna", "dune", "mesa", "arid", "canyon", "outback", "steppe", "volcanic", "scorched"]) {
        Climate::Dry
    } else if has(&["jungle", "swamp", "marsh", "bog", "rainforest", "mangrove", "bamboo", "tropic"]) {
        Climate::Wet
    } else {
        Climate::Mild
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Drizzle,
    Rain,
    Downpour,
    Thunderstorm,
    Fog,
    Hail,
    Blizzard,
    Sandstorm,
    Heat,
    Windstorm,
    Tornado,
    Calm,
}

/// How the air looks: which fog a player is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Haze {
    Grey,
    White,
    Sand,
    Heat,
    /// The green dark under a tornado.
    Murk,
    /// A volcano's, which another plugin tells of.
    Ash,
}

/// What a kind of weather is at its strongest.
pub struct Traits {
    pub rain: f32,
    pub thunder: f32,
    pub wind: f64,
    /// How much of the sky is cloud, and how dark that is.
    pub cover: f64,
    pub dark: f64,
    pub haze: Option<(Haze, f64)>,
    pub radius: (f64, f64),
    pub minutes: (f64, f64),
    /// Blocks a second.
    pub drift: (f64, f64),
}

impl Kind {
    pub const ALL: [Kind; 12] = [
        Kind::Drizzle,
        Kind::Rain,
        Kind::Downpour,
        Kind::Thunderstorm,
        Kind::Fog,
        Kind::Hail,
        Kind::Blizzard,
        Kind::Sandstorm,
        Kind::Heat,
        Kind::Windstorm,
        Kind::Tornado,
        Kind::Calm,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Kind::Drizzle => "drizzle",
            Kind::Rain => "rain",
            Kind::Downpour => "downpour",
            Kind::Thunderstorm => "thunderstorm",
            Kind::Fog => "fog",
            Kind::Hail => "hail",
            Kind::Blizzard => "blizzard",
            Kind::Sandstorm => "sandstorm",
            Kind::Heat => "heat",
            Kind::Windstorm => "windstorm",
            Kind::Tornado => "tornado",
            Kind::Calm => "calm",
        }
    }

    pub fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == name)
    }

    /// What people call it.
    pub fn title(self) -> &'static str {
        match self {
            Kind::Drizzle => "Drizzle",
            Kind::Rain => "Rain",
            Kind::Downpour => "Heavy rain",
            Kind::Thunderstorm => "A thunderstorm",
            Kind::Fog => "Fog",
            Kind::Hail => "Hail",
            Kind::Blizzard => "A blizzard",
            Kind::Sandstorm => "A sandstorm",
            Kind::Heat => "A heat wave",
            Kind::Windstorm => "A windstorm",
            Kind::Tornado => "A tornado",
            Kind::Calm => "Dead calm",
        }
    }

    pub fn traits(self) -> Traits {
        let t = |rain, thunder, wind, cover, dark, haze, radius, minutes, drift| Traits { rain, thunder, wind, cover, dark, haze, radius, minutes, drift };
        use Haze::*;
        match self {
            Kind::Drizzle => t(0.35, 0.0, 0.2, 0.8, 0.25, Some((Grey, 0.1)), (150.0, 320.0), (6.0, 14.0), (0.3, 0.8)),
            Kind::Rain => t(0.8, 0.0, 0.4, 1.0, 0.45, Some((Grey, 0.18)), (200.0, 420.0), (7.0, 15.0), (0.4, 1.0)),
            Kind::Downpour => t(1.0, 0.25, 0.55, 1.0, 0.7, Some((Grey, 0.24)), (180.0, 350.0), (5.0, 11.0), (0.5, 1.2)),
            Kind::Thunderstorm => t(1.0, 1.0, 0.8, 1.0, 0.9, Some((Grey, 0.05)), (220.0, 420.0), (7.0, 14.0), (0.6, 1.4)),
            Kind::Fog => t(0.0, 0.0, 0.02, 0.5, 0.1, Some((White, 0.75)), (160.0, 380.0), (6.0, 14.0), (0.1, 0.3)),
            Kind::Hail => t(0.7, 0.4, 0.6, 1.0, 0.75, Some((Grey, 0.26)), (110.0, 220.0), (3.0, 6.0), (0.6, 1.4)),
            Kind::Blizzard => t(0.45, 0.0, 0.9, 1.0, 0.5, Some((White, 0.78)), (200.0, 420.0), (6.0, 13.0), (0.6, 1.4)),
            Kind::Sandstorm => t(0.0, 0.0, 0.9, 0.0, 0.0, Some((Sand, 0.75)), (180.0, 400.0), (4.0, 9.0), (0.8, 1.8)),
            Kind::Heat => t(0.0, 0.0, 0.05, 0.0, 0.0, Some((Heat, 0.69)), (250.0, 500.0), (8.0, 16.0), (0.0, 0.2)),
            Kind::Windstorm => t(0.0, 0.0, 0.95, 0.6, 0.3, None, (250.0, 500.0), (5.0, 11.0), (0.8, 1.8)),
            Kind::Tornado => t(0.4, 0.8, 1.0, 1.0, 1.0, Some((Murk, 0.05)), (260.0, 340.0), (8.0, 11.0), (0.6, 1.1)),
            Kind::Calm => t(0.0, 0.0, 0.0, 0.0, 0.0, None, (300.0, 600.0), (5.0, 12.0), (0.0, 0.1)),
        }
    }

    /// How often it comes in such land, against the others.
    fn weight(self, land: Climate) -> f64 {
        use Climate::*;
        let [mild, wet, cold, dry, sea] = match self {
            Kind::Drizzle => [18.0, 14.0, 6.0, 0.0, 10.0],
            Kind::Rain => [28.0, 24.0, 30.0, 0.0, 18.0],
            Kind::Downpour => [13.0, 28.0, 0.0, 0.0, 14.0],
            Kind::Thunderstorm => [14.0, 18.0, 0.0, 7.0, 24.0],
            Kind::Fog => [11.0, 18.0, 12.0, 0.0, 15.0],
            Kind::Hail => [6.0, 3.0, 5.0, 0.0, 3.0],
            Kind::Blizzard => [0.0, 0.0, 28.0, 0.0, 0.0],
            Kind::Sandstorm => [0.0, 0.0, 0.0, 30.0, 0.0],
            Kind::Heat => [4.0, 5.0, 0.0, 26.0, 0.0],
            Kind::Windstorm => [8.0, 5.0, 10.0, 12.0, 12.0],
            Kind::Tornado => [2.5, 1.0, 0.0, 2.5, 1.5],
            Kind::Calm => [8.0, 8.0, 8.0, 8.0, 24.0],
        };
        match land {
            Mild => mild,
            Wet => wet,
            Cold => cold,
            Dry => dry,
            Sea => sea,
        }
    }

    /// What it turns into over other land than it was made for: no sand blows over a meadow.
    pub fn over(self, land: Climate, winter: bool) -> Kind {
        let cold = land == Climate::Cold || winter;
        match self {
            Kind::Sandstorm if land != Climate::Dry => Kind::Windstorm,
            Kind::Blizzard if land == Climate::Dry => Kind::Windstorm,
            Kind::Blizzard if !cold => Kind::Downpour,
            Kind::Downpour | Kind::Hail if land == Climate::Dry => Kind::Windstorm,
            Kind::Drizzle | Kind::Rain if land == Climate::Dry => Kind::Calm,
            k => k,
        }
    }
}

/// How often each kind comes in a season, against the rest of the year.
pub fn in_season(kind: Kind, season: &str) -> f64 {
    match (season, kind) {
        ("winter", Kind::Heat | Kind::Tornado) => 0.0,
        ("winter", Kind::Thunderstorm) => 0.2,
        ("winter", Kind::Fog) => 1.5,
        ("spring", Kind::Drizzle | Kind::Rain) => 1.5,
        ("spring", Kind::Tornado) => 2.0,
        ("spring", Kind::Heat) => 0.2,
        ("summer", Kind::Heat) => 4.0,
        ("summer", Kind::Thunderstorm) => 1.6,
        ("summer", Kind::Fog) => 0.4,
        ("autumn", Kind::Fog | Kind::Windstorm) => 2.0,
        ("autumn", Kind::Heat) => 0.2,
        _ => 1.0,
    }
}

/// Small, quick and the same everywhere: numbers to go by where nobody bets on them.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed ^ 0x9e37_79b9_7f4a_7c15)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// 0 to 1.
    pub fn part(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn between(&mut self, (low, high): (f64, f64)) -> f64 {
        low + (high - low) * self.part()
    }
    /// -1 to 1.
    pub fn either(&mut self) -> f64 {
        self.part() * 2.0 - 1.0
    }
}

pub fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Storm {
    pub id: u64,
    pub kind: Kind,
    pub x: f64,
    pub z: f64,
    pub vx: f64,
    pub vz: f64,
    pub radius: f64,
    /// In seconds.
    pub age: f64,
    pub life: f64,
    /// How long it takes to build up.
    pub build: f64,
    /// And to be gone again at the end.
    pub fade: f64,
    pub power: f64,
    /// Somebody asked for just this: it stays what it is over any land.
    #[serde(default)]
    pub asked: bool,
}

/// Where a tornado's foot is, and how grown it is (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Funnel {
    pub storm: u64,
    pub x: f64,
    pub z: f64,
    pub grown: f64,
}

impl Storm {
    /// How strong it is as a whole, 0 to 1.
    pub fn strength(&self) -> f64 {
        self.power * smooth(self.age / self.build).min(smooth((self.life - self.age) / self.fade))
    }

    /// How strong its rain and thunder are: they wait until its clouds have come from afar.
    pub fn falling(&self) -> f64 {
        self.strength() * smooth((self.age - 20.0) / 30.0)
    }

    /// What it is over such land.
    pub fn over_land(&self, land: Climate, winter: bool) -> Kind {
        if self.asked { self.kind } else { self.kind.over(land, winter) }
    }

    /// How far inside its rim it is at its full strength.
    pub fn edge(&self) -> f64 {
        self.radius * 0.35
    }

    /// How much of it there is at a place, 0 to 1.
    pub fn share(&self, x: f64, z: f64) -> f64 {
        smooth((self.radius - (x - self.x).hypot(z - self.z)) / self.edge())
    }

    pub fn over(&self) -> bool {
        self.age >= self.life
    }

    /// Have it end soon.
    pub fn end(&mut self, seconds: f64) {
        // Begin the way down where it is as strong as now.
        self.power = self.strength().max(0.01);
        self.build = 0.001;
        self.fade = seconds;
        self.life = self.age + seconds;
    }

    pub fn funnel(&self) -> Option<Funnel> {
        if self.kind != Kind::Tornado {
            return None;
        }
        let (from, to) = ((self.life * 0.25).min(45.0), self.life * 0.8);
        let grown = smooth((self.age - from) / 25.0).min(smooth((to - self.age) / 20.0));
        if grown <= 0.0 {
            return None;
        }
        // It wanders below its storm, never at an even pace.
        let t = self.age - from;
        let wide = self.radius * 0.22;
        let turn = self.id as f64 * 1.7;
        Some(Funnel {
            storm: self.id,
            x: self.x + wide * ((t / 31.0 + turn).sin() + 0.35 * (t / 11.0).sin()),
            z: self.z + wide * ((t / 24.0 + turn).cos() + 0.35 * (t / 13.0).cos()),
            grown,
        })
    }
}

/// The wind at a place: where it blows to, times how strong it is (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Wind {
    pub x: f64,
    pub z: f64,
}

impl Wind {
    pub fn strength(self) -> f64 {
        self.x.hypot(self.z).min(1.0)
    }
    /// Its way, of length 1.
    pub fn way(self) -> (f64, f64) {
        let l = self.x.hypot(self.z);
        if l < 1e-6 { (0.0, 1.0) } else { (self.x / l, self.z / l) }
    }
}

/// All the weather of one world.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Sky {
    /// Seconds since there is weather.
    pub clock: f64,
    pub next: u64,
    pub storms: Vec<Storm>,
    /// What an operator set the wind to.
    #[serde(default)]
    pub wind: Option<f64>,
}

/// What one player has of the weather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Felt {
    pub kind: Option<Kind>,
    /// How strong that is, 0 to 1.
    pub strength: f64,
    pub wind: Wind,
}

impl Sky {
    /// The wind where no storm is: it swings slowly between dead calm and a fresh breeze.
    pub fn fair_wind(&self) -> Wind {
        let t = self.clock;
        let strength = self.wind.unwrap_or_else(|| (0.24 + 0.2 * (t / 410.0).sin() + 0.12 * (t / 157.0 + 1.0).sin()).max(0.0));
        let way = t / 2600.0 * std::f64::consts::TAU + 0.8 * (t / 700.0).sin();
        Wind { x: way.cos() * strength, z: way.sin() * strength }
    }

    /// How cloudy it is where no storm is.
    pub fn fair_cover(&self) -> f64 {
        (0.35 + 0.3 * (self.clock / 900.0 + 2.0).sin()).clamp(0.0, 1.0)
    }

    /// The wind in the middle of a storm, as strong as it is now.
    pub fn wind_of(&self, s: &Storm, fair: Wind) -> Wind {
        let to = s.kind.traits().wind;
        let part = s.strength();
        let way = if s.vx.hypot(s.vz) > 0.05 { Wind { x: s.vx, z: s.vz }.way() } else { fair.way() };
        Wind { x: fair.x + (way.0 * to - fair.x) * part, z: fair.z + (way.1 * to - fair.z) * part }
    }

    pub fn wind_at(&self, x: f64, z: f64) -> Wind {
        let fair = self.fair_wind();
        self.storms.iter().fold(fair, |w, s| {
            let share = s.share(x, z);
            if share <= 0.0 {
                return w;
            }
            let own = self.wind_of(s, fair);
            Wind { x: w.x + (own.x - w.x) * share, z: w.z + (own.z - w.z) * share }
        })
    }

    pub fn felt(&self, x: f64, z: f64, land: Climate, winter: bool) -> Felt {
        let best = self.storms.iter().map(|s| (s.over_land(land, winter), s.share(x, z) * s.strength())).filter(|(k, n)| *n > 0.01 && *k != Kind::Calm).max_by(|a, b| a.1.total_cmp(&b.1));
        Felt { kind: best.map(|b| b.0), strength: best.map_or(0.0, |b| b.1), wind: self.wind_at(x, z) }
    }

    pub fn begin(&mut self, kind: Kind, x: f64, z: f64, dice: &mut Dice) -> &mut Storm {
        let t = kind.traits();
        let life = dice.between(t.minutes) * 60.0;
        let (wx, wz) = self.fair_wind().way();
        let turn = dice.either() * 0.6;
        let (sin, cos) = turn.sin_cos();
        let speed = dice.between(t.drift);
        self.next += 1;
        self.storms.push(Storm {
            id: self.next,
            kind,
            x,
            z,
            vx: (wx * cos - wz * sin) * speed,
            vz: (wx * sin + wz * cos) * speed,
            radius: dice.between(t.radius),
            age: 0.0,
            life,
            build: (life * 0.25).min(90.0),
            fade: (life * 0.3).min(120.0),
            power: dice.between((0.75, 1.0)),
            asked: false,
        });
        self.storms.last_mut().expect("just made")
    }

    /// A storm that passes over a place, or close by, some time later.
    pub fn send(&mut self, kind: Kind, x: f64, z: f64, dice: &mut Dice) -> &mut Storm {
        let aside = dice.either();
        let s = self.begin(kind, x, z, dice);
        let speed = s.vx.hypot(s.vz);
        let back = (speed * s.life * 0.4).min(900.0);
        let (wx, wz) = if speed > 0.0 { (s.vx / speed, s.vz / speed) } else { (0.0, 1.0) };
        s.x += -wx * back - wz * aside * s.radius;
        s.z += -wz * back + wx * aside * s.radius;
        s
    }

    /// Let so many seconds pass.
    pub fn pass(&mut self, seconds: f64) {
        self.clock += seconds;
        for s in &mut self.storms {
            s.age += seconds;
            s.x += s.vx * seconds;
            s.z += s.vz * seconds;
        }
        self.storms.retain(|s| !s.over());
    }

    /// Which kind comes next to such land.
    pub fn choose(&self, land: Climate, season: Option<&str>, off: &[Kind], dice: &mut Dice) -> Option<Kind> {
        let weights = Kind::ALL.map(|k| {
            if off.contains(&k) {
                return 0.0;
            }
            // Winter brings blizzards to land that has none otherwise.
            let own = if k == Kind::Blizzard && season == Some("winter") && land == Climate::Mild { 22.0 } else { k.weight(land) };
            own * season.map_or(1.0, |s| in_season(k, s))
        });
        let mut at = dice.part() * weights.iter().sum::<f64>();
        Kind::ALL.into_iter().zip(weights).find_map(|(k, w)| {
            at -= w;
            (w > 0.0 && at < 0.0).then_some(k)
        })
    }

    /// What comes to a place within so many seconds: which weather, and in how many.
    pub fn forecast(&self, x: f64, z: f64, land: Climate, winter: bool, within: f64) -> Option<(Kind, f64)> {
        let mut ahead = self.clone();
        let now = ahead.felt(x, z, land, winter);
        let mut seconds = 0.0;
        while seconds < within {
            ahead.pass(10.0);
            seconds += 10.0;
            let then = ahead.felt(x, z, land, winter);
            if then.strength > 0.3 && then.kind != now.kind.filter(|_| now.strength > 0.3) {
                return then.kind.map(|k| (k, seconds));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storm(kind: Kind) -> Storm {
        Storm { id: 1, kind, x: 0.0, z: 0.0, vx: 1.0, vz: 0.0, radius: 200.0, age: 300.0, life: 600.0, build: 60.0, fade: 120.0, power: 1.0, asked: false }
    }

    #[test]
    fn a_storm_builds_up_drifts_and_ends() {
        let mut sky = Sky::default();
        let mut dice = Dice::new(5);
        sky.begin(Kind::Rain, 0.0, 0.0, &mut dice);
        assert_eq!(sky.storms[0].strength(), 0.0);
        let mut top: f64 = 0.0;
        let mut last = 0.0;
        for _ in 0..1000 {
            sky.pass(1.0);
            let Some(s) = sky.storms.first() else { break };
            assert!((s.strength() - last).abs() < 0.06, "no jumps");
            last = s.strength();
            top = top.max(last);
        }
        assert!(sky.storms.is_empty() && top > 0.7 && last < 0.02);
    }

    #[test]
    fn it_can_be_ended_without_a_jump() {
        for age in [20.0, 60.0, 300.0, 580.0] {
            let mut s = Storm { age, ..storm(Kind::Rain) };
            let was = s.strength();
            s.end(30.0);
            assert!((s.strength() - was).abs() < 0.011, "{age}: {} is not {was}", s.strength());
            s.age += 31.0;
            assert!(s.over() || s.strength() < 0.05);
        }
    }

    #[test]
    fn the_wind_is_the_storms_inside_it_and_none_in_a_calm() {
        let mut sky = Sky { storms: vec![storm(Kind::Windstorm)], ..Sky::default() };
        assert!((sky.wind_at(0.0, 0.0).strength() - 0.95).abs() < 0.01);
        assert_eq!(sky.wind_at(500.0, 0.0), sky.fair_wind());
        sky.storms = vec![storm(Kind::Calm)];
        assert!(sky.wind_at(0.0, 0.0).strength() < 0.001);
    }

    #[test]
    fn fair_weather_has_calms_and_breezes() {
        let of = |t: usize| Sky { clock: t as f64, ..Sky::default() }.fair_wind().strength();
        let all: Vec<f64> = (0..20000).step_by(10).map(of).collect();
        let calm = all.iter().filter(|w| **w < 0.03).count() as f64 / all.len() as f64;
        assert!((0.04..0.4).contains(&calm), "{calm}");
        assert!(all.iter().all(|w| *w < 0.6) && all.iter().any(|w| *w > 0.45));
    }

    #[test]
    fn each_land_has_its_own_weather() {
        let sky = Sky::default();
        let mut dice = Dice::new(1);
        for _ in 0..500 {
            assert!(!matches!(sky.choose(Climate::Dry, None, &[], &mut dice), Some(Kind::Rain | Kind::Blizzard | Kind::Fog)));
            assert_ne!(sky.choose(Climate::Mild, None, &[], &mut dice), Some(Kind::Sandstorm));
            assert_ne!(sky.choose(Climate::Mild, Some("winter"), &[], &mut dice), Some(Kind::Heat));
        }
        assert!((0..200).any(|_| sky.choose(Climate::Mild, Some("winter"), &[], &mut dice) == Some(Kind::Blizzard)));
        assert_eq!(sky.choose(Climate::Mild, None, &Kind::ALL, &mut dice), None);
        assert_eq!((climate("minecraft:desert"), climate("minecraft:plains"), climate("minecraft:frozen_ocean"), climate("minecraft:warm_ocean")), (Climate::Dry, Climate::Mild, Climate::Cold, Climate::Sea));
        assert_eq!(Kind::Sandstorm.over(Climate::Mild, false), Kind::Windstorm);
        assert_eq!(Kind::Blizzard.over(Climate::Mild, true), Kind::Blizzard);
    }

    #[test]
    fn most_storms_that_are_sent_arrive() {
        let mut hit = 0;
        for n in 0..200 {
            let mut sky = Sky::default();
            let mut dice = Dice::new(n);
            sky.send(Kind::Thunderstorm, 1000.0, -500.0, &mut dice);
            assert!(sky.felt(1000.0, -500.0, Climate::Mild, false).strength < 0.05);
            if sky.forecast(1000.0, -500.0, Climate::Mild, false, 900.0).is_some_and(|(k, t)| k == Kind::Thunderstorm && t >= 20.0) {
                hit += 1;
            }
        }
        assert!(hit > 120, "{hit}");
    }

    #[test]
    fn a_tornado_touches_down_and_goes_no_faster_than_one_can_run() {
        let mut s = storm(Kind::Tornado);
        (s.age, s.vx) = (0.0, 0.8);
        let (mut last, mut seen): (Option<Funnel>, usize) = (None, 0);
        while !s.over() {
            if let (Some(a), Some(b)) = (last, s.funnel()) {
                let speed = (a.x - b.x).hypot(a.z - b.z);
                assert!(speed < 5.6, "{speed}");
                assert!(s.share(b.x, b.z) > 0.9);
            }
            last = s.funnel();
            seen += usize::from(last.is_some());
            s.age += 1.0;
            s.x += s.vx;
        }
        assert!(seen > 200);
        assert_eq!(storm(Kind::Rain).funnel(), None);
    }
}
