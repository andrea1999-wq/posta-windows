"""posta-tunnel against the real thing: an OpenVPN server and a ZeroTier network on this same computer, both with a server
that only answers inside. Needs root, openvpn, openssl and zerotier-one (with a controller) already running; only on GitHub.
Usage: sudo python3 real.py <posta-tunnel> openvpn|zerotier"""
import http.server, json, os, pathlib, queue, socket, subprocess, sys, tempfile, threading, time, urllib.request

PROGRAM, WHAT = sys.argv[1:3]
SAID = "eccomi, sono nella rete privata " * 3000


class Tunnel:
    def __init__(self, **start):
        self.p = subprocess.Popen([PROGRAM], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        self.said = queue.Queue()
        threading.Thread(target=self.hear, daemon=True).start()
        self.p.stdin.write(json.dumps(start) + "\n")

    def hear(self):
        for line in self.p.stdout:
            shown = {k: v for k, v in json.loads(line).items() if k not in ("word", "keep")}
            print("  tunnel:", shown, flush=True)
            self.said.put(json.loads(line))

    def until(self, test, seconds):
        end = time.time() + seconds
        while time.time() < end:
            try:
                s = self.said.get(timeout=max(0.1, end - time.time()))
            except queue.Empty:
                break
            if test(s):
                return s
        raise SystemExit("It never said it")

    def get(self, door, host, port, seconds=60):
        r = subprocess.run(
            ["curl", "-sS", "-m", str(seconds), "--socks5-hostname", f"127.0.0.1:{door['port']}", "--proxy-user", f"{door['user']}:{door['word']}", f"http://{host}:{port}/"],
            capture_output=True, text=True)
        return r.stdout, r.stderr

    def stop(self):
        self.p.stdin.close()
        assert self.p.wait(10) == 0


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("content-length", str(len(SAID)))
        self.end_headers()
        self.wfile.write(SAID.encode())
        seen.append(self.client_address[0])

    def log_message(self, *_):
        pass


seen = []


def serve(ip):
    """Only on the address of the private network, once it is there."""
    for _ in range(60):
        try:
            s = http.server.ThreadingHTTPServer((ip, 8099), Page)
            threading.Thread(target=s.serve_forever, daemon=True).start()
            return
        except OSError:
            time.sleep(1)
    raise SystemExit(f"{ip} isn't there")


def run(*a, **k):
    return subprocess.run(a, check=True, capture_output=True, text=True, **k).stdout


def openvpn():
    d = pathlib.Path(tempfile.mkdtemp())
    run("openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-days", "2", "-subj", "/CN=ca", "-keyout", d / "ca.key", "-out", d / "ca.crt")
    for who, use in (("server", "serverAuth"), ("client", "clientAuth")):
        run("openssl", "req", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-subj", f"/CN={who}", "-keyout", d / f"{who}.key", "-out", d / f"{who}.csr")
        (d / "x").write_text(f"extendedKeyUsage={use}\nkeyUsage=digitalSignature\n")
        run("openssl", "x509", "-req", "-in", d / f"{who}.csr", "-CA", d / "ca.crt", "-CAkey", d / "ca.key", "-CAcreateserial", "-days", "2", "-extfile", d / "x", "-out", d / f"{who}.crt")
    run("openvpn", "--genkey", "tls-crypt", d / "tc.key")
    (d / "check.sh").write_text('#!/bin/sh\n[ "$(head -1 "$1")" = anna ] && [ "$(tail -1 "$1")" = "se:gr@ta" ]\n')
    (d / "check.sh").chmod(0o755)
    (d / "server.conf").write_text(f"""port 11940
proto udp
dev tun
topology subnet
server 10.99.0.0 255.255.255.0
ca {d}/ca.crt
cert {d}/server.crt
key {d}/server.key
dh none
tls-crypt {d}/tc.key
script-security 2
auth-user-pass-verify {d}/check.sh via-file
keepalive 2 10
verb 3
""")
    log = open(d / "log", "w")
    server = subprocess.Popen(["openvpn", "--config", d / "server.conf"], stdout=log, stderr=log)
    serve("10.99.0.1")
    inside = "".join(f"<{t}>\n{(d / f).read_text()}</{t}>\n" for t, f in (("ca", "ca.crt"), ("cert", "client.crt"), ("key", "client.key"), ("tls-crypt", "tc.key")))
    profile = f"client\ndev tun\nproto udp\nremote 127.0.0.1 11940\nremote-cert-tls server\nauth-user-pass\n{inside}"
    try:
        t = Tunnel(kind="openvpn", config=profile, user="anna", word="se:gr@ta")
        door = t.until(lambda s: "port" in s, 10)
        # Asked at once: the door waits for the network.
        page, why = t.get(door, "10.99.0.1", 8099)
        assert page == SAID, why
        assert seen[-1].startswith("10.99.0."), seen
        t.p.stdin.write('{"do":"net"}\n')
        t.until(lambda s: s.get("state") == "wait", 20)
        t.until(lambda s: s.get("state") == "up", 40)
        page, why = t.get(door, "10.99.0.1", 8099)
        assert page == SAID, why
        t.stop()
        t = Tunnel(kind="openvpn", config=profile, user="anna", word="altra")
        assert t.until(lambda s: s.get("state") == "off", 40)["why"] == "auth"
        t.stop()
        t = Tunnel(kind="openvpn", config=profile, user="", word="")
        assert t.until(lambda s: s.get("state") == "off", 10)["why"] == "auth"
    except BaseException:
        print((d / "log").read_text()[-6000:])
        raise
    finally:
        server.terminate()


def zerotier():
    token = pathlib.Path("/var/lib/zerotier-one/authtoken.secret").read_text().strip()

    def ask(path, body=None):
        r = urllib.request.Request("http://127.0.0.1:9993" + path, None if body is None else json.dumps(body).encode(), {"X-ZT1-Auth": token}, method="GET" if body is None else "POST")
        return json.load(urllib.request.urlopen(r, timeout=10))

    me = ask("/status")["address"]
    net = ask(f"/controller/network/{me}______", {
        "name": "posta", "private": True, "v4AssignMode": {"zt": True},
        "ipAssignmentPools": [{"ipRangeStart": "10.88.0.10", "ipRangeEnd": "10.88.0.99"}],
        "routes": [{"target": "10.88.0.0/24", "via": None}]})["nwid"]
    ask(f"/network/{net}", {})
    ask(f"/controller/network/{net}/member/{me}", {"authorized": True, "ipAssignments": ["10.88.0.1"]})
    serve("10.88.0.1")
    t = Tunnel(kind="zerotier", config=net)
    who = t.until(lambda s: "node" in s, 30)
    door = t.until(lambda s: "port" in s, 10)
    # Not yet let in, and it says so.
    t.until(lambda s: s.get("why") == "denied", 120)
    ask(f"/controller/network/{net}/member/{who['node']}", {"authorized": True})
    t.until(lambda s: s.get("state") == "up", 120)
    page, why = t.get(door, "10.88.0.1", 8099)
    assert page == SAID, why
    assert seen[-1].startswith("10.88.0."), seen
    t.stop()
    # The same device again, already let in.
    t = Tunnel(kind="zerotier", config=net, keep=who["keep"])
    assert t.until(lambda s: "node" in s, 30)["node"] == who["node"]
    door = t.until(lambda s: "port" in s, 10)
    page, why = t.get(door, "10.88.0.1", 8099)
    assert page == SAID, why
    t.stop()


{"openvpn": openvpn, "zerotier": zerotier}[WHAT]()
print(WHAT, "ok")
