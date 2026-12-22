# Biome Titles for Flint

Walk into a biome and its name shows on the screen, as the Traveler's Titles mod does it on
Java. It is written from scratch, runs on the server alone and works the same for Java and
Bedrock players.

Drop `biometitles.wasm` into the server's `plugins/` folder and restart.

- **The first time** you are in a biome its name comes in big letters, with a soft chime.
- **After that** it comes in smaller letters, below the middle of the screen.
- **Another dimension** (the Nether, the End, a data pack's or a plugin's) shows its own name
  with the biome below it.

It waits until you have been in a biome for a moment, so a step over its edge or a river
you jump across says nothing. A biome you left less than two minutes ago is not named
again. A name too long for the big letters, which Java would cut off at the sides, always
gets the smaller ones.

Biomes of data packs and other plugins work too: the name is made from the id
(`wildlands:maple_forest` is Maple Forest) and the colour from its words.

| Command | What it does |
|---|---|
| `/biometitles` | The biomes you have found |
| `/biometitles off`, `/biometitles on` | Stop the names for yourself, or bring them back |
| `/biometitles show <biome>` | See how a name looks (`biometitles.admin`) |
| `/biometitles reload` | Read the settings again (`biometitles.admin`) |

`plugins/biometitles/config.toml` explains every setting: which visits get the big letters,
only first visits, the waits, how long a title stays, sounds, biomes to skip, and other
names and colours.

## For other plugins

A plugin can say what its own biomes are called. When every plugin runs, this one publishes
`biometitles:ready`. Answer it with `biometitles:biome` and a line for each biome:

    id|name|colour code|a line about it

    emberdeep:ashfall|Ashfall|§7|Grey dunes under an endless fall of ash.

The colour and the last part may be left out. The last part is sent in the chat on the
first visit. A plugin that shows titles of its own for its biomes should not do so while
`biometitles` is among `server::plugins()`.

The plugin only uses the title and the line below it: the bar above the hotbar and the boss
bars are free for others.
