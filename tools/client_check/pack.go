package main

import (
	"archive/zip"
	"bytes"
	"encoding/json"
	"fmt"
	"image/png"
	"io"
	"strings"

	"github.com/sandertv/gophertunnel/minecraft/nbt"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
)

func decodeNBT(b []byte, v any) error { return nbt.UnmarshalEncoding(b, v, nbt.NetworkLittleEndian) }

// checkPack checks the resource pack by itself and against the blocks and items it is for.
// Pictures the game brings itself (textures/models/armor/leather_1) are not in it, so only
// paths with "flint" in them are looked for.
func checkPack(b []byte, blocks []protocol.BlockEntry, items []protocol.ItemEntry) {
	z, err := zip.NewReader(bytes.NewReader(b), int64(len(b)))
	if err != nil {
		fail("pack", "not a zip file: %v", err)
		return
	}
	files := map[string][]byte{}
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
		if _, dup := files[f.Name]; dup {
			fail("pack", "%s is in it twice", f.Name)
		}
		if len(f.Name) > 80 || strings.Contains(f.Name, "\\") || f.Name != strings.ToLower(f.Name) && !strings.HasPrefix(f.Name, "texts/") && !strings.HasPrefix(f.Name, "font/") {
			fail("pack", "%s: consoles take paths of at most 80 letters, in lower case", f.Name)
		}
		files[f.Name] = data
	}
	geometry := map[string]bool{}
	parsed := map[string]map[string]any{}
	for name, data := range files {
		switch {
		case strings.HasSuffix(name, ".json"):
			var v map[string]any
			if err := json.Unmarshal(data, &v); err != nil {
				fail("pack", "%s: %v", name, err)
				continue
			}
			parsed[name] = v
			list, _ := v["minecraft:geometry"].([]any)
			for _, g := range list {
				if id, ok := get(g, "description", "identifier").(string); ok {
					geometry[id] = true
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
	if parsed["manifest.json"] == nil {
		fail("pack", "no manifest.json at its root")
	} else {
		head, _ := get(parsed["manifest.json"], "header", "uuid").(string)
		mods, _ := parsed["manifest.json"]["modules"].([]any)
		if len(mods) == 0 || head == "" || get(mods[0], "uuid") == head {
			fail("pack", "the manifest needs a module and two different ids")
		}
	}
	has := func(rule, who, path string) {
		if files[path+".png"] == nil {
			fail(rule, "%s: picture %s is not in the pack", who, path)
		}
	}
	atlas := func(file string) map[string]bool {
		names := map[string]bool{}
		data, _ := get(parsed[file], "texture_data").(map[string]any)
		for name, v := range data {
			names[name] = true
			if path, ok := get(v, "textures").(string); ok {
				has("pack", file+" "+name, path)
			}
		}
		return names
	}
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
	for name, v := range parsed {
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
	}
	for key := range categories {
		if !bytes.Contains(files["texts/en_US.lang"], []byte(key+"=")) {
			fail("creative", "the pack has no name for the category %s", key)
		}
	}
	fmt.Printf("ok   read the pack: %d files, %d shapes\n", len(files), len(geometry))
}
