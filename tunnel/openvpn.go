package main

/*
#include <stdlib.h>
#include "ovpn/ovpn.h"
*/
import "C"

import (
	"context"
	"net"
	"net/netip"
	"strings"
	"sync"
	"unsafe"

	"golang.zx2c4.com/wireguard/tun"
	"golang.zx2c4.com/wireguard/tun/netstack"
)

// OpenVPN's own core (openvpn3) does the protocol; the packets end up in a network that lives in this program only.
type openvpn struct {
	core unsafe.Pointer
	mu   sync.Mutex
	// Changed each time the state does.
	turn chan struct{}
	net  *netstack.Net
	dev  tun.Device
	dns  []netip.Addr
	dead error
}

// The core calls back without knowing who: there is one tunnel per program.
var ovpn *openvpn

func openOpenvpn(s Start) (Tunnel, error) {
	o := &openvpn{turn: make(chan struct{})}
	ovpn = o
	config, user, word := C.CString(s.Config), C.CString(s.User), C.CString(s.Word)
	defer C.free(unsafe.Pointer(config))
	defer C.free(unsafe.Pointer(user))
	defer C.free(unsafe.Pointer(word))
	var why *C.char
	o.core = C.ovpn_new(config, user, word, &why)
	if o.core == nil {
		defer C.free(unsafe.Pointer(why))
		kind, detail, _ := strings.Cut(C.GoString(why), "|")
		return nil, Failed{kind, detail}
	}
	go func() {
		C.ovpn_run(o.core)
		o.set(func() {
			if o.dead == nil {
				o.dead = Failed{"network", "stopped"}
			}
			say(off(o.dead))
		})
	}()
	return o, nil
}

func (o *openvpn) set(f func()) {
	o.mu.Lock()
	defer o.mu.Unlock()
	f()
	close(o.turn)
	o.turn = make(chan struct{})
}

//export ovpnUp
func ovpnUp(addresses, servers *C.char, mtu C.int) C.int {
	list := func(s *C.char) (l []netip.Addr) {
		for _, x := range strings.Fields(C.GoString(s)) {
			if a, err := netip.ParseAddr(x); err == nil {
				l = append(l, a)
			}
		}
		return
	}
	dns := list(servers)
	dev, n, err := netstack.CreateNetTUN(list(addresses), dns, int(mtu))
	if err != nil {
		return 0
	}
	o := ovpn
	o.set(func() { o.shut(); o.dev, o.net, o.dns = dev, n, dns })
	go func() {
		b := make([]byte, 65536)
		size := make([]int, 1)
		for {
			if _, err := dev.Read([][]byte{b}, size, 0); err != nil {
				return
			}
			if size[0] > 0 {
				C.ovpn_send(o.core, unsafe.Pointer(&b[0]), C.int(size[0]))
			}
		}
	}()
	say(Said{State: "up"})
	return 1
}

//export ovpnDown
func ovpnDown() {
	o := ovpn
	o.set(o.shut)
	say(Said{State: "wait"})
}

func (o *openvpn) shut() {
	if o.dev != nil {
		dev := o.dev
		go dev.Close()
	}
	o.dev, o.net = nil, nil
}

//export ovpnPacket
func ovpnPacket(p unsafe.Pointer, n C.int) {
	o := ovpn
	o.mu.Lock()
	dev := o.dev
	o.mu.Unlock()
	if dev != nil {
		_, _ = dev.Write([][]byte{unsafe.Slice((*byte)(p), int(n))}, 0)
	}
}

//export ovpnFailed
func ovpnFailed(why, detail *C.char) {
	o, e := ovpn, Failed{C.GoString(why), C.GoString(detail)}
	o.set(func() { o.dead = e })
}

func (o *openvpn) now() (*netstack.Net, chan struct{}, error) {
	o.mu.Lock()
	defer o.mu.Unlock()
	return o.net, o.turn, o.dead
}
func (o *openvpn) Up(ctx context.Context) error {
	for {
		n, turn, dead := o.now()
		if n != nil || dead != nil {
			return dead
		}
		select {
		case <-turn:
		case <-ctx.Done():
			return Failed{"network", "no answer"}
		}
	}
}

var errDown = Failed{"network", "down"}

func (o *openvpn) DialTCP(ctx context.Context, to netip.AddrPort) (net.Conn, error) {
	n, _, _ := o.now()
	if n == nil {
		return nil, errDown
	}
	return n.DialContextTCPAddrPort(ctx, to)
}
func (o *openvpn) DialUDP(_ context.Context, to netip.AddrPort) (net.Conn, error) {
	n, _, _ := o.now()
	if n == nil {
		return nil, errDown
	}
	return n.DialUDPAddrPort(netip.AddrPort{}, to)
}
func (o *openvpn) DNS() []netip.Addr {
	o.mu.Lock()
	defer o.mu.Unlock()
	return o.dns
}
func (o *openvpn) Moved() { C.ovpn_again(o.core) }
func (o *openvpn) Close() { C.ovpn_stop(o.core) }
