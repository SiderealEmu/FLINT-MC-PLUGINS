# Farsight

See what is far away as near as you like.

- **A spyglass you can adjust** (Java): look through it and sneak. Each time, it goes on to its next strength: 2, 4, 7
  and 10 times as near, 10 being the game's own. It stays that way for this player until they change it, also after
  they leave.
- **A zoom without one**, in creative and spectator mode: sneak twice quickly while standing still. Each further sneak
  brings things nearer (2, 4, 8 times), and one more after the last ends it. `/zoom`, `/zoom 3` and `/zoom off` do the
  same. An owner can allow it in survival, too.

| | Java | Bedrock |
| --- | --- | --- |
| Zoom without a spyglass | up to 10 times | up to 2 times: the game draws no narrower view than 30 degrees |
| Spyglass | the strengths above | its one usual strength |

## For server owners

`plugins/farsight/config.toml` has the strengths of both, and who may zoom without a spyglass: `"creative"` (the default),
`"everyone"` or `"nobody"`.

It needs a Flint with plugin API 0.127 or newer.

## How it works

Flint does the zooming (`Player::set_zoom` and `Player::set_spyglass`), with nothing to install on either edition. This
plugin only says how near: `steps.rs` has the order of the strengths and what counts as sneaking twice, `config.rs` the settings, `lib.rs`
the rest. It hears clicks only when the item is a spyglass, and has nothing to do in a tick.

Known limits on Java: below 10 times, the mouse turns the view as fast as without a spyglass, and the picture of the spyglass is
missing in the hotbar while it is looked through. A game older than 1.21.5 keeps its usual spyglass.

## Tests

`cargo test -p farsight`, and `tools/farsight_bot.py`, which plays a Java player with a spyglass and without. It has been
looked at in the real Java game, not yet on a Bedrock device.
