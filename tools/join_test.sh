#!/bin/bash
# Joins a server that runs a whole set of plugins, as a Bedrock console and as the official
# Java game do, and checks what each is sent. Run it on every set of files before anyone
# gets them, always with all the plugins together.
#
#   tools/join_test.sh [--no-java] <flint binary> <folder with the .wasm files> [output folder]
#
# Exits with 0 when all is well. The output folder (default: a new one in /tmp) keeps the
# server's log, the Java game's log, a picture of its screen and the Bedrock pack.
# Needs Go. The Java part needs what tools/java_client/setup.sh installs.
# FLINT_VANILLA_DIR: a folder the server keeps Mojang's data in, to download it only once.
set -u
java=1
[ "${1:-}" = --no-java ] && { java=0; shift; }
[ $# -ge 2 ] || { sed -n '2,12p' "$0"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
flint=$(realpath "$1"); plugins=$(realpath "$2")
out=$(realpath -m "${3:-$(mktemp -d /tmp/join_test.XXXXXX)}")
[ -e "$out/server" ] && { echo "$out has a server in it already"; exit 2; }
export FLINT_VANILLA_DIR=${FLINT_VANILLA_DIR:-/tmp/vanilla}
free_port() { python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }
jport=$(free_port); bport=$(free_port)
bad=0
problem() { echo "FAIL $*"; bad=1; }

mkdir -p "$out/server/plugins"
cp "$plugins"/*.wasm "$out/server/plugins/"
# Beside Cumulus, Daybreak brings no clouds of its own from the second start on (it logs an error at the first).
ls "$plugins"/cumulus*.wasm > /dev/null 2>&1 && mkdir -p "$out/server/plugins/daybreak" && touch "$out/server/plugins/daybreak/clouds-by-cumulus"
printf 'online_mode = false\n[java]\nbind = "127.0.0.1:%s"\n[bedrock]\nbind = "127.0.0.1:%s"\n' "$jport" "$bport" > "$out/server/flint.toml"
(cd "$here/client_check" && go build -o "$out/client_check" .) || exit 2

cd "$out/server" || exit 2
"$flint" < <(exec tail -f --pid=$$ /dev/null 2> /dev/null) > ../server.log 2>&1 &
server=$!
game=; screen=
trap 'kill $server $game $screen 2>/dev/null' EXIT
for _ in $(seq 120); do
    grep -q "Bedrock Edition listening" ../server.log && break
    kill -0 $server 2>/dev/null || break
    sleep 1
done
grep -q "Bedrock Edition listening" ../server.log || { problem "the server did not start"; tail -20 ../server.log; exit 1; }
sleep 2
want=$(ls "$plugins"/*.wasm | wc -l)
got=$(grep -c "Enabled plugin" ../server.log)
[ "$want" = "$got" ] || problem "$got of $want plugins run"

if [ $java = 1 ]; then
    display=:$((RANDOM % 1000 + 100))
    Xvfb $display -screen 0 1024x600x24 +extension GLX +render -noreset > /dev/null 2>&1 &
    screen=$!
    MC_DISPLAY=$display MC_HOME="$out/game" bash "$here/java_client/client.sh" JoinTest "$jport" > ../java.log 2>&1 &
    game=$!
fi

echo "== Bedrock"
"$out/client_check" -pack "$out/bedrock.mcpack" "http://127.0.0.1:$bport" || bad=1

if [ $java = 1 ]; then
    echo "== Java"
    # The game asks whether to take the server's pack; "Yes" is pressed until it is in.
    for _ in $(seq 60); do
        grep -q "JoinTest.* joined (Java" ../server.log && break
        kill -0 $game 2>/dev/null || break
        DISPLAY=$display xdotool mousemove 357 376 click 1 2>/dev/null
        sleep 2
    done
    grep -q "JoinTest.* joined (Java" ../server.log || problem "the Java game did not join"
    sleep 15
    DISPLAY=$display import -window root "$out/java.png"
    grep -q "JoinTest.* left" ../server.log && problem "the Java game left again"
    # What the game says about the plugins' packs: a missing picture, a model it can't read.
    grep -iE "missing (texture|model|sprite)|unable to (load|parse|bake)|failed to (load|parse|decode)|couldn't (load|parse)|exception (loading|parsing)|unknown registry" ../java.log \
        | grep -viE "realms|session|yggdrasil|authlib|telemetry|narrator|sound|user properties" | sort -u > ../java_problems.txt
    [ -s ../java_problems.txt ] && { problem "the Java game complains ($(wc -l < ../java_problems.txt) lines, java_problems.txt):"; head -5 ../java_problems.txt; }
fi

echo "== Server"
# The letters of the drawn screens (`panels`), which only Java players see: Bedrock's screens are forms.
# They take no room from other plugins' signs there. With another number somebody else has put
# signs into that font, and those Bedrock players would miss.
letters='the font minecraft:include/default of a resource pack has 11782 pictures: Bedrock players do not see them, for whom only 1024 would count'
grep -E " (WARN|ERROR)\]|panicked" ../server.log \
    | grep -v "Not visible to Bedrock LAN games lists" | grep -vE "^\[[0-9:]+ WARN\] $letters\$" | sort -u > ../server_problems.txt
[ -s ../server_problems.txt ] && { problem "the server warns:"; head -10 ../server_problems.txt; }
[ $bad = 0 ] && echo "PASS: all $want plugins together" || echo "FAILED"
echo "Kept in $out"
exit $bad
