# Saga

A long story campaign for the whole server: *The Long Quiet*. You wake up without a name, follow
the smoke to a fire, and find Maren Vale, who writes names into a book. Something is taking the
names out of the world, and nine Keepers once stopped it. There are 90 main quests in 11 chapters
(about 65 hours for somebody who plays it all through), 104 side quests, 26 contracts that come
again, and 119 echoes to hear in old places. It goes through the overworld, the Nether and the End,
and through every other plugin of this repository that is installed.

It works in any world, and leaves alone what players built. The Hearth, the village the story is about,
looks for even ground from 90 blocks from the spawn on, but only in land where nobody has been yet; in a
world that is explored far and wide it is further away. It begins as a fire
and a bench, and whoever the story brings home builds a house there, with what the players bring (see *How the Hearth grows*). Everything else is looked up in
the world the server has: the nearest windmill, fortress or colosseum. What is too far away is built
nearer, in land where nobody has been yet. Without one of the other plugins, the steps that need it
fall away or ask for something from the plain game instead.

## Playing

* The story begins by itself when you join. Smoke climbs from the fire of the Hearth and goes over the
  land toward the spawn, or toward you if you stray: walk against the wind and you come to it. It is made of
  black blocks that burst and are there again two blocks on, with embers in it at night. (Every two
  minutes a line says where it comes from.) No number of blocks is shown until you have been there.
* From then on the side of the screen says what to do, the line above
  the hotbar where, and Maren's Lantern draws a trail of light there. With [Maps](../maps), a star
  marks the place. Where a step has no place of its own, as "gather 16 logs", they lead back to whoever
  waits for it; where it lies in another dimension, to the portal you went through.
* Players who look for the fire in places far apart have a smoke each. With many of them the lumps rest longer before
  they go on, so that it never takes a server more than a small part of a tick.
* Whoever dies and comes back at the world's spawn sees the smoke again until they are at the Hearth, unless their
  quest leads elsewhere or they have a bed. The lantern and the page of the last quest are not lost.
* Talk to people by using them. They have something new to say as the story goes on, and some trade.
* `/saga` (also `/quests`, `/journal`), or using the lantern, opens the journal: story, side quests, echoes, people,
  options. Any quest can be followed; the trail, the board and the trail of light can be turned off.
* What newer plugins bring (a storm, a volcano, villages, new crops) stands beside the path in its chapter: the lantern leads
  there while you are in that chapter, but nothing waits for it, and somebody who is further on is not led back. They find it with
  whoever offers it.
* Everybody has a story of their own. Whoever fights beside you counts too, so friends can play together.
* `/saga lantern` brings a lost lantern back, `/saga begin` starts the story where it does not begin by itself.

### Advancements

A tab of advancements goes with it: one for each chapter, and for favours, contracts and echoes.

## How its people talk

What people say in `story/*.toml` is speech, not prose: contractions, half sentences, somebody losing the
thread. No wise last lines, no lists of three, and nothing told that is not there to see. Read it aloud.

| Who | How they talk |
|---|---|
| Maren | Dry, tired, kind. Fusses about food, sleep and wet feet. Starts a thought and drops it |
| Nell | Bossy and warm. Long breathless sentences that end in a question she answers herself |
| Brannoc | As few words as he can. Leaves out the "I". Grunts |
| Tobin | Too fast. "Um", "like", "wait". Corrects himself, never quite lands |
| Wren | Flat, a few words, literal |
| Aldous | Gentle and old-fashioned, apologises to everybody, the dead too |
| Orla | Thinks aloud, mostly to the machine |
| Corvin | Polite and careful. Stops before he says the thing, then changes the subject |
| Ines | Loud. "Sunshine", "bloody". Everything is a dare |
| Isk | Learned the language late: short plain sentences, asks what things cost |
| Petrik | Mumbles. A fishing story without its end |

## How the Hearth grows

No house appears. When somebody comes to stay, they stake out a plot and camp beside it with what they
carry. Then a quest asks for what the house takes, part by part: floor, walls, roof. What is brought lies on a pile
by the door, and the house goes up block by block, with its owner walking round it, tool in hand.
(`src/works.rs`; the list of houses is there, the quests are `inn`, `forge`, `lodge`, `chapel`, `workshop`,
`archive`, `dock`, `fishpond` and `ember`.)

* A part takes its builder about 80 seconds alone. Whoever uses, taps or hits the building site lends a
  hand, and it goes quicker. When nobody is near, it goes on all the same.
* It is one village for everybody on the server. What one player has brought nobody else is asked for, and
  whoever comes to a house that stands just meets the person in it (`stood` in the quest).
* Houses from before version 0.1.13 stay as they are.
* A plot looks for even ground in up to six places round the fire.

## The land of the village

Once the place of the fire is chosen, the land within 62 blocks of it is shaped for the village as it will be at the
very end (`src/shape.rs`): even where the nine houses will stand, gentle along their paths, and with no cliff one cannot
walk up in between. What is gentle already stays as it is, so the village is not flat. Trees near the fire, and those
whose ground moves, go with all of their crown. Where it snows, the ground is white again afterwards. Paths have half a block
to step on where they rise, and a bridge with rails over water.

It never changes land that was there before the Hearth, whatever a player has built or dug at (and two blocks round it), land
somebody has claimed (Homestead), or a building. Before a house is staked its own plot and path are looked at once more, for villages from before 0.1.33.
The whole land of such a village is shaped only if an operator wants it: `/saga hearth level` (also from the console). It takes
under a minute and lays the paths anew. There is no way back but a copy of the world.
* The great bell of chapter 10 is made in steps too: the frame, the pot, the bell.
* `/saga works` tells an operator how far each house is.

## A house of your own

Once Maren has her wood she hands out a set of stakes: the quest `own_house`, open to everybody who is past that point,
however far they are. It stands beside the path, so nothing waits for it. (`src/homes.rs`)

* With the stakes in hand one sees at each step whether a plot fits there. A tap on the ground sets it: 17 by 17
  blocks, at most 100 from the fire, not where a house of the village stands or will come, nor on land somebody has claimed.
  The lantern leads to good ground. Another tap somewhere else moves it. A house one has built there already can be staked out, too.
* What stands on it is up to the player. Saga only looks, from where they stand, whether there are walls and a roof
  all round with at least nine blocks of floor, a door, a bed, a chest or barrel, and a light. Where a gap is left, it sparkles.
* Nobody else builds, digs or opens chests on the plot, explosions spare it, and no monsters appear there by themselves. Maps shows it to its owner.
* Each player has one plot. Whoever uses their stakes on somebody else's asks to live there too; the owner gets a screen with the
  question. `/saga home` tells who lives there, `/saga home remove <name>` ends it.
* Once it is done a path leads there from the fire. The journal's options have new stakes for whoever wants to move; the old plot is then open land
  again, but the village never builds on it.

### Things put down at the Hearth

Between what the village is made of, players may put down chests, benches and whatever else they like: on the plaza, in the houses, and round
them. Each can take away only their own, and everybody can open the chests. Kept free are the places where somebody stands or something of the
story comes, plots while a house goes up on them, and the ground itself. Water, lava, fire and TNT are not let in.

## The Hearth defends itself

Monsters that come near the fire are not only the player's business. Everybody at the Hearth with a
`defends` line in `story/people.toml` takes up a weapon, goes for them, and walks back to where they stood:
Maren alone at first, ten of them in the end. They cannot be hurt. (`src/guard.rs`)

* They go for monsters within 40 blocks, those next to a player first, and draw them off the player. Pets
  with a name, monsters in boats and carts, zombie villagers that are being healed are left alone.
* Of all else, whatever is after a player or has just hurt one is an enemy, from any plugin. Until then it is left
  alone (endermen, piglins). Iron golems and Townsfolk's guards never are.
* They go for a wild animal, of the game or of Wilderkin, only while it is after a player, and let it go once
  it has had enough and is away from the players. Tame ones and players' friends are left alone.
* Fights of the story stay the player's: of those monsters, and of any other but animals with more than 30 hearts, they leave
  the last quarter. Nobody helps in Brannoc's drill.
* What a player struck and one of them ended counts for the player's quests. What they kill alone does not.
* `defended = false` under `[village]` in `config.toml` turns it off.

## The board at the side of the screen

It is a scoreboard, and Bedrock shows a score beside each line, which only keeps the lines in order. The pack for
Bedrock (`assets/ui/scoreboards.json`) hides the scores while the title is ours, so a server's own scoreboards keep
theirs. Java shows none.

## What is there to see

What somebody speaks of is in the world, not only in the text: the pan with the dent, the row of coats,
the marks on the door frame. Each such thing is a `[[show]]` next to its quest. It is made of display
entities, so no block of the world is changed, and only players who have come that far see it. (But
snow is swept away from under it, also what falls later: Bedrock draws an entity black whose place is in a
block of snow or in the ground. So nothing may have a height below 0.)

```toml
[[show]]
id = "gerald"
from = "s_brother"            # quest (done), "open:quest" (begun) or "quest@2" (at its third step)
until = "never"               # the same forms; left out: until the quest is done
at = "hearth:fire"            # "hearth:<spot>", "site:<id>/<spot>", "landmarks:treehouse", or "here"
shift = [-2.2, 0.0, 7.6]      # to the right, up, to the front
things = ["minecraft:cauldron*0.6"]
title = "A bucket"            # with `pages`: what is read when it is used
pages = ["There is a snail in it, on a lettuce leaf."]
```

* `or` is the place when no such place is in this world.
* `things`: `minecraft:block[state=x]*scale x y z`; `item:` lies flat, `hung:` hangs upright (`#rrggbb` dyes
  it), `model:` is a model of a plugin. `{front}`, `{back}` and `{along}` are the sides seen from it.
* `needs = "caldera"` shows it only where that plugin is. A line of small talk (`[[person.chat]]`) can have it too.
* `wall` writes lines on the nearest wall, or on a slab of stone in the open (`size`, `colour`).
* `sound = ["minecraft:entity.cow.ambient 0.5 1.0 23"]`: loudness, pitch, seconds between two.
* `names`, `ring`, `night`, `dance` and `round` are for the great scenes; see `Show` in `src/story.rs`.

Echoes (`story/echoes.toml`) are words and, where somebody says them, one or two pale figures who say them.

## For the owner

`plugins/saga/config.toml` is written on the first start, with a comment for each setting: whether the
story begins by itself, whether the Hearth is protected, safe and defended, how far from the spawn it may be, how
strong the story's monsters are, and how often the Hushed come at night.

### Where it builds

A server does not remember who placed a block, so Saga does not guess. When it looks for the Hearth it
only takes land that was never made, and writes down which land is old. Its houses and small places keep out
of the old land, and out of every spot where a player has built or dug since. If there is no such plot, the
house is not built, and whoever would live there stands at the fire.

`/saga hearth here` is your own choice, also in old land. It refuses where something may be built, or where trees or a
slope are in the way; with `anyway` it takes the 17 by 17 blocks round you whatever stands there. The houses follow
on ground that looks bare. A flat hut of plain dirt or stone looks bare too, so choose land where there is none.
To choose before anything is built, set `begins_by_itself = false` first.

What Saga knows about the land lies beside the world, in `plugins/saga/`. A new world gets a Hearth of its own, and the
old one is known again if the old world comes back. Besides that, at every start Saga looks whether
the Hearth really stands. If it does not (a server that was killed before the land was saved), it forgets where everything was and builds a new Hearth. A single house that is missing
is built again once somebody comes near. Players keep their progress; `/saga reset <player>` begins it again.

Operators (permission `saga.admin`) have more commands:

| Command | What it does |
|---|---|
| `/saga hearth [here [anyway]]` | Says where the Hearth is, or puts it where you stand (see below). What stood elsewhere stays |
| `/saga hearth level` | Shapes the land of a village that stands already and lays its paths anew (see *The land of the village*) |
| `/saga where <place>` | Where a place of the story is |
| `/saga goto <quest> [player]` | Puts a player at a quest, with all that comes before it done |
| `/saga step [player]` | Past what a player is stuck at |
| `/saga skip [player]` | Ends the quest a player follows |
| `/saga talk <person>` | Speaks to somebody from anywhere |
| `/saga reset [player]` | The story from the beginning |
| `/saga shows` | What of the story is standing around, and where |
| `/saga works` | How far each house of the Hearth is |
| `/saga status [player]`, `/saga done [player]` | What a player is at, for scripts |
| `/saga home` | (Everybody.) Whose plot one lives on, and who else does |
| `/saga check` | Looks for quests that name items or advancements this server does not have |
| `/saga reload` | Reads the settings and the quests again |

## Quests of your own

Files `plugins/saga/quests/*.toml` add quests. They look like the ones in [`story/`](story):

```toml
[[quest]]
id = "my_bread"
title = "Bread for Nell"
giver = "nell"
after = ["first_night"]
about = "Nell is out of bread."
offer = ["You would not have some bread, would you?"]
steps = [["give minecraft:bread 4 nell | Bring Nell 4 loaves of bread"]]
done = ["Bless you."]
reward = ["minecraft:emerald 2", "xp 50"]
```

Each list in `steps` is one step, and all of its tasks have to be done. `src/goal.rs` lists the kinds
of tasks. `?name` in front of one means "only with the plugin `name`", and `!name` "only without it".

* `needs = ["caldera"]` offers a quest only where that plugin is.
* A quest of a chapter with `aside = true` is on the path only for players who are in that chapter, and
  nothing else may wait for it. Use it for a chapter that players may already have behind them.
* Add a new task at the end of its step, never in between: players have the counts of the old ones saved in that order.
* Some tasks hear other plugins: `weather` (Tempest's storms, or the game's own weather), `season` (Seasons). `spy <site>` is
  a look at a place of the story through a spyglass, and `advs <ids> <n>` so many of these advancements.

## For other plugins

* Publish `saga:did` with `<player uuid> <what> [number]` when a player did something. Quests ask for it
  with `did <what> <number>` (added up) or `most <what> <number>` (the most at once). `<plugin>:found/<place>` and
  `<plugin>:beat/<boss>` count for `find` and `beat` too, and so do advancements with these names.
* Publish `saga:quests` with quests in the form above to bring your own, when your plugin starts and when you hear
  `saga:quests?`, which Saga says when it starts. (`plugins/wilderkin/data/quests.toml` is an example.)
* Ask `saga` `home` with a player's uuid for their plot: dimension, x, y, z of its middle (8 blocks each way), or nothing.
* Ask `saga` `chapter` with a player's uuid for how far they are, or `hearth` for where the village is.
  `may_wake` with `<uuid> <boss>` answers `yes` if that player's story needs the boss now.
* The land grows more dangerous with the story (`src/calm.rs`; `[world] grows` in the config): a quarter of the usual in
  chapter 1, the usual in chapter 5, twice that in chapter 11. Saga itself lets fewer of the game's monsters in around
  beginners. A plugin that brings anything that hurts players should follow: take the crate `peril` (`shared/peril`),
  hear `saga:peril`, and bring less or more of it.

## Tests

`tools/saga_bot.py` plays the story on a real server: all main and side quests, every fight in waves, the Long
Night, and the end both ways. `tools/saga/gen.py` draws the skins, items and buildings.
