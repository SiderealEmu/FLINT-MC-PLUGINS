# Nightfall for Flint

No night is like the one before. Works for Java and Bedrock players; drop `nightfall.wasm` into the server's
`plugins/` folder and restart (it brings pictures).

- **Nights follow the moon.** Around a full moon the air is clear and one sees far, as in the game's own nights. The less
  of it there is, the nearer the darkness comes, and without a moon the land is black from some 50 blocks on. A little
  chance is in it too, for clear and hazy air.
- **A red moon** rises on about every second full moon, never in the first days of a world. The moon and the air turn red.
  There are more monsters (120 around a player instead of 70), with half as much health again, blows a third harder and
  a quicker step. Beaten, they leave twice the experience and often one more of what they drop. One can't sleep through it.

Caves and houses are as they always were. Which nights are red follows from the world's seed, so a restart changes
nothing. `plugins/nightfall/config.toml` has the settings.

| Command | What it does |
|---|---|
| `/nightfall` | What kind of night it is, and when the moon is full |
| `/nightfall next` | When the next red moon rises (`nightfall.admin`) |
| `/nightfall red`, `bright`, `dark`, `plain` | Makes tonight that, until sunrise (`nightfall.admin`) |
| `/nightfall auto` | Back to what the moon says (`nightfall.admin`) |

## The same for both editions

Nobody sees better at night for playing the other edition. A server can't change the light on Bedrock, so no night
changes how bright the ground is, on Java neither: what differs is how far one sees, with the same distances for both
(a test compares them). What stays different:

- **Java** (26.1 and newer): under a red moon the ground and the sky turn red as well, no brighter than on other nights.
- **Bedrock**: the ground keeps its colour. The game darkens every fog at night, so the red one is a very dark red.
  At a new moon it shows the thinnest crescent, since the red moon's picture has the new moon's place. All moons there
  are drawn by this plugin, as the game has them in one picture.
- **Older Java versions** can't be sent this fog: dark nights look like any other to them.
- **Shaders on Java, Vibrant Visuals on Bedrock** draw light of their own, and may treat fog their own way.
- The brightness setting of each game is the player's, as ever.

It needs plugin API 0.158.

## With other plugins

- **Unique Mobs**: its spiders, creepers, grave crawlers and rattlers are stronger under a red moon, as the game's own are.
- **Saga**: who has only begun the story meets hardly more monsters than on other nights there, and may sleep.
- **Unique Mobs**: mini-bosses and special creatures come more often under a red moon.
- **Mobwright**: `time = "red"` in a mob's `spawns` brings it under a red moon only.
- **Tempest**: a storm's fog goes before the night's.

`nightfall:now` is published when the night changes and on `nightfall:ask`:
`{"now":"red","tonight":"red","day":16}`, with `red`, `bright`, `dark` or `plain`, and `day` for `now` while the sun is up;
`{"gone":true}` when the plugin stops. `nightfall:red` says how much more dangerous it is, in percent (`150`, or nothing):
the library `peril` reads it (`hear_red`).

## Tests

`tools/nightfall_bot.py` (Java) and `tools/nightfall_bedrock.js`. The pictures are drawn by `tools/gen_nightfall.py`.
