//! Every command: its names, who may use it by default, and what completes it.

pub mod economy;
pub mod fun;
pub mod info;
pub mod items;
pub mod kits;
pub mod messages;
pub mod moderation;
pub mod places;
pub mod players;
pub mod teleports;
pub mod worlds;

use crate::plugin::{Ctx, Essentials, Res};
use crate::{items as item, store};
use flint_plugin::server;

pub type Run = fn(&mut Essentials, &Ctx, &[String]) -> Res;

/// What a word of a command is, for tab completion.
#[derive(Clone, Copy)]
pub enum Arg {
    Any,
    Player,
    Home,
    Warp,
    Kit,
    Jail,
    Item,
    /// `sharpness:5` and the like after an item.
    Meta,
    Enchant,
    Effect,
    Mob,
    Lit(&'static [&'static str]),
    /// This and every word after it.
    Many(&'static Arg),
}

pub struct Cmd {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub about: &'static str,
    pub usage: &'static str,
    /// Operator level that has the command's permission unless /perm says otherwise.
    pub level: u8,
    pub run: Run,
    pub args: &'static [Arg],
}

impl Cmd {
    pub fn node(&self) -> String {
        format!("essentials.{}", self.name)
    }
}

/// Permissions besides the commands' own.
pub const NODES: &[(&str, &str, u8)] = &[
    ("back.death", "Return to where you died with /back", 0),
    ("back.others", "Send others back", 2),
    ("home.others", "Visit others' homes", 2),
    ("sethome.others", "Set and delete others' homes", 2),
    ("homes.unlimited", "Any number of homes", 4),
    ("warp.others", "Send others to warps", 2),
    ("spawn.others", "Send others to the spawn", 2),
    ("tptoggle.exempt", "Teleport requests reach players who turned them off", 2),
    ("tptoggle.others", "Turn others' teleport requests on or off", 2),
    ("tpr.others", "Send others somewhere random", 2),
    ("teleport.dimensions", "Teleport between dimensions where the config forbids it", 2),
    ("bypass.teleport-delay", "Teleport without the wait", 2),
    ("bypass.teleport-cooldown", "Teleport again at once", 2),
    ("bypass.teleport-move", "Move while waiting to teleport", 2),
    ("bypass.cooldown", "Commands without a cooldown", 2),
    ("bypass.cost", "Commands without a cost", 2),
    ("kits.exempt", "Kits without a cooldown or cost", 2),
    ("kit.others", "Give kits to others", 2),
    ("balance.others", "See others' balances", 0),
    ("sell.hand", "Sell what you hold", 0),
    ("sell.bulk", "Sell everything you carry", 0),
    ("afk.others", "Mark others as away", 2),
    ("afk.kickexempt", "Not kicked for being away", 2),
    ("chat.color", "Colours in chat", 2),
    ("chat.format", "Bold, italic and the like in chat", 2),
    ("chat.magic", "Scrambled text in chat", 4),
    ("chat.shout", "Reach everyone with ! when chat is local", 0),
    ("chat.ignoreexempt", "Heard by players who ignore you", 3),
    ("msg.color", "Colours in private messages", 2),
    ("msg.format", "Bold, italic and the like in private messages", 2),
    ("msg.magic", "Scrambled text in private messages", 4),
    ("msgtoggle.exempt", "Private messages reach players who turned them off", 2),
    ("msgtoggle.others", "Turn others' private messages on or off", 2),
    ("nick.color", "Colours in nicknames", 2),
    ("nick.format", "Bold, italic and the like in nicknames", 2),
    ("nick.magic", "Scrambled text in nicknames", 4),
    ("nick.others", "Change others' nicknames", 2),
    ("signs.color", "Colours on signs", 2),
    ("signs.format", "Bold, italic and the like on signs", 2),
    ("signs.magic", "Scrambled text on signs", 4),
    ("signs.use", "Use signs such as [Warp]", 0),
    ("signs.create", "Make signs such as [Warp]", 2),
    ("signs.trade", "Make [Trade] signs that swap your own goods", 0),
    ("mail.send", "Send mail", 0),
    ("mail.sendall", "Send mail to everyone", 3),
    ("socialspy.commands", "See the commands others type while spying", 3),
    ("notify", "Told about kicks, bans, mutes and jails", 2),
    ("helpop.receive", "Reads calls for help", 2),
    ("punish.exempt", "Cannot be kicked, banned, muted or jailed by a player", 4),
    ("seen.ip", "See addresses and other accounts from them", 3),
    ("heal.others", "Heal others", 2),
    ("feed.others", "Feed others", 2),
    ("god.others", "Make others invulnerable", 3),
    ("gamemode.others", "Change others' game mode", 2),
    ("potion.others", "Give others effects", 2),
    ("exp.others", "See and change others' experience", 2),
    ("clearinventory.others", "Clear others' inventories", 3),
    ("fly.others", "Let others fly", 2),
    ("speed.others", "Change others' speed", 2),
    ("vanish.others", "Hide others", 3),
    ("vanish.see", "See players who are hidden", 2),
    ("ext.others", "Put out others", 2),
    ("ice.others", "Freeze others", 2),
    ("ptime.others", "Change the time others see", 2),
    ("pweather.others", "Change the weather others see", 2),
    ("invsee.modify", "Change inventories you look into", 3),
    ("enderchest.others", "Look into others' ender chests", 3),
    ("enderchest.modify", "Change others' ender chests", 3),
    ("enchant.unsafe", "Enchantments beyond the game's levels", 3),
    ("repair.all", "Repair everything you carry at once", 2),
    ("editsign.others", "Change signs with /editsign", 2),
    ("reload", "Read the config again with /essentials reload", 4),
    ("build", "Build, where the config asks for this permission", 0),
    ("protect.bypass", "Use what the config's lists forbid", 3),
];

const ON_OFF: Arg = Arg::Lit(&["on", "off"]);

pub fn table() -> Vec<Cmd> {
    use Arg::*;
    let c = |name, aliases, about, usage, level, run: Run, args| Cmd { name, aliases, about, usage, level, run, args };
    vec![
        // Homes, warps, spawn and jails' places.
        c("home", &["homes"], "Go to one of your homes, or list them", "[name | player:name]", 0, places::home, &[Home]),
        c("sethome", &["createhome"], "Make a home where you stand", "[name | player:name]", 0, places::sethome, &[Home]),
        c("delhome", &["remhome", "rmhome"], "Delete a home", "<name | player:name>", 0, places::delhome, &[Home]),
        c("renamehome", &[], "Rename a home", "<name> <new name>", 0, places::renamehome, &[Home, Any]),
        c("warp", &["warps"], "Go to a warp, or list them", "[name] [player]", 0, places::warp, &[Warp, Player]),
        c("setwarp", &["createwarp"], "Make a warp where you stand", "<name>", 2, places::setwarp, &[Warp]),
        c("delwarp", &["remwarp", "rmwarp"], "Delete a warp", "<name>", 2, places::delwarp, &[Warp]),
        c("warpinfo", &[], "Where a warp is and who made it", "<name>", 2, places::warpinfo, &[Warp]),
        c("spawn", &[], "Go to the spawn", "[player]", 0, places::spawn, &[Player]),
        c("setspawn", &[], "Set the spawn where you stand", "[newcomers]", 3, places::setspawn, &[Lit(&["newcomers"])]),
        // Teleporting.
        c("tpa", &["call", "tpask"], "Ask to teleport to a player", "<player>", 0, teleports::tpa, &[Player]),
        c("tpahere", &[], "Ask a player to teleport to you", "<player>", 0, teleports::tpahere, &[Player]),
        c("tpaall", &[], "Ask everyone to teleport to you", "", 3, teleports::tpaall, &[]),
        c("tpaccept", &["tpyes"], "Accept a teleport request", "[player | *]", 0, teleports::tpaccept, &[Player]),
        c("tpdeny", &["tpno"], "Refuse a teleport request", "[player | *]", 0, teleports::tpdeny, &[Player]),
        c("tpacancel", &[], "Take back your teleport requests", "[player]", 0, teleports::tpacancel, &[Player]),
        c("tpauto", &[], "Accept every teleport request by itself", "[on | off]", 0, teleports::tpauto, &[ON_OFF]),
        c("tptoggle", &[], "Take teleport requests or not", "[on | off] [player]", 0, teleports::tptoggle, &[ON_OFF, Player]),
        c("tphere", &["s"], "Bring a player to you", "<player>", 2, teleports::tphere, &[Player]),
        c("tpo", &[], "Go to a player, whatever they prefer", "<player> [to player]", 2, teleports::tpo, &[Player, Player]),
        c("tpall", &[], "Bring everyone to you", "[player]", 3, teleports::tpall, &[Player]),
        c("tpoffline", &["otp"], "Go to where a player was last seen", "<player>", 2, teleports::tpoffline, &[Player]),
        c("tppos", &[], "Go to coordinates", "<x> <y> <z> [yaw] [pitch] [dimension]", 2, teleports::tppos, &[Any, Any, Any]),
        c("tpr", &["rtp", "wild"], "Go somewhere random and safe", "[player]", 0, teleports::tpr, &[Player]),
        c("settpr", &[], "Set where /tpr leads in this dimension", "<center | min | max | reset> [blocks]", 3, teleports::settpr, &[Lit(&["center", "min", "max", "reset"])]),
        c("back", &["return"], "Go back to where you were, or died", "[player]", 0, teleports::back, &[Player]),
        c("world", &[], "Go to another dimension", "[overworld | nether | end]", 2, teleports::world, &[Lit(&["overworld", "nether", "end"])]),
        c("top", &[], "Go to the highest block above you", "", 2, teleports::top, &[]),
        c("bottom", &[], "Go to the lowest free place below you", "", 2, teleports::bottom, &[]),
        c("jump", &["j", "jumpto"], "Go to the block you look at", "", 2, teleports::jump, &[]),
        // Kits.
        c("kit", &["kits"], "Take a kit, or see which there are", "[name] [player]", 0, kits::kit, &[Kit, Player]),
        c("showkit", &["kitpreview"], "Look at what is in a kit", "<name>", 0, kits::showkit, &[Kit]),
        c("createkit", &["kitcreate"], "Make a kit of what you carry", "<name> [cooldown | once]", 3, kits::createkit, &[Kit, Lit(&["once", "1h", "1d"])]),
        c("delkit", &["deletekit"], "Delete a kit made with /createkit", "<name>", 3, kits::delkit, &[Kit]),
        c("kitreset", &["resetkit"], "Let a player take a kit again at once", "<name> [player]", 3, kits::kitreset, &[Kit, Player]),
        // Money.
        c("balance", &["bal", "money"], "How much money someone has", "[player]", 0, economy::balance, &[Player]),
        c("balancetop", &["baltop"], "The richest players", "[page]", 0, economy::baltop, &[]),
        c("pay", &[], "Give a player some of your money", "<player> <amount>", 0, economy::pay, &[Player, Any]),
        c("paytoggle", &[], "Take payments or not", "[on | off]", 0, economy::paytoggle, &[ON_OFF]),
        c("payconfirmtoggle", &[], "Be asked before paying", "[on | off]", 0, economy::payconfirm, &[ON_OFF]),
        c("eco", &["economy"], "Change a player's money", "<give | take | set | reset> <player | *> [amount]", 3, economy::eco, &[Lit(&["give", "take", "set", "reset"]), Player, Any]),
        c("sell", &[], "Sell items to the server", "<hand | all | item> [amount]", 0, economy::sell, &[Item, Any]),
        c("worth", &["price"], "What an item sells for", "[item] [amount]", 0, economy::worth, &[Item, Any]),
        c("setworth", &[], "Set what an item sells for", "[item] <price>", 3, economy::setworth, &[Item, Any]),
        // Talking.
        c("msg", &["tell", "w", "m", "pm", "whisper"], "Write to a player privately", "<player> <message>", 0, messages::msg, &[Player, Any]),
        c("r", &["reply"], "Answer the last private message", "<message>", 0, messages::reply, &[]),
        c("rtoggle", &["replytoggle"], "Whether /r answers who wrote last or who you wrote to", "[on | off]", 0, messages::rtoggle, &[ON_OFF]),
        c("msgtoggle", &[], "Take private messages or not", "[on | off] [player]", 0, messages::msgtoggle, &[ON_OFF, Player]),
        c("me", &["action"], "Say what you do", "<what>", 0, messages::me, &[]),
        c("ignore", &["unignore"], "Stop hearing a player, or hear them again", "[player]", 0, messages::ignore, &[Player]),
        c("mail", &[], "Read and send mail", "<read | clear | send | sendtemp | sendall> ...", 0, messages::mail, &[Lit(&["read", "clear", "send", "sendtemp", "sendall"]), Player]),
        c("helpop", &["amsg", "ac"], "Ask the staff for help", "<message>", 0, messages::helpop, &[]),
        c("broadcast", &["bc", "bcast", "shout"], "Say something to everyone", "<message>", 2, messages::broadcast, &[]),
        c("broadcastworld", &["bcw"], "Say something to everyone in a dimension", "[dimension] <message>", 2, messages::broadcastworld, &[]),
        c("socialspy", &[], "Read others' private messages", "[on | off]", 3, messages::socialspy, &[ON_OFF]),
        c("nick", &["nickname"], "Change your nickname", "<nickname | off> | <player> <nickname | off>", 2, messages::nick, &[Player, Any]),
        c("realname", &[], "Who is behind a nickname", "<nickname>", 0, messages::realname, &[]),
        c("afk", &["away"], "Say that you are away", "[message]", 0, messages::afk, &[]),
        // Moderation.
        c("kick", &[], "Disconnect a player", "<player> [reason]", 3, moderation::kick, &[Player]),
        c("kickall", &[], "Disconnect everyone else", "[reason]", 4, moderation::kickall, &[]),
        c("ban", &[], "Ban a player", "<player> [reason]", 3, moderation::ban, &[Player]),
        c("tempban", &[], "Ban a player for a time", "<player> <time> [reason]", 3, moderation::tempban, &[Player, Lit(&["1h", "1d", "1w", "1mo"])]),
        c("banip", &["ban-ip"], "Ban an address", "<address | player> [reason]", 3, moderation::banip, &[Player]),
        c("tempbanip", &[], "Ban an address for a time", "<address | player> <time> [reason]", 3, moderation::tempbanip, &[Player, Lit(&["1h", "1d", "1w", "1mo"])]),
        c("unban", &["pardon"], "Lift a ban", "<player>", 3, moderation::unban, &[Any]),
        c("unbanip", &["pardon-ip", "pardonip"], "Lift the ban of an address", "<address | player>", 3, moderation::unbanip, &[Any]),
        c("bans", &["banlist"], "Who is banned", "[page]", 3, moderation::banlist, &[]),
        c("mute", &["unmute", "silence"], "Stop a player from talking, or let them", "<player> [time] [reason]", 3, moderation::mute, &[Player, Lit(&["10m", "1h", "1d"])]),
        c("jail", &["unjail", "togglejail"], "Put a player in jail, or let them out", "<player> [jail] [time] [reason]", 3, moderation::jail, &[Player, Jail, Lit(&["10m", "1h", "1d"])]),
        c("jails", &[], "The jails there are", "", 3, moderation::jails, &[]),
        c("jailedplayers", &["jailed"], "Who is in jail", "", 3, moderation::jailedplayers, &[]),
        c("setjail", &["createjail"], "Make a jail where you stand", "<name>", 3, moderation::setjail, &[Jail]),
        c("deljail", &["remjail", "rmjail"], "Delete a jail", "<name>", 3, moderation::deljail, &[Jail]),
        c("history", &["punishments"], "What a player was punished for", "<player>", 3, moderation::history, &[Player]),
        c("sudo", &[], "Make a player run a command", "<player | *> <command | c:message>", 4, moderation::sudo, &[Player, Any]),
        // Players.
        c("heal", &[], "Heal and feed", "[player]", 2, players::heal, &[Player]),
        c("feed", &["eat"], "Fill the hunger bar", "[player]", 2, players::feed, &[Player]),
        c("god", &["godmode", "tgm"], "Take no damage", "[player] [on | off]", 3, players::god, &[Player, ON_OFF]),
        c("fly", &["flight"], "Fly outside creative mode", "[player] [on | off]", 2, players::fly, &[Player, ON_OFF]),
        c("speed", &[], "Fly or walk faster (1 is normal)", "[fly | walk] <0-10> [player]", 2, players::speed, &[Lit(&["fly", "walk"]), Any, Player]),
        c("vanish", &["v"], "Hide from other players, or come back", "[player] [on | off]", 2, players::vanish, &[Player, ON_OFF]),
        c("gm", &[], "Change game mode", "<survival | creative | adventure | spectator> [player]", 2, players::gm, &[Lit(&["survival", "creative", "adventure", "spectator"]), Player]),
        c("gms", &[], "Survival mode", "[player]", 2, players::gms, &[Player]),
        c("gmc", &[], "Creative mode", "[player]", 2, players::gmc, &[Player]),
        c("gma", &[], "Adventure mode", "[player]", 2, players::gma, &[Player]),
        c("gmsp", &[], "Spectator mode", "[player]", 2, players::gmsp, &[Player]),
        c("exp", &[], "See or change experience", "[show | give | set | reset] [player] [points | 5L]", 2, players::exp, &[Lit(&["show", "give", "set", "reset"]), Player, Any]),
        c("potion", &["effects"], "Give effects", "<effect | clear> [seconds] [level] [player]", 2, players::potion, &[Effect, Any, Any, Player]),
        c("burn", &[], "Set a player on fire", "<player> <seconds>", 3, players::burn, &[Player, Any]),
        c("ext", &["extinguish"], "Put out a fire", "[player]", 2, players::ext, &[Player]),
        c("ice", &["freeze"], "Freeze a player for ten seconds", "[player]", 3, players::ice, &[Player]),
        c("ping", &["latency"], "How long the server takes to reach someone", "[player]", 0, players::ping, &[Player]),
        c("suicide", &[], "Die", "", 0, players::suicide, &[]),
        c("whois", &[], "What there is to know about a player", "<player>", 2, players::whois, &[Player]),
        c("seen", &["alts"], "When a player was last here", "<player | address>", 0, players::seen, &[Player]),
        c("playtime", &[], "How long someone has played", "[player]", 0, players::playtime, &[Player]),
        c("list", &["online", "who"], "Who is online", "", 0, players::list, &[]),
        c("near", &["nearby"], "Players around you", "[blocks]", 2, players::near, &[]),
        c("getpos", &["coords", "whereami"], "Where someone is", "[player]", 0, players::getpos, &[Player]),
        c("compass", &["direction"], "Which way you face", "", 0, players::compass, &[]),
        c("depth", &["height"], "How far you are from sea level", "", 0, players::depth, &[]),
        // Items.
        c("i", &[], "Give yourself an item", "<item> [amount] [enchantment:level name:... lore:...]", 2, items::item, &[Item, Any, Many(&Meta)]),
        c("more", &[], "Fill the stack in your hand", "[amount]", 2, items::more, &[]),
        c("itemdb", &[], "What the item in your hand is", "[item]", 0, items::itemdb, &[Item]),
        c("itemname", &["rename"], "Name the item in your hand", "[name]", 2, items::itemname, &[]),
        c("itemlore", &["lore"], "Lines under the name of the item in your hand", "<add | set | clear> [line] [text]", 2, items::itemlore, &[Lit(&["add", "set", "clear"])]),
        c("enchant", &[], "Enchant the item in your hand", "<enchantment> [level]", 2, items::enchant, &[Enchant, Any]),
        c("repair", &["fix"], "Repair what you hold, or everything", "[hand | all]", 2, items::repair, &[Lit(&["hand", "all"])]),
        c("hat", &[], "Wear what you hold on your head", "[remove]", 0, items::hat, &[Lit(&["remove"])]),
        c("skull", &["playerhead"], "Get a player's head", "[player]", 2, items::skull, &[Player]),
        c("book", &[], "Open a signed book for writing, or change its title or author", "[title | author] [text]", 2, items::book, &[Lit(&["title", "author"])]),
        c("firework", &[], "Change or launch the fireworks in your hand", "<power <1-3> | fire [n] | clear | shape:... color:... fade:... trail twinkle>", 2, items::firework, &[Many(&Lit(&["power", "fire", "clear", "shape:ball", "shape:large_ball", "shape:star", "shape:creeper", "shape:burst", "color:red", "color:blue", "color:green", "color:yellow", "color:white", "fade:red", "trail", "twinkle"]))]),
        c("condense", &["compact", "blocks"], "Pack ingots, gems and the like into blocks", "[item]", 0, items::condense, &[Item]),
        c("clearinventory", &["ci"], "Empty an inventory", "[player] [item | **] [amount]", 2, items::clearinventory, &[Player, Item, Any]),
        c("clearinventoryconfirmtoggle", &[], "Be asked before /clearinventory", "[on | off]", 2, items::clearconfirm, &[ON_OFF]),
        c("invsee", &["inventorysee"], "Open a player's inventory", "<player>", 2, items::invsee, &[Player]),
        c("enderchest", &["echest", "endersee", "ec"], "Open an ender chest", "[player]", 2, items::enderchest, &[Player]),
        c("workbench", &["craft", "wb", "crafting"], "Open a crafting table", "", 2, items::workbench, &[]),
        c("anvil", &[], "Open an anvil", "", 2, items::anvil, &[]),
        c("grindstone", &[], "Open a grindstone", "", 2, items::grindstone, &[]),
        c("cartographytable", &["cartography", "carttable"], "Open a cartography table", "", 2, items::cartography, &[]),
        c("loom", &[], "Open a loom", "", 2, items::loom, &[]),
        c("smithingtable", &["smithing", "smithtable"], "Open a smithing table", "", 2, items::smithing, &[]),
        c("stonecutter", &[], "Open a stonecutter", "", 2, items::stonecutter, &[]),
        c("disposal", &["trash", "bin"], "Throw things away for good", "", 0, items::disposal, &[]),
        c("powertool", &["pt"], "Run a command by using the item in your hand", "[command | a:command | c:message | l: | d:]", 3, items::powertool, &[]),
        c("powertooltoggle", &["ptt"], "Switch your powertools off or on", "[on | off]", 3, items::powertooltoggle, &[ON_OFF]),
        c("unlimited", &["ul"], "Never run out of a block you place", "<item | list | clear>", 3, items::unlimited, &[Item]),
        // The world.
        c("day", &[], "Make it day", "", 2, worlds::day, &[]),
        c("night", &[], "Make it night", "", 2, worlds::night, &[]),
        c("noon", &[], "Make it noon", "", 2, worlds::noon, &[]),
        c("sun", &["clearsky"], "Clear the sky", "[time]", 2, worlds::sun, &[]),
        c("rain", &[], "Let it rain", "[time]", 2, worlds::rain, &[]),
        c("storm", &["thunder"], "Start a thunderstorm", "[time]", 2, worlds::storm, &[]),
        c("ptime", &["playertime"], "A time of day only you see (with @ it stands still)", "<time | @time | reset> [player]", 2, worlds::ptime, &[Lit(&["day", "noon", "sunset", "night", "midnight", "@day", "@night", "reset"]), Player]),
        c("pweather", &["playerweather"], "A weather only you see", "<sun | rain | storm | reset> [player]", 2, worlds::pweather, &[Lit(&["sun", "rain", "storm", "reset"]), Player]),
        c("lightning", &["smite", "shock"], "Strike with lightning", "[player]", 3, worlds::lightning, &[Player]),
        c("tree", &[], "Grow a tree where you look", "[kind]", 3, worlds::tree, &[Lit(worlds::TREE_NAMES)]),
        c("bigtree", &[], "Grow a big tree where you look", "[spruce | jungle | dark_oak]", 3, worlds::bigtree, &[Lit(&["spruce", "jungle", "dark_oak"])]),
        c("break", &[], "Remove the block you look at", "", 3, worlds::break_block, &[]),
        c("spawnmob", &["mob"], "Spawn mobs where you look", "<mob[,rider...]> [amount] [baby] [name:...]", 3, worlds::spawnmob, &[Mob, Any]),
        c("spawner", &["changems"], "Change the spawner you look at", "<mob> [delay]", 3, worlds::spawner, &[Mob, Any]),
        c("remove", &["butcher", "killall"], "Remove mobs and things around", "<monsters | animals | mobs | drops | arrows | boats | minecarts | xp | paintings | all | mob> [blocks]", 3, worlds::remove, &[Lit(worlds::GROUPS), Any]),
        c("editsign", &["sign"], "Change the sign you look at", "<set <1-4> <text> | clear [1-4] | copy | paste>", 2, worlds::editsign, &[Lit(&["set", "clear", "copy", "paste"]), Lit(&["1", "2", "3", "4"])]),
        // Fun.
        c("fireball", &[], "Throw a fireball", "[small | large | arrow | skull | egg | snowball | dragon | wind]", 3, fun::fireball, &[Lit(fun::BALLS)]),
        c("kittycannon", &[], "Throw an exploding cat", "", 3, fun::kittycannon, &[]),
        c("beezooka", &[], "Throw an exploding bee", "", 3, fun::beezooka, &[]),
        c("antioch", &["grenade"], "Drop lit TNT where you look", "", 3, fun::antioch, &[]),
        c("nuke", &[], "Rain TNT on players", "[player]", 4, fun::nuke, &[Player]),
        // The server.
        c("motd", &[], "The message of the day", "", 0, info::motd, &[]),
        c("rules", &[], "The rules of this server", "", 0, info::rules, &[]),
        c("info", &["about"], "About this server", "", 0, info::info, &[]),
        c("gc", &["lag", "tps", "uptime"], "How the server is doing", "", 2, info::gc, &[]),
        c("pong", &["echo"], "Pong!", "[text]", 0, info::pong, &[]),
        c("essentials", &["ess"], "This plugin's commands, or reload its config", "[help [page] | reload | version]", 0, info::essentials, &[Lit(&["help", "reload", "version"])]),
    ]
}

/// What could be typed for a word.
pub fn complete(e: &Essentials, ctx: &Ctx, arg: Arg, typed: &str) -> Vec<String> {
    let own = |it: &mut dyn Iterator<Item = &'static str>| it.map(String::from).collect::<Vec<_>>();
    match arg {
        Arg::Any => Vec::new(),
        Arg::Player => {
            let seen: Vec<_> = server::online_players().into_iter().filter(|p| ctx.sees(p)).collect();
            let mut v: Vec<String> = seen.iter().map(|p| p.name.clone()).collect();
            v.extend(seen.iter().filter_map(|p| e.online.get(&p.uuid)).filter_map(|s| s.user.nick.as_deref().map(crate::text::plain)));
            v
        }
        Arg::Home => match (typed.split_once(':'), ctx.may("home.others")) {
            (Some((who, _)), true) => {
                e.find_user(who).ok().and_then(|u| store::homes(&u.uuid).ok()).unwrap_or_default().into_iter().map(|(h, _)| format!("{who}:{h}")).collect()
            }
            _ => store::homes(ctx.uuid()).unwrap_or_default().into_iter().map(|(h, _)| h).collect(),
        },
        Arg::Warp => e.warps.values().map(|w| w.name.clone()).collect(),
        Arg::Kit => kits::visible(e, ctx),
        Arg::Jail => e.jails.values().map(|w| w.name.clone()).collect(),
        Arg::Item => own(&mut ["hand", "all"].into_iter().chain(item::item_names())),
        Arg::Meta => own(&mut item::ENCHANTMENTS.iter().map(|(n, _)| *n)).into_iter().map(|n| n + ":").chain(["name:", "lore:", "unbreakable", "damage:"].map(String::from)).collect(),
        Arg::Enchant => own(&mut item::ENCHANTMENTS.iter().map(|(n, _)| *n)),
        Arg::Effect => own(&mut item::effect_names().chain(["clear"])),
        Arg::Mob => own(&mut item::entity_names()),
        Arg::Lit(l) => own(&mut l.iter().copied()),
        Arg::Many(a) => complete(e, ctx, *a, typed),
    }
}

/// `on` and `off` as typed, or the other of what it is now.
pub fn switch(arg: Option<&String>, now: bool) -> Res<bool> {
    match arg.map(|a| a.to_ascii_lowercase()).as_deref() {
        None => Ok(!now),
        Some("on" | "true" | "yes") => Ok(true),
        Some("off" | "false" | "no") => Ok(false),
        Some(_) => Err(crate::plugin::Fail::Usage),
    }
}

pub fn on_off(v: bool) -> &'static str {
    if v { "§aon" } else { "§coff" }
}

/// A page of a long list: the lines of page `arg`, with a header.
pub fn page(ctx: &Ctx, title: &str, lines: &[String], arg: Option<&String>, command: &str) -> Res {
    const PER: usize = 9;
    let pages = lines.len().div_ceil(PER).max(1);
    let n = match arg {
        None => 1,
        Some(a) => a.parse::<usize>().map_err(|_| "Which page? Give a number")?.clamp(1, pages),
    };
    ctx.say(if pages > 1 { format!("§6{title} §7(page {n} of {pages})") } else { format!("§6{title}") });
    for l in lines.iter().skip((n - 1) * PER).take(PER) {
        ctx.say(l);
    }
    if n < pages {
        ctx.say(format!("§7More: §e/{command} {}", n + 1));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_are_unique_and_valid() {
        let mut seen = HashSet::new();
        for c in table() {
            for n in std::iter::once(&c.name).chain(c.aliases) {
                assert!(seen.insert(*n), "/{n} twice");
                assert!(n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{n}");
            }
        }
        let mut nodes: HashSet<&str> = table().iter().map(|c| c.name).collect();
        for (n, _, _) in NODES {
            assert!(nodes.insert(n), "{n} twice");
        }
    }

    /// Every permission the code asks about is declared (an undeclared one needs level 4).
    #[test]
    fn permissions_are_declared() {
        let known: HashSet<String> = table().iter().map(|c| c.name.to_string()).chain(NODES.iter().map(|n| n.0.to_string())).collect();
        let sources = [
            include_str!("../plugin.rs"), include_str!("../chat.rs"), include_str!("../teleport.rs"), include_str!("../protect.rs"), include_str!("../signs.rs"),
            include_str!("economy.rs"), include_str!("fun.rs"), include_str!("info.rs"), include_str!("items.rs"), include_str!("kits.rs"),
            include_str!("messages.rs"), include_str!("moderation.rs"), include_str!("places.rs"), include_str!("players.rs"),
            include_str!("teleports.rs"), include_str!("worlds.rs"),
        ];
        for s in sources {
            for (call, prefix) in [("has_permission(\"", "essentials."), (".may(\"", ""), (".need(\"", ""), ("notify(\"", "")] {
                for part in s.split(call).skip(1) {
                    let node = part.split('"').next().unwrap();
                    let node = node.strip_prefix(prefix).unwrap_or(node);
                    assert!(known.contains(node) || node.starts_with("minecraft."), "{node} is not declared");
                }
            }
        }
    }
}
