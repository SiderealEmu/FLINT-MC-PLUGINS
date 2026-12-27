//! Titles that look like those of Biome Titles: small, high on the screen, and one after the
//! other. Each of these is false when that plugin does not run; then show the title yourself.

use flint_plugin::{Player, server};

fn ask(topic: &str, p: &Player, name: &str, line: &str) -> bool {
    let runs = server::plugins().iter().any(|p| p.id == "biometitles");
    if runs {
        server::publish(topic, &format!("{}|{}|{line}", p.id, name.replace('|', "/")));
    }
    runs
}

/// A name and a line of smaller text below it (may be empty), after what is on the screen now.
pub fn show(p: &Player, name: &str, line: &str) -> bool {
    ask("biometitles:title", p, name, line)
}

/// The same at once, in place of what is on the screen.
pub fn show_now(p: &Player, name: &str, line: &str) -> bool {
    ask("biometitles:title_now", p, name, line)
}
