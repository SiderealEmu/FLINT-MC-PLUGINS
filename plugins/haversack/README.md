# Haversack

Backpacks that everybody sees on your back.

| Backpack | Slots | Upgrades | Made from |
|---|---|---|---|
| Leather | 18 | 1 | leather, string, a chest |
| Iron | 27 | 2 | the leather one, iron ingots, leather |
| Diamond | 36 | 3 | the iron one, diamonds, leather |
| Netherite | 45 | 4 | the diamond one at a smithing table |

Use a backpack to put it on. It takes no armor slot. Stand still and sneak twice to open it, or type `/backpack`; sneak and
use one in your hand to look inside. Buttons below the slots sort it, open its upgrades and take it off. A dye in the upgrades' screen
colors it.

| Upgrade | What it does |
|---|---|
| Magnet | Pulls dropped items toward you, except while you sneak |
| Collector's Pouch | What you pick up goes into the pack if it holds some of it already |
| Quick Strap | Refills your hand from the pack when a stack or a tool is used up |
| Lunch Box | Feeds you from the pack |
| Folding Workbench | A crafting table in the pack |

## Nothing is lost or doubled

- What is in a pack is not in the item: the item has a number, and Flint keeps the things in a stash under it, saved in the same
  moment as the players. A copy of a pack (creative mode) opens the same things, not a second set.
- A worn pack is in a stash of its player's. It moves between there and the inventory within one tick.
- Packs, and boxes with one inside, do not go into packs. They come straight back.
- On death a worn pack goes where the other things go, so Gravestones buries it with them. It stays on its wearer with
  `keep_inventory`, with `keep_on_death`, and in the void. On the ground it does not vanish after five minutes, and nothing but
  the void destroys it.
- `/backpack list <player>` names the packs somebody last used, and `/backpack restore <number> [player]` makes an item that opens one again.

**After a hard crash** (power cut, killed process), what somebody did since the last save (at most five minutes) can be half undone, if
another player left in between: Flint then writes the stashes, but not the land. A normal stop or restart is always safe.

- Between a player and their pack nothing is doubled or lost from Flint 17f2d336 on (4a814812 had this only for things moved by hand).
- Between a pack and the land it still can be, and the plugin can't prevent it: what the magnet and the pouch had just put into the pack
  may lie on the ground again as well, and a pack that somebody had just dropped by dying may be gone. What was in that pack is not:
  `/backpack restore <number> <player>` brings it back.

`tools/haversack_crash.py` tries it all. Its last two ways fail until Flint writes only the stashes that the one who left had to do with.

## For operators

`/backpack give <item> [player]`, `fit <upgrade>` (into the one you wear), `list`, `restore` and `reload` need the permission `haversack.admin` (operators have it).
`plugins/haversack/config.toml` has the settings.

## Working on it

`tools/gen_haversack.py` draws everything. A worn pack is three models: the cloth in one of 17 colors, the frame of its tier, and the straps
(`Player::wear_model`, plugin API 0.162). The tests are in `tests`:

    flint --test-plugin target/wasm32-wasip2/release/haversack.wasm plugins/haversack/tests
