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
    ("back.death", "Return to your death location with /back", 0),
    ("back.others", "Teleport other players to their previous location", 2),
    ("home.others", "Visit other players' homes", 2),
    ("sethome.others", "Set and delete other players' homes", 2),
    ("homes.unlimited", "Unlimited homes", 4),
    ("warp.others", "Warp other players", 2),
    ("spawn.others", "Send other players to spawn", 2),
    ("tptoggle.exempt", "Send teleport requests to players with requests disabled", 2),
    ("tptoggle.others", "Toggle other players' teleport requests", 2),
    ("tpr.others", "Randomly teleport other players", 2),
    ("teleport.dimensions", "Bypass cross-dimension teleport restrictions", 2),
    ("bypass.teleport-delay", "Bypass teleport warmup delay", 2),
    ("bypass.teleport-cooldown", "Bypass teleport cooldown", 2),
    ("bypass.teleport-move", "Move during teleport warmup", 2),
    ("bypass.cooldown", "Bypass command cooldowns", 2),
    ("bypass.cost", "Bypass command costs", 2),
    ("kits.exempt", "Bypass kit cooldowns and costs", 2),
    ("kit.others", "Give kits to other players", 2),
    ("balance.others", "Check other players' balances", 0),
    ("sell.hand", "Sell the item in your hand", 0),
    ("sell.bulk", "Sell all items in your inventory", 0),
    ("afk.others", "Mark other players as AFK", 2),
    ("afk.kickexempt", "Exempt from AFK kick", 2),
    ("chat.color", "Use color codes in chat", 2),
    ("chat.format", "Use formatting codes in chat", 2),
    ("chat.magic", "Use obfuscated text in chat", 4),
    ("chat.shout", "Use ! to broadcast in local chat mode", 0),
    ("chat.ignoreexempt", "Bypass player /ignore lists", 3),
    ("msg.color", "Use color codes in private messages", 2),
    ("msg.format", "Use formatting codes in private messages", 2),
    ("msg.magic", "Use obfuscated text in private messages", 4),
    ("msgtoggle.exempt", "Message players who have private messages disabled", 2),
    ("msgtoggle.others", "Toggle private messages for other players", 2),
    ("nick.color", "Use color codes in nicknames", 2),
    ("nick.format", "Use formatting codes in nicknames", 2),
    ("nick.magic", "Use obfuscated text in nicknames", 4),
    ("nick.others", "Change other players' nicknames", 2),
    ("signs.color", "Use color codes on signs", 2),
    ("signs.format", "Use formatting codes on signs", 2),
    ("signs.magic", "Use obfuscated text on signs", 4),
    ("signs.use", "Use special signs like [Warp]", 0),
    ("signs.create", "Create special signs like [Warp]", 2),
    ("signs.trade", "Create player [Trade] signs", 0),
    ("mail.send", "Send mail", 0),
    ("mail.sendall", "Send mail to all players", 3),
    ("socialspy.commands", "View players' commands in social spy", 3),
    ("notify", "Receive kick, ban, mute, and jail notifications", 2),
    ("helpop.receive", "Receive /helpop staff requests", 2),
    ("punish.exempt", "Exempt from kicks, bans, mutes, and jails", 4),
    ("seen.ip", "View player IP addresses and linked accounts", 3),
    ("heal.others", "Heal other players", 2),
    ("feed.others", "Feed other players", 2),
    ("god.others", "Toggle god mode for other players", 3),
    ("gamemode.others", "Change other players' game mode", 2),
    ("potion.others", "Apply potion effects to other players", 2),
    ("exp.others", "View and modify other players' XP", 2),
    ("clearinventory.others", "Clear other players' inventories", 3),
    ("fly.others", "Toggle flight for other players", 2),
    ("speed.others", "Change other players' movement speed", 2),
    ("vanish.others", "Toggle vanish for other players", 3),
    ("vanish.see", "See vanished players", 2),
    ("ext.others", "Extinguish other players", 2),
    ("ice.others", "Freeze other players", 2),
    ("ptime.others", "Change other players' client time", 2),
    ("pweather.others", "Change other players' client weather", 2),
    ("invsee.modify", "Modify other players' inventories via /invsee", 3),
    ("enderchest.others", "View other players' ender chests", 3),
    ("enderchest.modify", "Modify other players' ender chests", 3),
    ("enchant.unsafe", "Apply enchantments above normal limits", 3),
    ("repair.all", "Repair all items in your inventory", 2),
    ("editsign.others", "Edit signs with /editsign", 2),
    ("reload", "Reload the config with /essentials reload", 4),
    ("build", "Build when build protection is enabled", 0),
    ("protect.bypass", "Bypass item and block protection restrictions", 3),
];

const ON_OFF: Arg = Arg::Lit(&["on", "off"]);

pub fn table() -> Vec<Cmd> {
    use Arg::*;
    let c = |name, aliases, about, usage, level, run: Run, args| Cmd { name, aliases, about, usage, level, run, args };
    vec![
        // Homes, warps, spawn and jails' places.
        c("home", &["homes"], "Teleport to a home or list your homes", "[name | player:name]", 0, places::home, &[Home]),
        c("sethome", &["createhome"], "Set a home at your current location", "[name | player:name]", 0, places::sethome, &[Home]),
        c("delhome", &["remhome", "rmhome"], "Delete a home", "<name | player:name>", 0, places::delhome, &[Home]),
        c("renamehome", &[], "Rename a home", "<name> <new name>", 0, places::renamehome, &[Home, Any]),
        c("warp", &["warps"], "Teleport to a warp or list warps", "[name] [player]", 0, places::warp, &[Warp, Player]),
        c("setwarp", &["createwarp"], "Create a warp at your current location", "<name>", 2, places::setwarp, &[Warp]),
        c("delwarp", &["remwarp", "rmwarp"], "Delete a warp", "<name>", 2, places::delwarp, &[Warp]),
        c("warpinfo", &[], "Show a warp's location and creator", "<name>", 2, places::warpinfo, &[Warp]),
        c("spawn", &[], "Teleport to spawn", "[player]", 0, places::spawn, &[Player]),
        c("setspawn", &[], "Set the server spawn at your location", "[newcomers]", 3, places::setspawn, &[Lit(&["newcomers"])]),
        // Teleporting.
        c("tpa", &["call", "tpask"], "Request to teleport to a player", "<player>", 0, teleports::tpa, &[Player]),
        c("tpahere", &[], "Request a player to teleport to you", "<player>", 0, teleports::tpahere, &[Player]),
        c("tpaall", &[], "Request all players to teleport to you", "", 3, teleports::tpaall, &[]),
        c("tpaccept", &["tpyes"], "Accept a teleport request", "[player | *]", 0, teleports::tpaccept, &[Player]),
        c("tpdeny", &["tpno"], "Deny a teleport request", "[player | *]", 0, teleports::tpdeny, &[Player]),
        c("tpacancel", &[], "Cancel your pending teleport requests", "[player]", 0, teleports::tpacancel, &[Player]),
        c("tpauto", &[], "Automatically accept incoming teleport requests", "[on | off]", 0, teleports::tpauto, &[ON_OFF]),
        c("tptoggle", &[], "Enable or disable incoming teleport requests", "[on | off] [player]", 0, teleports::tptoggle, &[ON_OFF, Player]),
        c("tphere", &["s"], "Teleport a player to you", "<player>", 2, teleports::tphere, &[Player]),
        c("tpo", &[], "Force-teleport to a player", "<player> [to player]", 2, teleports::tpo, &[Player, Player]),
        c("tpall", &[], "Teleport all players to you", "[player]", 3, teleports::tpall, &[Player]),
        c("tpoffline", &["otp"], "Teleport to a player's last known location", "<player>", 2, teleports::tpoffline, &[Player]),
        c("tppos", &[], "Teleport to coordinates", "<x> <y> <z> [yaw] [pitch] [dimension]", 2, teleports::tppos, &[Any, Any, Any]),
        c("tpr", &["rtp", "wild"], "Teleport to a random safe location", "[player]", 0, teleports::tpr, &[Player]),
        c("settpr", &[], "Configure random teleport bounds for this dimension", "<center | min | max | reset> [blocks]", 3, teleports::settpr, &[Lit(&["center", "min", "max", "reset"])]),
        c("back", &["return"], "Return to your previous or death location", "[player]", 0, teleports::back, &[Player]),
        c("world", &[], "Teleport to another dimension", "[overworld | nether | end]", 2, teleports::world, &[Lit(&["overworld", "nether", "end"])]),
        c("top", &[], "Teleport to the highest block above you", "", 2, teleports::top, &[]),
        c("bottom", &[], "Teleport to the lowest open space below you", "", 2, teleports::bottom, &[]),
        c("jump", &["j", "jumpto"], "Teleport to the block you're looking at", "", 2, teleports::jump, &[]),
        // Kits.
        c("kit", &["kits"], "Claim a kit or list available kits", "[name] [player]", 0, kits::kit, &[Kit, Player]),
        c("showkit", &["kitpreview"], "Preview the contents of a kit", "<name>", 0, kits::showkit, &[Kit]),
        c("createkit", &["kitcreate"], "Create a kit from your inventory", "<name> [cooldown | once]", 3, kits::createkit, &[Kit, Lit(&["once", "1h", "1d"])]),
        c("delkit", &["deletekit"], "Delete a custom kit", "<name>", 3, kits::delkit, &[Kit]),
        c("kitreset", &["resetkit"], "Reset a player's kit cooldown", "<name> [player]", 3, kits::kitreset, &[Kit, Player]),
        // Money.
        c("balance", &["bal", "money"], "Check a player's balance", "[player]", 0, economy::balance, &[Player]),
        c("balancetop", &["baltop"], "Show the richest players", "[page]", 0, economy::baltop, &[]),
        c("pay", &[], "Send money to another player", "<player> <amount>", 0, economy::pay, &[Player, Any]),
        c("paytoggle", &[], "Toggle receiving payments", "[on | off]", 0, economy::paytoggle, &[ON_OFF]),
        c("payconfirmtoggle", &[], "Toggle payment confirmation prompts", "[on | off]", 0, economy::payconfirm, &[ON_OFF]),
        c("eco", &["economy"], "Modify a player's balance", "<give | take | set | reset> <player | *> [amount]", 3, economy::eco, &[Lit(&["give", "take", "set", "reset"]), Player, Any]),
        c("sell", &[], "Sell items to the server", "<hand | all | item> [amount]", 0, economy::sell, &[Item, Any]),
        c("worth", &["price"], "Check an item's sell value", "[item] [amount]", 0, economy::worth, &[Item, Any]),
        c("setworth", &[], "Set an item's sell price", "[item] <price>", 3, economy::setworth, &[Item, Any]),
        // Talking.
        c("msg", &["tell", "w", "m", "pm", "whisper"], "Send a private message", "<player> <message>", 0, messages::msg, &[Player, Any]),
        c("r", &["reply"], "Reply to the last private message", "<message>", 0, messages::reply, &[]),
        c("rtoggle", &["replytoggle"], "Toggle whether /r replies to the last sender or last recipient", "[on | off]", 0, messages::rtoggle, &[ON_OFF]),
        c("msgtoggle", &[], "Toggle receiving private messages", "[on | off] [player]", 0, messages::msgtoggle, &[ON_OFF, Player]),
        c("me", &["action"], "Send an action message in chat", "<what>", 0, messages::me, &[]),
        c("ignore", &["unignore"], "Ignore or unignore a player", "[player]", 0, messages::ignore, &[Player]),
        c("mail", &[], "Read and send offline mail", "<read | clear | send | sendtemp | sendall> ...", 0, messages::mail, &[Lit(&["read", "clear", "send", "sendtemp", "sendall"]), Player]),
        c("helpop", &["amsg", "ac"], "Send a help request to online staff", "<message>", 0, messages::helpop, &[]),
        c("broadcast", &["bc", "bcast", "shout"], "Broadcast a message to all players", "<message>", 2, messages::broadcast, &[]),
        c("broadcastworld", &["bcw"], "Broadcast a message to a dimension", "[dimension] <message>", 2, messages::broadcastworld, &[]),
        c("socialspy", &[], "Toggle viewing private messages", "[on | off]", 3, messages::socialspy, &[ON_OFF]),
        c("nick", &["nickname"], "Change a nickname", "<nickname | off> | <player> <nickname | off>", 2, messages::nick, &[Player, Any]),
        c("realname", &[], "Look up the username behind a nickname", "<nickname>", 0, messages::realname, &[]),
        c("afk", &["away"], "Toggle AFK status", "[message]", 0, messages::afk, &[]),
        // Moderation.
        c("kick", &[], "Kick a player from the server", "<player> [reason]", 3, moderation::kick, &[Player]),
        c("kickall", &[], "Kick all other players", "[reason]", 4, moderation::kickall, &[]),
        c("ban", &[], "Permanently ban a player", "<player> [reason]", 3, moderation::ban, &[Player]),
        c("tempban", &[], "Temporarily ban a player", "<player> <time> [reason]", 3, moderation::tempban, &[Player, Lit(&["1h", "1d", "1w", "1mo"])]),
        c("banip", &["ban-ip"], "Permanently ban an IP address", "<address | player> [reason]", 3, moderation::banip, &[Player]),
        c("tempbanip", &[], "Temporarily ban an IP address", "<address | player> <time> [reason]", 3, moderation::tempbanip, &[Player, Lit(&["1h", "1d", "1w", "1mo"])]),
        c("unban", &["pardon"], "Unban a player", "<player>", 3, moderation::unban, &[Any]),
        c("unbanip", &["pardon-ip", "pardonip"], "Unban an IP address", "<address | player>", 3, moderation::unbanip, &[Any]),
        c("bans", &["banlist"], "List banned players and IPs", "[page]", 3, moderation::banlist, &[]),
        c("mute", &["unmute", "silence"], "Mute or unmute a player", "<player> [time] [reason]", 3, moderation::mute, &[Player, Lit(&["10m", "1h", "1d"])]),
        c("jail", &["unjail", "togglejail"], "Jail or release a player", "<player> [jail] [time] [reason]", 3, moderation::jail, &[Player, Jail, Lit(&["10m", "1h", "1d"])]),
        c("jails", &[], "List all jails", "", 3, moderation::jails, &[]),
        c("jailedplayers", &["jailed"], "List online jailed players", "", 3, moderation::jailedplayers, &[]),
        c("setjail", &["createjail"], "Create a jail at your location", "<name>", 3, moderation::setjail, &[Jail]),
        c("deljail", &["remjail", "rmjail"], "Delete a jail", "<name>", 3, moderation::deljail, &[Jail]),
        c("history", &["punishments"], "View a player's punishment history", "<player>", 3, moderation::history, &[Player]),
        c("sudo", &[], "Run a command or chat message as another player", "<player | *> <command | c:message>", 4, moderation::sudo, &[Player, Any]),
        // Players.
        c("heal", &[], "Restore health, hunger, and clear negative effects", "[player]", 2, players::heal, &[Player]),
        c("feed", &["eat"], "Restore hunger", "[player]", 2, players::feed, &[Player]),
        c("god", &["godmode", "tgm"], "Toggle invulnerability", "[player] [on | off]", 3, players::god, &[Player, ON_OFF]),
        c("fly", &["flight"], "Toggle flight mode", "[player] [on | off]", 2, players::fly, &[Player, ON_OFF]),
        c("speed", &[], "Set walk or fly speed (1 is default)", "[fly | walk] <0-10> [player]", 2, players::speed, &[Lit(&["fly", "walk"]), Any, Player]),
        c("vanish", &["v"], "Toggle invisibility to other players", "[player] [on | off]", 2, players::vanish, &[Player, ON_OFF]),
        c("gm", &[], "Change game mode", "<survival | creative | adventure | spectator> [player]", 2, players::gm, &[Lit(&["survival", "creative", "adventure", "spectator"]), Player]),
        c("gms", &[], "Switch to Survival mode", "[player]", 2, players::gms, &[Player]),
        c("gmc", &[], "Switch to Creative mode", "[player]", 2, players::gmc, &[Player]),
        c("gma", &[], "Switch to Adventure mode", "[player]", 2, players::gma, &[Player]),
        c("gmsp", &[], "Switch to Spectator mode", "[player]", 2, players::gmsp, &[Player]),
        c("exp", &[], "View or modify experience", "[show | give | set | reset] [player] [points | 5L]", 2, players::exp, &[Lit(&["show", "give", "set", "reset"]), Player, Any]),
        c("potion", &["effects"], "Apply or clear potion effects", "<effect | clear> [seconds] [level] [player]", 2, players::potion, &[Effect, Any, Any, Player]),
        c("burn", &[], "Set a player on fire", "<player> <seconds>", 3, players::burn, &[Player, Any]),
        c("ext", &["extinguish"], "Extinguish a player", "[player]", 2, players::ext, &[Player]),
        c("ice", &["freeze"], "Freeze a player for 10 seconds", "[player]", 3, players::ice, &[Player]),
        c("ping", &["latency"], "Check a player's connection latency", "[player]", 0, players::ping, &[Player]),
        c("suicide", &[], "Kill yourself", "", 0, players::suicide, &[]),
        c("whois", &[], "Show detailed player info", "<player>", 2, players::whois, &[Player]),
        c("seen", &["alts"], "Check when a player was last online", "<player | address>", 0, players::seen, &[Player]),
        c("playtime", &[], "Check a player's total playtime", "[player]", 0, players::playtime, &[Player]),
        c("list", &["online", "who"], "List online players", "", 0, players::list, &[]),
        c("near", &["nearby"], "List nearby players", "[blocks]", 2, players::near, &[]),
        c("getpos", &["coords", "whereami"], "Show a player's coordinates", "[player]", 0, players::getpos, &[Player]),
        c("compass", &["direction"], "Show the direction you're facing", "", 0, players::compass, &[]),
        c("depth", &["height"], "Show your elevation relative to sea level", "", 0, players::depth, &[]),
        // Items.
        c("i", &[], "Give yourself an item", "<item> [amount] [enchantment:level name:... lore:...]", 2, items::item, &[Item, Any, Many(&Meta)]),
        c("more", &[], "Fill the held item stack", "[amount]", 2, items::more, &[]),
        c("itemdb", &[], "Show an item's ID and details", "[item]", 0, items::itemdb, &[Item]),
        c("itemname", &["rename"], "Rename the held item", "[name]", 2, items::itemname, &[]),
        c("itemlore", &["lore"], "Edit the held item's lore", "<add | set | clear> [line] [text]", 2, items::itemlore, &[Lit(&["add", "set", "clear"])]),
        c("enchant", &[], "Enchant the held item", "<enchantment> [level]", 2, items::enchant, &[Enchant, Any]),
        c("repair", &["fix"], "Repair held or all inventory items", "[hand | all]", 2, items::repair, &[Lit(&["hand", "all"])]),
        c("hat", &[], "Wear the held item as a hat", "[remove]", 0, items::hat, &[Lit(&["remove"])]),
        c("skull", &["playerhead"], "Get a player's head", "[player]", 2, items::skull, &[Player]),
        c("book", &[], "Unlock a signed book or edit its title/author", "[title | author] [text]", 2, items::book, &[Lit(&["title", "author"])]),
        c("firework", &[], "Customize or launch held fireworks", "<power <1-3> | fire [n] | clear | shape:... color:... fade:... trail twinkle>", 2, items::firework, &[Many(&Lit(&["power", "fire", "clear", "shape:ball", "shape:large_ball", "shape:star", "shape:creeper", "shape:burst", "color:red", "color:blue", "color:green", "color:yellow", "color:white", "fade:red", "trail", "twinkle"]))]),
        c("condense", &["compact", "blocks"], "Compact ingots and gems into storage blocks", "[item]", 0, items::condense, &[Item]),
        c("clearinventory", &["ci"], "Clear an inventory", "[player] [item | **] [amount]", 2, items::clearinventory, &[Player, Item, Any]),
        c("clearinventoryconfirmtoggle", &[], "Toggle confirmation for /clearinventory", "[on | off]", 2, items::clearconfirm, &[ON_OFF]),
        c("invsee", &["inventorysee"], "Inspect a player's inventory", "<player>", 2, items::invsee, &[Player]),
        c("enderchest", &["echest", "endersee", "ec"], "Open an ender chest", "[player]", 2, items::enderchest, &[Player]),
        c("workbench", &["craft", "wb", "crafting"], "Open a crafting table", "", 2, items::workbench, &[]),
        c("anvil", &[], "Open an anvil", "", 2, items::anvil, &[]),
        c("grindstone", &[], "Open a grindstone", "", 2, items::grindstone, &[]),
        c("cartographytable", &["cartography", "carttable"], "Open a cartography table", "", 2, items::cartography, &[]),
        c("loom", &[], "Open a loom", "", 2, items::loom, &[]),
        c("smithingtable", &["smithing", "smithtable"], "Open a smithing table", "", 2, items::smithing, &[]),
        c("stonecutter", &[], "Open a stonecutter", "", 2, items::stonecutter, &[]),
        c("disposal", &["trash", "bin"], "Open a trash bin to discard items", "", 0, items::disposal, &[]),
        c("powertool", &["pt"], "Bind a command to the held item", "[command | a:command | c:message | l: | d:]", 3, items::powertool, &[]),
        c("powertooltoggle", &["ptt"], "Toggle your powertools on or off", "[on | off]", 3, items::powertooltoggle, &[ON_OFF]),
        c("unlimited", &["ul"], "Toggle unlimited placement for a block", "<item | list | clear>", 3, items::unlimited, &[Item]),
        // The world.
        c("day", &[], "Set time to day", "", 2, worlds::day, &[]),
        c("night", &[], "Set time to night", "", 2, worlds::night, &[]),
        c("noon", &[], "Set time to noon", "", 2, worlds::noon, &[]),
        c("sun", &["clearsky"], "Set weather to clear", "[time]", 2, worlds::sun, &[]),
        c("rain", &[], "Set weather to rain", "[time]", 2, worlds::rain, &[]),
        c("storm", &["thunder"], "Start a thunderstorm", "[time]", 2, worlds::storm, &[]),
        c("ptime", &["playertime"], "Set client-side time (prefix with @ to lock)", "<time | @time | reset> [player]", 2, worlds::ptime, &[Lit(&["day", "noon", "sunset", "night", "midnight", "@day", "@night", "reset"]), Player]),
        c("pweather", &["playerweather"], "Set client-side weather", "<sun | rain | storm | reset> [player]", 2, worlds::pweather, &[Lit(&["sun", "rain", "storm", "reset"]), Player]),
        c("lightning", &["smite", "shock"], "Strike lightning at a player or target block", "[player]", 3, worlds::lightning, &[Player]),
        c("tree", &[], "Grow a tree where you're looking", "[kind]", 3, worlds::tree, &[Lit(worlds::TREE_NAMES)]),
        c("bigtree", &[], "Grow a large tree where you're looking", "[spruce | jungle | dark_oak]", 3, worlds::bigtree, &[Lit(&["spruce", "jungle", "dark_oak"])]),
        c("break", &[], "Break the block you're looking at", "", 3, worlds::break_block, &[]),
        c("spawnmob", &["mob"], "Spawn mobs where you're looking", "<mob[,rider...]> [amount] [baby] [name:...]", 3, worlds::spawnmob, &[Mob, Any]),
        c("spawner", &["changems"], "Change the mob type of a spawner", "<mob> [delay]", 3, worlds::spawner, &[Mob, Any]),
        c("remove", &["butcher", "killall"], "Remove nearby entities", "<monsters | animals | mobs | drops | arrows | boats | minecarts | xp | paintings | all | mob> [blocks]", 3, worlds::remove, &[Lit(worlds::GROUPS), Any]),
        c("editsign", &["sign"], "Edit the sign you're looking at", "<set <1-4> <text> | clear [1-4] | copy | paste>", 2, worlds::editsign, &[Lit(&["set", "clear", "copy", "paste"]), Lit(&["1", "2", "3", "4"])]),
        // Fun.
        c("fireball", &[], "Launch a projectile", "[small | large | arrow | skull | egg | snowball | dragon | wind]", 3, fun::fireball, &[Lit(fun::BALLS)]),
        c("kittycannon", &[], "Launch an exploding cat", "", 3, fun::kittycannon, &[]),
        c("beezooka", &[], "Launch an exploding bee", "", 3, fun::beezooka, &[]),
        c("antioch", &["grenade"], "Spawn lit TNT where you're looking", "", 3, fun::antioch, &[]),
        c("nuke", &[], "Rain TNT on players", "[player]", 4, fun::nuke, &[Player]),
        // The server.
        c("motd", &[], "Show the message of the day", "", 0, info::motd, &[]),
        c("rules", &[], "Show the server rules", "", 0, info::rules, &[]),
        c("info", &["about"], "Show server information", "", 0, info::info, &[]),
        c("gc", &["lag", "tps", "uptime"], "Show server performance stats", "", 2, info::gc, &[]),
        c("pong", &["echo"], "Reply with Pong or echo text", "[text]", 0, info::pong, &[]),
        c("essentials", &["ess"], "Show Essentials help, version, or reload config", "[help [page] | reload | version]", 0, info::essentials, &[Lit(&["help", "reload", "version"])]),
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
        Some(a) => a.parse::<usize>().map_err(|_| "Invalid page number")?.clamp(1, pages),
    };
    ctx.say(if pages > 1 { format!("§6{title} §7(page {n} of {pages})") } else { format!("§6{title}") });
    for l in lines.iter().skip((n - 1) * PER).take(PER) {
        ctx.say(l);
    }
    if n < pages {
        ctx.say(format!("§7Next page: §e/{command} {}", n + 1));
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
