package main

import (
	"context"
	"crypto/subtle"
	"encoding/binary"
	"errors"
	"io"
	"net"
	"net/netip"
	"time"
)

// Door is a SOCKS5 server on this computer only, always with a password: another program can't use the private network.
type Door struct {
	user, word string
	tunnel     Tunnel
}

// What is answered when it doesn't work: the network isn't up, or it is but the server isn't there.
const (
	notUp    = 1
	notThere = 4
)

func (d Door) serve(l net.Listener) {
	for {
		c, err := l.Accept()
		if err != nil {
			return
		}
		go func() {
			defer c.Close()
			_ = d.one(c)
		}()
	}
}

func (d Door) one(c net.Conn) error {
	_ = c.SetDeadline(time.Now().Add(60 * time.Second))
	host, port, err := d.asked(c)
	if err != nil {
		return err
	}
	ctx, done := context.WithTimeout(context.Background(), 40*time.Second)
	defer done()
	answer := func(n byte) error {
		_, err := c.Write([]byte{5, n, 0, 1, 0, 0, 0, 0, 0, 0})
		return err
	}
	if err := d.tunnel.Up(ctx); err != nil {
		return errors.Join(err, answer(notUp))
	}
	far, err := dial(ctx, d.tunnel, host, port)
	if err != nil {
		return errors.Join(err, answer(notThere))
	}
	defer far.Close()
	if err := answer(0); err != nil {
		return err
	}
	_ = c.SetDeadline(time.Time{})
	end := make(chan struct{}, 2)
	pour := func(to, from net.Conn) {
		_, _ = io.Copy(to, from)
		if h, ok := to.(interface{ CloseWrite() error }); ok {
			_ = h.CloseWrite()
		}
		end <- struct{}{}
	}
	go pour(far, c)
	go pour(c, far)
	<-end
	// The other way may still have something to say, but not forever.
	select {
	case <-end:
	case <-time.After(30 * time.Second):
	}
	return nil
}

var errStrange = errors.New("not SOCKS5 as Posta speaks it")

func (d Door) asked(c net.Conn) (host string, port uint16, err error) {
	take := func(n int) []byte {
		b := make([]byte, n)
		if err == nil {
			_, err = io.ReadFull(c, b)
		}
		return b
	}
	h := take(2)
	ways := take(int(h[1]))
	if err != nil {
		return
	}
	named := false
	for _, w := range ways {
		named = named || w == 2
	}
	if h[0] != 5 || !named {
		_, _ = c.Write([]byte{5, 255})
		return "", 0, errStrange
	}
	if _, err = c.Write([]byte{5, 2}); err != nil {
		return
	}
	user := take(int(take(2)[1]))
	word := take(int(take(1)[0]))
	if err != nil {
		return
	}
	if subtle.ConstantTimeCompare(user, []byte(d.user))&subtle.ConstantTimeCompare(word, []byte(d.word)) != 1 {
		_, _ = c.Write([]byte{1, 1})
		return "", 0, errStrange
	}
	if _, err = c.Write([]byte{1, 0}); err != nil {
		return
	}
	r := take(4)
	switch r[3] {
	case 1:
		host = netip.AddrFrom4([4]byte(take(4))).String()
	case 3:
		host = string(take(int(take(1)[0])))
	case 4:
		host = netip.AddrFrom16([16]byte(take(16))).String()
	default:
		err = errors.Join(err, errStrange)
	}
	port = binary.BigEndian.Uint16(take(2))
	if err == nil && (r[0] != 5 || r[1] != 1 || host == "" || port == 0) {
		_, _ = c.Write([]byte{5, 7, 0, 1, 0, 0, 0, 0, 0, 0})
		err = errStrange
	}
	return
}

func dial(ctx context.Context, t Tunnel, host string, port uint16) (net.Conn, error) {
	all, err := lookup(ctx, t, host)
	if err != nil {
		return nil, err
	}
	for _, a := range all {
		one, done := context.WithTimeout(ctx, 12*time.Second)
		c, e := t.DialTCP(one, netip.AddrPortFrom(a, port))
		done()
		if e == nil {
			return c, nil
		}
		err = errors.Join(err, e)
	}
	return nil, err
}

// The names are asked first to the private network, which may be the only one to know them, then to the computer.
func lookup(ctx context.Context, t Tunnel, host string) ([]netip.Addr, error) {
	if a, err := netip.ParseAddr(host); err == nil {
		return []netip.Addr{a.Unmap()}, nil
	}
	for _, server := range t.DNS() {
		r := net.Resolver{PreferGo: true, Dial: func(ctx context.Context, network, _ string) (net.Conn, error) {
			to := netip.AddrPortFrom(server, 53)
			if len(network) > 2 && network[:3] == "tcp" {
				return t.DialTCP(ctx, to)
			}
			return t.DialUDP(ctx, to)
		}}
		one, done := context.WithTimeout(ctx, 5*time.Second)
		l, err := r.LookupNetIP(one, "ip", host)
		done()
		if err == nil && len(l) > 0 {
			return plain(l), nil
		}
	}
	l, err := net.DefaultResolver.LookupNetIP(ctx, "ip", host)
	return plain(l), err
}

// IPv4 first: it is what small private networks have.
func plain(l []netip.Addr) []netip.Addr {
	var four, six []netip.Addr
	for _, a := range l {
		if a = a.Unmap(); a.Is4() {
			four = append(four, a)
		} else {
			six = append(six, a)
		}
	}
	return append(four, six...)
}
