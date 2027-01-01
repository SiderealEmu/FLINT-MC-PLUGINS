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

**One gap, in Flint as of d40b1681:** when a player leaves, Flint writes all stashes but only that player's own file. If the server
then crashes hard (power cut, killed process) before the next save, at most five minutes later, somebody else who moved things into or
out of a pack since the last save can find them doubled or gone. A normal stop or restart is not affected. This is the same
for every plugin that uses stashes, and is being mended in Flint; take this paragraph out once it is.

## For operators

`/backpack give <item> [player]`, `fit <upgrade>` (into the one you wear), `list`, `restore` and `reload` need the permission `haversack.admin` (operators have it).
`plugins/haversack/config.toml` has the settings.

## Working on it

`tools/gen_haversack.py` draws everything. A worn pack is three models: the cloth in one of 17 colors, the frame of its tier, and the straps
(`Player::wear_model`, plugin API 0.162). The tests are in `tests`:

    flint --test-plugin target/wasm32-wasip2/release/haversack.wasm plugins/haversack/tests
