# Earshot (trial)

Sounds that know the walls around them: muffled behind stone, coming through the doorway, echoing in a
cave. **For now this is a trial**: two rooms to listen in, in the `Tests` item of [Test Bench](../testbench)
("Sounds: wall" and "Sounds: cave"). Nothing else on the server sounds different.

- `src/trace.rs` works out what reaches an ear: straight through the walls, the shortest way through the air,
  and what the walls give back (48 rays that bounce six times). `src/blocks.rs` says what each block does to sound.
- A Bedrock game can neither muffle nor echo a sound, so there is a recording for each: plain, muffled by wood,
  muffled by stone, and what a room and a cave give back. The server picks them and says how loud and from where.
- The recordings are made from the game's own by `tools/earshot_sounds.py`, which has to run before a build.
  They are Mojang's, so they are **not in the repository, and this plugin must not go into a release** as it is.

Tests: `cargo test -p earshot`; `tools/earshot_bedrock.js` plays both rooms as a Bedrock player, and
`tools/earshot_listen.py` mixes what it was sent into a clip.

## For the whole game (not begun)

- Flint has to hand the game's own sounds to the plugin before it sends them, and make the muffled and echoing
  recordings on the owner's server from what it fetches from Mojang, as it does for the sounds of blows.
- Bedrock's PlaySound also has a start delay, and running sounds can be faded or changed in volume and pitch
  (UpdateSound); Flint's plugin API has neither yet.
- Java players with the companion mod could get real filters and echo (OpenAL's effects) for every sound.
