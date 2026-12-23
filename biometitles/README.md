# Biome Titles for Flint

Walk into a biome and its name shows on the screen, as the Traveler's Titles mod does it on
Java. It is written from scratch, runs on the server alone and works the same for Java and
Bedrock players.

Drop `biometitles.wasm` into the server's `plugins/` folder and restart.

The name stands in the upper part of the screen, below the boss bars, half as big as the game's
own titles, for six seconds.

- **The first time** you are in a biome "New biome" stands below its name, with a soft chime.
- **Another dimension** (the Nether, the End, a data pack's or a plugin's) shows its own name
  with the biome below it.

It waits until you have been in a biome for a moment, so a step over its edge or a river
you jump across says nothing. A biome you left less than two minutes ago is not named
again.

Biomes of data packs and other plugins work too: the name is made from the id
(`wildlands:maple_forest` is Maple Forest) and the colour from its words.

| Command | What it does |
|---|---|
| `/biometitles` | The biomes you have found |
| `/biometitles off`, `/biometitles on` | Stop the names for yourself, or bring them back |
| `/biometitles show <biome>` | See how a name looks (`biometitles.admin`) |
| `/biometitles reload` | Read the settings again (`biometitles.admin`) |

`plugins/biometitles/config.toml` explains every setting: only first visits, the waits, how long a title stays, sounds, biomes to skip, and other
names and colours.

## For other plugins

A plugin can say what its own biomes are called. When every plugin runs, this one publishes
`biometitles:ready`. Answer it with `biometitles:biome` and a line for each biome:

    id|name|colour code|a line about it

    emberdeep:ashfall|Ashfall|§7|Grey dunes under an endless fall of ash.

The colour and the last part may be left out. The last part is sent in the chat on the
first visit. A plugin that shows titles of its own for its biomes should not do so while
`biometitles` is among `server::plugins()`.

A plugin can also have its own titles shown here, in the same look and one after the other:
publish `biometitles:title` with `player id|name|line below`, or `biometitles:title_now` to
take the place of what is on the screen. The `titles` library in this repository does that, as
Landmarks, Emberdeep and Waystones do for places and bosses. They show the game's own titles
where this plugin does not run.

## How it gets there

The game's titles have one size and one place. Bedrock's are moved by a file of its interface in
the server's pack (`assets/hud_screen.json`), which goes for every title, `/title` too. On Java
the name is written in fonts of the plugin's own, whose letters stand far above their line
(`src/java.rs`). They hold the letters of western European languages; a name with others, and
players who refused the server's pack, get the smaller of the game's own letters in the middle.
The letters are those of the X11 font 6x10 (public domain), made by `tools/gen_title_font.py`.

The plugin only uses the title and the line below it: the bar above the hotbar and the boss
bars are free for others.
