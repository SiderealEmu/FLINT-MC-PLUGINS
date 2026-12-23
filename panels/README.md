# Panels: screens of a plugin's own

A small library, no plugin. It draws a dark panel with a gold edge on Java and on Bedrock,
from one description: a title, up to twenty cards in four columns or a list of rows, four
buttons below and five tabs at the side. `skills/src/screens.rs` is the example to read.

```rust
// content(): the font, the art and your own 16x16 icons go into the server's pack.
let content = panels::content(content, "skills", &[("mining", include_bytes!("..."))]);

// Showing one.
let mut panel = Panel::new("SKILLS", Body::Cards(cards));
panels.show(player, panel)?;   // `panels` is a Panels, kept by the plugin
```

Hand the plugin's `on_menu_click`, `on_menu_close` and `on_form_response` to `clicked`,
`closed` and `answered`: they say what was pressed (`Press`). `drawn(player)` is false for a
Java player without the pack; show such a player something plain. On Bedrock a server is not
told whether the pack was taken, so give players a command for the plain way.

## How it works

- **Java**: a chest menu of six rows. Its title is made of letters of our own font, and those
  letters are the panel, the cards and the words. The slots hold the icons and the tooltips.
- **Bedrock**: a form. `ui/server_form.json` in the pack draws forms whose title begins with
  `flint:cards:` or `flint:rows:`, and leaves all others to the game.

## Limits

- Flint takes 256 characters for a menu title. Long second lines are cut to fit on Java, and
  the tooltip has them in full.
- When two plugins bring the same files Flint keeps the first and logs a warning for each
  other one, which fails the join test. Before a second plugin uses this, Flint has to accept
  identical files silently.
- A pack has one `ui/server_form.json`. No other plugin may bring its own.
- Nobody has seen the Bedrock side in the real game yet.

## Changing the looks

    tools/gen_panel_icons.py                     the icons of Skills
    tools/gen_panels.py <X11 misc fonts folder>  the art and the letters
    tools/gen_panel_screen.py                    the Bedrock screen
    tools/panel_preview.py <pack> <the game's ui folder> <form.json> <out.png>

The last one checks a form (as `tools/skills_bedrock.js` saves them) against the game's own
screen files and draws it. The letters come from the public domain X11 fonts; the art is ours.
