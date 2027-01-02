package main

import (
	"context"
	"encoding/base64"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"net"
	"net/netip"
	"os"
	"os/exec"
	"strings"
	"testing"
	"time"

	"golang.org/x/net/proxy"
	"golang.zx2c4.com/wireguard/conn"
	"golang.zx2c4.com/wireguard/device"
	"golang.zx2c4.com/wireguard/tun/netstack"
)

func keys(t *testing.T) (secret, public string) {
	t.Helper()
	make := func(args string, in string) string {
		c := exec.Command("wg", args)
		c.Stdin = strings.NewReader(in)
		b, err := c.Output()
		if err != nil {
			t.Skip("no wg")
		}
		return strings.TrimSpace(string(b))
	}
	secret = make("genkey", "")
	return secret, make("pubkey", secret)
}
func digits(k string) string {
	b, _ := base64.StdEncoding.DecodeString(k)
	return hex.EncodeToString(b)
}

// A WireGuard on the other side, with a server that echoes inside its network.
func farSide(t *testing.T, secret, public string) int {
	t.Helper()
	dev, n, err := netstack.CreateNetTUN([]netip.Addr{netip.MustParseAddr("10.77.0.1")}, nil, 1420)
	if err != nil {
		t.Fatal(err)
	}
	free, _ := net.ListenUDP("udp4", nil)
	port := free.LocalAddr().(*net.UDPAddr).Port
	free.Close()
	d := device.NewDevice(dev, conn.NewDefaultBind(), device.NewLogger(device.LogLevelSilent, ""))
	t.Cleanup(d.Close)
	if err := d.IpcSet(fmt.Sprintf("private_key=%s\nlisten_port=%d\npublic_key=%s\nallowed_ip=10.77.0.2/32\n", digits(secret), port, digits(public))); err != nil {
		t.Fatal(err)
	}
	if err := d.Up(); err != nil {
		t.Fatal(err)
	}
	l, err := n.ListenTCP(&net.TCPAddr{Port: 8443})
	if err != nil {
		t.Fatal(err)
	}
	go func() {
		for {
			c, err := l.Accept()
			if err != nil {
				return
			}
			go func() { _, _ = io.Copy(c, c); c.Close() }()
		}
	}()
	return port
}

func through(t *testing.T, d Door) (dial func(user, word, to string) (net.Conn, error)) {
	t.Helper()
	l, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { l.Close() })
	go d.serve(l)
	return func(user, word, to string) (net.Conn, error) {
		s, err := proxy.SOCKS5("tcp", l.Addr().String(), &proxy.Auth{User: user, Password: word}, proxy.Direct)
		if err != nil {
			return nil, err
		}
		return s.Dial("tcp", to)
	}
}

func TestWireguardGetsToTheServer(t *testing.T) {
	ours, oursPublic := keys(t)
	theirs, theirsPublic := keys(t)
	port := farSide(t, theirs, oursPublic)
	w, err := openWireguard(fmt.Sprintf("\ufeff# casa\n[Interface]\nPrivateKey = %s\nAddress = 10.77.0.2/24\nPostUp = touch /tmp/never\n\n[Peer]\nPublicKey=%s\nAllowedIPs = 10.77.0.0/24\nEndpoint = localhost:%d\n", ours, theirsPublic, port))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(w.Close)
	dial := through(t, Door{"posta", "giusta", w})
	c, err := dial("posta", "giusta", "10.77.0.1:8443")
	if err != nil {
		t.Fatal(err)
	}
	// More than one packet, both ways.
	sent := strings.Repeat("Posta ", 50000)
	go func() { _, _ = io.WriteString(c, sent) }()
	got := make([]byte, len(sent))
	_ = c.SetReadDeadline(time.Now().Add(20 * time.Second))
	if _, err := io.ReadFull(c, got); err != nil || string(got) != sent {
		t.Fatal("not what was sent", err)
	}
	c.Close()
	if _, err := os.Stat("/tmp/never"); err == nil {
		t.Fatal("a command of the file was run")
	}
	if !w.(*wireguard).answered() {
		t.Fatal("the handshake isn't seen")
	}
	// Without the password the private network is closed, and so is a door nobody opened.
	if _, err := dial("posta", "sbagliata", "10.77.0.1:8443"); err == nil {
		t.Fatal("came in with the wrong password")
	}
	if _, err := dial("posta", "giusta", "10.77.0.1:9"); err == nil {
		t.Fatal("nobody is there")
	}
}

func TestReadsTheFile(t *testing.T) {
	k := base64.StdEncoding.EncodeToString(make([]byte, 32))
	good := "[Interface]\nPrivateKey=" + k + "\nAddress=10.0.0.2/32, fd00::2/128\nDNS=10.0.0.1, casa.lan\nMTU=1280\n[Peer]\nPublicKey=" + k + "\nAllowedIPs=0.0.0.0/0, ::/0, 10.1.2.3\nEndpoint=[fd00::1]:51820\nPersistentKeepalive=25\n"
	c, err := readWireguard(good)
	if err != nil || len(c.addresses) != 2 || len(c.dns) != 1 || c.mtu != 1280 || c.peers[0].alive != 25 || c.peers[0].allowed[2] != "10.1.2.3/32" {
		t.Fatal(c, err)
	}
	for what, s := range map[string]string{
		"privatekey": strings.Replace(good, "PrivateKey="+k, "", 1),
		"address":    strings.Replace(good, "10.0.0.2/32", "casa", 1),
		"peer":       good[:strings.Index(good, "[Peer]")],
		"endpoint":   strings.Replace(good, "]:51820", "]", 1),
		"mtu":        strings.Replace(good, "1280", "9", 1),
	} {
		var f Failed
		if _, err := readWireguard(s); !errors.As(err, &f) || f.why != "config" || f.detail != what {
			t.Error(what, err)
		}
	}
}

func TestRefusesWhatCantWork(t *testing.T) {
	for _, s := range []Start{{Kind: "zerotier", Config: "123"}, {Kind: "zerotier", Config: "zzzzzzzzzzzzzzzz"}, {Kind: "openvpn", Config: "remote"}, {Kind: "altro"}} {
		var f Failed
		if _, err := open(s); !errors.As(err, &f) || f.why != "config" {
			t.Error(s, err)
		}
	}
}

type nowhere struct{ Tunnel }

func (nowhere) Up(context.Context) error { return errDown }

func TestSaysTheNetworkIsDown(t *testing.T) {
	_, err := through(t, Door{"a", "b", nowhere{}})("a", "b", "posta.lan:443")
	if err == nil || !strings.Contains(err.Error(), "general SOCKS server failure") {
		t.Fatal(err)
	}
}
