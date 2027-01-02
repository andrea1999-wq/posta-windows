// ZeroTier's core without its service: no system network device, the frames go to Go.
#include "../include/ZeroTierOne.h"

#include "InetAddress.hpp"
#include "MulticastGroup.hpp"

#include <cstring>
#include <string>

#include "zt.h"

// In zerotier.go.
extern "C" {
int ztWire(int64_t socket, void *ip, int ipSize, int port, void *data, int size, int ttl);
void ztFrame(uint64_t network, uint64_t from, uint64_t to, int type, void *data, int size);
void ztNetwork(uint64_t network, int status, uint64_t mac, int mtu, char *addresses, char *routes, char *dns);
void ztOnline(int yes);
void ztPut(int kind, void *data, int size);
int ztGet(int kind, void *data, int size);
}

namespace {
using ZeroTier::InetAddress;

std::string text(const sockaddr_storage &s, bool bits)
{
    char b[64];
    const InetAddress &a = *reinterpret_cast<const InetAddress *>(&s);
    return bits ? a.toString(b) : a.toIpString(b);
}
bool is(const sockaddr_storage &s)
{
    return s.ss_family == AF_INET || s.ss_family == AF_INET6;
}
int configured(ZT_Node *, void *, void *, uint64_t id, void **, ZT_VirtualNetworkConfigOperation, const ZT_VirtualNetworkConfig *c)
{
    std::string addresses, routes, dns;
    for (unsigned i = 0; i < c->assignedAddressCount; ++i)
        addresses += text(c->assignedAddresses[i], true) + " ";
    for (unsigned i = 0; i < c->routeCount; ++i)
        if (is(c->routes[i].target))
            routes += text(c->routes[i].target, true) + "," + (is(c->routes[i].via) ? text(c->routes[i].via, false) : "") + " ";
    for (const auto &s : c->dns.server_addr)
        if (is(s))
            dns += text(s, false) + " ";
    ztNetwork(id, c->status, c->mac, static_cast<int>(c->mtu), addresses.data(), routes.data(), dns.data());
    return 0;
}
void framed(ZT_Node *, void *, void *, uint64_t id, void **, uint64_t from, uint64_t to, unsigned type, unsigned, const void *data, unsigned size)
{
    ztFrame(id, from, to, static_cast<int>(type), const_cast<void *>(data), static_cast<int>(size));
}
void happened(ZT_Node *, void *, void *, ZT_Event e, const void *)
{
    if (e == ZT_EVENT_ONLINE || e == ZT_EVENT_OFFLINE)
        ztOnline(e == ZT_EVENT_ONLINE);
}
// Only who we are and where the roots are is kept: the rest is asked again.
void put(ZT_Node *, void *, void *, ZT_StateObjectType kind, const uint64_t *, const void *data, int size)
{
    if (size > 0 && (kind == ZT_STATE_OBJECT_IDENTITY_SECRET || kind == ZT_STATE_OBJECT_IDENTITY_PUBLIC))
        ztPut(kind, const_cast<void *>(data), size);
}
int get(ZT_Node *, void *, void *, ZT_StateObjectType kind, const uint64_t *, void *data, unsigned size)
{
    if (kind == ZT_STATE_OBJECT_IDENTITY_SECRET || kind == ZT_STATE_OBJECT_IDENTITY_PUBLIC)
        return ztGet(kind, data, static_cast<int>(size));
    return -1;
}
int wired(ZT_Node *, void *, void *, int64_t socket, const sockaddr_storage *to, const void *data, unsigned size, unsigned ttl)
{
    const InetAddress &a = *reinterpret_cast<const InetAddress *>(to);
    return ztWire(socket, const_cast<void *>(a.rawIpData()), a.isV4() ? 4 : 16, static_cast<int>(a.port()), const_cast<void *>(data), static_cast<int>(size), static_cast<int>(ttl));
}
} // namespace

extern "C" void *zt_new(int64_t now)
{
    ZT_Node_Callbacks c;
    std::memset(&c, 0, sizeof(c));
    c.statePutFunction = put;
    c.stateGetFunction = get;
    c.wirePacketSendFunction = wired;
    c.virtualNetworkFrameFunction = framed;
    c.virtualNetworkConfigFunction = configured;
    c.eventCallback = happened;
    ZT_Node_Config config;
    std::memset(&config, 0, sizeof(config));
    ZT_Node *node = nullptr;
    return ZT_Node_new(&node, &config, nullptr, nullptr, &c, now) == ZT_RESULT_OK ? node : nullptr;
}
extern "C" void zt_free(void *node)
{
    ZT_Node_delete(node);
}
extern "C" uint64_t zt_address(void *node)
{
    return ZT_Node_address(node);
}
extern "C" int zt_join(void *node, uint64_t network)
{
    return ZT_Node_join(node, network, nullptr, nullptr);
}
extern "C" int64_t zt_wire(void *node, int64_t now, int64_t socket, const void *ip, int ipSize, int port, const void *data, int size)
{
    volatile int64_t next = now + 500;
    const InetAddress from(ip, static_cast<unsigned>(ipSize), static_cast<unsigned>(port));
    ZT_Node_processWirePacket(node, nullptr, now, socket, reinterpret_cast<const sockaddr_storage *>(&from), data, static_cast<unsigned>(size), &next);
    return next;
}
extern "C" int64_t zt_tasks(void *node, int64_t now)
{
    volatile int64_t next = now + 500;
    ZT_Node_processBackgroundTasks(node, nullptr, now, &next);
    return next;
}
extern "C" int64_t zt_frame(void *node, int64_t now, uint64_t network, uint64_t from, uint64_t to, int type, const void *data, int size)
{
    volatile int64_t next = now + 500;
    ZT_Node_processVirtualNetworkFrame(node, nullptr, now, network, from, to, static_cast<unsigned>(type), 0, data, static_cast<unsigned>(size), &next);
    return next;
}
extern "C" void zt_answer_for(void *node, uint64_t network, const void *ip, int ipSize)
{
    const auto g = ZeroTier::MulticastGroup::deriveMulticastGroupForAddressResolution(InetAddress(ip, static_cast<unsigned>(ipSize), 0));
    ZT_Node_multicastSubscribe(node, nullptr, network, g.mac().toInt(), g.adi());
}
