// OpenVPN's core with a network device of ours: the packets go to Go instead of to the system, so no driver is needed.
// The core is made of headers and wants to be compiled together with who uses it.
#include <client/ovpncli.cpp>

#include <openvpn/tun/builder/capture.hpp>

#include <cstdlib>
#include <cstring>
#include <mutex>

#include "ovpn.h"

// In openvpn.go.
extern "C" {
int ovpnUp(char *addresses, char *servers, int mtu);
void ovpnDown();
void ovpnPacket(void *data, int size);
void ovpnFailed(char *why, char *detail);
}

namespace {
using namespace openvpn;

class Device;
// Shared between Go's threads, which send, and the core's only one.
struct Bridge
{
    std::mutex m;
    openvpn_io::io_context *io = nullptr;
    // Used by the core's thread only.
    Device *device = nullptr;
};

class Device : public TunClient
{
  public:
    Device(openvpn_io::io_context &io, TunClientParent &parent, const ExternalTun::Config &config, Bridge &bridge)
        : io_(io), parent_(parent), config_(config), bridge_(bridge)
    {
    }

    void tun_start(const OptionList &opt, TransportClient &transport, CryptoDCSettings &) override
    {
        if (up_)
            return;
        try
        {
            TunBuilderCapture::Ptr seen(new TunBuilderCapture());
            TunProp::configure_builder(seen.get(), &state_, config_.stats.get(), transport.server_endpoint_addr(), config_.tun_prop, opt, nullptr, true);
            std::string addresses, servers;
            for (const auto &a : seen->tunnel_addresses)
                addresses += a.address + " ";
            for (const auto &s : seen->dns_options.servers)
                for (const auto &a : s.second.addresses)
                    servers += a.address + " ";
            mtu_ = seen->mtu ? seen->mtu : 1500;
            parent_.tun_pre_tun_config();
            parent_.tun_pre_route_config();
            if (!ovpnUp(addresses.data(), servers.data(), mtu_))
                throw std::runtime_error("addresses");
            {
                std::lock_guard<std::mutex> l(bridge_.m);
                bridge_.io = &io_;
                bridge_.device = this;
            }
            up_ = true;
            parent_.tun_connected();
        }
        catch (const std::exception &e)
        {
            stop();
            parent_.tun_error(openvpn::Error::TUN_SETUP_FAILED, e.what());
        }
    }
    bool tun_send(BufferAllocated &buf) override
    {
        if (!up_ || buf.empty())
            return false;
        ovpnPacket(buf.data(), static_cast<int>(buf.size()));
        return true;
    }
    void stop() override
    {
        if (!up_)
            return;
        up_ = false;
        {
            std::lock_guard<std::mutex> l(bridge_.m);
            bridge_.io = nullptr;
            bridge_.device = nullptr;
        }
        ovpnDown();
    }
    void set_disconnect() override
    {
    }
    // From Go, already on the core's thread.
    void arrived(const std::string &packet)
    {
        BufferAllocated buf;
        config_.frame->prepare(Frame::READ_TUN, buf);
        if (packet.size() > buf.remaining())
            return;
        buf.write(packet.data(), packet.size());
        parent_.tun_recv(buf);
    }

    std::string tun_name() const override
    {
        return "posta";
    }
    std::string vpn_ip4() const override
    {
        return state_.vpn_ip4_addr.specified() ? state_.vpn_ip4_addr.to_string() : "";
    }
    std::string vpn_ip6() const override
    {
        return state_.vpn_ip6_addr.specified() ? state_.vpn_ip6_addr.to_string() : "";
    }
    int vpn_mtu() const override
    {
        return mtu_;
    }

  private:
    openvpn_io::io_context &io_;
    TunClientParent &parent_;
    ExternalTun::Config config_;
    Bridge &bridge_;
    TunProp::State state_;
    int mtu_ = 0;
    bool up_ = false;
};

class DeviceFactory : public TunClientFactory
{
  public:
    DeviceFactory(const ExternalTun::Config &config, Bridge &bridge)
        : config_(config), bridge_(bridge)
    {
    }
    TunClient::Ptr new_tun_client_obj(openvpn_io::io_context &io, TunClientParent &parent, TransportClient *) override
    {
        return TunClient::Ptr(new Device(io, parent, config_, bridge_));
    }
    bool supports_epoch_data() override
    {
        return true;
    }

  private:
    ExternalTun::Config config_;
    Bridge &bridge_;
};

class Core : public ClientAPI::OpenVPNClient
{
  public:
    Bridge bridge;

    TunClientFactory *new_tun_factory(const ExternalTun::Config &config, const OptionList &) override
    {
        return new DeviceFactory(config, bridge);
    }
    bool pause_on_connection_timeout() override
    {
        return false;
    }
    void event(const ClientAPI::Event &e) override
    {
        if (e.fatal)
            failed(e.name, e.info);
    }
    void acc_event(const ClientAPI::AppCustomControlMessageEvent &) override
    {
    }
    void log(const ClientAPI::LogInfo &) override
    {
    }
    void external_pki_cert_request(ClientAPI::ExternalPKICertRequest &r) override
    {
        r.error = true;
    }
    void external_pki_sign_request(ClientAPI::ExternalPKISignRequest &r) override
    {
        r.error = true;
    }
    void failed(const std::string &name, const std::string &info)
    {
        std::string why = name.find("AUTH") != std::string::npos || name.find("CHALLENGE") != std::string::npos ? "auth" : "network";
        std::string detail = name + " " + info;
        ovpnFailed(why.data(), detail.data());
    }
};
} // namespace

extern "C" void *ovpn_new(const char *config, const char *user, const char *word, char **why)
{
    auto no = [&](const char *kind, const std::string &words) -> void *
    {
        *why = strdup((std::string(kind) + "|" + words).c_str());
        return nullptr;
    };
    try
    {
        auto core = std::make_unique<Core>();
        ClientAPI::Config c;
        c.content = config;
        c.guiVersion = "Posta";
        c.info = false;
        c.compressionMode = "asym";
        c.connTimeout = 0;
        c.retryOnAuthFailed = false;
        const ClientAPI::EvalConfig e = core->eval_config(c);
        if (e.error)
            return no("config", e.message);
        if (e.externalPki)
            return no("config", "no certificate inside");
        if (!e.autologin)
        {
            if (!*user)
                return no("auth", "user");
            ClientAPI::ProvideCreds p;
            p.username = user;
            p.password = word;
            const ClientAPI::Status s = core->provide_creds(p);
            if (s.error)
                return no("auth", s.message);
        }
        return core.release();
    }
    catch (const std::exception &e)
    {
        return no("config", e.what());
    }
}
extern "C" void ovpn_run(void *core)
{
    Core *c = static_cast<Core *>(core);
    const ClientAPI::Status s = c->connect();
    if (s.error)
        c->failed(s.status, s.message);
}
extern "C" void ovpn_send(void *core, const void *data, int size)
{
    Bridge &b = static_cast<Core *>(core)->bridge;
    std::lock_guard<std::mutex> l(b.m);
    if (b.io)
        openvpn_io::post(*b.io, [&b, packet = std::string(static_cast<const char *>(data), size)]()
                         {
            if (b.device)
                b.device->arrived(packet); });
}
extern "C" void ovpn_again(void *core)
{
    static_cast<Core *>(core)->reconnect(0);
}
extern "C" void ovpn_stop(void *core)
{
    static_cast<Core *>(core)->stop();
}
