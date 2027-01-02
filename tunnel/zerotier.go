package main

/*
#include "zt/zt.h"
*/
import "C"

import (
	"context"
	"encoding/binary"
	"fmt"
	"net"
	"net/netip"
	"strconv"
	"strings"
	"sync"
	"time"
	"unsafe"

	"gvisor.dev/gvisor/pkg/buffer"
	"gvisor.dev/gvisor/pkg/tcpip"
	"gvisor.dev/gvisor/pkg/tcpip/adapters/gonet"
	"gvisor.dev/gvisor/pkg/tcpip/header"
	"gvisor.dev/gvisor/pkg/tcpip/link/channel"
	"gvisor.dev/gvisor/pkg/tcpip/link/ethernet"
	"gvisor.dev/gvisor/pkg/tcpip/network/arp"
	"gvisor.dev/gvisor/pkg/tcpip/network/ipv4"
	"gvisor.dev/gvisor/pkg/tcpip/network/ipv6"
	"gvisor.dev/gvisor/pkg/tcpip/stack"
	"gvisor.dev/gvisor/pkg/tcpip/transport/tcp"
	"gvisor.dev/gvisor/pkg/tcpip/transport/udp"
)

// What the network's controller answered, as in ZeroTierOne.h.
const (
	ztAsking = iota
	ztOK
	ztDenied
	ztMissing
	ztPortError
	ztTooOld
	ztSignIn
)

type ztNet struct {
	status                 int
	mac                    uint64
	mtu                    int
	addresses, routes, dns string
}

// ZeroTier's own core does the protocol; here are its sockets and the private network, which lives in this program only.
type zerotier struct {
	node    unsafe.Pointer
	network uint64
	wires   [2]*net.UDPConn // IPv4 and IPv6, either may be missing
	wake    chan struct{}
	end     chan struct{}

	mu     sync.Mutex
	turn   chan struct{}
	secret []byte
	public []byte
	told   chan ztNet
	now    ztNet
	stack  *stack.Stack
	link   *channel.Endpoint
	dns    []netip.Addr
}

// The core calls back without knowing who: there is one tunnel per program.
var zt *zerotier

func millis() C.int64_t { return C.int64_t(time.Now().UnixMilli()) }

func openZerotier(s Start) (Tunnel, error) {
	id := strings.ToLower(strings.TrimSpace(s.Config))
	network, err := strconv.ParseUint(id, 16, 64)
	if err != nil || len(id) != 16 {
		return nil, Failed{"config", "network"}
	}
	z := &zerotier{network: network, wake: make(chan struct{}, 1), end: make(chan struct{}), turn: make(chan struct{}), told: make(chan ztNet, 64), secret: []byte(s.Keep)}
	zt = z
	for i, kind := range []string{"udp4", "udp6"} {
		if c, err := net.ListenUDP(kind, nil); err == nil {
			z.wires[i] = c
		}
	}
	if z.wires[0] == nil && z.wires[1] == nil {
		return nil, Failed{"network", "no socket"}
	}
	if z.node = C.zt_new(millis()); z.node == nil {
		return nil, Failed{"config", "identity"}
	}
	z.mu.Lock()
	keep := string(z.secret)
	z.mu.Unlock()
	say(Said{Node: fmt.Sprintf("%010x", uint64(C.zt_address(z.node))), Keep: keep})
	for i, w := range z.wires {
		if w != nil {
			go z.hear(i, w)
		}
	}
	go z.tasks()
	go z.follow()
	C.zt_join(z.node, C.uint64_t(network))
	return z, nil
}

func (z *zerotier) hear(i int, w *net.UDPConn) {
	b := make([]byte, 65536)
	for {
		n, from, err := w.ReadFromUDPAddrPort(b)
		if err != nil {
			select {
			case <-z.end:
				return
			case <-time.After(50 * time.Millisecond):
				continue
			}
		}
		if n == 0 {
			continue
		}
		ip := from.Addr().Unmap().AsSlice()
		C.zt_wire(z.node, millis(), C.int64_t(i+1), unsafe.Pointer(&ip[0]), C.int(len(ip)), C.int(from.Port()), unsafe.Pointer(&b[0]), C.int(n))
	}
}

func (z *zerotier) tasks() {
	for {
		now := millis()
		wait := time.Duration(C.zt_tasks(z.node, now)-now) * time.Millisecond
		select {
		case <-z.end:
			return
		case <-z.wake:
		case <-time.After(min(max(wait, 50*time.Millisecond), 5*time.Second)):
		}
	}
}

//export ztWire
func ztWire(socket C.int64_t, ip unsafe.Pointer, ipSize, port C.int, data unsafe.Pointer, size, _ C.int) C.int {
	a, _ := netip.AddrFromSlice(C.GoBytes(ip, ipSize))
	w := zt.wires[0]
	if a.Is6() {
		w = zt.wires[1]
	}
	if w == nil {
		return -1
	}
	if _, err := w.WriteToUDPAddrPort(unsafe.Slice((*byte)(data), int(size)), netip.AddrPortFrom(a, uint16(port))); err != nil {
		return -1
	}
	return 0
}

//export ztPut
func ztPut(kind C.int, data unsafe.Pointer, size C.int) {
	zt.mu.Lock()
	defer zt.mu.Unlock()
	if kind == 2 {
		zt.secret = C.GoBytes(data, size)
	} else {
		zt.public = C.GoBytes(data, size)
	}
}

//export ztGet
func ztGet(kind C.int, data unsafe.Pointer, size C.int) C.int {
	zt.mu.Lock()
	defer zt.mu.Unlock()
	b := zt.public
	if kind == 2 {
		b = zt.secret
	}
	if len(b) == 0 || len(b) > int(size) {
		return -1
	}
	return C.int(copy(unsafe.Slice((*byte)(data), int(size)), b))
}

//export ztOnline
func ztOnline(C.int) {}

//export ztNetwork
func ztNetwork(_ C.uint64_t, status C.int, mac C.uint64_t, mtu C.int, addresses, routes, dns *C.char) {
	n := ztNet{int(status), uint64(mac), int(mtu), C.GoString(addresses), C.GoString(routes), C.GoString(dns)}
	// Not handled here: the core holds its locks while it calls.
	select {
	case zt.told <- n:
	default:
	}
}

func (z *zerotier) follow() {
	for {
		select {
		case <-z.end:
			return
		case n := <-z.told:
			z.mu.Lock()
			was := z.now
			if n.status != ztOK && was.status == ztOK {
				// Asked again now and then: the network goes on with what it knew, unless it's a no.
				if n.status == ztAsking {
					z.mu.Unlock()
					continue
				}
			}
			z.now = n
			z.mu.Unlock()
			if n.status == ztOK && n.addresses != "" {
				if n != was {
					if err := z.build(n); err != nil {
						say(Said{State: "wait", Why: "other", Detail: err.Error()})
						continue
					}
					say(Said{State: "up"})
				}
			} else if n.status != was.status || n.status == ztOK {
				why := map[int]string{ztDenied: "denied", ztMissing: "missing", ztSignIn: "signin", ztOK: "address"}[n.status]
				z.mu.Lock()
				z.shut()
				z.mu.Unlock()
				say(Said{State: "wait", Why: why})
			}
		}
	}
}

func (z *zerotier) shut() {
	if z.stack != nil {
		s, l := z.stack, z.link
		go func() { l.Close(); s.Close() }()
	}
	z.stack, z.link = nil, nil
}

func mac(n uint64) tcpip.LinkAddress {
	b := binary.BigEndian.AppendUint64(nil, n)
	return tcpip.LinkAddress(b[2:])
}

func number(a tcpip.LinkAddress) C.uint64_t {
	return C.uint64_t(binary.BigEndian.Uint64(append([]byte{0, 0}, a[:6]...)))
}

func subnet(p netip.Prefix) (tcpip.Subnet, error) {
	p = p.Masked()
	return tcpip.NewSubnet(tcpip.AddrFromSlice(p.Addr().AsSlice()), tcpip.MaskFromBytes(net.CIDRMask(p.Bits(), p.Addr().BitLen())))
}

func (z *zerotier) build(n ztNet) error {
	link := channel.New(1024, uint32(n.mtu+header.EthernetMinimumSize), mac(n.mac))
	s := stack.New(stack.Options{
		NetworkProtocols:   []stack.NetworkProtocolFactory{ipv4.NewProtocol, ipv6.NewProtocol, arp.NewProtocol},
		TransportProtocols: []stack.TransportProtocolFactory{tcp.NewProtocol, udp.NewProtocol},
	})
	sack := tcpip.TCPSACKEnabled(true)
	s.SetTransportProtocolOption(tcp.ProtocolNumber, &sack)
	if e := s.CreateNIC(1, ethernet.New(link)); e != nil {
		return fmt.Errorf("nic: %v", e)
	}
	var ours []netip.Addr
	var routes []tcpip.Route
	for _, t := range strings.Fields(n.addresses) {
		p, err := netip.ParsePrefix(t)
		if err != nil {
			return err
		}
		number := ipv4.ProtocolNumber
		if p.Addr().Is6() {
			number = ipv6.ProtocolNumber
		}
		a := tcpip.ProtocolAddress{Protocol: number, AddressWithPrefix: tcpip.AddressWithPrefix{Address: tcpip.AddrFromSlice(p.Addr().AsSlice()), PrefixLen: p.Bits()}}
		if e := s.AddProtocolAddress(1, a, stack.AddressProperties{}); e != nil {
			return fmt.Errorf("address: %v", e)
		}
		net, err := subnet(p)
		if err != nil {
			return err
		}
		routes = append(routes, tcpip.Route{Destination: net, NIC: 1})
		ours = append(ours, p.Addr())
	}
	for _, t := range strings.Fields(n.routes) {
		to, via, _ := strings.Cut(t, ",")
		p, err := netip.ParsePrefix(to)
		if err != nil {
			continue
		}
		net, err := subnet(p)
		if err != nil {
			continue
		}
		r := tcpip.Route{Destination: net, NIC: 1}
		if g, err := netip.ParseAddr(via); err == nil {
			r.Gateway = tcpip.AddrFromSlice(g.AsSlice())
		}
		routes = append(routes, r)
	}
	// The narrowest first: it is the one that counts.
	for bits := 128; bits >= 0; bits-- {
		for _, r := range routes {
			if r.Destination.Prefix() == bits {
				s.AddRoute(r)
			}
		}
	}
	var dns []netip.Addr
	for _, t := range strings.Fields(n.dns) {
		if a, err := netip.ParseAddr(t); err == nil {
			dns = append(dns, a)
		}
	}
	z.mu.Lock()
	z.shut()
	z.stack, z.link, z.dns = s, link, dns
	close(z.turn)
	z.turn = make(chan struct{})
	z.mu.Unlock()
	for _, a := range ours {
		b := a.AsSlice()
		C.zt_answer_for(z.node, C.uint64_t(z.network), unsafe.Pointer(&b[0]), C.int(len(b)))
	}
	go z.send(link)
	return nil
}

// From the private network to the others.
func (z *zerotier) send(link *channel.Endpoint) {
	for {
		p := link.ReadContext(context.Background())
		if p == nil {
			return
		}
		v := p.ToView()
		b := v.AsSlice()
		if h := header.Ethernet(b); len(b) > header.EthernetMinimumSize {
			data := b[header.EthernetMinimumSize:]
			C.zt_frame(z.node, millis(), C.uint64_t(z.network), number(h.SourceAddress()), number(h.DestinationAddress()), C.int(h.Type()), unsafe.Pointer(&data[0]), C.int(len(data)))
		}
		v.Release()
		p.DecRef()
	}
}

//export ztFrame
func ztFrame(_, from, to C.uint64_t, kind C.int, data unsafe.Pointer, size C.int) {
	zt.mu.Lock()
	link := zt.link
	zt.mu.Unlock()
	if link == nil {
		return
	}
	b := make([]byte, header.EthernetMinimumSize+int(size))
	header.Ethernet(b).Encode(&header.EthernetFields{SrcAddr: mac(uint64(from)), DstAddr: mac(uint64(to)), Type: tcpip.NetworkProtocolNumber(kind)})
	copy(b[header.EthernetMinimumSize:], unsafe.Slice((*byte)(data), int(size)))
	p := stack.NewPacketBuffer(stack.PacketBufferOptions{Payload: buffer.MakeWithData(b)})
	link.InjectInbound(tcpip.NetworkProtocolNumber(kind), p)
	p.DecRef()
}

func (z *zerotier) Up(ctx context.Context) error {
	for {
		z.mu.Lock()
		s, turn := z.stack, z.turn
		z.mu.Unlock()
		if s != nil {
			return nil
		}
		select {
		case <-turn:
		case <-ctx.Done():
			return Failed{"network", "no answer"}
		}
	}
}

func (z *zerotier) place(to netip.AddrPort) (*stack.Stack, tcpip.FullAddress, tcpip.NetworkProtocolNumber) {
	z.mu.Lock()
	defer z.mu.Unlock()
	kind := ipv4.ProtocolNumber
	if to.Addr().Is6() {
		kind = ipv6.ProtocolNumber
	}
	return z.stack, tcpip.FullAddress{NIC: 1, Addr: tcpip.AddrFromSlice(to.Addr().AsSlice()), Port: to.Port()}, kind
}
func (z *zerotier) DialTCP(ctx context.Context, to netip.AddrPort) (net.Conn, error) {
	s, a, kind := z.place(to)
	if s == nil {
		return nil, errDown
	}
	return gonet.DialContextTCP(ctx, s, a, kind)
}
func (z *zerotier) DialUDP(_ context.Context, to netip.AddrPort) (net.Conn, error) {
	s, a, kind := z.place(to)
	if s == nil {
		return nil, errDown
	}
	return gonet.DialUDP(s, nil, &a, kind)
}
func (z *zerotier) DNS() []netip.Addr {
	z.mu.Lock()
	defer z.mu.Unlock()
	return z.dns
}
func (z *zerotier) Moved() {
	select {
	case z.wake <- struct{}{}:
	default:
	}
}

// The core isn't freed: another thread may still be inside, and the program is about to end.
func (z *zerotier) Close() {
	close(z.end)
	for _, w := range z.wires {
		if w != nil {
			w.Close()
		}
	}
}
