# Powderkeg

Black-powder weapons for [Flint](https://github.com/SiderealEmu/FLINT-MC), for Java and Bedrock players alike: muskets and
pistols that load slowly and hit hard, cannons, mortars and rocket racks you aim by looking, things to throw, and powder kegs
with fuses.

## What it adds

- Seven hand guns: pistol, duck's foot pistol, musket, bayonet musket, rifle, blunderbuss and hand mortar.
- Guns to put down: cannon, mortar, swivel gun and a rack for nine rockets.
- Round shot, grape shot, shells and fire shot.
- Grenades, smoke bombs and fire pots.
- Powder kegs, and gunpowder poured out as a fuse.
- Six guns nobody can craft, in rare chests.

**Hand guns.** Hold use to load, hold it again to aim, and let go to fire.

**Cannons.** Use powder and shot on the cannon to load it. Use it with an empty hand to man it, look to aim, and attack or use to
fire; sneak to step away. Flint and steel, a linstock or redstone fire it too. It works the same aboard the ships of
[Tidewright](../tidewright) and [Skywright](../skywright).

The crews of [Broadside](../broadside) fight with these guns.

## For server owners

`/powderkeg` shows how it is used. `/powderkeg give <item> [count] [player]` and `/powderkeg reload` are for operators
(`powderkeg.admin`).

`plugins/powderkeg/config.toml` is written at the first start, with a comment on each line:

| Setting | Usual | What it does |
|---|---|---|
| `break_blocks` | `true` | Shots, rockets, grenades and kegs break blocks, bullets break glass |
| `fire` | `true` | Fire shot, fire pots and burning powder set things on fire |
| `players` | `true` | Bullets hurt other players. Explosions hurt everybody either way |
| `damage` | `1.0` | Multiplies what bullets and cannonballs do |
| `shake` | `true` | The view shakes beside a cannon that fires |
| `smoke` | `1.0` | How much smoke there is, 0 for none |
| `chests` | `1.0` | Multiplies how often chests hold guns and powder, from the next start |

Where [Homestead](../homestead) is installed, nothing breaks on land the player may not build on.

## Testing

`tools/powderkeg_bot.py` plays it with scripted Java players, `tools/powderkeg_bedrock.js` as a Bedrock player.
