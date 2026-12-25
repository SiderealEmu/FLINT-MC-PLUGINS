//! How heavy a plugin is on a server, as a number from 1 to 10 for its owner. Each number is for
//! twice as much as the one before.
//!
//! `tools/perf.py ... impact <plugin>` measures it and writes it into `<plugin>/impact.txt`.
//! [`stated!`] puts that into the plugin's file, where Flint reads it (`/plugins <plugin>`,
//! `/plugins menu`). The Guide has all of them, for older Flints.
//!
//! (Flint's SDK has the same as `flint_plugin::impact!`, but only since its plugin API 0.126, and
//! these plugins are built for older versions, to run on more servers.)

/// `impact::stated!();` once in a plugin: what its `impact.txt` says goes into its file.
#[macro_export]
macro_rules! stated {
    () => {
        const _: () = {
            const TEXT: &[u8] = ::core::include_bytes!(::core::concat!(::core::env!("CARGO_MANIFEST_DIR"), "/impact.txt"));
            assert!($crate::level(TEXT) != 0, "impact.txt holds a number from 1 to 10");
            #[cfg(target_arch = "wasm32")]
            #[used]
            #[unsafe(link_section = "flint:impact")]
            static IMPACT: [u8; TEXT.len()] = *TEXT.first_chunk().unwrap();
        };
    };
}

/// The number, or 0 if it is none from 1 to 10.
pub const fn level(text: &[u8]) -> u8 {
    match text {
        [n @ b'1'..=b'9', b'\n'] => *n - b'0',
        [b'1', b'0', b'\n'] => 10,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_from_one_to_ten() {
        assert_eq!(["10\n", "1\n", "5\n", "0\n", "11\n", "5", "", "x\n", "5\nx"].map(|t| level(t.as_bytes())), [10, 1, 5, 0, 0, 0, 0, 0, 0]);
    }
}
