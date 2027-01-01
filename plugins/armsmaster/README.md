# Armsmaster

Fighting with more to it. Eighteen new kinds of weapons, each with its own reach, speed and
way to strike; blows that meet everybody in their way; combos of three; a special move for
every blade; and a roll out of harm's way. Thirty-six famous weapons have powers of their
own. They are not made: they lie in the finest places of the other plugins, and with the
bosses that live there.

Everything here is an original design, drawn and animated for this plugin. Java and Bedrock
players have nothing to install; Java players see the animations of the body with the
[Flint companion mod](https://github.com/SiderealEmu/FLINT-MC/tree/main/companion).

## Fighting

- **Sweeping blows.** A claymore's blow goes through everyone in front of you, a halberd's
  through a whole line. Whoever stands beyond a hand's reach but within the weapon's is
  struck as well. Only monsters are swept up: animals, villagers, pets and (unless
  `blows.players` says otherwise) other players have to be aimed at.
- **Combos.** Three blows in a row, each when the weapon has recharged. Every kind has three
  different ones, and the third does 35% more.
- **Special moves.** Use the weapon. It rests for some seconds then. With a shield in the
  other hand the button is the shield's: sneak and use.
- **The roll.** Hold a direction and sneak twice quickly. For about half a second no blow or
  arrow hurts you. (On a controller or a touch screen, where sneaking is a switch, that is on
  and off again.) A thin line along the foot of the hunger bar fills up afterwards: when it shines
  white and goes, you can roll again. (`roll_bar` in `config.toml` turns it off. Java players see it
  if they took the server's resource pack.)

| Kind | Damage (iron) | Blows a second | Reach | Special move | What is special |
|---|---|---|---|---|---|
| Dagger | 4 | 2.8 | 2.6 | Dash | 60% more from behind |
| Sickle | 5 | 2.1 | 2.9 | Whirl | |
| Katana | 6.5 | 1.8 | 3.4 | Dash | |
| Claymore | 10.5 | 0.95 | 3.9 | Double whirl | Very wide |
| Rapier | 5.5 | 2.2 | 4 | Flurry | Thrusts through a line |
| Cutlass | 6.5 | 1.7 | 3.1 | Flurry | |
| Glaive | 7.5 | 1.25 | 4.4 | Double whirl | |
| Halberd | 9 | 1.05 | 5 | Long thrust | Thrusts through a line, breaks shields |
| Battlestaff | 5.5 | 1.9 | 3.8 | Twirl: blocks 80% | Pushes hard |
| Double Axe | 11.5 | 0.85 | 3.5 | Double whirl | Breaks shields |
| Great Hammer | 13.5 | 0.7 | 3.4 | Leap and slam | The third blow shakes the ground |
| Flail | 8.5 | 1.15 | 3.9 | Double whirl | The third blow stuns |
| Claws | 3.5 | 3.6 | 2.5 | Flurry | |
| Scythe | 8.5 | 1 | 4.2 | Reap: pulls in and heals | The widest |
| Whip | 5 | 1.5 | 6 | Yank | The longest |

Diamond does 1 more, netherite 2, famous ones 3. The **longbow** is slow and hits hard, the
**shortbow** is drawn on the run, and the **repeater** looses three bolts from one pull. All
three use arrows and take a bow's enchantments. Blades take a sword's or an axe's.

`/armsmaster` (or `/arms`) opens the armoury, which shows every kind. Recipes are in the
recipe book, in Compendium and in the Guide.

### Advancements

A tab of advancements goes with it: combos, rolls, special moves, and the famous arms to collect.

## Where weapons are

- Smaller places of Landmarks, Emberdeep and Lastlight, and some of the game's own chests, hold iron
  and diamond ones.
- The treasures at the heart of the great places hold famous ones, each kind of place its
  own: the ice ones lie in the frost palace, a captain's in his ship.
- The bosses and champions of Landmarks, Emberdeep and Lastlight leave some of theirs, and so do the
  mini-bosses of Unique Mobs, the more stars the better.

Without those plugins a few of the game's rarest chests hold famous ones.

## For the owner

`config.toml` in the plugin's folder is written on the first start and explains itself.
`/armsmaster give <weapon> [player]` and `/armsmaster reload` need the permission
`armsmaster.admin` (operators have it), which also lets one take weapons out of the armoury.

## Working on it

- `tools/armsmaster/gen_art.py` draws the pictures and writes `src/art.rs`.
- `tools/armsmaster/gen_moves.py` makes the animations and writes `src/moves.rs`.
- `tools/armsmaster_bot.py` fights on a running server.
- `tools/armsmaster_bedrock.js` rolls there as Bedrock players do: with keys, a controller and a
  touch screen.
- The Skills plugin counts these weapons by its own list (`plugins/skills/src/items.rs`).

It needs a Flint server with plugin API 0.126.
Bedrock's sneak-twice also readies a tool of the Skills plugin, for who stands still; with a
direction held it is the roll alone.
