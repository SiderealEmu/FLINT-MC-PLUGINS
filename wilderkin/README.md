# Wilderkin

Eighty-two animals that the game does not have, in the lands they belong to, and more to do with them than to
milk them. Shapes, pictures and movements are our own. Java and Bedrock players see and do the same,
with nothing to install.

It needs a Flint server with plugin API 0.115.

## Who lives where

| Land | Animals |
|---|---|
| Woods | doe, stag, moose, boar, bison, bear, black bear, raccoon, badger, skunk, hedgehog, porcupine, squirrel, beaver, otter, lynx |
| Savanna | zebra, gazelle, giraffe, elephant, rhinoceros, hippopotamus, lion, lioness, hyena, cheetah, warthog, meerkat, ostrich |
| Jungle | tiger, tapir, capybara, sloth, gorilla, monkey, crocodile, iguana, toucan, peacock |
| Desert and badlands | coyote, fennec, tortoise, monitor, jerboa, rattlesnake, kangaroo, bighorn, roadrunner, vulture |
| Snow, ice and peaks | reindeer, yak, ibex, snow leopard, red panda, marmot, seal, walrus, penguin, eagle |
| Fields and water | robin, blue jay, crow, owl, turkey, pheasant, seagull, duck, goose, swan, heron, flamingo |
| Out of legends | unicorn, moon stag, jackalope, kitsune, griffin, phoenix, thunderbird, mossback, yeti, cindertort (Nether), void moth (End) |

`src/land.rs` reads what kind of land a biome is from its name, so the biomes of Wildlands and Emberdeep and
of data packs have animals too. A quarter of a minute after somebody comes to a place there is something to see. What comes by itself
goes when nobody is near and is never saved, so the land does not fill up. What somebody befriended or named stays.

Some animals come by day or by night only, some not in winter (with Seasons), young ones more often in spring,
and the thunderbird only in a thunderstorm (Tempest's too).

## How they are

- **Calm** ones mind nobody. **Shy** ones run from whoever comes near, unless they sneak or hold out what it likes.
- **Proud** ones (boar, moose, goose, rattlesnake...) warn first. Who steps back is left alone.
- **Hunters** (lions and hyenas by night, tigers, crocodiles, the yeti) go after players. Fire in the hand or bright light keeps them off.
- Raccoons, monkeys, crows and seagulls take food out of the hand.
- They graze, doze, call and dig, and those who hunt chase the others, without ever catching them.

## What to do with them

| What | How |
|---|---|
| Hear what it eats | Click it with an empty hand |
| Befriend it | Feed it a few times. An animal treat counts double. Homegrown's crops count as food |
| Give orders | Click a friend: follow, stay, roam. The whistle calls all of them, sneaking tells them to stay |
| Pet it | Sneak and click |
| See its trick | Click with a stick |
| Brush it | A grooming brush gives soft fur, plumes or quills, twice a day |
| Milk it | A bucket: doe, moose, bison, reindeer, yak |
| Ride it | A saddle, then an empty hand: zebra, giraffe, elephant, moose, reindeer, yak, ostrich, mossback, unicorn, moon stag, griffin (hold jump to fly) |
| Have young ones | Feed two friends of a kind close to each other |
| Carry it | The carrying basket, for small ones |
| Take a shower | A water bucket on an elephant: it puts out fires and wets fields |
| Take its venom | A glass bottle on a rattlesnake, for antidotes |
| Note it down | Meet it, or look at it through a spyglass. `/animals` or the field notes show all of them |

Friends guard their owner, bring gifts (a boar brings truffles), and some help just by being near: the
page in the Guide says who.

## Commands

`/animals` opens the field notes. For operators: `/animals bring <name> [how many] [friend|baby] [test]` and `/animals away [test]`. What came with `test` is never saved, and `away test` takes only that: the look tests use it.

## Other plugins

- Says `saga:did` with `wilderkin:met`, `wilderkin:legend`, `wilderkin:befriended`, `wilderkin:bred` and `wilderkin:brushed`, and brings
  Saga three quests and three jobs for the board (`data/quests.toml`).
- Gives Taming experience in Skills for a new friend.
- Hears `seasons:now` and `tempest:storms`.
- Has two look tests for the Test Bench.

## Settings

`plugins/wilderkin/config.toml`: how many animals, whether they hunt, defend their place or steal, whether there are legends, gifts,
and which animals are not to come.

## Files

- `src/species.rs` is the table of all animals. `src/wild.rs` is what they do by themselves, `src/bonds.rs` what people do with them.
- `tools/wilderkin/animals.py` makes shapes, pictures and movements, `items.py` the pictures of items. Run them again after
  a change; with a file's name (and animals) `animals.py` draws a sheet to look at instead.
- A new animal needs an entry in both, and its name in `files!` in `species.rs`.

## Tests

`cargo test -p wilderkin`, `tools/wilderkin_bot.py` (Java; its part `looks` needs `testbench.wasm` beside it) and `tools/wilderkin_bedrock.js` on a running server.
