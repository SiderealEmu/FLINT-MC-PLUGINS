//! Reading an entity's saved data, as `server::entity_data` writes it.

/// The value of a key of the outermost compound, as it stands there.
pub fn field<'a>(data: &'a str, key: &str) -> Option<&'a str> {
    let bytes = data.as_bytes();
    let (mut depth, mut quote, mut start) = (0, None, 0);
    let mut i = 0;
    let mut wanted = None;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(_) if b == b'\\' => i += 1,
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None => match b {
                b'"' | b'\'' => quote = Some(b),
                b'{' | b'[' => {
                    depth += 1;
                    if depth == 1 {
                        start = i + 1;
                    }
                }
                b':' if depth == 1 && wanted.is_none() => {
                    let name = data[start..i].trim().trim_matches(|c| c == '"' || c == '\'');
                    wanted = Some(name == key);
                    start = i + 1;
                }
                b',' | b'}' | b']' => {
                    if depth == 1 {
                        if wanted == Some(true) {
                            return Some(data[start..i].trim());
                        }
                        (wanted, start) = (None, i + 1);
                    }
                    if b != b',' {
                        depth -= 1;
                    }
                }
                _ => {}
            },
        }
        i += 1;
    }
    None
}

/// Whether somebody made this item for show, or to be found by its name: those stay as they are.
pub fn for_show(data: &str) -> bool {
    let on = |key| field(data, key).is_some_and(|v| v != "0b" && v != "false");
    on("NoGravity")
        || on("Glowing")
        || on("CustomNameVisible")
        || field(data, "PickupDelay").is_some_and(|v| v.trim_end_matches('s') == "32767")
        || field(data, "Tags").is_some_and(|v| v != "[]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_found_whatever_is_in_them() {
        let d = r#"{Age:0s,Item:{count:3,id:"minecraft:stone",components:{"minecraft:custom_name":"a}\"b,Tags:["}},Tags:["x","y"],"PickupDelay":10s}"#;
        assert_eq!(field(d, "Item").unwrap(), r#"{count:3,id:"minecraft:stone",components:{"minecraft:custom_name":"a}\"b,Tags:["}}"#);
        assert_eq!((field(d, "Tags"), field(d, "PickupDelay"), field(d, "id")), (Some(r#"["x","y"]"#), Some("10s"), None));
        assert!(for_show(d));
        assert!(!for_show("{Age:0s,PickupDelay:10s,NoGravity:0b}"));
        assert!(for_show("{PickupDelay:32767s}") && for_show("{NoGravity:1b}"));
    }
}
