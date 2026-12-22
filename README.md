# Flint MC plugins

Official plugins for the [Flint](https://github.com/SiderealEmu/FLINT-MC) Minecraft server.
Each plugin is one `.wasm` file that works for Java and Bedrock players alike, with nothing
to install on their side.

| Plugin | What it is |
|---|---|
| [`create`](create) | A port of the Create mod: rotational power, stress, and the machines that run on it |
| [`essentials`](essentials) | Server management: homes, warps, teleports, kits, economy, moderation, signs and more, about 140 commands |
| [`maps`](maps) | A minimap on the screen in the game, and a live web map of the world, flat and in 3D |
| [`skills`](skills) | mcMMO-style skills: 19 skills that level as you play, with perks, timed abilities, parties and leaderboards |
| [`skywright`](skywright) | Ships built out of blocks that fly on hot air, buoystones and airscrews, and carts that drive on wheels |
| [`uniquemobs`](uniquemobs) | Zombies and skeletons with their own faces and clothes (custom heads too), and mini-bosses with gear, traits and loot |
| [`waystones`](waystones) | Fast travel between places you have found: waystones, sharestones, warp plates, scrolls and portals |
| [`wildlands`](wildlands) | 94 new overworld biomes made of vanilla blocks: maple forests, painted mesas, volcanoes, floating isles, crystal caves |

## Building

You need Rust 1.89 or newer and the WebAssembly target:

```sh
rustup target add wasm32-wasip2
cargo build --release --target wasm32-wasip2
```

Each plugin lands in `target/wasm32-wasip2/release/<name>.wasm`. Copy it into a Flint
server's `plugins/` folder and restart the server (or `/plugins reload`).

A Flint server only loads plugins built for its own plugin API version. The plugins here are
built for 0.33 (the version of `flint-plugin` in `Cargo.lock`).

`cargo test` runs the plugins' own tests (the parts that need no server).

## Testing on a real server

`tools/create_bot.py` plays the Create plugin on a running Flint server with Flint's
scripted Java client: it builds machines with `/setblock` and checks what they do. See the
top of the file for how to run it. `tools/essentials_bot.py` does the same for Essentials,
with three players, `tools/waystones_bot.py` for Waystones, `tools/skywright_bot.py` for
Skywright, `tools/maps_bot.py` for Maps, `tools/uniquemobs_bot.py` for Unique Mobs,
`tools/wildlands_bot.py` for Wildlands, and
`tools/skills_bot.py` for Skills, where fourteen bots mine, fight, fish and brew at the same
time.
