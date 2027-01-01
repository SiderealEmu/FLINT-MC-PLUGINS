# Making the plugins faster, a little at a time

Every plugin is looked at about every ten hours by a session that starts from nothing and has
one plugin to make cheaper. This page is what such a session goes by.

The numbers are on the page "Flint plugin performance" (the address is in the project's memory,
`performance.md`). The first versions, all plugins as they were on 2026-12-24 and the Flint they were
measured on, are in the project's files under `performance/baseline/`.

## One run

1. **Get what you need.** Both repositories' `main`. The first plugin files are in
   `/mnt/project-files/performance/baseline/wasm/`, a finished Flint in `performance/flint/` (`flint.xz`, with
   its commit in `COMMIT`). If that Flint is more than two days old, or lacks something the plugin needs, build a new one
   (`cargo build --release`, 30 minutes) and put it there for the others.
   Plain `main` will do: the benchmark reads the text of `/plugins times <plugin>`. Build Flint's `tools/bench` too.
2. **Build the plugin** as it is on `main` and measure it beside the first version:

       tools/perf.py ../FLINT-MC/tools run <plugin> base=<first flint>,<first files> now=<flint>,<your files> --out /tmp/before.json

   `base` is always the first Flint with the first files (`performance/baseline/`), so that what Flint itself got faster
   counts too. A plugin that came later and does not load on it takes the Flint in `performance/flint/` for `base`. Nothing else may run meanwhile. If `cpu_pct` or the rounds of one build differ wildly, measure again.
3. **Look for what costs most.** `events` says which calls take the time. Read that code and ask
   why it does so much: work done every tick that could wait for a change, the same question asked of the server twice, all
   players against all things, text or JSON made only to be thrown away, data copied over to the server that did not
   change. A call from a plugin to the server costs more than most of what is done inside the plugin, so
   fewer and larger calls win. `longest_us` is as important as the average: one call of 50 ms is a hitch.
   If the server is what is slow (a call of the API that takes long, or one that is missing, such as asking for
   many things at once), the change belongs in Flint.
   When one call does many things, look closely before changing any of them, as the guess is often wrong. Flint (95562fb8 or
   newer) tells which calls to the server and which of the plugin's own functions take the time:

       CARGO_PROFILE_RELEASE_STRIP=debuginfo cargo build --release --target wasm32-wasip2 -p <plugin> --target-dir /tmp/named
       tools/perf.py ../FLINT-MC/tools closely <plugin> now=<flint>,/tmp/named/wasm32-wasip2/release

   It sets the plugin's scene up and has the console type `/plugins times <plugin> 20`. Without that variable the functions
   have no names, and with it the file is 10 to 25% larger, so it is for this only: files for servers and releases are built as
   ever. Work on other cores (`run_job`, land) is not in it. For times to the microsecond put `std::time::Instant` around
   the parts in a scratch copy of the plugin.

   What was found before, so look for it first: `entities_near` once for every player of a crowd (`crowd::groups`, or `crowd::balls` where those groups still overlap); `online_players` for
   every machine or every item; `entity_data` of the same entities again and again; the whole inventory read for
   one slot; everything done in the same tick of twenty where it could take turns; a write to the database for every
   change, each a transaction of its own (`plugins/create/src/store.rs` gathers them for a second); the same block asked for again by every
   check of one click.

   An event that matters only at times (blows on blocks, swings, clicks on mobs) costs its 10 to 15 us every time all the same. Stop it with
   `server::hear(event, false)` (plugin API 0.116) and have it back while it is needed: `listen` in `plugins/byways/src/plugin.rs`.

   A plugin that wants clicks only with an item of its own says so with `server::hear_with("on_interact", &[ITEM])` (plugin
   API 0.125; `plugins/compendium/src/plugin.rs`): a third of the Compendium's time went to other people's clicks.

   One that wants clicks or blows on certain blocks, whatever is held, says so with `server::hear_on("on_interact", &["#minecraft:doors"])`
   (plugin API 0.148; `plugins/pastimes/src/clicks.rs`, which also hears all clicks while somebody sneaks). Mind the other hand's half of a click: by then the
   block may be gone, so name `minecraft:air` too if the plugin stops that half. Pastimes went from 0.09 to 0.02 ms a tick.

   Placed blocks have no such filter, but a player places a block by a click with it. So a plugin that needs only its own keeps
   `on_block_place` off and has it come from the click with such an item (`on_interact`, told just before, in the same go) to
   its next tick: `listen_for_places` in `plugins/waystones/src/plugin.rs`. Clicks, digging and placing together: 0.15 to 0.06 ms.

   A trap: `on_wear` spares reading everybody's armour, but it does not tell what is lost or kept through a death. Look again
   at `on_death` and `on_respawn` too, and let the play-test die with a set on.

   Memory runs out before time does: Flint gives a plugin 64 MB (`max_memory_mb`) and switches it off when it asks for
   more, and a table that grows needs three times its size for a moment. So for what is kept for each chunk or each player, count what 30
   players far apart come to, and let what is alike share one (`Open` in `plugins/groundswell/src/plugin.rs`). The benchmark's players
   stand together and don't show it.

   Large lists cost far more in a plugin that is built for an older plugin API, if the call that carries them has changed since: Flint's translator
   then hands them over number by number instead of all at once. Nearly every answer changed with 0.157 (`error`, `heard`), so whoever moves
   a hundred kilobytes at a time should be built for that or newer, as Horizons is: 0.49 to 0.21 ms a tick, together with fewer copies of its own.
   Many middling lists are as bad: Maps hands over some eight pictures of 20 KB a tick, and took 1.75 ms before and 1.23 after.
   `closely` shows it as "functions without a name".
   Many small calls add up as well: the Guide asks some hundred times how far a player is with an advancement, and 0.157 alone took a page from 0.28 to 0.24 ms.

   What did not work: giving each player's look a tick of its own. The first call after a pause costs several times what the
   next do (a command for each player, 30 at once: 0.6 ms; one at a time: 0.1 ms each, 3 ms in all). Ask one question
   about everybody instead (`execute at @a if ...`), and go on to each player only if the answer is yes.
   **What brings the world back to one core counts as well**, and no clock of a plugin shows it. Flint ticks one world on
   several cores when players are far apart and there are 200 mobs or more. While blocks tick, water flows
   or something blows up, a plugin that is told of it and looks at the world makes all of that wait for one
   core, and for as long as that work lasts. So:
   - `on_block_change` comes first. In Flint's own test the split took a tick from 81 to 50 ms, but only from 82 to 78 ms
     beside a plugin that hears every change. So say which ones are needed with
     `hear_changes` (plugin API 0.115), as Create, Essentials, Skills and Skywright do: with all plugins a tick took 28 to 45 ms before
     and 26 to 40 after, 2 to 5 less in each round (2026-12-25). `.afterwards()` belongs on a rule unless the plugin stops the change or needs the
     blocks around as they were: Create's vaults and tanks do. Flint stops sending an event for good after the answer
     `Unhandled`, so never give it for "not this time".
   - After it comes `on_entity_spawn`. Decide by the kind of the entity, which the event brings along, before asking the server anything.
   - In both, note what happened and look at the world in the next `on_timer`, if a player can't tell the difference.

   See it with players spread far apart, which the plugin's own scene does not have:

       tools/perf.py ../FLINT-MC/tools spread none <plugin> --build now=<flint>,<your files>

   What `<plugin>` has more than `none` in `mspt`, beyond its own time, is what it costs the rest of the server: cores that wait, but
   also the entities it puts there. One set of plugins takes about two minutes a round, and the rounds differ by up to 3 ms.
4. **Change it, and measure `before` against `after`** (two builds of the same Flint). Keep a change only if it is
   clearly better, by more than the rounds differ among themselves (`spread`).
5. **Nothing may play differently.** Run `cargo test -p <plugin>`, the plugin's own play-test
   (`tools/<plugin>_bot.py`) and the join test with all plugins together (`tools/join_test.sh`). An optimization that changes what
   a player sees, hears or can do is not one.
6. **Merge it.** One pull request here, reviewed by yourself and merged when it is ready, with the version in the plugin's
   `Cargo.toml` raised. A change to Flint is a pull request of its own on FLINT-MC, which the Flint
   project reviews and merges: never merge there. Put the new file in `/mnt/project-files/api-0.67/`, with a line in
   its README, and tell the coordinator that it is ready for the test server.
7. **Write down the numbers**, also when nothing was changed. Read the plugin's row on the page
   (`data/perf/plugins/<plugin>` in the page's data) into a file, then

       tools/perf.py row /tmp/after.json base now --old row.json --note "what was done" > new.json

   and put `new.json` in its place (`db_get`, then `db_write` with the version you read). `base` is always the first version, measured again in the same run, because
   two machines are never equally fast. That is what makes the numbers of different days comparable.

`embody` and `emotes` do nothing while the game runs, and `daybreak` only a look at its Bedrock players twice a second (see
`events.on_timer` in the results: the tick is rounded to nothing) and, in a storm, at where leaves shake (not in its scene:
put `s.con("weather thunder 1000000")` before `everyday` in a scratch copy), so it is their start that is compared. Flint's text says how
long that takes since `f96d83d`, not yet in the first Flint: name the new Flint for `base` too, with the first files. One start may
take five times what the next does, so `run` takes the median of ten in each round. Check as well that they still take
as good as nothing of a tick.

Maps draws for as many milliseconds a tick as its config allows, so while it has land to draw its time a tick says
little. How much it draws in that time counts too: `drawn` in the results, and `behind`, the tiles that still wait
(also those that changed and wait their few seconds on purpose). Fewer chunks drawn is no loss if fewer wait.

## The impact number

Each plugin tells the server's owner how heavy it is with a number from 1 (next to nothing) to 10 (a quarter of what a tick
has); each is for twice as much as the one before. Only that number is shown in the game: Wilson wants no details there
and no list of what takes the most. It is in `<plugin>/impact.txt`, goes from there into the plugin's own file
(crate `impact`), where Flint reads it, and into the Guide. How it is reckoned stands in `tools/perf.py` above `level`.

After a change that makes a plugin clearly faster, slower or able to do more, measure it anew before the pull request, build
the plugin again afterwards, and correct the number in the table of README.md:

    tools/perf.py ../FLINT-MC/tools impact <plugin> --build <flint>,<your files>

A run that changes nothing in the plugin leaves the number alone: near a border it would only jump to and fro. A new plugin needs
a scene, an `impact.txt`, `impact::stated!();` beside its `export!`, and its id in `measured!` in `plugins/guide/src/pages.rs`.

## Who hears of it

Write to the person only when something got faster (one or two sentences, with the numbers before and after) or when you need
something from them. A run that finds nothing ends without a message. Save to the project's memory only what the next runs
need and could not find in the code.

## When to stop

If nothing stands out, or what is left is within what the rounds differ, write down the numbers and end.
Do not make code harder to read for a gain nobody can measure. If the last two runs of a plugin found nothing, only
measure, unless the plugin changed since.

Another session may be working on the same plugin. Look at the open pull requests first, and leave the plugin alone if one
of them changes the same code.
