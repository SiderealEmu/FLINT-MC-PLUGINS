# Caldera

Volcanoes that sleep, and wake up. For Java and Bedrock players alike, with nothing to install.

- **Volcanoes** stand in new land: great ones about 100 blocks high, lesser ones of 56, and some that rise from
  the sea. Each has a crater with a lake of lava, a side where it is lower, and a name. A great one has a chamber below
  its crater, for those who find the way in.
- **First the ground trembles** for one or two minutes, with a rumble and steam. That is the time to leave.
- **Then it erupts, and grows.** At first a little smoke and a few drops of lava, then more and higher each time, for about a
  minute, until the great blast.
- **After the blast** a column of smoke, built of dark blocks, becomes a cloud over all the land around (some 200 blocks each way in a
  giant eruption). Clots of lava leap out of the crater and come down on its sides, lightning strikes in the smoke, ash falls, and
  burning rocks fly far and leave holes.
- **A rock as large as a house** shoots out with the blast, trails smoke, and crashes down 100 to 180 blocks away, where somebody can see
  it but not on anybody. It stays there in its hole, and there is ore in it. A giant eruption throws three.
- About one eruption in three is a giant one, with more of everything and lava that breaks out of the mountain's sides.
- **Lava comes down** over the lower side of the crater. It finds the valleys by itself, fills hollows until it runs over, goes
  round a hill or a wall that is too high for it, builds land out into the sea, and sets fire to trees and wooden houses.
- **After some seven minutes** it calms down. In the minutes after that the lava turns to basalt, blackstone and now and then ore. The land
  stays changed.

A volcano only wakes while somebody is near, about once in three hours of that, and sleeps two hours after it.
`/volcano` tells where those that were found are.

## For server owners

**An eruption destroys things: trees, land, and what people have built near a volcano.** To keep places whole:

- `/volcano protect <radius>` where you stand, or `spare` in the config. 64 blocks round the world's spawn are spared anyway.
- Or turn off what you do not want: `burn` (fire), `rocks_break` (holes, and the great rock that stays), `lava` (it stays in the crater), `erupts` (all of it).

| Command | What it does |
| --- | --- |
| `/volcano` | The volcanoes that were found, the nearest first (everybody) |
| `/volcano erupt [small\|giant]` | The nearest one erupts, after a quarter of a minute |
| `/volcano calm` | Ends it. The lava then grows cold |
| `/volcano raise [great\|lesser]` | A new volcano, some 150 blocks ahead of you. **It buries what stands there** |
| `/volcano protect <radius>`, `unprotect` | Keeps the place round you whole |
| `/volcano reload` | Reads the config again |

All but the first need `caldera.admin` (operators of level 2). `plugins/caldera/config.toml` also has how often, how long,
how much lava, how far, how strongly the ground shakes, and how many volcanoes new land gets.

Land that is there already gets no volcanoes by itself. It needs a Flint with plugin API 0.126 or newer.

## With other plugins

- **Wildlands, Pangaea**: volcanoes are most frequent in the volcanic biomes and on high land.
- **Tempest** makes the sky dark and the air thick where ash falls, on both editions, and its wind carries the smoke.
  Without it Bedrock players get a fog of ours, and there is always a light wind.
- **Maps** shows a volcano while it erupts.
- A plugin that wants its places spared publishes `caldera:spare` at its start and when asked with `caldera:spare?`: one line for each,
  `minecraft:overworld <x> <z> <radius>`. The next message takes the place of the last.
- `caldera:ash` tells where ash falls: a JSON list of `{"id","dimension","x","z","radius","strength","color"}`, empty when it is over. It
  comes when that changes, once a minute, and on `caldera:ask`.

## How it works

- `tools/caldera/gen.py` draws the volcanoes (all our own) as pieces of a jigsaw structure, and writes `data/` and `src/files.rs`.
  `tools/caldera/look.py` makes the blocks of the smoke and the sounds.
- `flow.rs`: lava always goes on at the lowest place it can reach. What it lays is still lava, set without waking the blocks
  around, so it costs little and stays where the plugin knows it.
- `land.rs` reads the land a chunk at a time and writes a beat's changes together.
- `smoke.rs`: the smoke is lumps of blocks, as over Saga's Hearth: a lump bursts into crumbs and is there again some blocks on.
  They are item displays that stand near the players and are drawn farther off, so that they are seen from 500 blocks away. Players
  who are close together share theirs, and those far from the crater get half of them, larger, that move half as often.
  What has been up for a while glides on instead. What is far off is drawn nearer and smaller, on the same line, so that the haze at the
  end of a player's view does not swallow the cloud.
- `flung.rs`: clots of lava and great rocks are models as well, that glide along an arc worked out when they start.
- `raise.rs`: a volcano raised by a command is read and cut up on another core and put into the world a few cubes at a time.
- `eruption.rs` is the course of one, `show.rs` what is seen and heard. Where lava lies is written down, so it grows cold after a
  restart too.

## Tests

`cargo test -p caldera`; `tools/caldera_bot.py` raises a volcano on a real server and lets it erupt;
`tools/caldera_bedrock.js` reads what a Bedrock game is told of it. It has been looked at in the real Java game, not yet on a Bedrock device.
