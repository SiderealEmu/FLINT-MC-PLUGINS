# Create port roadmap

The goal is all of Create: the same parts, the same numbers and the same gameplay, for
Java and Bedrock players with nothing installed. It is built in phases, each playable on
its own. Where Flint's plugin API cannot do something yet, the missing piece goes into
Flint first (see [API-GAPS.md](API-GAPS.md)).

## Phase 1: rotation and the first machines (this PR)

- The kinetic network, ported from Create's `RotationPropagator` and `KineticNetwork`:
  shafts, cogwheels and large cogwheels (2:1), encased shafts, gearboxes, clutches and
  gearshifts; fastest source wins; opposite sources, loops that disagree and anything above
  256 RPM break a part; stress capacity and impact with Create's default values; an
  overstressed network stops.
- Sources: hand crank (32 RPM, 256 SU), water wheel (8 RPM, 256 SU, driven by the fluid's
  real flow), creative motor (-256 to 256 RPM).
- Machines: millstone (all of Create's milling recipes, hopper in, container out), press
  (in-world pressing), encased fan (pushing and pulling entities, washing, smoking,
  blasting, haunting), drill, saw (fells whole trees; facing up it cuts items).
- Tools: wrench (turn a part, sneak to pick it up), engineer's goggles (speed and stress in
  the action bar), speedometer, stressometer.
- Materials and recipes: andesite alloy, andesite casing (alloy on a stripped log), sheets,
  wheat flour, dough, propeller, and every crafting recipe for these parts, generated from
  Create's own data.

## Phase 2: logistics

Belts, depots, funnels, chutes, smart chutes, mechanical arms, item vaults, weighted
ejectors, deployers. Needs block models (#1), containers (#9) and item entities (#6).

## Phase 3: processing

Crushing wheels (crushed ores, zinc), mechanical mixer and basin, blaze burner, mechanical
crafter, sequenced assembly, brass and its casing. Needs block models and containers.

## Phase 4: fluids

Pipes, pumps, tanks, valves, spouts, item drains, hose pulley, honey and chocolate. Needs
fluids (#10).

## Phase 5: contraptions

Mechanical bearings and windmills (windmill bearing as a source), pistons, gantries,
pulleys, minecart contraptions, schematics and the schematicannon. Needs plugin entities
and moving structures (#11).

## Phase 6: trains

Tracks, stations, signals, schedules. Needs everything above.

## Also

Steam engines and the flywheel, rotation speed controller, sequenced gearshift, adjustable
chain gearshift, encased chain drives, the turntable, the decoration blocks (palettes,
windows, copper), Create's advancements, the ponder scenes as books.
