package main

import (
	"bufio"
	"context"
	"encoding/base64"
	"encoding/hex"
	"fmt"
	"net"
	"net/netip"
	"strconv"
	"strings"
	"time"

	"golang.zx2c4.com/wireguard/conn"
	"golang.zx2c4.com/wireguard/device"
	"golang.zx2c4.com/wireguard/tun/netstack"
)

type wgPeer struct {
	key, shared, endpoint string
	allowed               []string
	alive                 int
}
type wgConfig struct {
	key       string
	addresses []netip.Addr
	dns       []netip.Addr
	mtu       int
	peers     []wgPeer
}

// The .conf file as every WireGuard program writes it. The commands it may contain (PostUp…) are never run.
func readWireguard(text string) (c wgConfig, err error) {
	c.mtu = 1420
	wrong := func(s string) (wgConfig, error) { return c, Failed{"config", s} }
	key := func(s string) (string, bool) {
		b, err := base64.StdEncoding.DecodeString(s)
		return hex.EncodeToString(b), err == nil && len(b) == 32
	}
	section := ""
	in := bufio.NewScanner(strings.NewReader(strings.TrimPrefix(text, "\ufeff")))
	for in.Scan() {
		line, _, _ := strings.Cut(in.Text(), "#")
		if line = strings.TrimSpace(line); line == "" {
			continue
		}
		if line[0] == '[' {
			section = strings.ToLower(line)
			if section == "[peer]" {
				c.peers = append(c.peers, wgPeer{})
			}
			continue
		}
		k, v, ok := strings.Cut(line, "=")
		if k, v = strings.ToLower(strings.TrimSpace(k)), strings.TrimSpace(v); !ok || v == "" {
			return wrong(k)
		}
		var list []string
		for _, s := range strings.Split(v, ",") {
			if s = strings.TrimSpace(s); s != "" {
				list = append(list, s)
			}
		}
		switch section + k {
		case "[interface]privatekey":
			if c.key, ok = key(v); !ok {
				return wrong(k)
			}
		case "[interface]address":
			for _, s := range list {
				s, _, _ = strings.Cut(s, "/")
				a, err := netip.ParseAddr(s)
				if err != nil {
					return wrong(k)
				}
				c.addresses = append(c.addresses, a)
			}
		case "[interface]dns":
			for _, s := range list {
				// A name here is a search domain.
				if a, err := netip.ParseAddr(s); err == nil {
					c.dns = append(c.dns, a)
				}
			}
		case "[interface]mtu":
			if c.mtu, err = strconv.Atoi(v); err != nil || c.mtu < 576 || c.mtu > 9000 {
				return wrong(k)
			}
		case "[peer]publickey":
			if c.peers[len(c.peers)-1].key, ok = key(v); !ok {
				return wrong(k)
			}
		case "[peer]presharedkey":
			if c.peers[len(c.peers)-1].shared, ok = key(v); !ok {
				return wrong(k)
			}
		case "[peer]endpoint":
			if _, _, err := net.SplitHostPort(v); err != nil {
				return wrong(k)
			}
			c.peers[len(c.peers)-1].endpoint = v
		case "[peer]allowedips":
			for _, s := range list {
				a, err := netip.ParsePrefix(s)
				if err != nil {
					one, e := netip.ParseAddr(s)
					if e != nil {
						return wrong(k)
					}
					a = netip.PrefixFrom(one, one.BitLen())
				}
				p := &c.peers[len(c.peers)-1]
				p.allowed = append(p.allowed, a.Masked().String())
			}
		case "[peer]persistentkeepalive":
			n, err := strconv.Atoi(v)
			if v != "off" && (err != nil || n < 0 || n > 65535) {
				return wrong(k)
			}
			c.peers[len(c.peers)-1].alive = n
		}
	}
	if c.key == "" {
		return wrong("privatekey")
	}
	if len(c.addresses) == 0 {
		return wrong("address")
	}
	if len(c.peers) == 0 {
		return wrong("peer")
	}
	for _, p := range c.peers {
		if p.key == "" {
			return wrong("publickey")
		}
	}
	return c, nil
}

type wireguard struct {
	*netstack.Net
	c    wgConfig
	dev  *device.Device
	stop context.CancelFunc
}

func openWireguard(text string) (Tunnel, error) {
	c, err := readWireguard(text)
	if err != nil {
		return nil, err
	}
	t, n, err := netstack.CreateNetTUN(c.addresses, c.dns, c.mtu)
	if err != nil {
		return nil, Failed{"config", err.Error()}
	}
	w := &wireguard{Net: n, c: c, dev: device.NewDevice(t, conn.NewDefaultBind(), device.NewLogger(device.LogLevelSilent, ""))}
	var s strings.Builder
	fmt.Fprintf(&s, "private_key=%s\nreplace_peers=true\n", c.key)
	for _, p := range c.peers {
		fmt.Fprintf(&s, "public_key=%s\n", p.key)
		if p.shared != "" {
			fmt.Fprintf(&s, "preshared_key=%s\n", p.shared)
		}
		fmt.Fprintf(&s, "persistent_keepalive_interval=%d\nreplace_allowed_ips=true\n", p.alive)
		for _, a := range p.allowed {
			fmt.Fprintf(&s, "allowed_ip=%s\n", a)
		}
	}
	if err := w.dev.IpcSet(s.String()); err != nil {
		return nil, Failed{"config", err.Error()}
	}
	if err := w.dev.Up(); err != nil {
		return nil, Failed{"network", err.Error()}
	}
	var ctx context.Context
	ctx, w.stop = context.WithCancel(context.Background())
	go w.follow(ctx)
	return w, nil
}

// Endpoints may be names whose address changes: they are looked at again as long as nobody answers.
func (w *wireguard) follow(ctx context.Context) {
	said := ""
	tell := func(s string) {
		if s != said {
			say(Said{State: s})
			said = s
		}
	}
	for first := true; ; first = false {
		answered := w.answered()
		if answered {
			tell("up")
		} else {
			tell("wait")
			if first || said == "wait" {
				w.Moved()
			}
		}
		wait := 20 * time.Second
		if !answered {
			wait = 5 * time.Second
		}
		select {
		case <-ctx.Done():
			return
		case <-time.After(wait):
		}
	}
}

// A handshake is made again every two minutes while something passes: older than three, nobody is there or nothing was sent.
func (w *wireguard) answered() bool {
	s, err := w.dev.IpcGet()
	if err != nil {
		return false
	}
	for _, l := range strings.Split(s, "\n") {
		if t, ok := strings.CutPrefix(l, "last_handshake_time_sec="); ok {
			if n, _ := strconv.ParseInt(t, 10, 64); n > 0 && time.Since(time.Unix(n, 0)) < 190*time.Second {
				return true
			}
		}
	}
	return false
}

func (w *wireguard) Moved() {
	for _, p := range w.c.peers {
		if p.endpoint == "" {
			continue
		}
		host, port, _ := net.SplitHostPort(p.endpoint)
		ctx, done := context.WithTimeout(context.Background(), 8*time.Second)
		l, err := net.DefaultResolver.LookupNetIP(ctx, "ip", host)
		done()
		if err != nil || len(l) == 0 {
			continue
		}
		to := net.JoinHostPort(plain(l)[0].String(), port)
		_ = w.dev.IpcSet(fmt.Sprintf("public_key=%s\nupdate_only=true\nendpoint=%s\n", p.key, to))
	}
}

// Up at once: the first packet makes the handshake start.
func (w *wireguard) Up(context.Context) error { return nil }
func (w *wireguard) DialTCP(ctx context.Context, to netip.AddrPort) (net.Conn, error) {
	return w.DialContextTCPAddrPort(ctx, to)
}
func (w *wireguard) DialUDP(_ context.Context, to netip.AddrPort) (net.Conn, error) {
	return w.DialUDPAddrPort(netip.AddrPort{}, to)
}
func (w *wireguard) DNS() []netip.Addr { return w.c.dns }
func (w *wireguard) Close() {
	w.stop()
	w.dev.Close()
}
