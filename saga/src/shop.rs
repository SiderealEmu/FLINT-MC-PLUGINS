//! What people sell. A line: `minecraft:bread 4 for minecraft:emerald 1 | quest`.

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub gives: (String, u32),
    pub wants: (String, u32),
    /// The quest that must be done first.
    pub after: String,
}

pub fn read(line: &str) -> Option<Offer> {
    let (what, after) = line.split_once('|').map_or((line, ""), |(a, b)| (a, b.trim()));
    let (gives, wants) = what.split_once(" for ")?;
    let stack = |s: &str| {
        let mut w = s.split_whitespace();
        let id = w.next().filter(|i| i.contains(':'))?.to_string();
        let n = w.next().map_or(Some(1), |n| n.parse().ok())?;
        (w.next().is_none() && (1..=64).contains(&n)).then_some((id, n))
    };
    Some(Offer { gives: stack(gives)?, wants: stack(wants)?, after: after.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_are_read() {
        let o = read("minecraft:bread 4 for minecraft:emerald | wake").unwrap();
        assert_eq!((o.gives, o.wants, o.after.as_str()), (("minecraft:bread".into(), 4), ("minecraft:emerald".into(), 1), "wake"));
        assert!(read("bread for emerald").is_none() && read("minecraft:bread 4").is_none());
    }
}
