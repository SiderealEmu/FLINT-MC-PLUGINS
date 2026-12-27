//! What is in the books on a shelf: a line of one of them.

const LINES: &[&str] = &[
    "\"Chapter one. It was raining, and nobody had shut the chicken coop.\"",
    "\"To make a good stew, begin the day before.\"",
    "Somebody has pressed a poppy between the pages.",
    "\"The third pig, who had read a little about bricks...\"",
    "A shopping list falls out: string, eggs, string, more string.",
    "\"On the Keeping of Bees. First: do not run.\"",
    "The last page is missing. Of course it is.",
    "\"He never did find the other boot.\"",
    "It is a book of maps. All of them are of the same hill.",
    "\"Knots, Volume Two.\" There is no volume one.",
    "Every margin is full of small drawings of cats.",
    "\"A lantern is only a very patient fire.\"",
    "\"Dear diary, today I dug straight down. I shall not do it again.\"",
    "The corner of page forty is folded. Nobody came back for it.",
    "\"Turnips: A Defence.\"",
    "\"...and that is why the lighthouse keeper does not play cards.\"",
    "It smells of smoke and apples.",
    "\"If you can hear the cave, the cave can hear you.\"",
    "This one is hollow. Whatever was in it is gone.",
    "\"The goat was not sorry, then or later.\"",
    "\"How to Whistle, With Pictures.\"",
    "A long poem about a short walk.",
    "\"Property of the library. Due back a very long time ago.\"",
    "\"Measure twice, cut once, blame the saw.\"",
];

pub fn line(n: usize) -> &'static str {
    LINES[n % LINES.len()]
}
