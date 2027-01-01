# Bulwark for Flint

Shows the armor you wear on the screen, with how much each piece can still take, alike on Java and Bedrock and with
nothing to install. In the spirit of the old ArmorStatusHUD mod; no code or picture of it is used.

- What you wear stands in a row beside the minimap, from head to feet. In a second row stand the things in your hands
  that wear out, and for a bow or crossbow how many arrows you have left.
- Below each is how many uses are left: white, yellow from half, orange from a quarter, red from a tenth. Once a thing is
  worn at all it has the game's own bar too.
- Armor of other plugins is shown with its own picture and its own durability, since Flint draws the item itself:
  Regalia's sets, Fathoms' and Create's diving gear, and whatever comes later. Things that never wear out, like a pumpkin,
  have no number.

| Command | What |
|---|---|
| `/armorhud` | The settings as buttons |
| `/armorhud on`, `/armorhud off` | Show or hide it |

Each player chooses for themselves: the display, the row for the hands, and uses left, percent or only the bar.
`plugins/bulwark/config.toml` says what holds for those who have not chosen.

## Where it stands

Below the minimap, in the same corner, or beside it where there is no room below. Without [Maps](../maps), or with the
minimap off, in the upper right corner, below the icons of effects. Bedrock shows the pictures of one upper corner at a time,
so it must be the same corner. Maps tells where the minimap is with `maps:place` (crate `corner`, in `shared/`).

## Limits

- It needs the server's resource pack, as the minimap does.
- It is not shown to spectators.
- The pictures of the game's own items are fetched from Mojang when the first player is shown one, so right after a
  server's very first start they can take a moment.

## Testing

`cargo test -p bulwark` for the places and the numbers, `tools/bulwark_bot.py` (Java) and `tools/bulwark_bedrock.js` on a
running server, and "Bulwark: Armor Display" in the Test Bench.
