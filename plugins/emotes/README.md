# Menu Emote

On Bedrock, any emote opens the server's main menu (the [Guide](../guide)'s `/menu`). Other
players see the emote as usual. Java has no emotes; there the G key does the same.

A player who wants to emote without the menu types `/menu emote off`, or presses the button on
the menu's *Shortcuts* page. `emote = false` in `plugins/guide/config.toml` turns it off for
everyone.

It needs the Guide, and a Flint server with plugin API 0.86. That is newer than what the other
plugins here need, which is why this is a file of its own: all it does is publish the player's
uuid on the topic `guide:emote`. On an older server leave it out; everything else works
without it.

`tools/guide_bedrock.js` tests it with a scripted player.
