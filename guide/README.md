# Guide for Flint

A menu of the server's plugins. Players read what each one adds and how to begin with it, and
open a spoiler section if they want to. Whoever runs the server switches plugins on and off
from the same menu, without the console. Java and Bedrock players use it alike, with nothing
to install.

Drop `guide.wasm` into the server's `plugins/` folder and restart.

## For players

`/guide` (or `/pl`) opens the list, and `/guide create` goes straight to one plugin. A plugin's
page says what it does, what it adds and how to begin. From there:

- **Commands** lists the ones that player may use.
- **Spoilers** holds what is more fun to find out alone, such as bosses and where things are.
  It asks first, then shows titles only, and each title opens by itself.

The first time someone joins, one line in the chat tells them about `/guide`.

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
| `welcome` | `true` | Tell new players about `/guide` |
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

[[spoilers]]
title = "The ruby dragon"
text = "It sleeps under the biggest ore."
```

All of it is optional. A plugin can also bring its page itself: publish the same text on the
topic `guide:page` when a message on `guide:pages?` asks for it, a moment after the start. The
file on the server wins over that.

## What it needs

A Flint server whose plugin API has `plugin-standings` (newer than 0.53).

## Testing

`cargo test -p guide` checks the pages and the menu. `tools/guide_bot.py` plays it on a running
server as a Java player and an operator, `tools/guide_bedrock.js` as a Bedrock player.
