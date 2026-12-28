# Relish

What food does for you, where the game keeps quiet about it. For Java and Bedrock players alike.

- **Saturation.** Behind the hunger bar is a second one that is used up first and that the game never shows. It is a golden
  edge around the drumsticks, from the right as they fill. When the gold is gone, the bar starts to go down.
- **Before you bite.** With food in your hand, darker drumsticks, a paler gold and darker hearts show what it would fill and
  heal: by the health that comes back while you are full, and by the effects of golden apples.
- **Under the name.** Every food says in small drumsticks how much hunger (brown) and saturation (gold) it gives. That goes
  for food of other plugins too, with nothing for them to do.
- **New pictures** for 40 foods of the game, all drawn by `tools/gen_relish.py`.

The signs on the bars are there in survival and adventure mode. While you ride a horse, Java has its hearts in place of the
hunger bar, and nothing is drawn there. They come with the server's resource pack, so a Java player who refuses the pack does
not see them, and has boxes in place of the signs under the names. On Java they share their place with the line above the hotbar: while a message in other than plain English
letters stands there, they are gone for a moment.

## Commands

| Command | What it does |
|---|---|
| `/relish` | Your hunger, saturation and health in numbers |
| `/relish off`, `/relish on` | The game's own bars, or ours again. Only for you, and kept |

## Settings

`config.toml` switches off the `pictures`, the `lines` under a food's name or the `bars` for the whole server.

## Tests

`cargo test -p relish`, and on a running server `tools/relish_bedrock.js`. "Relish: a hungry bite" in Test Bench is for the eye.
