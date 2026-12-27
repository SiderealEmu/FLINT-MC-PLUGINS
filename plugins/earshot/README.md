# Earshot

Sounds that know the walls around you. A zombie behind stone is faint, one round the corner is heard from the
corner, a hall gives an echo, and a blast far away rolls on. For every player on both editions, with nothing to
install. `/earshot` switches it off and on for oneself; the server remembers it.

- Flint hands over what players are about to hear once a tick (`on_sounds`, plugin API 0.130), and
  `src/engine.rs` answers. It reads the blocks round each listener once and again only where some changed, and
  does so much in a tick at most; what is not worked out yet is heard as the game has it.
- `src/trace.rs` works out what reaches an ear: straight through the walls, the shortest way through the air,
  and what the walls give back (48 rays that bounce six times). `src/blocks.rs` says what each block does to sound.
- A game without mods can neither muffle nor echo a sound. So a wall makes it softer, a way round moves it to the
  opening, and an echo is the same sound again, softer, later and from the walls. The hum of a cave and the rumble
  of a blast are recordings of our own, made from noise by `tools/earshot_hum.py`.
- What a player's own game makes by itself stays as it is: their steps, blocks that break, rain, caves and music, and
  on Java the blocks they place. Flint's guide has the list ("Changing what players hear").
- `/earshot wall`, `/earshot cave` and `/earshot stop` (operators) are two rooms to listen in, Normal and Realistic
  in turn, also in the `Tests` item of [Test Bench](../testbench).

Tests: `cargo test -p earshot`; `tools/earshot_bot.py` (Java) and `tools/earshot_bedrock.js` (Bedrock) on a real server.
