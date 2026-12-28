# Tidy for Flint

Sorts inventories and chests, alike on Java and Bedrock, with nothing to install.

| What | How |
|---|---|
| Sort what you look into | Pick up a whole stack and put it straight back in its slot (within about a second) |
| Sort your inventory | `/sort` |
| Sort the chest you opened last | `/sort chest`, up to eight blocks away from it |
| Everything as buttons | `/sort menu`, or "Sorting" in the Guide's menu |
| Have your inventory sorted by itself | Switch it on in `/sort menu`: it is sorted when something new comes in, but not within five seconds of moving things by hand |
| Have chests sorted by themselves | Switch it on there: each is sorted when you close it |

Stacks that belong together are joined and lie in the order of the creative inventory, plugins' things last. The
hotbar, armour and other hand stay. Items that differ in their name, enchantments, wear or contents are not
joined. Chests, double chests, barrels, shulker boxes and ender chests can be sorted; furnaces, hoppers,
dispensers and plugins' own blocks are left alone, since their slots mean something.

Each player's choice is kept. `plugins/tidy/config.toml` says what is on for those who have not chosen.

## Limits

- There is no button in the inventory's own screen. Bedrock's game has no way we know of for one there to reach the server,
  and both editions are to have the same.
- On a touch screen, a tap on a stack and another on the same slot may only mark it and tell the server nothing.
  Not tried on a real device.
- In creative mode Java's game does not tell what is on the pointer, so there the move does nothing. `/sort` works.
- Chests in carts and boats are not sorted.

## Testing

`cargo test -p tidy` for the order and the move; `tools/tidy_bot.py` (Java) and `tools/tidy_bedrock.js` on a running server.
