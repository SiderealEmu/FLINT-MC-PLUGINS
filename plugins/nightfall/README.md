# Nightfall for Flint

No night is like the one before. Works for Java and Bedrock players; drop `nightfall.wasm` into the server's
`plugins/` folder and restart (it brings pictures).

- **Nights follow the moon.** Around a full moon the land lies in silver light. The fewer of it there is, the darker it
  gets, and without a moon one hardly sees one's hand. A little chance is in it too, for clear and hazy air.
- **A red moon** rises on about every second full moon, never in the first days of a world. Sky, light and fog turn red.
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

## On each edition

- **Java** (26.1 and newer): the light of the sky itself changes, with fog, sky, clouds and stars. Older versions have
  the stronger monsters, but the nights look as ever. With the companion mod's shaders on, those draw their own light and moon.
- **Bedrock** has no way to change the light from a server. There the fog does it: near and black in a dark night, red
  under a red moon, pale in a bright one. At a new moon it shows the thinnest crescent, since the red moon's picture has
  the new moon's place. All moons there are drawn by this plugin, as the game has them in one picture.

It needs plugin API 0.158.

## With other plugins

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
