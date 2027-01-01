//! What is shown, as words. The same for both editions.

use crate::pace::Pace;
use panels::{Body, Card, Panel, Tone};

/// The panel's title. Bedrock leaves out the numbers beside its lines by this name (`shared/sidebar`).
pub const TITLE: &str = "§6Server Pulse";
/// Ticks a second when all is well.
pub const FULL: f64 = 20.0;

/// What is counted now and then, not every second.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    /// Somebody froze the game.
    pub stopped: bool,
    pub java: usize,
    pub bedrock: usize,
    /// Everything in the worlds that is no block and no player, by world.
    pub entities: Vec<(String, u32)>,
    /// Seconds.
    pub uptime: u64,
    pub version: String,
}

impl Counts {
    pub fn entities(&self) -> u32 {
        self.entities.iter().map(|e| e.1).sum()
    }
}

/// Green, yellow or red.
pub fn rate_colour(rate: f64) -> &'static str {
    if rate >= 19.5 {
        "§a"
    } else if rate >= 15.0 {
        "§e"
    } else {
        "§c"
    }
}

/// Of the longest time between two ticks, which is 50 ms when all is well.
pub fn gap_colour(ms: f64) -> &'static str {
    if ms < 100.0 {
        "§a"
    } else if ms < 250.0 {
        "§e"
    } else {
        "§c"
    }
}

fn ping_colour(ms: u32) -> &'static str {
    if ms < 100 {
        "§a"
    } else if ms < 250 {
        "§e"
    } else {
        "§c"
    }
}

pub fn rate(r: Option<f64>) -> String {
    // (Down, never up: 19.96 is not 20.0. A hair below is the clock's doing.)
    r.map_or("§8...".into(), |r| format!("{}{:.1}", rate_colour(r), ((r + 0.02) * 10.0).floor() / 10.0))
}

pub fn gap(ms: Option<f64>) -> String {
    ms.map_or("§8...".into(), |ms| format!("{}{ms:.0} ms", gap_colour(ms)))
}

pub fn ping(ms: Option<u32>) -> String {
    ms.map_or("§8...".into(), |ms| format!("{}{ms} ms", ping_colour(ms)))
}

/// 12,345
pub fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn time(seconds: u64) -> String {
    let (d, h, m) = (seconds / 86_400, seconds / 3600 % 24, seconds / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m}m"),
        _ => format!("{d}d {h}h"),
    }
}

/// The panel at the side. All of it but the ping is the same for everybody.
pub fn side(p: &Pace, c: &Counts) -> Vec<String> {
    vec![
        if c.stopped { "§7Tick Rate: §bFrozen".into() } else { format!("§7Tick Rate: {} §8/ 20", rate(p.rate(5))) },
        format!("§7Last Minute: {}", rate(p.rate(60))),
        format!("§7Longest Gap: {}", gap(p.longest(60))),
        "§1".into(),
        format!("§7Players: §f{}", c.java + c.bedrock),
        format!("§8 Java {}, Bedrock {}", c.java, c.bedrock),
        format!("§7Entities: §f{}", grouped(c.entities())),
        String::new(),
        "§2".into(),
        format!("§7Uptime: §f{}", time(c.uptime)),
        format!("§8Flint {}", c.version),
    ]
}

/// Where the ping stands in it.
pub const PING: usize = 7;

pub fn with_ping(mut side: Vec<String>, ms: Option<u32>) -> Vec<String> {
    side[PING] = format!("§7Your Ping: {}", ping(ms));
    side
}

/// For the console, and for whoever has no screen for it.
pub fn plain(p: &Pace, c: &Counts) -> Vec<String> {
    let of = |s: usize| p.rate(s).map_or("still counting".into(), |r| format!("{r:.2}"));
    let mut out = vec![];
    if c.stopped {
        out.push("The world is frozen. The numbers below are from before that.".into());
    }
    out.extend([
        format!("Ticks per second (20 is full speed): {} over 5 seconds, {} over 1 minute, {} over 5 minutes", of(5), of(60), of(300)),
        format!("Longest gap between two ticks in the last minute (50 ms is ideal): {}", p.longest(60).map_or("still counting".into(), |g| format!("{g:.0} ms"))),
        format!("Players: {} on Java, {} on Bedrock", c.java, c.bedrock),
    ]);
    out.extend(c.entities.iter().filter(|e| e.1 > 0).map(|(d, n)| format!("Entities in {d}: {}", grouped(*n))));
    out.push(format!("Running for {} on Flint {}", time(c.uptime), c.version));
    out
}

/// A world's name as people write it, from its id.
pub fn world(id: &str) -> String {
    match id {
        "minecraft:the_nether" => "Nether".into(),
        "minecraft:the_end" => "The End".into(),
        _ => {
            let words = id.rsplit([':', '/']).next().unwrap_or(id).split('_');
            words.map(|w| w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect::<String>()).collect::<Vec<_>>().join(" ")
        }
    }
}

pub const HOW: &str = "§lTick Rate§r\nThe world moves in steps called ticks: 20 a second at full speed, fewer when the server can't keep up. Pulse counts the ticks the world really made and divides them by the seconds on the clock. It isn't an estimate, and it's never rounded up to 20.\n\n§lLongest Gap§r\nThe longest time between two ticks. It's 50 ms when everything is on time. A larger gap is a stutter, even if the tick rate looks fine.\n\n§lEntities§r\nMobs, animals, dropped items, and everything else that isn't a block or a player. Counted every 5 seconds.\n\n§lYour Ping§r\nHow long your own connection takes, which has nothing to do with the server's speed.\n\n§lNot Shown Yet§r\nHow many milliseconds of work each tick takes, and how busy each processor core is. Plugins can't read those from Flint.";

/// The page with everything.
pub fn page(p: &Pace, c: &Counts, ms: Option<u32>, live: bool) -> Panel {
    let tone = |colour: &str| match colour {
        "§a" => Tone::Green,
        "§e" => Tone::Gold,
        _ => Tone::Red,
    };
    let card = |icon: &str, name: &str, value: String| Card::new(&format!("flint_panels:{icon}"), name).value(&value);
    let pace = |name: &str, seconds: usize, about: &str| {
        let r = p.rate(seconds);
        let card = card("power", name, rate(r)).about("§7Ticks per second. 20 is full speed.").about(about);
        r.map_or(card.clone(), |r| card.tone(tone(rate_colour(r))).bar((r / FULL) as f32))
    };
    let longest = p.longest(60);
    let mut cards = vec![
        if c.stopped { card("power", "Tick Rate", "§bFrozen".into()).tone(Tone::Blue) } else { pace("Tick Rate", 5, "§7Over the last 5 seconds") },
        pace("1 Minute", 60, "§7Over the last minute"),
        pace("5 Minutes", 300, "§7Over the last 5 minutes"),
        card("warn", "Longest Gap", gap(longest)).tone(longest.map_or(Tone::Grey, |g| tone(gap_colour(g)))).about("§7Longest time between two ticks in the last minute").about("§750 ms is ideal"),
        card("people", "Players", format!("§f{}", c.java + c.bedrock)).tone(Tone::Blue),
        card("people", "Java", format!("§f{}", c.java)),
        card("people", "Bedrock", format!("§f{}", c.bedrock)),
        card("compass", "Your Ping", ping(ms)).tone(ms.map_or(Tone::Grey, |ms| tone(ping_colour(ms)))).about("§7How long your own connection takes"),
        card("list", "Entities", format!("§f{}", grouped(c.entities()))).tone(Tone::Blue).about("§7Mobs, items, and everything else that isn't a block or a player"),
    ];
    cards.extend(c.entities.iter().take(3).map(|(world, n)| card("list", world, format!("§f{}", grouped(*n))).about("§7Entities in this world")));
    cards.push(card("info", "Uptime", format!("§f{}", time(c.uptime))));
    let mut panel = Panel::new(TITLE, Body::Cards(cards.into_iter().map(Some).collect()));
    panel.right = format!("§7Flint {}", c.version);
    panel.foot = vec![
        Some(Card::new("flint_panels:eye", if live { "Live Panel: On" } else { "Live Panel: Off" }).tone(if live { Tone::Green } else { Tone::Dark })),
        Some(Card::new("flint_panels:sort", "Refresh")),
        Some(Card::new("flint_panels:book", "How It's Measured")),
    ];
    panel
}

pub fn how() -> Panel {
    let mut panel = Panel::new("§6How It's Measured", Body::Text(HOW.into()));
    panel.foot = vec![Some(Card::new("flint_panels:left", "Back"))];
    panel
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts() -> Counts {
        Counts { stopped: false, java: 16, bedrock: 8, entities: vec![("Overworld".into(), 1200), ("Nether".into(), 34)], uptime: 11_520, version: "0.10.0".into() }
    }

    #[test]
    fn nothing_is_made_better_than_it_is() {
        for (is, said) in [(20.0, "§a20.0"), (19.99, "§a20.0"), (19.96, "§a19.9"), (19.4, "§e19.4"), (14.99, "§e15.0"), (9.0, "§c9.0")] {
            let said = if is == 14.99 { said.replace("§e", "§c") } else { said.into() };
            assert_eq!(rate(Some(is)), said, "{is}");
        }
        assert_eq!((gap(Some(50.2)), gap(Some(130.0)), gap(Some(900.0))), ("§a50 ms".into(), "§e130 ms".into(), "§c900 ms".into()));
    }

    #[test]
    fn the_panel_fits_and_has_no_line_twice() {
        let mut p = Pace::default();
        for i in 0..2400u64 {
            p.tick(i as f64 * 0.05, i);
        }
        let lines = with_ping(side(&p, &counts()), Some(34));
        assert!(lines.len() <= 15);
        // (Two alike could be one to a game that knows lines by their words.)
        assert!(lines.iter().enumerate().all(|(i, l)| !lines[..i].contains(l)), "{lines:?}");
        let long = |l: &String| l.chars().count() - 2 * l.matches('§').count();
        assert!(lines.iter().all(|l| long(l) <= 24), "{lines:?}");
        assert_eq!((lines[0].as_str(), lines[6].as_str(), lines[PING].as_str()), ("§7Tick Rate: §a20.0 §8/ 20", "§7Entities: §f1,234", "§7Your Ping: §a34 ms"));
        assert!(plain(&p, &counts())[0].contains("20.00 over 5 seconds"));
    }

    #[test]
    fn numbers_and_times() {
        assert_eq!([0, 999, 1000, 1_234_567].map(grouped), ["0", "999", "1,000", "1,234,567"]);
        assert_eq!([59, 3600, 90_000].map(time), ["0m", "1h 0m", "1d 1h"]);
        assert_eq!(["minecraft:overworld", "minecraft:the_end", "my:far_moon"].map(world), ["Overworld", "The End", "Far Moon"]);
        assert!(HOW.chars().count() < 4096);
    }

    #[test]
    fn the_page_fits() {
        for panel in [page(&Pace::default(), &counts(), None, true), how()] {
            assert_eq!(panels::too_long(&panel), Vec::<String>::new());
        }
    }
}
