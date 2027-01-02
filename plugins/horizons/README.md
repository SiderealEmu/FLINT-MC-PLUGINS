# Horizons for Flint

Mountains on the horizon: Java players who have the
[Distant Horizons](https://modrinth.com/mod/distanthorizons) mod see the land far beyond the server's
view distance, two kilometres and more, with its forests, structures and seas, in the overworld,
the Nether and the End. Nobody has to have been there before, and what somebody builds shows from afar
soon after. Players without the mod, and everybody on Bedrock, play as always.

Drop `horizons.wasm` into the server's `plugins/` folder and restart. It needs a Flint with plugin API
0.97 or newer. Players install the mod and join; there is nothing to set up.

`plugins/horizons/config.toml` says how far the land reaches (128 chunks) and how much each player may be
sent a second (8000 kB; a file written by an older version keeps its lower number until you raise it).
The farther away land is, the coarser it is made and sent, so twice the distance is far from four times the
work. How far they really look is up to the players: the
mod's own render distance is 256 chunks at first.

`/horizons` (operators) tells how much has been sent to whom.

## How it works

The mod asks the server for the land around its player, square by square, the nearest first. This plugin
answers: close by with every block, from 768 blocks away with one column for 2 by 2 blocks, and so on up
to 16 by 16. The server makes only the columns that show (`server::look_from_farther`): what players built
and what was loaded before is as it is, the rest is only the surface, made from the seed with everything
other plugins do to the land. A square of 8 by 8 blocks a column costs about 1/28 of what all its chunks
would. That happens on other cores and nothing of it is saved. The player's game
keeps what it got, so land is sent once.

The Nether and the End have no surface to stop at, since one sees them from inside and from below. There
the server makes the whole land, and what is hidden is what has ground on every side.

On four cores all the land within 128 chunks took 30 seconds in the overworld, 36 in the Nether and 15 in
the End.

Where a block changes, that square counts as changed once the building pauses (8 seconds, or after a
minute of building without end). Those who may have it are sent it anew, as soon as they are more than a
few chunks away from it. The times are saved, so who was away gets it on coming back
(`src/changes.rs`). A square that looks as before is not sent.

`src/wire.rs` has the messages, `src/lod.rs` how a square is packed. Both are written from what the mod's
protocol 17 looks like (Distant Horizons 3.4 and 3.5); nothing of the mod is in here. A version of the mod
that speaks another protocol gets no land, and the server's log says so.

## What is not there yet

- Dimensions of data packs and worlds that plugins made are not shown from afar, nor are flat worlds.
- Blocks of other plugins look like a plain block of about their colour from afar.
- Daybreak's shaders on Java need a companion mod from 0.24.0 on to show the far land (those from 0.22.0 to 0.23.1
  turn all shaders off as soon as Distant Horizons is there). Far land has shadows with it, and melts into the sky where the
  server's land ends, from the second start with both plugins on.
- A slow computer takes a while to unpack much land at once, so what somebody builds can show late there.
- On Minecraft 26.4.1 the mod has to be 3.5.0 or newer (and it needs Fabric API on Fabric).

Tests: `cargo test` in this folder, and `tools/horizons_bot.py` on a server.
