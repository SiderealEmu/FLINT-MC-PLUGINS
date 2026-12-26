# Farsight

See what is far away as near as you like.

- **A spyglass you can adjust**: look through it and sneak. Each time, it goes on to its next strength: 2, 4, 7 and 10
  times as near on Java, 6, 10, 15 and 20 on Bedrock, 10 being the game's own. It stays that way for this player until
  they change it, also after they leave.
- **A zoom without one**, in creative and spectator mode: sneak twice quickly while standing still. Each further sneak
  brings things nearer (2, 4, 8 times), and one more after the last ends it. `/zoom`, `/zoom 3` and `/zoom off` do the
  same. An owner can allow it in survival, too.

| | Java | Bedrock |
| --- | --- | --- |
| Zoom without a spyglass | up to 10 times | up to 2 times: the game draws no narrower view than 30 degrees |
| Spyglass | from 1.5 to 10 times | from 5.5 to 20 times |

## For server owners

`plugins/farsight/config.toml` has the strengths of both, and who may zoom without a spyglass: `"creative"` (the default),
`"everyone"` or `"nobody"`.

It needs a Flint with plugin API 0.132 or newer.

## How it works

Flint does the zooming (`Player::set_zoom` and `Player::set_spyglass`), with nothing to install on either edition.
Bedrock's spyglass is the exception: the game makes the angle of view narrower than it already is while somebody looks
through one, so the plugin gives them another angle meanwhile (`/camera ... fov_set`, 30 to 110 degrees, 60 being usual)
and looks every other tick whether they still do. Otherwise this plugin only says how near: `steps.rs` has the order of the strengths and what counts as sneaking twice, `config.rs` the settings, `lib.rs`
the rest. It hears clicks only when the item is a spyglass, and has nothing to do in a tick
while nobody looks through a Bedrock spyglass that was changed.

Known limits on Java: below 10 times, the mouse turns the view as fast as without a spyglass, and the picture of the spyglass is
missing in the hotbar while it is looked through. A game older than 1.21.5 keeps its usual spyglass.

On Bedrock the strengths are worked out for the usual angle of view of 60 degrees. Somebody who set another one in their game
has 10 times as their own angle gives it, and the others as said.

## Tests

`cargo test -p farsight`, and `tools/farsight_bot.py`, which plays a Java player with a spyglass and without;
`tools/farsight_bedrock.js` does the same for Bedrock. It has been looked at in the real Java game. On a Bedrock device it was
seen that the angle of view changes through the spyglass, but not yet how near each strength is: `testbench/farsight.toml`
asks for that.
