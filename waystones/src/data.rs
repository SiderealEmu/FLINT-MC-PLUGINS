//! The plugin's own data on item stacks, and reading the little SNBT it needs.

use flint_plugin::prelude::*;

/// The number under `key` anywhere in a piece of SNBT (`{a:{ws_point:12}}`).
pub fn int_in(snbt: &str, key: &str) -> Option<i64> {
    let mut rest = snbt;
    while let Some(i) = rest.find(key) {
        let whole = !rest[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        rest = &rest[i + key.len()..];
        let after = rest.trim_start_matches('"').trim_start();
        if let (true, Some(v)) = (whole, after.strip_prefix(':')) {
            let v = v.trim_start();
            let end = v.char_indices().find(|&(j, c)| !(c.is_ascii_digit() || j == 0 && c == '-')).map_or(v.len(), |(j, _)| j);
            if let Ok(n) = v[..end].parse() {
                return Some(n);
            }
        }
    }
    None
}

/// A decimal number under a key at the top of a compound (`XpP: 0.5f`).
pub fn float_at(snbt: &str, key: &str) -> Option<f64> {
    let v = entries(snbt).into_iter().find(|(k, _)| *k == key)?.1;
    v.trim_end_matches(['f', 'd', 'F', 'D', 'b', 's', 'L']).parse().ok()
}

/// The top-level entries of a compound: (key, value) as written.
pub fn entries(snbt: &str) -> Vec<(&str, &str)> {
    let s = snbt.trim();
    let Some(s) = s.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else { return Vec::new() };
    let mut out = Vec::new();
    let (mut depth, mut quote, mut escaped, mut start, mut colon) = (0, None, false, 0, None);
    for (i, c) in s.char_indices().chain([(s.len(), ',')]) {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            ':' if depth == 0 && colon.is_none() => colon = Some(i),
            ',' if depth == 0 => {
                if let Some(k) = colon.take() {
                    out.push((s[start..k].trim().trim_matches(['"', '\'']), s[k + 1..i].trim()));
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    out
}

/// The compound without some of its top-level entries.
pub fn without(snbt: &str, keys: &[&str]) -> String {
    let kept: Vec<String> = entries(snbt).into_iter().filter(|(k, _)| !keys.contains(k)).map(|(k, v)| format!("\"{k}\":{v}")).collect();
    format!("{{{}}}", kept.join(","))
}

/// A UUID as vanilla writes it in SNBT: four numbers (`1,-2,3,4`).
pub fn uuid_ints(uuid: &str) -> Option<String> {
    let hex: String = uuid.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || !hex.is_ascii() {
        return None;
    }
    let parts: Option<Vec<String>> = (0..4).map(|i| u32::from_str_radix(&hex[i * 8..i * 8 + 8], 16).ok().map(|v| (v as i32).to_string())).collect();
    parts.map(|p| p.join(","))
}

/// A number the plugin keeps on a stack.
pub fn get(stack: &ItemStack, key: &str) -> Option<i64> {
    int_in(stack.components.as_deref()?, key)
}

/// The stack with numbers of the plugin's own on it (these and no others).
pub fn put(stack: ItemStack, values: &[(&str, i64)]) -> ItemStack {
    let list: Vec<String> = values.iter().map(|(k, v)| format!("{k}:{v}")).collect();
    stack.components(&format!("{{\"minecraft:custom_data\":{{{}}}}}", list.join(",")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_on_items() {
        let s = put(ItemStack::new("waystones:bound_scroll", 1), &[("ws_point", 12), ("ws_uses", -3)]);
        assert_eq!((get(&s, "ws_point"), get(&s, "ws_uses"), get(&s, "point")), (Some(12), Some(-3), None));
        assert_eq!(int_in("{\"minecraft:custom_data\": {\"ws_point\": 7L}}", "ws_point"), Some(7));
    }

    #[test]
    fn compounds_come_apart() {
        let s = r#"{Pos:[1.0d,2.0d],UUID:[I;1,2,3,4],CustomName:'a, "b": {c}',leash:{UUID:[I;5,6,7,8]},XpP:0.25f}"#;
        assert_eq!(entries(s).len(), 5);
        assert_eq!(float_at(s, "XpP"), Some(0.25));
        assert_eq!(without(s, &["Pos", "UUID", "XpP"]), r#"{"CustomName":'a, "b": {c}',"leash":{UUID:[I;5,6,7,8]}}"#);
        assert_eq!(entries("{}"), vec![]);
    }

    #[test]
    fn uuids() {
        assert_eq!(uuid_ints("00000001-ffff-ffff-0000-000300000004").unwrap(), "1,-1,3,4");
        assert_eq!(uuid_ints("nope"), None);
    }
}
