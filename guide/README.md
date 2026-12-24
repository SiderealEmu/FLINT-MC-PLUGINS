# Guide for Flint

The server's main menu, and a guide to its plugins. One item, or a key on Java, opens skills, the
map, waystones and all else the plugins can show, without a command. Players read what each one adds and how to begin with it, and
open a spoiler section if they want to. Whoever runs the server switches plugins on and off
from the same menu, without the console. Java and Bedrock players use it alike, with nothing
to install.

Drop `guide.wasm` into the server's `plugins/` folder and restart.

## The main menu

It has a button for each thing the plugins can show, and only what the player may use. A new
player gets the **Menu** item once: hold it and use it. Dropping it puts it away, `/menu item`
brings it back, and nobody loses it by dying. Besides that there are:

- **Java: the G key** ("Quick Actions" in the game's controls) and a button in the Escape menu. The
  game shows these as a plain list of its own. It knows since the last start of the server which
  buttons there are, so a new plugin's come with the second start.
- **Bedrock: an emote**, with the plugin [`emotes`](../emotes). Any emote does it. Whoever wants to emote without the
  menu types `/menu emote off`, or presses the button on the *Shortcuts* page.
- **`/menu`**, on both editions.

## The guide to the plugins

`/guide` (or `/pl`) opens the list, and `/guide create` goes straight to one plugin. A plugin's
page says what it does, what it adds and how to begin. From there:

- **Commands** lists the ones that player may use.
- **Spoilers** holds what is more fun to find out alone, such as bosses and where things are.
  It asks first, then shows titles only, and each title opens by itself.

The first time someone joins, one line in the chat tells them about the menu.

## Tutorials

`/tutorial`, or the button in the main menu or on a plugin's page, shows how things work in
moving pictures: a lesson has one to four steps, each a looping animation and two or three short
lines. `/tutorial create` lists the lessons of one plugin, and with an item in the hand
`/tutorial` opens the lesson about it.

To add one:

1. Write the scenes in `tools/tutorials/<plugin>.py`: a function that puts blocks, models and
   people in place for a time between 0 and 1. `python3 tools/gen_tutorials.py --look <folder> <name>`
   draws one as a GIF to look at, without `--look` it goes into `assets/tutorials`. The game's own
   pictures come from its Java client (`VANILLA_ASSETS`).
2. Write the words in `data/tutorials/<plugin>.toml`, and add the plugin to `bundled!` in
   `src/tutorials.rs`. The tests say when a text is too long for the screen.

What moves costs: every picture of a moving part is in the players' download, and on Java in the
graphics card's memory. So let the ground and the water lie still.

## Advancements

`/advancements`, or the button in the main menu, shows what there is to achieve: a tab for each
plugin and those of the game, with how far the player is. It shows as much as Java's own screen
(the L key) does. Bedrock has no such screen for what a server adds, and shows nothing when a
player gets one, so the Guide also tells Bedrock players at the top of the screen.

## For whoever runs the server

Operators of level 4 (or anyone with the permission `guide.manage`) also see plugins that are
switched off or do not run, and why.

- **Switch on / Switch off** on a plugin's page. It says first which other plugins stop with it.
- **Manage plugins** has everything that needs a look, and **Reload all plugins** for new files
  or changed settings. *What would a reload change?* and *What have plugins blocked?* answer in
  the chat, as `/plugins check` and `/plugins stopped` do. They are for level 4 only.

A switch reloads all plugins, as `/plugins off` does. The game goes on meanwhile, and the menu
comes back by itself. What a plugin adds to the game (items, blocks, land) changes with the
next restart of the server.

If you switch the Guide itself off, `/plugins on guide` brings it back.

| Permission | Who has it | What it allows |
|---|---|---|
| `guide.use` | everyone | Opening the menu |
| `guide.manage` | operators, level 4 | Switching and reloading plugins in it |

## Settings

`plugins/guide/config.toml`, read when the plugins start:

| Setting | Default | What it does |
|---|---|---|
| `welcome` | `true` | Tell new players about the menu |
| `item` | `true` | Give every player the Menu item once |
| `g_key` | `true` | Java's G key and Escape menu list what the plugins show (from the next start on) |
| `emote` | `true` | On Bedrock, an emote opens the main menu, if the plugin [`emotes`](../emotes) is there |
| `toasts` | `true` | Tell Bedrock players at the top of the screen when they get an advancement of a plugin |
| `spoilers` | `true` | Show the spoiler sections at all |
| `hidden` | `[]` | Ids of plugins players do not see in the list |

## Pages

The plugins in this repository have pages here (`data/pages/`). Any other plugin shows its
description and its commands. To write or change a page, put a file
`plugins/guide/pages/<plugin id>.toml` on the server and reload:

```toml
name = "Ruby Gems"
summary = "Rubies and what to make of them"      # one short line for the list
about = "Rubies grow deep down in the mountains."
adds = ["Ruby ore", "Ruby tools"]
start = "Mine below y 16 with an iron pickaxe."
owner = "Without it, ruby blocks turn to bedrock until it is back."   # shown before switching off

[[open]]                       # a button in the main menu, as many as you like
name = "Ruby shop"             # up to 11 letters stay whole
about = "Buy and sell rubies"
command = "rubies shop"        # one of the plugin's own commands
icon = "flint_panels:star"     # may be left out

[[spoilers]]
title = "The ruby dragon"
text = "It sleeps under the biggest ore."
```

All of it is optional. A plugin can also bring its page itself: publish the same text on the
topic `guide:page` when a message on `guide:pages?` asks for it, a moment after the start. The
file on the server wins over that.

## What it needs

A Flint server with plugin API 0.67, like the other plugins here.

## Testing

`cargo test -p guide` checks the pages and the menu. `tools/guide_bot.py` plays it on a running
server as a Java player and an operator, `tools/guide_bedrock.js` as a Bedrock player.
`tools/menu_bot.py` goes through the main menu with all plugins there.
`tools/advancements_bot.py` and `tools/advancements_bedrock.js` test the advancements and their screen.
