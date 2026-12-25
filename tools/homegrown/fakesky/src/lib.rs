//! A stand-in for the plugins that make seasons and weather, for tools/homegrown_bot.py: it says on
//! any topic what an operator types, so every season and storm comes when it is wanted.
//!
//!     cd tools/homegrown/fakesky && cargo build --release --target wasm32-wasip2
use flint_plugin::prelude::*;
struct Fake;
impl Plugin for Fake {
    fn enable() -> Result<Self, String> {
        Command::new("tell_plugins").usage("/tell_plugins <topic> <text>").register()?;
        Ok(Fake)
    }
    fn on_command(&mut self, _s: CommandSender, _c: String, a: Vec<String>) -> Outcome {
        server::publish(&a[0], &a[1..].join(" "));
        Outcome::Allow
    }
}
flint_plugin::export!(Fake);
