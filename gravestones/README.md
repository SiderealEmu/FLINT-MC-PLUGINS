# Gravestones

Die, and a gravestone stands there with your name and how it happened. It keeps everything you carried, armour, off hand
and experience too, until you come for it.

- **Taking it back.** Hit or use your stone once, or sneak right beside it (the way to do it inside spawn protection, where
  the game tells plugins of no clicks). Everything goes to the slot it was in. If something else is there by now, it goes
  wherever there is room, and what has no room stays in the grave.
- **Yours alone.** Nobody else can open it, break it, blow it up or push it. Operators open any grave by sneaking and
  clicking. `others_after_minutes` opens graves to everybody after a while.
- **It never vanishes.** What is in a grave is in the plugin's database, not in the block. If the stone is lost, it is put
  up again as soon as its owner comes near.
- **It stands where you can get to it.** Whoever falls into the void finds it where they last stood on ground, whoever
  drowns at the surface, whoever burns in lava at its shore.
- **The way back.** The mark on the bar above the hotbar points to it, `/graves` says where it is, and with `maps` it is on the
  map, for its owner only.
- **Experience.** The stone keeps what the game would drop: 7 points a level, at most 100. `all_experience` keeps all.
- Six stones: plain, mossy (on moss, mud and podzol), sandstone, deepslate, Nether and End.

With the game rule `keepInventory` nobody loses anything, so no grave appears.

## Commands

| Command | What it does | Who |
|---|---|---|
| `/graves` | Where your graves are | everybody |
| `/graves of <player>` | Somebody's graves, and those opened in the last week | `gravestones.admin` |
| `/graves go <number>` | Takes you to one | `gravestones.admin` |
| `/graves restore <number>` | Closes one again that was opened in the last week, with all that was in it | `gravestones.admin` |
| `/graves remove <number>` | Takes one away with what is in it; for a week `restore` brings it back | `gravestones.admin` |
| `/graves reload` | Reads `config.toml` again | `gravestones.admin` |

Operators have `gravestones.admin`.

## With other plugins

`keep` in `config.toml` names items a player still has after dying (the menu of `guide`), and `leave` those that drop on the
ground as ever, since their own plugins look for them there (the memorial charm of `waystones`, the lantern and pages of
`saga`). Where graves stand is published on the topic `maps:marker`.

If the server is killed in the middle of its work, the database can be a few minutes ahead of the players' files, which
the game saves now and then. `/graves restore` helps whoever lost something that way.

## Tests

`cargo test -p gravestones`, and on a running server `tools/gravestones_bot.py` (Java) and `tools/gravestones_bedrock.js`.
