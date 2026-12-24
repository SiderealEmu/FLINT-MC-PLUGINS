# Embody

Look down and there you are: your chest, your legs and the armor you wear, walking, sneaking and
sitting as you do. The hand and what it holds stay as they are.

- **Bedrock**: it works by itself, through the server's resource pack. A character creator's skin
  is drawn in the plain colours of its shirt, trousers and shoes, because the pack cannot know how such
  a skin is laid out. Armor trims do not show.
- **Java**: it needs the [Flint companion mod](https://github.com/SiderealEmu/FLINT-MC/tree/main/companion)
  0.13.0 or newer. Without it the game looks as ever.
- `/body` turns it off and on for you alone (`/body on`, `/body off`). The server remembers it.

Nothing is drawn while you swim, crawl, glide, sleep or watch as a spectator, and the head and arms are
never drawn: you would look at them from inside.

Flint does the drawing (`Content::own_body` in its plugin API, 0.100 and newer; the files are made in
`src/plugin/own_body.rs` there). This plugin asks for it and keeps who does not want it.

## Tests

`tools/embody_bot.py` plays a Java player who turns it off and on and joins again;
`tools/embody_bedrock.js` reads what a Bedrock game is told of its player's body and armor. The Java side
has been looked at in the real game. The Bedrock side has not been seen on a device yet: its sizes
come from Mojang's own files.
