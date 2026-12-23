"""What all parts of the Fathoms generator share: where things are, and the namespace. The NBT
writer and the canvas come from the generators of Emberdeep and Landmarks."""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = os.path.join(HERE, '../../fathoms')
sys.path += [os.path.join(HERE, '../landmarks'), os.path.join(HERE, '../emberdeep')]
# The game's own data: `java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --reports --server --output <folder>`.
GAME = os.environ.get('FATHOMS_GAME_DATA', '/tmp/van/run/generated')
VANILLA = GAME + '/data/minecraft'
NS = 'fathoms'

import kit
import common
import structures

common.NS = structures.NS = kit.NS = NS
