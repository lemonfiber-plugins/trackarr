"""Does a picture uploaded to Trackarr survive a new container without its uploads folder?

Starts the images plugin.toml pins, uploads one picture through each of the four places
that take one, removes the container, starts a new one without the mount and asks again."""
import hashlib, json, os, pathlib, re, secrets, struct, subprocess, sys, time, tomllib, urllib.error, urllib.request, uuid, zlib

M = tomllib.load(open("plugin.toml", "rb"))
S = {s["id"]: s for s in M["service"]}
AT = "http://127.0.0.1:3000"
WORDS = {k: secrets.token_hex(24) for k in ("db", "valkey", "app", "ip", "internal")}
ROOT = pathlib.Path(os.environ["RUNNER_TEMP"]) / "pictures"
FOLDER = ROOT / "uploads"
FOLDER.mkdir(parents=True)
bad = []


def sh(*a, check=True):
    r = subprocess.run(a, capture_output=True, text=True)
    if check and r.returncode:
        sys.exit(f"{a[:3]} failed: {r.stdout[-1500:]} {r.stderr[-1500:]}")
    return r.stdout


def image(i):
    s = S[i]
    return f"{s['image']}@{s['digest']}"


def png(shade):
    def part(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = b"".join(b"\0" + bytes([shade, 80, 160]) * 16 for _ in range(16))
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", 16, 16, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b"")


def ask(method, path, body=None, kind=None, cookie=None):
    q = urllib.request.Request(AT + path, data=body, method=method)
    if kind:
        q.add_header("Content-Type", kind)
    if cookie:
        q.add_header("Cookie", cookie)
    try:
        with urllib.request.urlopen(q, timeout=30) as a:
            return a.status, a.read(), a.headers
    except urllib.error.HTTPError as e:
        return e.code, e.read(), e.headers


def form(fields, name, data):
    edge = uuid.uuid4().hex
    out = b""
    for k, v in fields.items():
        out += f'--{edge}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode()
    out += f'--{edge}\r\nContent-Disposition: form-data; name="{name}"; filename="p.png"\r\nContent-Type: image/png\r\n\r\n'.encode() + data + f"\r\n--{edge}--\r\n".encode()
    return out, f"multipart/form-data; boundary={edge}"


def trackarr(name, mounted):
    env = {
        "NODE_ENV": "production", "DB_SSL": "false", "UPDATE_CHECK": "false",
        "DATABASE_URL": f"postgres://trackarr:{WORDS['db']}@trackarr-postgres:5432/trackarr",
        "REDIS_URL": "redis://trackarr-valkey:6379", "REDIS_PASSWORD": WORDS["valkey"],
        "NUXT_APP_SECRET": WORDS["app"], "NUXT_SESSION_PASSWORD": WORDS["app"],
        "IP_HASH_SECRET": WORDS["ip"], "TRACKER_INTERNAL_TOKEN": WORDS["internal"],
        "TRACKER_INTERNAL_URL": "http://trackarr-tracker:8090",
        "TRACKER_HTTP_URL": "http://localhost:6969/announce",
        "NUXT_PUBLIC_TRACKER_HTTP_URL": "http://localhost:6969/announce",
    }
    for k, v in S["trackarr"].get("env", {}).items():
        if isinstance(v, str):
            env.setdefault(k, v)
    a = ["docker", "run", "-d", "--name", name, "--network", "pictures", "-p", "127.0.0.1:3000:3000",
         "--user", f"{os.getuid()}:{os.getgid()}"]
    for k, v in env.items():
        a += ["-e", f"{k}={v}"]
    if mounted:
        a += ["-v", f"{FOLDER}:/app/public/uploads"]
    sh(*a, image("trackarr"))
    for _ in range(90):
        try:
            if ask("GET", "/api/health")[0] == 200:
                break
        except OSError:
            pass
        time.sleep(2)
    else:
        sys.exit("Trackarr did not come up: " + sh("docker", "logs", "--tail", "60", name))
    # Trackarr reads the folder five seconds after its start.
    time.sleep(12)


sh("docker", "network", "create", "pictures")
sh("docker", "run", "-d", "--name", "trackarr-postgres", "--network", "pictures",
   "-e", "POSTGRES_USER=trackarr", "-e", "POSTGRES_DB=trackarr", "-e", f"POSTGRES_PASSWORD={WORDS['db']}",
   "-v", f"{pathlib.Path('config/trackarr-postgres').resolve()}:/docker-entrypoint-initdb.d:ro", image("trackarr-postgres"))
sh("docker", "run", "-d", "--name", "trackarr-valkey", "--network", "pictures", image("trackarr-valkey"),
   "valkey-server", "--requirepass", WORDS["valkey"])
time.sleep(12)
print("image", image("trackarr"), S["trackarr"]["tag"])
trackarr("first", True)

asked = json.loads(ask("GET", "/api/auth/pow")[1])
n = 0
while True:
    h = hashlib.sha256(f"{asked['challenge']}:{n}".encode()).digest()
    if int.from_bytes(h, "big") >> (256 - asked["difficulty"]) == 0:
        break
    n += 1
code, said, head = ask("POST", "/api/auth/register", json.dumps({
    "username": "lemonfiber", "authSalt": secrets.token_hex(24), "authVerifier": secrets.token_hex(24),
    "powChallenge": asked["challenge"], "powNonce": str(n), "powHash": h.hex(),
    "panicPassword": secrets.token_hex(16)}).encode(), "application/json")
if code != 200:
    sys.exit(f"the first account was not made: {code} {said[:400]}")
cookie = "; ".join(c.split(";")[0] for c in head.get_all("Set-Cookie") or [])

sent = {}
for what, path, fields, name, shade in (
        ("logo", "/api/admin/logo", {}, "logo", 10), ("favicon", "/api/admin/favicon", {}, "favicon", 60),
        ("login page picture", "/api/admin/appearance/image", {"slot": "loginImage"}, "image", 110),
        ("avatar", "/api/users/me/avatar", {}, "avatar", 160)):
    data = png(shade)
    body, kind = form(fields, name, data)
    code, said, _ = ask("POST", path, body, kind, cookie)
    at = re.search(rb"/uploads/[a-z]+-[0-9a-f]{16}\.[a-z]+", said)
    print("uploaded", what, code, at and at.group().decode())
    if code != 200 or not at:
        sys.exit(f"{what} was not taken: {said[:400]}")
    sent[what] = (at.group().decode(), data)


def shown(when):
    for what, (at, data) in sent.items():
        code, got, _ = ask("GET", at)
        same = code == 200 and got == data
        print(when, what, code, "the same bytes" if same else "NOT the same")
        if not same:
            bad.append(f"{when}: {what}")


shown("first container:")
in_folder = sorted(str(p.relative_to(FOLDER)) for p in FOLDER.rglob("*"))
print("in the mounted folder:", in_folder or "nothing")
if in_folder:
    bad.append("something landed in the folder")
print("written elsewhere in the container:", [l for l in sh("docker", "diff", "first").splitlines() if "upload" in l.lower()] or "no path with upload in it")
sh("docker", "rm", "-f", "first")

trackarr("second", False)
shown("new container, no mount:")
inside = sh("docker", "exec", "second", "ls", "-A", "/app/public/uploads").split()
print("in the new container's own folder:", inside or "nothing")
if inside:
    bad.append("the new container's folder is not empty")
print("about uploads in its log:", [l for l in sh("docker", "logs", "second").splitlines() if "Uploads" in l] or "nothing")
if bad:
    sys.exit("FAILED: " + "; ".join(bad))
print("PROVEN: every picture is in the database, and nothing lands in the folder")
