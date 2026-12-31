package main

import (
	"archive/zip"
	"bytes"
	"encoding/json"
	"fmt"
	"image/png"
	"io"
	"slices"
	"strings"

	"github.com/sandertv/gophertunnel/minecraft/nbt"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
)

func decodeNBT(b []byte, v any) error { return nbt.UnmarshalEncoding(b, v, nbt.NetworkLittleEndian) }

// pack is what is in a resource pack.
type pack struct {
	files    map[string][]byte
	parsed   map[string]map[string]any // the JSON files
	geometry map[string]bool           // the shapes it brings
	moving   []flipbook                // the pictures that move
}

const flipbooks = "textures/flipbook_textures.json"

// flipbook is a picture of a block that moves: its frames lie below each other.
type flipbook struct {
	Texture string `json:"flipbook_texture"`
	Tile    string `json:"atlas_tile"`
	Frames  []int  `json:"frames"`
}

// readPack reads a pack and checks what can be told from it alone.
func readPack(b []byte) pack {
	p := pack{files: map[string][]byte{}, parsed: map[string]map[string]any{}, geometry: map[string]bool{}}
	z, err := zip.NewReader(bytes.NewReader(b), int64(len(b)))
	if err != nil {
		fail("pack", "not a zip file: %v", err)
		return p
	}
	for _, f := range z.File {
		r, err := f.Open()
		if err != nil {
			fail("pack", "%s: %v", f.Name, err)
			continue
		}
		data, err := io.ReadAll(r)
		if err != nil {
			fail("pack", "%s: %v", f.Name, err)
		}
		if _, dup := p.files[f.Name]; dup {
			fail("pack", "%s is in it twice", f.Name)
		}
		if len(f.Name) > 80 || strings.Contains(f.Name, "\\") || f.Name != strings.ToLower(f.Name) && !strings.HasPrefix(f.Name, "texts/") && !strings.HasPrefix(f.Name, "font/") {
			fail("pack", "%s: consoles take paths of at most 80 letters, in lower case", f.Name)
		}
		p.files[f.Name] = data
	}
	for name, data := range p.files {
		switch {
		case name == "texts/languages.json":
			// The languages the pack has names in: a list, unlike most files.
			var v []string
			if err := json.Unmarshal(data, &v); err != nil {
				fail("pack", "%s: %v", name, err)
			}
		case name == flipbooks:
			// A list as well.
			if err := json.Unmarshal(data, &p.moving); err != nil {
				fail("pack", "%s: %v", name, err)
			}
		case strings.HasSuffix(name, ".json"):
			var v map[string]any
			if err := json.Unmarshal(data, &v); err != nil {
				fail("pack", "%s: %v", name, err)
				continue
			}
			p.parsed[name] = v
			// (The older format has a shape's name as a key, with the one it builds on behind a colon.)
			for key := range v {
				if id, _, _ := strings.Cut(key, ":"); strings.HasPrefix(id, "geometry.") {
					p.geometry[id] = true
				}
			}
			list, _ := v["minecraft:geometry"].([]any)
			for _, g := range list {
				if id, ok := get(g, "description", "identifier").(string); ok {
					p.geometry[id] = true
				}
			}
		case strings.HasSuffix(name, ".png"):
			c, err := png.DecodeConfig(bytes.NewReader(data))
			if err != nil || c.Width == 0 || c.Height == 0 {
				fail("pack", "%s is no picture: %v", name, err)
			} else if _, err := png.Decode(bytes.NewReader(data)); err != nil {
				fail("pack", "%s: %v", name, err)
			}
		}
	}
	if p.parsed["manifest.json"] == nil {
		fail("pack", "no manifest.json at its root")
	} else {
		head, _ := get(p.parsed["manifest.json"], "header", "uuid").(string)
		mods, _ := p.parsed["manifest.json"]["modules"].([]any)
		if len(mods) == 0 || head == "" || get(mods[0], "uuid") == head {
			fail("pack", "the manifest needs a module and two different ids")
		}
	}
	return p
}

// checkPacks checks the resource packs by themselves and against the blocks and items they are
// for. The game lays packs over each other, so what one names may be in another. Pictures the
// game brings itself (textures/models/armor/leather_1) are in none, so only paths with "flint"
// in them are looked for.
func checkPacks(zipped [][]byte, blocks []protocol.BlockEntry, items []protocol.ItemEntry) {
	files, geometry := map[string]bool{}, map[string]bool{}
	var packs []pack
	for _, b := range zipped {
		p := readPack(b)
		packs = append(packs, p)
		for name := range p.files {
			files[name] = true
		}
		for id := range p.geometry {
			geometry[id] = true
		}
	}
	has := func(rule, who, path string) {
		if !files[path+".png"] {
			fail(rule, "%s: picture %s is not in the pack", who, path)
		}
	}
	atlas := func(file string) map[string]bool {
		names := map[string]bool{}
		for _, p := range packs {
			data, _ := get(p.parsed[file], "texture_data").(map[string]any)
			for name, v := range data {
				names[name] = true
				if path, ok := get(v, "textures").(string); ok {
					has("pack", file+" "+name, path)
				}
			}
		}
		return names
	}
	// Which faces a neighbour hides: each rule has to name a face that the block's shape has.
	culling, shapes := map[string][]any{}, map[string]any{}
	for _, p := range packs {
		for name, v := range p.parsed {
			if id, ok := get(v, "minecraft:block_culling_rules", "description", "identifier").(string); ok && strings.HasPrefix(name, "block_culling/") {
				culling[id], _ = get(v, "minecraft:block_culling_rules", "rules").([]any)
			}
			list, _ := v["minecraft:geometry"].([]any)
			for _, g := range list {
				if id, ok := get(g, "description", "identifier").(string); ok {
					shapes[id] = g
				}
			}
		}
	}
	hides := func(who, shape, id string) {
		rules, ok := culling[id]
		if !ok {
			fail("block looks", "%s: what hides its faces (%s) is not in the pack", who, id)
		}
		bones, _ := get(shapes[shape], "bones").([]any)
		for _, r := range rules {
			found := false
			for _, b := range bones {
				cubes, _ := get(b, "cubes").([]any)
				n, _ := get(r, "geometry_part", "cube").(float64)
				face, _ := get(r, "geometry_part", "face").(string)
				found = found || get(b, "name") == get(r, "geometry_part", "bone") && int(n) < len(cubes) && get(cubes[int(n)], "uv", face) != nil
			}
			if !found {
				fail("block looks", "%s: %s hides a face that %s has not: %v", who, id, shape, r)
			}
		}
	}
	hidden := 0
	terrain, icons := atlas("textures/terrain_texture.json"), atlas("textures/item_texture.json")
	for _, b := range blocks {
		if !own(b.Name) {
			continue
		}
		sets := []any{b.Properties["components"]}
		perms, _ := b.Properties["permutations"].([]any)
		for _, p := range perms {
			sets = append(sets, get(p, "components"))
		}
		for _, s := range sets {
			if id, ok := get(s, "minecraft:geometry", "identifier").(string); ok && !strings.HasPrefix(id, "minecraft:") && !geometry[id] {
				fail("block looks", "%s: shape %s is not in the pack", b.Name, id)
			}
			if id, _ := get(s, "minecraft:geometry", "culling").(string); id != "" {
				shape, _ := get(s, "minecraft:geometry", "identifier").(string)
				hides(b.Name, shape, id)
				hidden++
			}
			mats, _ := get(s, "minecraft:material_instances", "materials").(map[string]any)
			for face, m := range mats {
				if t, _ := get(m, "texture").(string); !terrain[t] {
					fail("block looks", "%s: picture %q of %s is not in the pack", b.Name, t, face)
				}
			}
		}
	}
	for _, it := range items {
		if t, ok := get(it.Data, "components", "item_properties", "minecraft:icon", "textures", "default").(string); own(it.Name) && ok && !icons[t] {
			fail("item looks", "%s: picture %q is not in the pack", it.Name, t)
		}
	}
	for _, p := range packs {
		for _, m := range p.moving {
			if !terrain[m.Tile] {
				fail("moving pictures", "tile %q is not in the pack", m.Tile)
			}
			c, err := png.DecodeConfig(bytes.NewReader(p.files[m.Texture+".png"]))
			if err != nil {
				fail("moving pictures", "%s is not in the pack with its tile: %v", m.Texture, err)
			} else if c.Width == 0 || c.Height%c.Width != 0 || len(m.Frames) > 0 && slices.Max(m.Frames) >= c.Height/c.Width {
				fail("moving pictures", "%s has %d by %d pixels, which does not fit its frames", m.Texture, c.Width, c.Height)
			}
		}
		for name, v := range p.parsed {
			for _, kind := range []string{"minecraft:attachable", "minecraft:client_entity"} {
				tex, _ := get(v, kind, "description", "textures").(map[string]any)
				for _, t := range tex {
					if path := fmt.Sprint(t); strings.Contains(path, "flint") {
						has("looks", name, path)
					}
				}
				geo, _ := get(v, kind, "description", "geometry").(map[string]any)
				for _, g := range geo {
					if id := fmt.Sprint(g); strings.Contains(id, "flint") && !geometry[id] {
						fail("looks", "%s: shape %s is not in the pack", name, id)
					}
				}
			}
			// The files that say how a picture takes light lie next to it, and so do those they name.
			if set, ok := v["minecraft:texture_set"].(map[string]any); ok {
				for _, layer := range set {
					if file, ok := layer.(string); ok {
						has("light on pictures", name, name[:strings.LastIndex(name, "/")+1]+file)
					}
				}
			}
		}
	}
	for key := range categories {
		named := slices.ContainsFunc(packs, func(p pack) bool { return bytes.Contains(p.files["texts/en_US.lang"], []byte(key+"=")) })
		if !named {
			fail("creative", "no pack has a name for the category %s", key)
		}
	}
	fmt.Printf("ok   read %d packs: %d files, %d shapes, %d blocks with faces that neighbours hide\n", len(packs), len(files), len(geometry), hidden)
}
