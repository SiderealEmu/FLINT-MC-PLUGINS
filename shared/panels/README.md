# Panels: screens of a plugin's own

A small library, no plugin. It draws a dark panel with a gold edge on Java and on Bedrock,
from one description: a title; up to twenty cards in four columns, wide buttons in two
(`Body::Wide`, for a menu), a list of rows, or words to read; four buttons below and five tabs at the side. It gives the game's own forms and chest
screens the same look. Every plugin here uses it, so that no screen looks like the game's plain
menu. Examples to read: `plugins/guide/src/screens.rs` (lists and texts), `plugins/skills/src/screens.rs` (cards),
`plugins/waystones/src/screens.rs` (long lists that change).

```rust
// content(): the font, the art and your own 16x16 icons go into the server's pack.
let content = panels::content(content, "skills", &[("mining", include_bytes!("..."))]);

// Showing one.
let mut panel = Panel::new("SKILLS", Body::Cards(cards));
panels.show(player, panel)?;   // `panels` is a Panels, kept by the plugin
```

Hand the plugin's `on_menu_click`, `on_menu_close` and `on_form_response` to `clicked`,
`closed` and `answered`: they say what was pressed (`Press`).

- A list of any length turns its own pages. Such a list has only the first two buttons below for
  itself. `show_at` opens it at the page a row is on.
- `Card::item` has Java show an item in the icon's place. Bedrock keeps the icon, or shows what
  `Card::picture` names: any picture in the packs, the game's own too.
- Icons every plugin may use are in `assets/icons`, named `flint_panels:<name>`.

For the game's own kinds of screens:

```rust
panels::show_form(player, &form)?;      // in place of player.show_form(&form)
panels::confirmed(&response)            // whether a Form::confirm shown so was answered with yes
panels::show_menu(player, &item_menu)?; // in place of player.show_menu(&item_menu)
panels::title(player, "Disposal", 4)    // the title for a chest screen opened another way
```

A Java player who did not take the pack gets a panel as a plain list of buttons, and forms and
chests as the game draws them (`drawn(player)` tells). On Bedrock a server is not told whether
the pack was taken.

## How it works

- **Java**: a chest menu of six rows. Its title is made of letters of our own font, and those
  letters are the panel, the cards and the words. The slots hold the icons and the tooltips. Words
  to read, and forms, are dialogs with the same letters in them.
- **Bedrock**: a form. `ui/server_form.json` in the pack draws forms whose title begins with
  `flint:` in our look and leaves all others to the game. `ui/chest_screen.json` (and
  `ui/pocket_containers.json` for phones) does the same for chest screens. `ui/ui_common.json` has the closing
  cross for phones.

## Moving pictures

`Body::Scene { name, words }` shows a looping animation with a few words below. A plugin hands its
own over with `panels::scenes(content, &[Scene { .. }])`; the Guide's tutorials are made this way
(`tools/gen_tutorials.py` draws them and writes all the files a `Scene` needs). Each game plays
them by itself: the server only sends the screen.

- **Java**: one item that is as wide as the panel (`oversized_in_gui`), with animated pictures.
- **Bedrock**: a picture with all steps in it, and the list of them in Aseprite's form, as the
  game's own tips have (`ui/game_tip_screen.json`). Not seen on a real device yet.

An animation is 288 by 144 dots. The words have three lines of about 38 small letters on Java.

## Limits

- Flint takes 256 characters for a menu title. Long second lines are cut to fit on Java, and
  the tooltip has them in full.
- All plugins bring the same files, which Flint accepts silently since FLINT-MC PR 67. An older
  server logs a warning for each.
- A pack has one each of `ui/server_form.json`, `ui/chest_screen.json`,
  `ui/pocket_containers.json` and `ui/ui_common.json`. No other plugin may bring its own.
- The Bedrock side is checked against the game's own files, not in the real game. The drawn forms
  work there. Item menus first came out as the game's plain chest: a condition does not see
  `$container_title`, only a copy of it made by the screen (`tools/gen_panel_screen.py`).
- The real Bedrock game does not open a chest screen while the chat is still closing, so one that
  a command opens needs a server with FLINT-MC PR 75. Forms, and so panels, open without it.

## Changing the looks

    tools/gen_panel_icons.py                     the icons of Skills
    tools/gen_panels.py <X11 misc fonts folder>  the art and the letters
    tools/gen_panel_screen.py                    the Bedrock screen
    tools/panel_preview.py <pack> <the game's ui folder> <form.json> <out.png>

The last one checks a form (as `tools/skills_bedrock.js` saves them) against the game's own
screen files and draws it. The letters come from the public domain X11 fonts; the art is ours.

`tools/panel_words.py` reads the drawn Java screens for the scripted players: what is on them,
what can be clicked, and a click on a name.
