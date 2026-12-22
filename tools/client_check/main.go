// client_check joins a running Flint server as a Bedrock player does and checks what the
// server's plugins send against the rules a real Bedrock client goes by. Scripted clients
// read past mistakes that make a console or a phone leave while it joins; this one reports them.
//
//	client_check [-prompt 5] [-stay 15] [-pack out.mcpack] http://127.0.0.1:19132
//
// It connects over NetherNet (the transport consoles use), waits at the resource pack
// question as a person would, downloads the pack, spawns and stays. Then it checks the
// packets and the pack (rules.go, pack.go). Mojang's own blocks and items, which Flint sends
// along with the plugins', are the model: a component has to have the types Mojang's have.
//
// FAIL lines make it exit with 1. NOTE lines are things Mojang's data has no example of, so
// nothing here can say whether a real client takes them.
package main

import (
	"context"
	"flag"
	"fmt"
	"log/slog"
	"net"
	"os"
	"sort"
	"strings"
	"sync"
	"time"

	"github.com/df-mc/go-nethernet"
	"github.com/df-mc/go-nethernet/endpoint"
	"github.com/google/uuid"
	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol/login"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

var (
	fails  int
	byRule = map[string]int{}
	notes  = map[string][]string{}
)

func fail(rule, format string, a ...any) {
	fails++
	if byRule[rule]++; byRule[rule] <= 5 {
		fmt.Printf("FAIL %s: %s\n", rule, fmt.Sprintf(format, a...))
	}
}

func note(what, who string) { notes[what] = append(notes[what], who) }

func main() {
	prompt := flag.Int("prompt", 5, "seconds to wait at the resource pack question")
	stay := flag.Int("stay", 15, "seconds to stay after spawning")
	out := flag.String("pack", "", "write the downloaded resource pack here")
	flag.Parse()
	if flag.NArg() != 1 {
		flag.Usage()
		os.Exit(2)
	}
	seen, packs, err := join(flag.Arg(0), time.Duration(*prompt)*time.Second, time.Duration(*stay)*time.Second)
	if err != nil {
		fail("join", "%v", err)
	}
	for i, zipped := range packs {
		name := *out
		if name == "" {
			break
		}
		if i > 0 {
			name = fmt.Sprintf("%s.%d.mcpack", strings.TrimSuffix(name, ".mcpack"), i+1)
		}
		if err := os.WriteFile(name, zipped, 0o644); err != nil {
			fail("pack", "%v", err)
		}
	}
	checkPackets(seen, packs)
	keys := make([]string, 0, len(notes))
	for k := range notes {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	for _, k := range keys {
		fmt.Printf("NOTE %s (%d, e.g. %s)\n", k, len(notes[k]), notes[k][0])
	}
	for rule, n := range byRule {
		if n > 5 {
			fmt.Printf("FAIL %s: %d in all\n", rule, n)
		}
	}
	if fails > 0 {
		fmt.Printf("%d problems: a real Bedrock client may refuse to join\n", fails)
		os.Exit(1)
	}
	fmt.Println("PASS client_check")
}

// join plays the client and returns the payloads the server sent by packet id, and the packs.
func join(url string, prompt, stay time.Duration) (map[uint32][][]byte, [][]byte, error) {
	seen := map[uint32][][]byte{}
	var mu sync.Mutex
	var asked bool
	d := minecraft.Dialer{
		IdentityData: login.IdentityData{DisplayName: "ClientCheck"},
		ErrorLog:     slog.Default(),
		PacketFunc: func(h packet.Header, payload []byte, _, _ net.Addr) {
			// Only the first few of a kind: what is sent while joining.
			mu.Lock()
			defer mu.Unlock()
			if len(seen[h.PacketID]) < 200 {
				seen[h.PacketID] = append(seen[h.PacketID], append([]byte(nil), payload...))
			}
		},
		DownloadResourcePack: func(uuid.UUID, string, int, int) bool {
			if !asked {
				asked = true
				time.Sleep(prompt)
			}
			return true
		},
	}
	copySeen := func() map[uint32][][]byte {
		mu.Lock()
		defer mu.Unlock()
		m := make(map[uint32][][]byte, len(seen))
		for k, v := range seen {
			m[k] = v
		}
		return m
	}
	ctx, cancel := context.WithTimeout(context.Background(), prompt+40*time.Second)
	defer cancel()
	conn, err := d.DialContextNetwork(ctx, minecraft.NetherNet{Signaling: endpoint.NewClient(), Dialer: nethernet.Dialer{DisableTrickleICE: true}}, url)
	if err != nil {
		return copySeen(), nil, fmt.Errorf("could not connect: %w", err)
	}
	defer conn.Close()
	var packs [][]byte
	size := 0
	for _, p := range conn.ResourcePacks() {
		b := make([]byte, p.Len())
		if _, err := p.ReadAt(b, 0); err != nil {
			return copySeen(), nil, fmt.Errorf("reading the pack: %w", err)
		}
		packs = append(packs, b)
		size += len(b)
	}
	if err := conn.DoSpawn(); err != nil {
		return copySeen(), packs, fmt.Errorf("did not spawn: %w", err)
	}
	end := time.Now().Add(stay)
	_ = conn.SetReadDeadline(end)
	chunks := 0
	for {
		pk, err := conn.ReadPacket()
		if err != nil {
			if time.Now().After(end.Add(-100 * time.Millisecond)) {
				break
			}
			return copySeen(), packs, fmt.Errorf("thrown out after spawning: %w", err)
		}
		if _, ok := pk.(*packet.LevelChunk); ok {
			chunks++
		}
	}
	if chunks == 0 {
		return copySeen(), packs, fmt.Errorf("no chunks came")
	}
	fmt.Printf("ok   joined, spawned and stayed %v (%d chunks, %d packs of %d KiB)\n", stay, chunks, len(packs), size/1024)
	return copySeen(), packs, nil
}

func own(name string) bool {
	return strings.Contains(name, ":") && !strings.HasPrefix(name, "minecraft:")
}
