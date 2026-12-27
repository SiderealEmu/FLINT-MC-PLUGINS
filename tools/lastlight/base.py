"""What the generator of Lastlight borrows: the canvas, the NBT writer and the placing of
features from Emberdeep's, whole buildings of any size from Landmarks'. Import this first: it
sets the name everything is filed under."""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path += [os.path.join(HERE, '../emberdeep'), os.path.join(HERE, '../landmarks')]
import common
import kit
import structures

NS = common.NS = structures.NS = kit.NS = 'lastlight'

import biomes as placing  # noqa: E402  (these two take the name as they are read)
import plants  # noqa: E402
from common import FILES, SAVED, Canvas, mc, put, state  # noqa: E402,F401

HOME = os.path.join(HERE, '../../plugins/lastlight')
