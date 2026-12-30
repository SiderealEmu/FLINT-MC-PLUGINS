# Regalia

Armor, talismans and magic gear that you unlock as you go. `/regalia` opens the codex: 27 things to
learn, in four circles. Learning takes experience levels, and spells take essences as well. What
you have learnt you can make at a crafting table, and what you have not learnt does nothing in
your hands.

Everything here is an original design, drawn for this plugin. Java and Bedrock players have
nothing to install and get the same.

## The circles

| Circle | It opens when | Armor | Talismans | Magic |
|---|---|---|---|---|
| First | From the start | Roamer | Gatherer's Knot, Kindled Coal, Scholar's Seal, Ironwood Ring | Runestaff with Spark |
| Second | Four things of the first, and the Nether | Briar | Bloodroot, Cat's Whisker, Mole's Claw, Anchor Stone | Mend, Bloom, Satchel |
| Third | Four things of the second, and a great foe | Shade, Gale | Giant's Knuckle, Heartwood, Windward Feather, Moon Lens | Lift, Hush |
| Fourth | Four things of the third, three great foes, and the End | Aegis | Phoenix Ash, Thunder Idol | Scatter, Bottomless Satchel |

A great foe has at least 100 health, or is a boss of one of the other plugins.

- **Essences.** Monsters slain by players leave one now and then: wild above ground, stone in
  caves, tide in water, gale high up, ember in the Nether, void in the End. Some lie in chests.
- **Armor.** A set does something once all four pieces are worn. The Shade Set hides you while you
  sneak, the Gale Set gives a second jump, the Aegis Set has a ward that swallows a blow.
- **Talismans.** They are worn in a pouch with one place for each open circle, and stay there on death.
- **The runestaff.** Use it to cast, sneak and use it to turn to the next spell. Spells take focus,
  which comes back by itself.
- **Satchels.** Every satchel of a player opens the same slots, so losing one loses nothing in it.

## For the owner

`config.toml` in the plugin's folder is written on the first start and explains itself.
`/regalia give <item> [player]`, `/regalia teach <thing|all> [player]` and `/regalia reload` need the
permission `regalia.admin` (operators have it).

## Working on it

- `tools/gen_regalia.py` draws the pictures and writes `src/art.rs`.
- `tools/regalia_bot.py` (Java) and `tools/regalia_bedrock.js` play it on a running server.
- Attributes are changed with the game's own `/attribute`, under names that begin with
  `regalia:`. They are taken off when a player leaves, and again when they join.
- Bloom asks `shared/claims` before it makes anything grow, so not on land claimed by others.
- Other plugins' bosses count through the message `saga:did` with `beat/` in it.

It needs a Flint server with plugin API 0.156.
