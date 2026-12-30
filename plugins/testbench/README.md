# Test Bench for Flint

Some things only a person in the real game can judge: whether a block turns, whether a screen
looks right. Test Bench gives operators an item that opens a list of such tests. Pick one, press
Start, look, and use the item again to answer with buttons. No commands to type, which matters
on a console. It works alike on Bedrock and Java.

Drop `testbench.wasm` into the server's `plugins/` folder and restart.

- An operator gets the **Tests** item once. Dropping it puts it away, `/tests item` brings it back.
- The list has what runs on top, then the tests you have not answered yet, then the others, each by name.
- `/tests` opens the list, `/tests run <test>` starts one, `/tests stop [test]` ends one or all (the
  console can do that too).
- A test that is running when the server stops is cleared away at the next start.
- Tests run commands as the console, so everything here needs the permission `testbench.use`
  (operators of level 4). It is asked again at each click.

## The answers

Each answer is a line in `plugins/testbench/results.jsonl`, and in the server's log:

```json
{"time":1798146000,"test":"look3","question":"Red","answer":"All right","player":"Alex","edition":"bedrock","flint":"0.9.0"}
```

The last line of a player about a question counts. Starting a test again begins a new round.

## Adding a test

Put a file into `plugins/testbench/tests/`, such as `glow.toml`. It is in the list at once, without a
reload. One with the name of a test that comes along takes its place. A file with a mistake is in
the list in red, and says what is wrong.

```toml
name = "Glowing block"              # up to about 20 letters
about = "Does the lamp glow?"       # a line in the list
look = "Go somewhere dark. A lamp appears beside you."   # what to do and what to look for
start = ["setblock ~1 ~ ~ minecraft:sea_lantern", "/tutorial"]
stop = ["setblock ~1 ~ ~ minecraft:air"]
answers = ["Yes", "No"]             # up to 5; for every question without its own

[[every]]                           # over and over while it runs
ticks = 20
run = ["particle minecraft:flame ~1 ~1 ~"]

[[ask]]
name = "Lamp"
about = "Is it bright around it?"
answers = ["Yes", "A little", "No"]
```

Only `name` is needed. The console runs the commands where the player stood at the start, also
those of `stop` and `every`, so `~` always means the same place. A command in `start` with a `/` before
it is run by the player themselves, as if they had typed it: for screens, and for commands of plugins.
Those come last. `camera` (of Bedrock) runs without a place, so give it coordinates and no `~`. The others are not told in the chat (the game rule `send_command_feedback` is off while they run), and what the ones in `start` answer is in the server's log. If a test leaves entities behind, have it
`forceload` its place until it stops, or `stop` misses them when the player is far away.

Tests that come with this plugin are in `data/tests` (and in `BUNDLED` in `src/tests.rs`).

## For other plugins

A plugin can bring tests of its own. Send the same text, with an `id`, whenever the bench asks:

```rust
fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
    if topic == "testbench:tests?" {
        server::publish("testbench:test", include_str!("../data/my_test.toml"));
    }
    Outcome::Allow   // never Unhandled, or Flint sends no more messages
}
```

Send it in `enable` too, for when only your plugin is reloaded. Its commands can be your
plugin's own (`"/myplugin show"`). Such a command runs only after everything else in `start`, `stop` or
`every`, as Flint holds it back until Test Bench is done with its turn.

## Testing

`tools/testbench_bot.py` plays it as a Java player and `tools/testbench_bedrock.js` as a Bedrock player,
on a running server. How they look on a real console is not known yet.
