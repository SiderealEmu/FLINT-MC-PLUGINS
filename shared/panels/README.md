# Panels: screens of a plugin's own

A small library, no plugin. A plugin says what is on a screen, and the library draws it on Java and
on Bedrock in the plugin's own look: the Compendium is an open book, the tutorials are a blackboard,
the Waystones a carved stone. No screen of ours is a chest with buttons in it. Examples to read:
`plugins/guide/src/screens.rs` (lists, texts, lessons), `plugins/skills/src/screens.rs` (cards),
`plugins/waystones/src/screens.rs` (a dial, long lists that change).

```rust
// content(): the look, the letters and your own 16x16 icons go into the server's pack.
let content = panels::content(content, "skills", &[("mining", include_bytes!("..."))], &looks::STARS);

// Showing one.
let mut panel = Panel::new("Skills", Body::Cards(cards));
panels.show(player, panel)?;   // `panels` is a Panels, kept by the plugin
```

Hand the plugin's `on_form_response` to `answered`: it says what was pressed (`Press`).

- What is on a screen (`Body`): up to twenty `Cards` in four columns; `Wide` buttons in two, for a
  menu; a list of `Rows`; a `Text`; a `Scene` that moves; a `Dial` of places; a `Book`. Four
  buttons are below and five tabs at the side.
- **Looks** are in `src/looks.rs`. Pick the one that fits what the screen is, or draw one
  (`tools/gen_looks.py`). `also` adds a second look to a plugin; `Panel::look` picks it for a screen.
- A list of any length turns its own pages. Such a list has only the first two buttons below for
  itself. `show_at` opens it at the page a row is on.
- `Card::item` shows an item in the icon's place on Java. Bedrock keeps the icon, or shows what
  `Card::picture` names: any picture in the packs, the game's own too.
- `Card::about` is what the mouse shows on Java. Bedrock lists show its first line below the name.
- Icons every plugin may use are in `assets/icons`, named `flint_panels:<name>`. A new icon needs
  something painted in its last column, or Java moves what is behind it: run `tools/icon_edges.py`.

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

- **Java**: a dialog. Its text is letters of our own fonts, and those letters are the picture
  behind, the boxes and the words; letters that show nothing move the pen, so everything can stand
  anywhere. What can be clicked is a stretch of such letters. Items lie over the text on Flint's
  item boards. Needs Flint's plugin API 0.156 (drawn forms).
- **Bedrock**: a form. `ui/server_form.json` in the pack draws forms whose title begins with
  `flint:` with a button for every place on the screen, in the same places as on Java.
  (`tools/panel_layout.py` says what is where for both.) `ui/chest_screen.json` (and
  `ui/pocket_containers.json` for phones) does the same for chest screens. `ui/ui_common.json` has the closing
  cross for phones.
  What the pointer is on, or a controller's choice, has a thick white frame between dark lines
  (`pointed_at` in `tools/gen_panel_screen.py`): with a faint tint in its place, a player on an Xbox
  pressed the cross and took it for the button below. A controller is asked not to begin on the cross.

## Moving pictures

`Body::Scene { name, words, lessons, step }` shows a looping animation with the lessons and their steps beside it and a few words below. A plugin hands its
own over with `panels::scenes(content, &[Scene { .. }])`; the Guide's tutorials are made this way
(`tools/gen_tutorials.py` draws them and writes all the files a `Scene` needs). Each game plays
them by itself: the server only sends the screen.

- **Java**: one item that is as wide as the picture (`oversized_in_gui`), with animated pictures.
- **Bedrock**: a picture with all steps in it, and the list of them in Aseprite's form, as the
  game's own tips have (`ui/game_tip_screen.json`). Not seen on a real device yet.

An animation is 288 by 144 dots. It is shown smaller, beside the list of lessons.

## Limits

- What is too wide is cut, and shown whole under the mouse (Java).
- A line of a Java screen may not get wider than the dialog, also not on the pen's way: the game would
  break it. So 8 are free on each side. And the game looks for what is under the mouse only between
  the first and the last letter with a picture in a line: each line with something to click has a
  letter that nobody sees, as wide as the screen.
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
    tools/gen_looks.py                           the looks
    tools/panel_layout.py                        what is where, for both editions
    tools/gen_panels.py <X11 misc fonts folder>  what all screens share, and the letters
    tools/gen_panel_screen.py                    the Bedrock screen
    tools/panel_preview.py <pack> <the game's ui folder> <form.json> <out.png>

The last one checks a form (as `tools/skills_bedrock.js` saves them) against the game's own
screen files and draws it. The letters come from the public domain X11 fonts; the art is ours.

`tools/panel_words.py` reads the drawn Java screens for the scripted players: what is on them,
what can be clicked, and a click on a name.
