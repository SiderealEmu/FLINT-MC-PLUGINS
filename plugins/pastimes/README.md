# Pastimes for Flint

Small things to do with the world that is there already. They work alike on Java and Bedrock, with
nothing to install, and mostly with an empty hand.

| What | How |
|---|---|
| Sit on stairs, slabs, lying logs, stumps, carpets and hay | Click it; a sword, pickaxe or shovel in hand is fine too. Jump or sneak to get up; you stand where you stood before |
| Sit on the ground | Sneak, look at your feet, click, let go of sneak. Or `/sit` |
| Warm up | Sit within four blocks of a burning campfire: half a heart every four seconds, and frost thaws |
| Stir a fire | Click a burning campfire with a stick |
| Pet an animal | Sneak and click it. (Not horses: the same click opens their bags) |
| High five | Click another player, and have them click you |
| Knock | Hit a door (survival and adventure) |
| Double doors | Open one half, the other follows. For anything in hand |
| Harvest | Click a ripe crop, also with a hoe. It is planted again for one of its seeds |
| Leaf through books | Click a bookshelf |

Seats look at a campfire if one is near, else at whoever clicks. A row of stairs that goes up is a staircase or a roof
and no chair, a field of slabs or carpets is a floor, a cloth on a fence post is a table, and a log that stands
on a log is a tree.

`/sit off` keeps clicks from sitting you down, `/sit on` brings it back.

Every one of these can be switched off in `plugins/pastimes/config.toml`, and `sit_also` and `sit_never` name blocks
to add to the seats or take from them. Harvesting breaks the crop as the player would, so plugins that guard land
or count harvests are asked. Within the server's spawn protection only operators can click blocks, so only they can
sit there (`spawn_protection` in `flint.toml`).

People sit on an empty text display that is never saved. Who leaves the server while sitting comes back standing
where they stood.

## Testing

`cargo test -p pastimes` for what is a seat; `tools/pastimes_bot.py` (two Java players) and
`tools/pastimes_bedrock.js` (two Bedrock players) on a running server with `spawn_protection = 0`. The Test Bench has
"Pastimes: seats" for a look on a real device.
