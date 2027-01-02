// posta-tunnel: a private network of Posta's own. Posta starts it, tells it on standard input which tunnel to open, and
// reaches its server through the SOCKS5 door it opens on this computer, with a password made up each time. Nothing else
// on the computer goes through it: no driver, no system network, no administrator.
//
// In, one JSON per line: first a Start, then {"do":"net"} when the network has changed. When the input closes it stops.
// Out, one JSON per line: see Said.
package main

import (
	"bufio"
	"context"
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"net"
	"net/netip"
	"os"
	"runtime"
	"slices"
	"sync"
	"time"
)

// Start is what to open. Everything secret comes from here, never from the command line, where others could read it.
type Start struct {
	Kind string `json:"kind"` // wireguard, openvpn, zerotier
	// The .conf or .ovpn file; for ZeroTier the 16 digits of the network.
	Config string `json:"config"`
	User   string `json:"user"`
	Word   string `json:"word"`
	// ZeroTier: who this device is, as given by an earlier Said.Keep.
	Keep string `json:"keep"`
}

// Said is what happens, for Posta to show.
type Said struct {
	// The door, said once: 127.0.0.1:Port with this name and password.
	Port int    `json:"port,omitempty"`
	User string `json:"user,omitempty"`
	Word string `json:"word,omitempty"`
	// wait, up, or off: off with Why is for good.
	State string `json:"state,omitempty"`
	// config, auth, denied, missing, signin, network, other
	Why string `json:"why,omitempty"`
	// The words of the engine, for who has to understand.
	Detail string `json:"detail,omitempty"`
	// ZeroTier: the address to authorise, and what to keep secret and give back next time.
	Node string `json:"node,omitempty"`
	Keep string `json:"keep,omitempty"`
}

var out sync.Mutex

func say(s Said) {
	out.Lock()
	defer out.Unlock()
	_ = json.NewEncoder(os.Stdout).Encode(s)
}

// Tunnel is one of the three: once up, it opens connections inside the private network.
type Tunnel interface {
	// Up waits until the network is there; an error if it can't be.
	Up(ctx context.Context) error
	DialTCP(ctx context.Context, to netip.AddrPort) (net.Conn, error)
	DialUDP(ctx context.Context, to netip.AddrPort) (net.Conn, error)
	// DNS of the private network, if it has one.
	DNS() []netip.Addr
	// Moved: the computer is on another network.
	Moved()
	Close()
}

// Failed is an error Posta has words for.
type Failed struct{ why, detail string }

func (f Failed) Error() string { return f.why + ": " + f.detail }

func open(s Start) (Tunnel, error) {
	switch s.Kind {
	case "wireguard":
		return openWireguard(s.Config)
	case "openvpn":
		return openOpenvpn(s)
	case "zerotier":
		return openZerotier(s)
	}
	return nil, Failed{"config", "unknown kind"}
}

func secret() string {
	b := make([]byte, 24)
	if _, err := rand.Read(b); err != nil {
		panic(err)
	}
	return hex.EncodeToString(b)
}

func main() {
	if len(os.Args) > 1 {
		fmt.Println("posta-tunnel: started by Posta, which talks to it on standard input")
		os.Exit(2)
	}
	in := bufio.NewScanner(os.Stdin)
	in.Buffer(nil, 4<<20)
	if !in.Scan() {
		return
	}
	var s Start
	if err := json.Unmarshal(in.Bytes(), &s); err != nil {
		say(Said{State: "off", Why: "config", Detail: "start"})
		os.Exit(1)
	}
	t, err := open(s)
	if err != nil {
		say(off(err))
		os.Exit(1)
	}
	door, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		say(Said{State: "off", Why: "other", Detail: err.Error()})
		os.Exit(1)
	}
	d := Door{user: secret(), word: secret(), tunnel: t}
	say(Said{Port: door.Addr().(*net.TCPAddr).Port, User: d.user, Word: d.word, State: "wait"})
	go d.serve(door)
	if runtime.GOOS != "android" {
		go watch(t)
	}
	for in.Scan() {
		var c struct {
			Do string `json:"do"`
		}
		if json.Unmarshal(in.Bytes(), &c) == nil && c.Do == "net" {
			t.Moved()
		}
	}
	// Posta has closed, or asks to stop. An engine that doesn't let go must not stay behind.
	time.AfterFunc(3*time.Second, func() { os.Exit(0) })
	door.Close()
	t.Close()
}

// The computer went to another network, or has just woken up. On Android Posta says it: the system tells her.
func watch(t Tunnel) {
	here := func() []string {
		l, _ := net.InterfaceAddrs()
		var s []string
		for _, a := range l {
			if p, err := netip.ParsePrefix(a.String()); err == nil && p.Addr().IsGlobalUnicast() {
				s = append(s, p.String())
			}
		}
		slices.Sort(s)
		return s
	}
	was, at := here(), time.Now().Round(0)
	for {
		time.Sleep(5 * time.Second)
		now, clock := here(), time.Now().Round(0)
		if len(now) > 0 && !slices.Equal(now, was) || clock.Sub(at) > 30*time.Second {
			t.Moved()
		}
		if at = clock; len(now) > 0 {
			was = now
		}
	}
}

func off(err error) Said {
	if f, ok := err.(Failed); ok {
		return Said{State: "off", Why: f.why, Detail: f.detail}
	}
	return Said{State: "off", Why: "other", Detail: err.Error()}
}
