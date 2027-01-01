# Joinery for Flint

Furniture to craft. It looks and works alike on Java and Bedrock, with nothing to install.

| Piece | How it is made | What it does |
|---|---|---|
| Chair, stool (12 woods) | `P··` `PPP` `S·S` makes 2 chairs, `PPP` `S·S` makes 2 stools | Click to sit, sneak to get up |
| Table (12 woods) | `PPP` `S·S` `S·S` makes 2 | Tables of one wood side by side are one table, with legs at its corners. Shows one thing that is put on it |
| Display shelf (12 woods) | slabs, two sticks, slabs, makes 2 | Shows four stacks, each where one clicks. Hoppers reach them |
| Cabinet (12 woods) | `PNP` `PCP` `PCP` | Two blocks high, and holds as much as a double chest |
| Sofa (16 colors) | `W·W` `WWW` `P·P` makes 2 | Sofas in a row are one, with an arm at each end. A dye in the hand or on the crafting table changes the color |
| Table, floor, hanging and wall lamp | paper, a torch and copper | As bright as a torch. A click switches it, and so does redstone when it comes or goes |

`P` planks, `S` stick, `W` wool, `N` iron nugget, `C` chest.

To put a thing on a table or a shelf, click with it in the hand; an empty hand takes it back, and another thing takes
its place. A block goes on a shelf but is built on top of a table, as a lamp should be. Sneak to use what you hold.

Who may change a place is asked before anything is put down, taken, dyed or switched ([Homestead](../homestead) and
the server's spawn protection), and pieces do not join over the border of somebody's land.

In `plugins/joinery/config.toml`: `set_tables` (things on tables) and `join` (one table, one sofa).

## How it works

The pieces are the plugin's own blocks. What lies on tables and shelves is in the block itself, as in a chest, and is
shown by item displays that are never saved: they are made again whenever the land comes into play. Nothing runs on a
clock. Flint tells of tables, shelves and sofas as they come and go (`follow_blocks`), and of clicks on them alone.

It adds 192 of the 512 models that a server has room for, all plugins together.

`python3 tools/gen_joinery.py` writes the shapes and the three pictures of its own. Everything else wears the game's
pictures of planks, logs and wool, so a resource pack changes the furniture too.

## Limits

- Between two woods, or around a corner, sofas and tables stay apart.
- A wall lamp is hung by clicking a wall, and stays when the wall goes.
- Joining stops where nobody has loaded the land beside it, and goes on once somebody does.

## Testing

`cargo test -p joinery`; `tools/joinery_bot.py` (Java) and `tools/joinery_bedrock.js` (Bedrock) on a running server with
`spawn_protection = 0`. The Test Bench has "Joinery: Furniture" for a look on a real device.
