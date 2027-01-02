# posta-tunnel

**English** · [Italiano](#posta-tunnel-in-italiano) · [the whole repo](../README.md)

The private networks inside Posta, for the apps for Windows, Linux and Android: WireGuard, OpenVPN and ZeroTier. The app starts this program, which opens a SOCKS5 door on the same device, with a password made up each time; through it the app reaches its server. No driver, no administrator, no VPN of the system: the network lives in this program only, and nothing else on the device goes through it.

| File | What it does |
|---|---|
| `main.go` | what the app says and what it is told, one line of JSON at a time |
| `door.go` | the SOCKS5 door, and the names looked up inside the private network |
| `wireguard.go` | WireGuard, from its `.conf`; the commands in the file are never run |
| `openvpn.go`, `ovpn/` | OpenVPN, from its `.ovpn`, on its own core |
| `zerotier.go`, `zt/` | ZeroTier, from the code of the network, on its own core |
| `build.sh`, `versions.sh`, `go.sh` | how it is built, and from which sources |
| `tunnel_test.go` | WireGuard between two ends, the files, the door |
| `tests/real.py` | against a real OpenVPN server and a real ZeroTier network, on GitHub |

Inside: [wireguard-go](https://git.zx2c4.com/wireguard-go) (MIT), [gVisor](https://gvisor.dev) (Apache-2.0), [OpenVPN 3](https://github.com/OpenVPN/openvpn3) (MPL-2.0 or AGPL-3.0), the core of [ZeroTierOne](https://github.com/zerotier/ZeroTierOne) (MPL-2.0; nothing from `nonfree/`), [OpenSSL](https://www.openssl.org) (Apache-2.0), [asio](https://think-async.com/Asio) (BSL-1.0), [fmt](https://fmt.dev) (MIT), [lz4](https://lz4.org) (BSD-2-Clause). None of them is changed, apart from the patches to asio that come with OpenVPN 3.

---

# posta-tunnel in italiano

[English](#posta-tunnel) · **Italiano** · [tutta la repo](../README.md)

Le reti private dentro Posta, per le app per Windows, Linux e Android: WireGuard, OpenVPN e ZeroTier. L'app accende questo programma, che apre una porta SOCKS5 sullo stesso dispositivo, con una password inventata ogni volta; da lì l'app raggiunge il suo server. Niente driver, niente amministratore, niente VPN di sistema: la rete vive solo in questo programma, e nient'altro del dispositivo ci passa.

| File | Che cosa fa |
|---|---|
| `main.go` | ciò che l'app dice e ciò che le viene detto, una riga di JSON alla volta |
| `door.go` | la porta SOCKS5, e i nomi cercati dentro la rete privata |
| `wireguard.go` | WireGuard, dal suo `.conf`; i comandi nel file non si eseguono mai |
| `openvpn.go`, `ovpn/` | OpenVPN, dal suo `.ovpn`, sul suo motore |
| `zerotier.go`, `zt/` | ZeroTier, dal codice della rete, sul suo motore |
| `build.sh`, `versions.sh`, `go.sh` | come si compila, e da quali sorgenti |
| `tunnel_test.go` | WireGuard fra due capi, i file, la porta |
| `tests/real.py` | contro un server OpenVPN e una rete ZeroTier veri, su GitHub |

Le licenze di ciò che c'è dentro sono elencate qui sopra, nella parte in inglese.
