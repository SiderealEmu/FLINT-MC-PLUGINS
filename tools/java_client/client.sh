#!/bin/bash
# client.sh <player name> <server port>: runs the official Java game against a local server
# with online_mode off. MC_DISPLAY is the X display (default :77), MC_HOME the game's folder.
# It needs EGL: GLX and software Vulkan are refused. What it logs about Microsoft's services
# is expected. "Yes" to the plugins' pack is at 357,376 on a 1024x600 screen.
G=${MC_HOME:-/tmp/mc/game_$1}; mkdir -p "$G" /tmp/mc/nat
[ -f "$G"/options.txt ] || printf 'renderDistance:4\nsimulationDistance:5\nmaxFps:20\ngraphicsMode:0\nenableVsync:false\nonboardAccessibility:false\nskipMultiplayerWarning:true\njoinedFirstServer:true\ntutorialStep:none\npauseOnLostFocus:false\nguiScale:2\nnarrator:0\nresourcePacks:[]\n' > "$G"/options.txt
unset JAVA_TOOL_OPTIONS _JAVA_OPTIONS
cd "$G"; export DISPLAY=${MC_DISPLAY:-:77} LIBGL_ALWAYS_SOFTWARE=1 SDL_AUDIODRIVER=dummy ALSOFT_DRIVERS=null
U=$(python3 -c "import hashlib,uuid;h=bytearray(hashlib.md5(b'OfflinePlayer:$1').digest());h[6]=h[6]&15|48;h[8]=h[8]&63|128;print(uuid.UUID(bytes=bytes(h)))")
export SDL_VIDEO_FORCE_EGL=1 SDL_VIDEO_DRIVER=x11
exec /usr/lib/jvm/java-25-openjdk-amd64/bin/java -Xmx3g -XX:StackShadowPages=32 --enable-native-access=ALL-UNNAMED --add-exports java.base/jdk.internal.misc=ALL-UNNAMED -Djava.library.path=/tmp/mc/nat -Dorg.lwjgl.system.SharedLibraryExtractPath=/tmp/mc/nat -Dio.netty.native.workdir=/tmp/mc/nat -cp "$(cat /tmp/mc/cp)" net.minecraft.client.main.Main --username $1 --version 26.4.1 --gameDir "$G" --assetsDir /tmp/mc/assets --assetIndex $(ls /tmp/mc/assets/indexes | sed 's/.json//') --uuid $U --accessToken 0 --versionType release --width ${MC_W:-854} --height ${MC_H:-480} --quickPlayMultiplayer 127.0.0.1:$2
