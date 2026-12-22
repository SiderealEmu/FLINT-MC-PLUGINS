# Compendium for Flint

A book that finds things. It shows every item of the game and of every plugin on the server,
sorted into categories, with a search and with how each thing is made and what it is used for.
Java and Bedrock players use it alike, with nothing to install.

Drop `compendium.wasm` into the server's `plugins/` folder and restart.

## Using it

Craft a Compendium from a book and a compass and use it, or type `/compendium` (or `/lookup`).
`/compendium iron` opens it at what a search for "iron" finds.

- **Categories:** Building Blocks, Nature, Equipment and Items hold the game's own things.
  Every plugin that adds items has a category with its name.
- **Search** (the spyglass): part of a name is enough, and a plugin's name works too.
- **An item's page** shows how to make it. The hopper at the top turns to what it is used for,
  and the arrows at the bottom to the next recipe. Click any item in a recipe for its own page.
  Where several items will do, a click lists them all.
- The arrow on the left goes back, the book in the middle to all the categories.
- In creative mode, an item's page has buttons to take one or a full stack.

It is a screen of its own. A server can't add tabs or a panel to the inventory of the game.

## Permissions

| Permission | Who has it | What it allows |
|---|---|---|
| `compendium.use` | everyone | Opening the book |
| `compendium.take` | everyone | Taking items out of it, in creative mode only |

## For other plugins

Recipes that go through Flint show by themselves. A plugin whose machines have recipes of
their own can tell them. Compendium publishes `compendium:recipes?` a second after it starts.
Answer on `compendium:recipes` with text, one recipe a line, its parts between tabs:

    <machine>  <item to show for it>  <what it makes>  <what it takes>  <a note, or nothing>

for example (tabs shown as spaces):

    Millstone  create:millstone  create:wheat_flour*2 minecraft:wheat_seeds@25  minecraft:wheat

Items stand between spaces. `*2` is a count, `@25` a chance in percent, and `a|b` means that
either will do. Send long lists as several messages of up to 64 KiB. A new message adds to
those before it.

## Limits

- Recipes without a fixed result are not in it: fireworks, dyed armour, armour trims, copies
  of books and maps, repairs.
- What mobs drop and what villagers sell is not in it.
