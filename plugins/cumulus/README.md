# Cumulus

**A trial.** Clouds made of blocks in place of the game's flat ones, alike on Java and Bedrock, with nothing to install.

- The game's own clouds are gone: the server's packs leave their picture empty. (Daybreak, which has a picture of
  its own for them, leaves it out from the second start on. At the first the log has a line about it.)
- Clouds of six sizes drift with the wind. In rain there are more and they are grey, in a thunderstorm dark.
- Everybody on the server sees the same clouds at the same places.
- `/clouds off` takes them away for you alone, `/clouds on` brings them back. (Operators only, for now.)

## For server owners

`plugins/cumulus/config.toml`: how high clouds are, how far they are shown, how many there are, and the wind.

It needs a Flint with plugin API 0.113 or newer.

## How it works

- `shape.rs` heaps round puffs up, cuts them into cubes and puts those together to at most 256 boxes: one plugin model.
- `sky.rs` says which cloud stands where, by numbers that look like chance but come out the same every time.
- `plugin.rs` gives each player entities of their own for the clouds round them. They stand 64 blocks from the player, on the
  way to the cloud, and only what they draw is out where the cloud is (a display's translation), as neither game shows
  entities that are far away. The game glides them along by itself; they are told where to every half minute, on Bedrock every 5 to 7 seconds.

On Bedrock (seen on an Xbox, 0.1.0): an entity is as bright as the place IT stands in, wherever its model is drawn, so one that
stands in the ground makes a black cloud. It stands half a model (32 blocks) below its display. And the game leaves a model
out while the place round its entity is out of view: `"flint:reach"` in the model's JSON tells a newer Flint how large that place is.

## For other plugins

`cumulus:here` with `{"base":256,"storm":214.5}`, the height of the underside of fair weather's clouds and of a storm's, goes out at
the start and whenever somebody publishes `cumulus:ask`; `{"gone":true}` at the stop.

It hears `tempest:storms` and `tempest:wind`. With Tempest beside it, each of its storms has a closed cover of clouds that goes
along with it (`storms.rs`), as dark as the storm says and wider than the rain: square sheets that touch but never overlap (overlapping faces
flash), single clouds round them as a ragged rim, and towers on the dark ones. Storms near each other get heights of their own. Fair
weather's clouds go with Tempest's wind, and there are more or fewer of them as Tempest says. Without Tempest the game's own rain
and thunder bring the same cover everywhere.

Nothing comes or goes in the middle of the sky. A storm's clouds roll in together from beyond everybody's sight in the first minute
after it formed (Tempest's rain waits for them), and roll away with the wind when it dies. A fair cloud that is in sight stays;
how cloudy it is only decides about those that drift in.

## Limits

- Beyond the player's own view distance both games' fog takes a cloud's colour: on Java it stays as a pale shape
  in the haze. How it is on Bedrock is what the trial is to show.
- Java lights a cloud's underside and two of its sides darkly, as it does with every item, and a pack can't change that
  but with a shader.

## Tests

- Test Bench has three looks: "Block clouds", "How far clouds show" and "Storm cloud".
- `tools/cumulus_bedrock.js` reads what a Bedrock game is told. It has been looked at in the real Java game, not yet on a
  Bedrock device.
