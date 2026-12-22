#!/bin/bash
# Gets what the official Java game needs to run without a screen (Debian or Ubuntu, as root):
# the packages, then the game 26.4.1 from Mojang into /tmp/mc (about 180 MB, without sounds).
set -eu
apt-get update -q
apt-get install -y -q openjdk-25-jre mesa-vulkan-drivers libgl1-mesa-dri libegl1 xdotool imagemagick xvfb
mkdir -p /tmp/mc
python3 "$(dirname "$0")/get_client.py"
