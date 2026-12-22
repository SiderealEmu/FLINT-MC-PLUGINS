#!/usr/bin/env python3
"""Makes Emberdeep's world files (emberdeep/data/): python3 tools/emberdeep/gen.py [out-dir]

Everything is drawn or computed here; nothing comes from another pack or mod.
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import biomes, common, plants, structures, terrain

plants.build()
biomes.build()
biomes.tags()
terrain.build(biomes.BIOMES)
structures.build()
out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../emberdeep/data')
common.write_all(out)
print(len(common.FILES), 'files', sum(map(len, common.FILES.values())), 'bytes')
