# Wilderkin

Eighty-two animals that the game does not have, in the lands they belong to, and more to do with them than to
milk them. Shapes, pictures and movements are our own. Java and Bedrock players see and do the same,
with nothing to install.

It needs a Flint server with plugin API 0.156.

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

## How they live

All of this happens by itself near players, to our animals and to the game's wolves, foxes, rabbits, polar bears and
farm animals. `src/habits.rs` says who does what.

- **Eat**: grazers eat tufts of grass off, which grow back after 3 to 6 minutes. Giraffes and moose pull at leaves, bears empty berry
  bushes, boars dig. Plants are found by words in their names (`GREENS` in `src/life.rs`), so those of other plugins count.
- **Drink and fish**: at the nearest bank. Bears, otters, herons and eagles catch salmon, now and then.
- **Hunt**: wolves and foxes go after rabbits, lionesses after gazelles, tigers after tapirs, and so on. First they stalk, then they run, and a bit
  less than half the time they catch it, eat, and have had enough for 5 to 10 minutes. The herd scatters, and crows and vultures
  finish what is left. Who walks up to a hunter at its meal drives it off.
- **Fight for the herd**: stags, moose, rams, kangaroos, bison and others measure their strength. Nobody is hurt.
- **Play**: young ones chase each other.
- **Sleep**: by night, or by day those who are up at night, and bears in winter.

Never hunted: pets, farm animals, young ones, whoever has a name, a lead, a saddle or a rider, and anyone on claimed land
(Homestead). Rabbits that the world keeps are hunted only where there are three or more and nothing was built nearby. The herds
that hunters here live on come twice as often, so a land does not run out of them.

## Homes

| Home | Who lives there |
|---|---|
| Cave under a rocky hill | bear, black bear, polar bear, tiger, snow leopard, lionesses |
| Den, a smaller one | wolves, lynx, coyotes, hyenas, cheetah |
| Burrow | rabbits, fox, badgers, hedgehog, marmots, meerkats, fennecs, jerboas, skunk |
| Nest on a branch | robins, blue jays, crows, owl, toucans, eagle |
| Nest between reeds | ducks, geese, swans, heron, flamingos |
| Lodge of sticks and mud | beavers |

They are made of the land's own blocks, out of sight of everybody (40 to 110 blocks away), in old land as well as new, and only on
natural, unclaimed ground with nothing built nearby. The land is cut into squares, and each has at most one home, decided once and
kept in the plugin's database (`homes`; a new world starts without any). Those who live there come into the world when a player comes within 60 blocks and are
never saved. Small ones run into their hole when somebody comes, and look out again when it is quiet. Nests have eggs or chicks,
which changes with the days and is over in winter; the old ones feed the chicks. If all who live in a home die, it stays empty for three days.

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

`/animals` opens the field notes. For operators: `/animals bring <name> [how many] [friend|baby] [test]`, `/animals scene <what> [who] [back|left|right]` (a home, a hunt, a duel... right before you, gone with `away test`) and `/animals away [test]`. What came with `test` is never saved, and `away test` takes only that: the look tests use it.

## Other plugins

- Says `saga:did` with `wilderkin:met`, `wilderkin:legend`, `wilderkin:befriended`, `wilderkin:bred` and `wilderkin:brushed`, and brings
  Saga three quests and three jobs for the board (`data/quests.toml`).
- Gives Taming experience in Skills for a new friend.
- Hears `seasons:now` and `tempest:storms`.
- Has four look tests for the Test Bench.

## Settings

`plugins/wilderkin/config.toml`: how many animals and homes, whether they hunt each other (`hunts`) or players (`hunters`), eat the grass off, defend their place or steal, whether there are legends, gifts,
and which animals are not to come.

## Files

- `src/species.rs` is the table of all animals. `src/wild.rs` is what they do by themselves, `src/bonds.rs` what people do with them,
  `src/life.rs` what they are at for longer, `src/homes.rs` their homes, `src/scenes.rs` any of it at a command.
- `tools/wilderkin/nest.py` draws the nest.
- `tools/wilderkin/animals.py` makes shapes, pictures and movements, `items.py` the pictures of items. Run them again after
  a change; with a file's name (and animals) `animals.py` draws a sheet to look at instead.
- A new animal needs an entry in both, and its name in `files!` in `species.rs`.

## Tests

`cargo test -p wilderkin`, `tools/wilderkin_bot.py` (Java; its part `looks` needs `testbench.wasm` beside it) and `tools/wilderkin_bedrock.js` on a running server.
