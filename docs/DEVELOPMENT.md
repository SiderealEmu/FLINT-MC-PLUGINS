# Working on the plugins

How to build them is in the [README](../README.md).

## The shared libraries

They are in `shared/`. They are no plugins, and a plugin builds them in.

| Library | What it does |
|---|---|
| `bars` | Who has a boss's bar on the screen. Every plugin that shows one for a boss has to say so, or `whatsit` puts its line over it on Bedrock |
| `claims` | Says whether a plugin may change blocks somewhere, by the claims of `homestead`. Every plugin that changes blocks itself, for a player or a machine, has to ask it, since Flint tells no plugin of another one's changes |
| `corner` | Where the minimap is on a player's screen, for plugins that draw beside it |
| `crowd` | Groups players who stand together, so that a plugin looks around them once |
| `dims` | Gives a data pack's dimension a number that a plugin can save |
| `feats` | Makes a plugin's advancements from a list of them (see any `src/advancements.rs`) |
| `impact` | How heavy a plugin is on a server, as a number from 1 to 10 (`impact.txt` in the plugin's folder) |
| [`panels`](../shared/panels) | Draws the screens of all plugins on both editions; use it for every form and menu |
| `peril` | How dangerous the land is to be for each player, by how far they are in the story of `saga` |
| `seas` | Says where the biomes of `fathoms` lie, for it and for `wildlands` |
| `sight` | Tells whether a player can see a mob, so that a boss's bar gives nothing away through a wall |
| `titles` | Shows a plugin's title through `biometitles` |
| `winds` | The wind of `tempest` at a place, for sails and airships |
| `worlds` | Keeps what a plugin saved about one world out of the next (see below) |

`shared/now/` has some of them once more, for plugins on a newer plugin API. A `newer/` folder inside a plugin is the
same for that plugin alone.

## Releases

`.github/workflows/release.yml` builds every plugin and publishes them as pre-releases when a tag
starting with `v` is pushed (such as `v0.1.0-beta.4`), or from the Actions tab. With them go a zip of all
plugins, the companion mod for Java players and the licenses (`THIRD_PARTY_NOTICES.md`). The text comes from
`.github/release-notes.md`: bring it up to date first, and `FLINT_TESTED` in the workflow with the Flint
commit the join test passed on. `HOLD_BACK` in the workflow names plugins that stay out for now. Each file is named `<plugin>-<version>.wasm`
with the version from the plugin's `Cargo.toml`. The release `current` always has the newest files
and `plugins.json`, the list a server installs from:

    /plugins get https://github.com/SiderealEmu/FLINT-MC-PLUGINS/releases/download/current/plugins.json <plugin>

(`github:owner/name` addresses only read full releases, not
pre-releases.) `/plugins updates` offers a plugin again when its version in
`Cargo.toml` goes up. Run the join test below before you tag.

## A new world on the same server

What a plugin saves lies in `plugins/`, beside the world. When the owner begins a new world there, that is still about the
old one. So every plugin that saves places calls `worlds::storage` or `worlds::tables` first thing in `enable`, with the
names of what belongs to the world. In a new world all that is set aside, and comes back if the server goes back to the old
one (the last three are kept). What belongs to players or the server is not named, so levels, money, settings and story
progress stay. Another seed, or a world with no time passed and no land saved, counts as new; when in doubt it is the same.
A plugin that saves something about places has to do this too, and gets a line in `tools/worlds_test.py`:

    tools/worlds_test.py <flint binary> <folder with the .wasm files> [folder with older .wasm files]

starts a server with the same world, a new one and the old one again, and checks what each plugin still has. The older files
make it an update. It takes about a minute and a half.

## Before anyone gets the files: the join test

    tools/join_test.sh <flint binary> <folder with the .wasm files>

Run it on every set of files, always with all the plugins together. It starts a server of
its own, joins it as a Bedrock console does (over NetherNet, waiting at the resource pack
question as a person would) and with the official Java game, and says PASS or FAILED. It
takes about a minute. `tools/java_client/setup.sh` installs what the Java part needs;
`--no-java` leaves that part out.

Scripted Bedrock clients read past mistakes that make an Xbox leave with "Door" and no
reason. So `tools/client_check` checks what the server sends against Mojang's own data:

- every block has its item at the number the game looks for it at (`255 - block number`);
- the data of blocks and items has the types Mojang's own has, and nothing is left over in a
  packet, there twice, or named in a recipe or the creative list without being there;
- the pack has no file twice, only names and pictures consoles take, and every picture,
  shape and texture that something asks for.

It can't draw the game or know the rules only the real game has. Its NOTE lines name data
that Mojang's blocks and items have no example of. A new kind of content still needs one look
on a real console, phone or PC.

## How fast the plugins are

`tools/perf.py` measures what a plugin costs the server, or compares two versions of it, in a scene where it has work to
do. [PERFORMANCE.md](PERFORMANCE.md) says how to use it and how the plugins are made faster.

## Old branches

`.github/workflows/branches.yml` deletes finished branches once a day: those whose work is all on `main` or whose pull request was
merged as it stands, once nobody has pushed to them for 24 hours. Branches with other work or an open pull request stay. Pushing
to a deleted branch simply makes it anew. The job's log names each one with its last commit, to bring it back. Work that reached
`main` in another form is listed by hand in `.github/finished-branches.txt`.

## Testing on a real server

The scripts in `tools/` play the plugins on a running Flint server and check what they do. `tools/<plugin>_bot.py` plays as
Java players with Flint's scripted client, `tools/<plugin>_bedrock.js` as a Bedrock player; most plugins have one or both. The top
of each file says how to set up the server and run it.

Some look at one thing only:

| Script | What it tries |
|---|---|
| `advancements_bot.py` | The advancements of all plugins |
| `create_away_bot.py`, `create_chassis_bedrock.js`, `create_glue_bedrock.js`, `create_looks_bot.py` | Create: machines left and come back to, chassis, super glue, the machines of Create's look tests |
| `create_restart_bot.py` | Create: whether what moves keeps its glue when the server is restarted or killed, the mending of Landmarks' clock towers, and whether pistons, pulleys, elevators, gantries, loaded carts and trains go on with every block, all they hold and their couplings |
| `homestead_others_bot.py` | Whether the other plugins leave claimed land alone |
| `helmet_view_bedrock.js` | The view through diving helmets |
| `leaves_bedrock.js` | Daybreak's leaves, calm and in a storm |
| `links_bot.py` | What the plugins do to each other |
| `maps_flight.py` | How fast the minimap keeps up with a flying player |
| `menu_bot.py` | The Guide's main menu, and the plugins' screens from there |
| `skywright_look_bot.py` | The ship of Skywright's look test |
| `tutorials_bedrock.js` | Every tutorial, as a Bedrock player |
| `uniquemobs_beasts_bot.py` | What the creatures of Unique Mobs do |
| `land_diff.py` | Compares the blocks of two copies of a world |
