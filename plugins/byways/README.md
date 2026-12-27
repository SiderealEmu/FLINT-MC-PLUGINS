# Byways

You ride along, minding your own business, and somebody calls out to you. Or there is smoke behind the
hill, a horse without its rider, a well that says hello. Byways puts chance encounters on the road, as in
games about the open country: some take ten seconds, some take ten minutes, and each has its own people,
its own way of playing and its own end. Java and Bedrock players have nothing to install.

It is an original design: people, words and pictures were made for this plugin.

## Before you start

- **It never builds and never breaks anything.** People, animals and things are there only while it lasts, and
  are never saved with the world.
- It works by itself. Beside the other plugins in this repository there is more of it (see below).
- Time counts only while somebody really travels. Nothing happens near a player's bed, and `/byways` has a
  switch for whoever wants to be left alone.
- One can always walk on. Nobody follows for long, and nobody is made to answer.

## On the road

| | Encounters |
|---|---|
| Someone needs a hand | A courier with a letter that must be there soon, a cart without its wheel, a runaway horse, a child who hid too well, a prisoner and his guard, a mapmaker, two men with a pane of glass, a man on a rock among wolves |
| Someone wants a wager | Pots to throw at, three cups, a race, a duel, a sword in a stone |
| Someone wants your purse | A new toll, a pickpocket, a very good tonic |
| Best left asleep | A giant |
| After dark | A bride who asks not to be looked at, a hunter's fire, a fallen star, a market without names, a funeral |
| Hard to explain | A scarecrow, somebody you know, a voice from a well, Her Majesty, a man and his bees |
| Outdoors | A flute, a white fox, ten paces, the big one, a man on holiday, a knock in the rock, a bad hand of cards in the Nether |
| Again | Five people remember you, and what they say depends on what you did |

## With the other plugins

Each is there only if its plugin is. People turn up at a place some time after a player comes to it, half of
the time (`at_places`), and rarely a second time.

| With | Where | Who |
|---|---|---|
| Landmarks | Ghost galleon, frozen ship | The bosun, who has you down as late |
| | Graveyard, ruined abbey | Mr. Pettle, who is not dead |
| | Inn, caravan rest, camp | Old Barnaby and his stories (they are about the encounters you have not had) |
| | Fair, colosseum | Madam Orsolya. What she foretells is what comes next |
| | Hedge maze | Percy, day nine |
| Townsfolk, or the game's villages | Village | The crier. His news are about you |
| Fathoms, Landmarks | Rafts, sea market, lighthouse | A florist's wife |
| Fathoms, or the game's ruins | Sunken places | Ina, who has just done the floor |
| Emberdeep | Camps and holds | The Auditor |
| Lastlight | Shrines and lodges | Ilvane, one star short |
| Create | Road | Tilda and a machine that worked yesterday |
| Skills | Road | Master Oren, who teaches one of your skills |
| Unique Mobs | Road | Harrow, after one of its mini-bosses |
| Saga | Road | A man without a name |
| Tidewright | At sea | Something looks at your ship |
| Skywright | In the air | A balloon, and which way is down |
| Waystones | After a trip | There was a queue |
| Homegrown | Road | A cabbage patch and three birds, a soup that needs something |
| Seasons | Road, in winter | Nell, Otis and a great many snowballs |
| | Road, in autumn | A tree with a few leaves left to catch |
| | Road, in any season | A man who overslept, and what you tell him |
| Wilderkin | Road | A raccoon with somebody's teeth, five ducks less one, a good boy as long as a cart |
| Unique Mobs | Road | Six bushes, one of which is not; a skeleton who sneezed |
| Tempest | Road | A kite, a professor who foretells the weather (the opposite then really comes) |
| | Road, at night | Two lanterns in the fog |
| Tempest and Cumulus | Road | A man with a cloud of his own |
| Caldera | On a volcano | Somebody boiling an egg |
| Groundswell | At sea, in a boat | A bottle with a letter, and a quick reply |
| Torchlight | In a cave | Pictures that show only without a torch |
| Powderkeg | Road | Barnabas the Great, who needs a human cannonball; a fuse that is still lit |
| Farsight | Road | Two neighbours who talk by signs, too far off to read |
| Pastimes | Road | Old Gus, who has never blinked first |
| Handiwork | Road | A workbench with one piece wrong |

Rewards now and then are things of the plugins that are there. Linnea the mapmaker's place goes on the map of
Maps. Advancements are on a page of their own.

## Commands

| Command | What it does | Who |
|---|---|---|
| `/byways` | The journal: whom you have met, and the switch | everybody |
| `/byways quiet` | The switch | everybody |
| `/byways start <name> [player]` | Begins one, ahead of them | owners |
| `/byways soon [player]` | The next one comes as soon as they are on the road | owners |
| `/byways stop [player]`, `list`, `status`, `reload` | | owners |

`plugins/byways/config.toml` says how often they come, how far from home, how strong the fights are, and
which never come.

## For people who work on it

- An encounter is one `async` function in `src/scenes/` that gets a `Stage`: who is there, what they say, what
  one can answer. `src/scenes/mod.rs` has the list. What it puts into the world goes when it ends.
- `with = [..]` keeps an encounter away unless one of those plugins runs; `season = ".."` goes by what Seasons says of the
  place (`seasons:now`), and the kite by the wind of Tempest (`tempest:wind`).
- `Site` encounters: the game itself says who is in a structure, by the hidden advancements
  `byways:at/<site>` that `src/content.rs` makes from its list of structures.
- Whatever somebody speaks of has to be there to see, and people talk like people.
- Java shows nobody who lies down from farther than 13 blocks, so somebody to be seen from afar sits.
- Faces are drawn by `tools/byways/gen.py`.
- Tests: `cargo test -p byways`; `tools/byways_bot.py` plays sixty of them the right way on a flat world;
  `tools/byways_bedrock.js` is a Bedrock player who meets some.
- With [Test Bench](../testbench) on the server, `/tests` has six things only a person can judge (`data/test_*.toml`).
