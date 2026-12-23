# Horizons for Flint

Mountains on the horizon: Java players who have the
[Distant Horizons](https://modrinth.com/mod/distanthorizons) mod see the land far beyond the server's
view distance, two kilometres and more, with its forests, structures and seas. Nobody has to have been
there before. Players without the mod, and everybody on Bedrock, play as always.

Drop `horizons.wasm` into the server's `plugins/` folder and restart. It needs a Flint with plugin API
0.85 or newer. Players install the mod and join; there is nothing to set up.

`plugins/horizons/config.toml` says how far the land reaches (128 chunks) and how much each player may be
sent a second. Each doubling of the distance is four times the land.

`/horizons` (operators) tells how much has been sent to whom.

## How it works

The mod asks the server for the land around its player, square by square, the nearest first. This plugin
answers. The server looks at those chunks from afar (`server::look_from_afar`): what players built and
what was loaded before is as it is, the rest is only the surface, made from the seed with everything
other plugins do to the land. That happens on other cores and nothing of it is saved. The player's game
keeps what it got, so land is sent once.

`src/wire.rs` has the messages, `src/lod.rs` how a square is packed. Both are written from what the mod's
protocol 17 looks like (Distant Horizons 3.4); nothing of the mod is in here. A version of the mod
that speaks another protocol gets no land, and the server's log says so.

## What is not there yet

- What changes after a player got it stays as it was in their far view.
- Only the overworld is shown from afar.
- Blocks of other plugins look like stone from afar.
- Daybreak's shaders on Java hide the far land while they are on.
- The mod's own list says Minecraft 26.4 only (3.4.1): on 26.4.1 it needs a changed jar or a newer release.

Tests: `cargo test` in this folder, and `tools/horizons_bot.py` on a server.
