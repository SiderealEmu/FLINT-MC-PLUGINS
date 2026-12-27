//! Text the players see and type: colour codes, durations, money, placeholders.

use flint_plugin::prelude::*;

/// The game's sixteen colours, for picking the nearest one to `&#rrggbb`.
const COLORS: [(char, [i32; 3]); 16] = [
    ('0', [0, 0, 0]),
    ('1', [0, 0, 170]),
    ('2', [0, 170, 0]),
    ('3', [0, 170, 170]),
    ('4', [170, 0, 0]),
    ('5', [170, 0, 170]),
    ('6', [255, 170, 0]),
    ('7', [170, 170, 170]),
    ('8', [85, 85, 85]),
    ('9', [85, 85, 255]),
    ('a', [85, 255, 85]),
    ('b', [85, 255, 255]),
    ('c', [255, 85, 85]),
    ('d', [255, 85, 255]),
    ('e', [255, 255, 85]),
    ('f', [255, 255, 255]),
];

/// Which `&` codes someone may use.
#[derive(Clone, Copy)]
pub struct Codes {
    pub color: bool,
    pub format: bool,
    pub magic: bool,
}

impl Codes {
    pub const ALL: Codes = Codes { color: true, format: true, magic: true };
}

fn hex(s: &[char]) -> Option<char> {
    let s: String = s.get(..6)?.iter().collect();
    let v = i32::from_str_radix(&s, 16).ok()?;
    let c = [v >> 16 & 255, v >> 8 & 255, v & 255];
    COLORS.iter().min_by_key(|(_, k)| (0..3).map(|i| (k[i] - c[i]).pow(2)).sum::<i32>()).map(|(n, _)| *n)
}

/// `&a` into `§a` (and `&#55ff55` into the nearest colour both editions have), for the
/// codes that are allowed; the rest stays as typed. `&&` is a plain `&`.
pub fn color_with(s: &str, allow: Codes) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < c.len() {
        if c[i] == '&' && i + 1 < c.len() {
            let n = c[i + 1].to_ascii_lowercase();
            let ok = match n {
                '0'..='9' | 'a'..='f' => allow.color,
                'l'..='o' => allow.format,
                'k' => allow.magic,
                'r' => allow.color || allow.format,
                _ => false,
            };
            if ok {
                out.push('§');
                out.push(n);
                i += 2;
                continue;
            }
            if n == '&' {
                out.push('&');
                i += 2;
                continue;
            }
            if n == '#' && allow.color {
                if let Some(h) = hex(&c[i + 2..]) {
                    out.push('§');
                    out.push(h);
                    i += 8;
                    continue;
                }
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

pub fn color(s: &str) -> String {
    color_with(s, Codes::ALL)
}

/// The text without emoji and the other signs past U+FFFF. Flint writes those in a way that Java
/// games cannot read in a broadcast or in the reason of a kick, and they lose their connection
/// (public builds up to 5be2620d at least).
pub fn without_emoji(s: &str) -> String {
    s.chars().filter(|&c| c <= '\u{ffff}').collect()
}

/// Tells everybody. All broadcasts go through here, as a player's words may be in them.
pub fn broadcast(msg: &str) {
    server::broadcast(&without_emoji(msg));
}

/// Sends a player off, for a reason that somebody may have typed.
pub fn kick(p: &Player, why: &str) {
    p.kick(&without_emoji(why));
}

/// The text without its `§` codes.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '§' {
            it.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// `1d2h30m`, `10m`, `45` (seconds), `1mo`: seconds.
pub fn parse_duration(s: &str) -> Option<i64> {
    let mut total: i64 = 0;
    let mut num = String::new();
    let mut unit = String::new();
    let mut any = false;
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() {
            return if unit.is_empty() { Some(()) } else { None };
        }
        let n: i64 = num.parse().ok()?;
        let k = match unit.as_str() {
            "" | "s" | "sec" | "secs" | "second" | "seconds" => 1,
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "h" | "hour" | "hours" => 3600,
            "d" | "day" | "days" => 86_400,
            "w" | "week" | "weeks" => 604_800,
            "mo" | "month" | "months" => 2_592_000,
            "y" | "year" | "years" => 31_536_000,
            _ => return None,
        };
        total = total.checked_add(n.checked_mul(k)?)?;
        any = true;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in s.to_ascii_lowercase().chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if c.is_ascii_alphabetic() {
            unit.push(c);
        } else {
            return None;
        }
    }
    flush(&mut num, &mut unit)?;
    any.then_some(total)
}

/// `1 day 2 hours`: the two or three biggest units.
pub fn duration(secs: i64) -> String {
    let mut left = secs.max(0);
    let mut out = Vec::new();
    for (k, name) in [(31_536_000, "year"), (2_592_000, "month"), (86_400, "day"), (3600, "hour"), (60, "minute"), (1, "second")] {
        let n = left / k;
        left %= k;
        if n > 0 && out.len() < 3 {
            out.push(format!("{n} {name}{}", if n == 1 { "" } else { "s" }));
        }
    }
    if out.is_empty() { "a moment".into() } else { out.join(" ") }
}

/// Money typed by a player (`12`, `12.5`, `1,000.25`, `3k`, `1.5m`) in cents.
pub fn parse_money(s: &str) -> Option<i64> {
    let s = s.trim().trim_start_matches(['$', '€', '£']).replace(',', "").to_ascii_lowercase();
    let (num, k) = match s.chars().last()? {
        'k' => (&s[..s.len() - 1], 1_000),
        'm' => (&s[..s.len() - 1], 1_000_000),
        'b' => (&s[..s.len() - 1], 1_000_000_000),
        _ => (s.as_str(), 1),
    };
    let (whole, frac) = num.split_once('.').unwrap_or((num, ""));
    if whole.is_empty() && frac.is_empty() || !whole.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) || frac.len() > 9 {
        return None;
    }
    let w: i64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let mut cents = w.checked_mul(100)?.checked_mul(k)?;
    let mut unit = 10 * k;
    for d in frac.chars() {
        cents = cents.checked_add(d.to_digit(10)? as i64 * unit)?;
        unit /= 10;
    }
    Some(cents)
}

/// Cents as `$1,234.50`.
pub fn money(cents: i64, symbol: &str) -> String {
    let abs = cents.unsigned_abs();
    let whole = (abs / 100).to_string();
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let sign = if cents < 0 { "-" } else { "" };
    if abs % 100 == 0 { format!("{sign}{symbol}{grouped}") } else { format!("{sign}{symbol}{grouped}.{:02}", abs % 100) }
}

/// Fill `{NAME}` placeholders in one pass: what a value contains is never filled again, so
/// a player cannot smuggle a placeholder into a message.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let known = after.find('}').and_then(|j| values.iter().find(|(k, _)| *k == &after[..j]).map(|(_, v)| (j, *v)));
        match known {
            Some((j, v)) => {
                out.push_str(v);
                rest = &after[j + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A JSON string literal, for `/tellraw`.
pub fn json(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

pub fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(color("&aHi &lthere && you &z"), "§aHi §lthere & you &z");
        assert_eq!(color("&#ff5555red"), "§cred");
        assert_eq!(color("&#12"), "&#12");
        let none = Codes { color: false, format: false, magic: false };
        assert_eq!(color_with("&aHi&r", none), "&aHi&r");
        assert_eq!(plain("§aHi §lthere"), "Hi there");
    }

    #[test]
    fn emoji_go() {
        assert_eq!(without_emoji("§aWell done 🎉, Zoë ❤ 你好🐦"), "§aWell done , Zoë ❤ 你好");
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("1d2h30m"), Some(95_400));
        assert_eq!(parse_duration("45"), Some(45));
        assert_eq!(parse_duration("1mo"), Some(2_592_000));
        assert_eq!(parse_duration("10minutes"), Some(600));
        for bad in ["", "abc", "10x", "d", "99999999999999999999", "-5m", "9223372036854775807d"] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
        assert_eq!(duration(95_400), "1 day 2 hours 30 minutes");
        assert_eq!(duration(1), "1 second");
    }

    #[test]
    fn amounts() {
        assert_eq!(parse_money("12.5"), Some(1250));
        assert_eq!(parse_money("$1,000.25"), Some(100_025));
        assert_eq!(parse_money("1.5k"), Some(150_000));
        assert_eq!(parse_money("0.019"), Some(1));
        for bad in ["", "-5", "1e9", "nan", "inf", ".", "k", "1.2.3", "99999999999999999999", "92233720368547758b"] {
            assert_eq!(parse_money(bad), None, "{bad}");
        }
        assert_eq!(money(123_456_789, "$"), "$1,234,567.89");
        assert_eq!(money(-500, "$"), "-$5");
    }

    #[test]
    fn placeholders_are_filled_once() {
        assert_eq!(fill("{A}: {B} {C}", &[("A", "{B}"), ("B", "x")]), "{B}: x {C}");
        assert_eq!(fill("{ {A}", &[("A", "1")]), "{ 1");
    }
}
