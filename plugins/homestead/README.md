# Homestead for Flint

Land of one's own, alike on Java and Bedrock, with nothing to install. A claim is a rectangle from the bottom of the
world to the top. Nobody else builds or digs there, opens chests, harms animals or villagers, and no explosion, fire,
water, piston, machine or hopper reaches in from next door.

| What | How |
|---|---|
| Claim land | Click the ground with a golden shovel at one corner, then at the one across from it. Or `/claim <radius>` |
| First land | Put down your first chest: the land four blocks around it is yours |
| Make it larger or smaller | Click a corner of it with the shovel, then where that corner should be. Or `/claim`, "Move the edges" |
| Everything as buttons | `/claim`, or "My land" in the Guide's menu |
| See the border | `/claim show` (green where you may do things, red where not) |
| Let others do things | `/claim trust <player> [use\|chests\|build]`, `/claim untrust <player>` |
| Give it up | `/claim remove` |

Levels: a **visitor** (`use`) uses doors, beds and benches, a **helper** (`chests`) chests and animals too, a **builder**
(`build`) everything. A whole claim can be opened to everybody at one of these levels. Each claim has switches for
explosions, spreading fire, and peace between players. Monsters can be fought on anybody's land.

Players start with 1000 blocks of land and get 200 for each hour they play, up to 50,000 (`plugins/homestead/config.toml`).

## For the server's owner

Operators are players like all others until they type `/claimadmin ignore`, and again after typing it once more.
`/claimadmin server` gives the land one stands on to the server, `/claimadmin give <player> <blocks>` gives (or takes)
blocks of land. Permissions: `homestead.claim` (everybody), `homestead.admin` (operators of level 2). No land can be
claimed within 96 blocks of Saga's hearth.

## With other plugins

Flint tells no plugin of blocks that another plugin changes. So **a plugin that changes blocks itself has to ask**, with the
crate [`claims`](../../shared/claims): `claims::player(uuid, at)`, `claims::machine(from, to)`, `claims::blast(at, power, by)`.
Without Homestead they always say yes. Create, Skills, Powderkeg, Tidewright and Skywright do. Caldera and Tempest are
sent the claims as places to spare (`caldera:spare`), and Maps shows them (`maps:area`).

Questions (`server::ask("homestead", ...)`):

| Question | Details | Answer |
|---|---|---|
| `may` | `<uuid> <dimension> <x> <y> <z> <use\|chests\|build>` | `yes` or `no` |
| `areas` | | A JSON list: `id`, `dimension`, `area` (west, north, east, south), `owner`, `name`, `builders`, `everybody` |
| `land` | The stamp of the last answer | For `claims`: a stamp, and if it is another one, `free` with the admins who ignore claims and a line for each claim |

It publishes `homestead:changed` when any of that changes.

## Limits

- Create's funnels, arms and pipes are not kept from a chest or tank right at the border by its owner's neighbour; leave a block between.
- The wild creatures of other plugins are not guarded, but for those in `animals` of the config.
- Claims of players who never come back stay until an admin removes them.
- Land is claimed by each player for themselves. There are no towns.

## Testing

`cargo test -p homestead -p claims`; `tools/homestead_bot.py` (Java), `tools/homestead_bedrock.js` and `tools/homestead_others_bot.py`
(with the plugins that ask) on a running server. Flint's own tests of its example `claims` (`src/game/sim/plugin_claim_tests.rs`) can be
run with this plugin's file in its place: all pass but `strangers_do_nothing_to_any_creature`, which wants monsters guarded too.
