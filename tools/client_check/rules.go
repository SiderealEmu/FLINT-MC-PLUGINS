package main

import (
	"bytes"
	"fmt"
	"sort"
	"strings"

	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

// read decodes the first packet of a kind and fails when bytes are left over.
func read(seen map[uint32][][]byte, pk packet.Packet) (ok bool) {
	all := seen[pk.ID()]
	name := fmt.Sprintf("%T", pk)[len("*packet."):]
	if len(all) == 0 {
		fail("packets", "%s never came", name)
		return false
	}
	defer func() {
		if e := recover(); e != nil {
			fail("packets", "%s cannot be read: %v", name, e)
			ok = false
		}
	}()
	r := bytes.NewReader(all[0])
	pk.Marshal(protocol.NewReader(r, 0, false))
	if r.Len() > 0 {
		fail("packets", "%s has %d bytes left over", name, r.Len())
	}
	return true
}

// types gathers the type of everything in a piece of NBT, by its path. Names a pack or a
// plugin chooses (material names) count as one path.
func types(p string, v any, out map[string]string) {
	switch t := v.(type) {
	case map[string]any:
		out[p] = "compound"
		for k, x := range t {
			if strings.HasSuffix(p, "/materials") {
				k = "<face>"
			}
			types(p+"/"+k, x, out)
		}
	case []any:
		out[p] = "list"
		for _, x := range t {
			types(p+"[]", x, out)
		}
	default:
		out[p] = fmt.Sprintf("%T", v)
	}
}

// model holds the types Mojang's own entries have, by path.
type model map[string]map[string]bool

func (m model) learn(data map[string]any) {
	t := map[string]string{}
	types("", data, t)
	for k, ty := range t {
		if m[k] == nil {
			m[k] = map[string]bool{}
		}
		m[k][ty] = true
	}
}

func (m model) check(kind, name string, data map[string]any) {
	t := map[string]string{}
	types("", data, t)
	for k, ty := range t {
		if m[k] == nil {
			// Only the outermost thing Mojang's data has no example of.
			if parent := k[:strings.LastIndex(k, "/")]; m[parent] != nil {
				note(fmt.Sprintf("%s data without an example in Mojang's: %s (%s)", kind, k, ty), name)
			}
		} else if !m[k][ty] {
			var want []string
			for w := range m[k] {
				want = append(want, w)
			}
			sort.Strings(want)
			fail(kind+" types", "%s: %s is %s, Mojang's is %s", name, k, ty, strings.Join(want, " or "))
		}
	}
}

func get(v any, path ...string) any {
	for _, p := range path {
		m, ok := v.(map[string]any)
		if !ok {
			return nil
		}
		v = m[p]
	}
	return v
}

func checkPackets(seen map[uint32][][]byte, packs [][]byte) {
	var sg packet.StartGame
	var ir packet.ItemRegistry
	if !read(seen, &sg) || !read(seen, &ir) {
		return
	}
	byID, byName := map[int32]string{}, map[string]protocol.ItemEntry{}
	placed := map[string]bool{} // blocks an item of its own places and stands for
	items, blocks := model{}, model{}
	for _, it := range ir.Items {
		if o, dup := byID[int32(it.RuntimeID)]; dup {
			fail("items", "%s and %s have the same number %d", o, it.Name, it.RuntimeID)
		}
		if _, dup := byName[it.Name]; dup {
			fail("items", "%s is listed twice", it.Name)
		}
		byID[int32(it.RuntimeID)], byName[it.Name] = it.Name, it
		if !own(it.Name) {
			items.learn(it.Data)
		}
		if b, ok := get(it.Data, "components", "minecraft:block_placer", "block").(string); ok {
			placed[b] = true
		}
	}
	for _, it := range ir.Items {
		if own(it.Name) {
			items.check("item", it.Name, it.Data)
		}
	}

	for _, b := range sg.Blocks {
		if !own(b.Name) {
			blocks.learn(b.Properties)
		}
	}
	numbers := map[int32]string{}
	ownBlocks := 0
	for _, b := range sg.Blocks {
		id, ok := get(b.Properties, "vanilla_block_data", "block_id").(int32)
		if !ok {
			fail("blocks", "%s has no number", b.Name)
			continue
		}
		if o, dup := numbers[id]; dup {
			fail("blocks", "%s and %s have the same number %d", o, b.Name, id)
		}
		numbers[id] = b.Name
		// The game finds a block's item by the block's number. Mojang's server gives every
		// block above 255 the item 255 - number; a client that finds none there leaves
		// on the loading screen.
		want := id
		if id > 255 {
			want = 255 - id
		}
		if byID[want] != b.Name && !placed[b.Name] {
			fail("block items", "%s is block %d, so its item has to be %d; there is %q, and %s is item %d", b.Name, id, want, byID[want], b.Name, byName[b.Name].RuntimeID)
		}
		if own(b.Name) {
			ownBlocks++
			blocks.check("block", b.Name, b.Properties)
			checkStates(b)
		}
	}
	fmt.Printf("ok   read %d blocks (%d of plugins) and %d items\n", len(sg.Blocks), ownBlocks, len(ir.Items))

	checkCreative(seen, byID)
	checkRecipes(seen, byID, byName)
	checkCommands(seen)
	checkEntities(seen)
	if packs != nil {
		checkPacks(packs, sg.Blocks, ir.Items)
	} else {
		fmt.Println("ok   no resource pack")
	}
}

// checkStates holds a block's own properties to the limits of add-on blocks: at most 16
// values each, names with a namespace, conditions that name them.
func checkStates(b protocol.BlockEntry) {
	names := map[string]map[string]bool{}
	props, _ := b.Properties["properties"].([]any)
	states := 1
	for _, p := range props {
		name, _ := get(p, "name").(string)
		values, _ := get(p, "enum").([]any)
		if !strings.Contains(name, ":") {
			fail("block states", "%s: property %q has no namespace", b.Name, name)
		}
		if len(values) < 1 || len(values) > 16 {
			fail("block states", "%s: %s has %d values, 1 to 16 are allowed", b.Name, name, len(values))
		}
		names[name] = map[string]bool{}
		for _, v := range values {
			names[name][fmt.Sprint(v)] = true
		}
		states *= max(len(values), 1)
	}
	if states > 65536 {
		fail("block states", "%s has %d states", b.Name, states)
	}
	perms, _ := b.Properties["permutations"].([]any)
	for _, p := range perms {
		cond, _ := get(p, "condition").(string)
		for _, part := range strings.Split(cond, " && ") {
			q := strings.Split(part, "'")
			if len(q) == 5 && !names[q[1]][q[3]] {
				fail("block states", "%s: condition %q asks for a value it does not have", b.Name, cond)
			}
		}
	}
}

func checkCreative(seen map[uint32][][]byte, byID map[int32]string) {
	var cc packet.CreativeContent
	if !read(seen, &cc) {
		return
	}
	ids := map[uint32]bool{}
	for _, it := range cc.Items {
		if it.CreativeItemNetworkID == 0 || ids[it.CreativeItemNetworkID] {
			fail("creative", "entry number %d is 0 or used twice", it.CreativeItemNetworkID)
		}
		ids[it.CreativeItemNetworkID] = true
		if int(it.GroupIndex) >= len(cc.Groups) {
			fail("creative", "entry %d is in group %d of %d", it.CreativeItemNetworkID, it.GroupIndex, len(cc.Groups))
		}
		if byID[it.Item.NetworkID] == "" {
			fail("creative", "entry %d shows item %d, which is in no list", it.CreativeItemNetworkID, it.Item.NetworkID)
		}
	}
	// Every plugin has categories of its own, which open to show its things.
	in, tabs := map[uint32]int{}, map[byte]string{1: "Construction", 2: "Nature", 3: "Equipment", 4: "Items"}
	for _, it := range cc.Items {
		if int(it.GroupIndex) >= len(cc.Groups) || !own(byID[it.Item.NetworkID]) {
			continue
		}
		in[it.GroupIndex]++
		plugin, _, _ := strings.Cut(byID[it.Item.NetworkID], ":")
		if g := cc.Groups[it.GroupIndex]; !strings.HasPrefix(g.Name, plugin+":") || g.Icon.NetworkID == 0 {
			fail("creative", "%s is not in a category of its plugin but in %q", byID[it.Item.NetworkID], g.Name)
		}
	}
	fmt.Printf("ok   read %d creative entries\n", len(cc.Items))
	for i, g := range cc.Groups {
		if n := in[uint32(i)]; n > 0 {
			categories[g.Name] = true
			fmt.Printf("ok   category %s in %s: %d things, shown as %s\n", g.Name, tabs[g.Category], n, byID[g.Icon.NetworkID])
		}
	}
}

// categories are the plugins' in the creative inventory, by the keys of their names.
var categories = map[string]bool{}

func checkRecipes(seen map[uint32][][]byte, byID map[int32]string, byName map[string]protocol.ItemEntry) {
	var cd packet.CraftingData
	if !read(seen, &cd) {
		return
	}
	names, nets := map[string]bool{}, map[uint32]bool{}
	check := func(id string, net uint32, in []protocol.ItemDescriptorCount, out []protocol.ItemStack) {
		if net == 0 || nets[net] || names[id] {
			fail("recipes", "%s: its name or its number %d is used twice", id, net)
		}
		names[id], nets[net] = true, true
		if len(in) == 0 || len(out) == 0 {
			fail("recipes", "%s has nothing going in or coming out", id)
		}
		for _, o := range out {
			if byID[o.NetworkID] == "" || o.Count == 0 {
				fail("recipes", "%s makes %d of item %d, which is in no list", id, o.Count, o.NetworkID)
			}
		}
		for _, i := range in {
			if d, ok := i.Descriptor.(*protocol.DefaultItemDescriptor); ok {
				// Mojang's server names an item with a fixed kind as "minecraft:stick:0".
				name := strings.TrimSuffix(d.Name, fmt.Sprintf(":%d", d.MetadataValue))
				if _, ok := byName[name]; !ok {
					fail("recipes", "%s takes %s, which is in no list", id, d.Name)
				}
			}
		}
	}
	for _, r := range cd.ShapedRecipes {
		if r.Width < 1 || r.Height < 1 || r.Width > 3 || r.Height > 3 {
			fail("recipes", "%s is %dx%d", r.RecipeID, r.Width, r.Height)
		}
		check(r.RecipeID, r.RecipeNetworkID, r.Input, r.Output)
	}
	for _, r := range cd.ShapelessRecipes {
		check(r.RecipeID, r.RecipeNetworkID, r.Input, r.Output)
	}
	fmt.Printf("ok   read %d recipes\n", len(cd.ShapedRecipes)+len(cd.ShapelessRecipes))
}

func checkCommands(seen map[uint32][][]byte) {
	var ac packet.AvailableCommands
	if !read(seen, &ac) {
		return
	}
	names := map[string]bool{}
	for _, c := range ac.Commands {
		if names[c.Name] || c.Name == "" || c.Name != strings.ToLower(c.Name) || strings.ContainsAny(c.Name, " /") {
			fail("commands", "%q is listed twice or is not a plain lower case word", c.Name)
		}
		names[c.Name] = true
		if len(c.Overloads) == 0 {
			fail("commands", "%s has no form", c.Name)
		}
		if c.AliasesOffset != 0xffffffff && int(c.AliasesOffset) >= len(ac.Enums) {
			fail("commands", "%s: its aliases are in no list", c.Name)
		}
	}
	fmt.Printf("ok   read %d commands\n", len(ac.Commands))
}

func checkEntities(seen map[uint32][][]byte) {
	m := model{}
	var plugins []packet.SyncActorProperty
	for _, b := range seen[packet.IDSyncActorProperty] {
		var p packet.SyncActorProperty
		p.Marshal(protocol.NewReader(bytes.NewReader(b), 0, false))
		if name, _ := p.PropertyData["type"].(string); own(name) {
			plugins = append(plugins, p)
		} else {
			m.learn(p.PropertyData)
		}
	}
	known := map[string]bool{}
	if len(plugins) > 0 {
		var ids packet.AvailableActorIdentifiers
		if read(seen, &ids) {
			var data map[string]any
			if err := decodeNBT(ids.SerialisedEntityIdentifiers, &data); err != nil {
				fail("entities", "their list cannot be read: %v", err)
			}
			list, _ := data["idlist"].([]any)
			for _, e := range list {
				if id, ok := get(e, "id").(string); ok {
					known[id] = true
				}
			}
		}
	}
	for _, p := range plugins {
		name := p.PropertyData["type"].(string)
		if !known[name] {
			fail("entities", "%s has properties and is not in the list of entities", name)
		}
		props, _ := p.PropertyData["properties"].([]any)
		if len(props) > 32 {
			fail("entities", "%s has %d properties, 32 are allowed", name, len(props))
		}
	}
	fmt.Printf("ok   read %d plugin entities\n", len(plugins))
}
