# Mobwright for Flint

Make mobs and bosses of your own, without writing code: on a screen in the game, or in a file for each. Java and
Bedrock players see and fight the same, with nothing to install.

It works beside Unique Mobs, which brings finished monsters; here you make your own.

## In the game

`/mobwright` (or `/mw`) opens the workshop. Pick a mob and change its strengths, gear, drops, abilities, phases and
where it turns up, then call one. Every change goes straight into its file, and your own notes there stay.

| Command | What it does |
|---|---|
| `/mobwright` | The workshop |
| `/mobwright call <mob> [how many, or x y z]` | One comes a few steps ahead of you, or at a place |
| `/mobwright egg <mob>` | A spawn egg of it. It works on a spawner and in a dispenser too |
| `/mobwright place <mob> [seconds] [at most]` | It lives where you stand, and comes back so long after it was beaten |
| `/mobwright places`, `unplace <number>` | The places, and away with one |
| `/mobwright list`, `clear [mob]` | Those near players, and away with them |
| `/mobwright reload` | Reads the files again. Mistakes are told with their line |

All of it needs the permission `mobwright.admin`, which operators of level 2 have.

Three examples come with it. None of them turns up by itself: the lines for that are there, switched off.

- `frostking`: a boss with a skin of his own, in three phases.
- `slaghulk`: a brute with its own shape and movements.
- `bandit`: one of the game's own mobs with other gear and two tricks.

## A mob's file

`plugins/mobwright/mobs/<id>.toml`. Nothing in it is needed; what is not said is as the game has it.

```toml
name = "§6Pit Lord"
kind = "husk"          # what is under it: any mob
boss = true
health = 200
[[abilities]]
do = "slam"
every = 8
```

| Line | Meaning |
|---|---|
| `name`, `kind` | Its name (with colours, `§c`), and the mob that is under it |
| `health`, `damage`, `armor`, `sight` | 20 is a player's health; 2 damage is a heart, and a weapon in its hand adds to it. Health up to 100,000 |
| `speed`, `size` | Times the usual |
| `steady` | 0 to 1: how little blows push it |
| `attributes` | Any other attribute: `attributes = { jump_strength = 0.8 }` |
| `skin`, `slim` | A player's skin, a PNG in `looks/`; `slim = true` for thin arms |
| `shape`, `texture`, `animations`, `head` | Or a shape from Blockbench ("Bedrock Entity"), with its picture, movements, and the bone that looks at people. Movements called `idle`, `walk`, `attack`, `hurt` and `death` play by themselves |
| `boss`, `bar` | A bar once it is seen. A boss stays, and is whole again when all have left it (`stays`, `recovers` say otherwise). `red`, `purple`, `blue`, `green`, `yellow`, `pink` or `white` |
| `baby`, `glows`, `silent`, `show_name`, `burns` | `true` or `false` |
| `fights` | Whom it fights, if not whom its kind does: `["players"]`, `["zombie", "skeleton"]` |
| `arrives`, `falls` | Told to those near when it comes, and to all when it is beaten: `{mob}`, `{player}`, `{players}` |
| `experience`, `usual_drops` | What it gives, and whether it also drops what its kind drops |
| `[gear]` | `hand`, `off`, `head`, `chest`, `legs`, `feet`, and the `chance` that each is left behind |
| `[[drops]]` | `item`, `min`, `max`, `chance`, and `each = true` for one for everybody who helped |
| `[[phases]]` | From `below` so many percent of its health on: `say`, `damage`, `speed` and `size` (times the first), `bar` |
| `[[spawns]]` | It takes the place of some of the game's: `instead_of`, `chance`, `biomes`, `dimension`, `time` (`day`, `night`, or `red`: only under a red moon of the plugin `nightfall`), `min_y`, `max_y`, `away` from the spawn, `most` near one another |

An item is `"iron_sword"`, or `{ item = "iron_sword", name = "...", lore = ["..."], enchants = { sharpness = 2 }, components = '{...}' }`.
Items of other plugins work too. A mob with a skin or shape of its own shows it after the server's next start, and its
file's name has 11 letters at most. Until then it looks like its `kind`.

## Abilities

Each `[[abilities]]` has `do`, and says when: `when = "every"` (the usual: again and again in a fight, `every` so many
seconds), `"hit"`, `"hurt"`, `"once"`, `"spawn"` or `"death"`. `chance`, `below` and `above` (percent of its health),
`within` and `beyond` (blocks to its target) narrow it down. `then` is a list of what follows, each with `after`
seconds.

In brackets is what counts when nothing is said.

| `do` | What it does | What it takes |
|---|---|---|
| `leap` | Jumps at its target | `power` 0.5 to 3 (1.2) |
| `charge` | Rushes ahead and knocks over who stands there | `amount` 0 to 40 (8), `warn` 0 to 4 (0.8) |
| `slam` | Hits the ground: a ring shows how far it reaches | `amount` 0 to 60 (8), `radius` 2 to 16 (5), `lift` 0 to 2 (0.7), `warn` 0 to 5 (1.2) |
| `fireball` | Throws fire | `count` 1 to 9 (1), `speed` 0.2 to 3 (0.9), `what` (small_fireball) |
| `arrows` | Shoots several arrows at once | `count` 1 to 15 (5), `amount` 0 to 30 (4) |
| `frost` | Cold bursts out of it, hurts and slows | `amount` 0 to 40 (3), `radius` 2 to 16 (5), `seconds` 1 to 30 (5), `warn` 0 to 5 (1) |
| `flames` | Fire bursts out of it and sets players alight | `amount` 0 to 40 (3), `radius` 2 to 16 (5), `seconds` 1 to 30 (5), `warn` 0 to 5 (1) |
| `cloud` | Leaves a cloud under its target's feet | `effect` (poison), `level` 1 to 5 (1), `radius` 1 to 8 (3), `seconds` 1 to 30 (6) |
| `lightning` | Strikes where players stand. Burns nothing | `amount` 0 to 40 (6), `count` 1 to 10 (1), `warn` 0 to 5 (1.3) |
| `meteors` | Blasts rain down around it. They break nothing | `count` 1 to 16 (6), `amount` 0 to 40 (8), `radius` 4 to 24 (12), `warn` 0.5 to 5 (1.6) |
| `beam` | A line shows where it aims, then all who stand there are hit | `amount` 0 to 60 (9), `length` 4 to 32 (18), `warn` 0.2 to 5 (1) |
| `pull` | Drags everybody near to itself | `power` 0.2 to 3 (1), `radius` 3 to 32 (16) |
| `push` | Throws everybody near away from itself | `power` 0.2 to 3 (1.2), `radius` 2 to 16 (5) |
| `blink` | Is behind its target all of a sudden |  |
| `summon` | Calls others to help: the game's mobs or yours | `mob` (zombie), `count` 1 to 10 (2), `most` 1 to 24 (4) |
| `heal` | Gets some of its health back | `percent` 1 to 100 (10) |
| `shield` | Is hurt less for a while, or not at all | `seconds` 1 to 30 (4), `percent` 10 to 100 (100) |
| `rage` | Is faster and stronger for a while | `seconds` 1 to 60 (8), `level` 1 to 4 (1) |
| `effect` | Gives an effect to its target, to all near, or to itself | `effect` (slowness), `who` (target), `level` 1 to 5 (1), `seconds` 1 to 60 (5), `radius` 2 to 32 (8) |
| `say` | Says something to all near | `text`, `radius` 4 to 128 (32) |
| `title` | Large words on the screens of all near | `text`, `radius` 4 to 128 (32) |
| `sound` | Makes a sound | `sound` (entity.ravager.roar), `volume` 0.1 to 4 (1), `pitch` 0.5 to 2 (1) |
| `particles` | Something flies around it | `particle` (soul_fire_flame), `count` 1 to 200 (30) |
| `animation` | Plays a movement of its own shape | `movement` |
| `command` | The server runs a command. Only in the file | `line` |

Blasts and lightning break and burn nothing. In a command, `{player}` is its target and `{at}` its place; it runs with
the server's rights, so it can only be written in the file.

## For other plugins

- `server::ask("mobwright", "call", "<mob> <dimension> <x> <y> <z>")` brings one; the answer is its UUID. `"mobs"` lists the ids.
- The topic `mobwright:beaten` says `<mob> <dimension> <x> <y> <z> <player's UUID>`.
- Each has the tag `mobwright.<id>`, for commands and data packs: `@e[tag=mobwright.frostking]`. `/summon` with that tag makes one too.
- With Saga, those that turn up by themselves are fewer at the start of the story (the crate `peril`).

## Limits

- A mob's own look needs a start of the server, as players get it with the server's pack.
- What is under a mob decides how it moves: a `kind` that flies flies, and one that burns in daylight does, unless `burns = false`.
- An ability needs a target. A peaceful `kind` has none until somebody hurts it.

## Testing

`cargo test -p mobwright`; `tools/mobwright_bot.py` (Java) and `tools/mobwright_bedrock.js` on a running server.
`tools/gen_mobwright.py` draws the examples.
