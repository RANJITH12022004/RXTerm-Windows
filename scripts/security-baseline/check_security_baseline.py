#!/usr/bin/env python3
"""
RXTerm V2 security-baseline check (local / CI).

Enforces the head-of-ops rulings:
  * no loopback/network servers in the Tauri app + crates (MCP is stdio-only)
  * webSecurity never disabled; CSP present and strict; no dangerous Tauri flags;
    no global Tauri object; no release devtools; capabilities allowlist
  * no eval / new Function / dangerouslySetInnerHTML in front-end source
  * cargo audit, cargo deny, npm/pnpm audit --omit=dev (high), gitleaks
  * release.yml: contents: write only on the publish job, never workflow-wide

Usage:
  python3 check_security_baseline.py [--repo PATH] [--strict] [--skip-tools]
                                     [--config FILE] [--deny-config FILE]
                                     [--json FILE]

Exit codes: 0 = pass (warnings allowed), 1 = one or more FAIL, 2 = usage/config error.
Standard library only. Runs on Linux, macOS and Windows (Python 3.8+).
"""
import argparse
import fnmatch
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent

DEFAULT_CONFIG = {
    # Explicit scan scope: the Tauri app and the Rust crates. If Electron/V1 code
    # is reintroduced *inside* these trees it is scanned too.
    "scan_roots": ["apps", "crates"],
    # V1 legacy kept at the repo root for reference (being removed). Reported as
    # warnings only, never failures.
    "legacy_out_of_scope": ["electron", "renderer", "backend", "package.json"],
    "exclude_dirs": ["node_modules", "target", "dist", "dist-ssr", "gen", ".git", "coverage"],
    "tauri_dirs": ["apps/desktop/src-tauri"],
    "frontend_dirs": ["apps/desktop"],
    "npm_audit_dirs": ["apps/desktop"],
    # Extra allowances (each entry needs a "reason").
    "allow": {
        # Loopback hosts that are not listeners.
        "loopback_mentions": [
            {"path": "apps/desktop/src-tauri/tauri*.conf.json", "pattern": "\"devUrl\"\\s*:\\s*\"http://localhost:",
             "reason": "Tauri dev server URL, used only by 'tauri dev'"},
            {"path": "apps/desktop/src-tauri/tauri*.conf.json", "pattern": "ipc\\.localhost|tauri\\.localhost",
             "reason": "Tauri IPC custom-protocol origins in the CSP, not a TCP listener"},
            {"path": "apps/desktop/vite.config.*", "pattern": "localhost|127\\.0\\.0\\.1",
             "reason": "Vite dev server config (dev only, not shipped)"}
        ],
        "frontend_sinks": [],
        "capabilities": []
    },
    "release_publish_jobs": ["publish"],
}

SKIP_EXT = {".png", ".ico", ".icns", ".jpg", ".jpeg", ".gif", ".webp", ".woff", ".woff2",
            ".ttf", ".otf", ".pdf", ".zip", ".gz", ".exe", ".dll", ".so", ".dylib", ".db"}
FRONT_EXT = {".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".html", ".htm"}


class Report:
    def __init__(self):
        self.items = []  # (level, check, message, location)

    def add(self, level, check, message, location=""):
        self.items.append((level, check, message, location))

    def fail(self, check, message, location=""):
        self.add("FAIL", check, message, location)

    def warn(self, check, message, location=""):
        self.add("WARN", check, message, location)

    def ok(self, check, message, location=""):
        self.add("PASS", check, message, location)

    def skip(self, check, message, location=""):
        self.add("SKIP", check, message, location)

    def count(self, level):
        return sum(1 for i in self.items if i[0] == level)


def rel(repo, p):
    try:
        return Path(p).resolve().relative_to(repo.resolve()).as_posix()
    except ValueError:
        return str(p)


def iter_files(repo, roots, exclude_dirs):
    for root in roots:
        base = repo / root
        if base.is_file():
            yield base
            continue
        if not base.is_dir():
            continue
        for dirpath, dirnames, filenames in os.walk(base):
            dirnames[:] = [d for d in dirnames if d not in exclude_dirs]
            for fn in filenames:
                p = Path(dirpath) / fn
                if p.suffix.lower() in SKIP_EXT:
                    continue
                yield p


def read_text(p):
    try:
        data = p.read_bytes()
    except OSError:
        return None
    if b"\x00" in data[:4096]:
        return None
    return data.decode("utf-8", errors="replace")


def line_of(text, idx):
    return text.count("\n", 0, idx) + 1


def load_json(p):
    txt = p.read_text(encoding="utf-8")
    try:
        return json.loads(txt)
    except json.JSONDecodeError:
        stripped = re.sub(r"/\*.*?\*/", "", txt, flags=re.S)
        stripped = re.sub(r"(^|[^:\"'])//[^\n]*", r"\1", stripped)
        stripped = re.sub(r",\s*([}\]])", r"\1", stripped)
        return json.loads(stripped)


def is_comment_line(line):
    s = line.lstrip()
    return s.startswith("//") or s.startswith("*") or s.startswith("/*") or (s.startswith("#") and not s.startswith("#["))


# ---------------------------------------------------------------- listeners
LISTENER_PATTERNS = [
    ("rust socket listener", re.compile(r"\b(TcpListener|UdpSocket|UnixListener|TcpSocket|UnixDatagram)\b")),
    ("tokio net listener", re.compile(r"\btokio::net::(TcpListener|UdpSocket|UnixListener)\b")),
    ("HTTP/WS server framework", re.compile(
        r"\b(axum|warp|tiny_http|actix_web|actix-web|rouille|salvo|poem|tide)\b"
        r"|\bhyper\s*::\s*server\b|\bServer::bind\b|\bHttpServer::new\b")),
    ("WebSocket server", re.compile(
        r"\b(tokio_tungstenite|tokio-tungstenite|async_tungstenite|tungstenite|fastwebsockets|WebSocketServer)\b"
        r"|\bWebSocket\.Server\b|\baccept_async\b")),
    ("socket bind/listen call", re.compile(r"\.(listen|bind)\s*\(\s*[^)]*(:\d{2,5}|localhost|127\.0\.0\.1|0\.0\.0\.0|SocketAddr)")),
    ("Node HTTP/net server", re.compile(r"\b(http|https|net|tls)\.createServer\s*\(|\.listen\s*\(\s*\d+")),
    ("named pipe / local socket server", re.compile(r"\b(interprocess|NamedPipeServer)\b|\\\\\\\\\.\\\\pipe\\\\")),
    ("V1 API port 8765", re.compile(r"(?<!\d)8765(?!\d)")),
]
LOOPBACK = re.compile(r"127\.0\.0\.1|0\.0\.0\.0|\[::1\]|\[::\]|\blocalhost\b")
SERVER_CRATES = {"axum", "warp", "tiny_http", "actix-web", "hyper", "hyper-util", "tokio-tungstenite",
                 "tungstenite", "async-tungstenite", "fastwebsockets", "rouille", "salvo", "poem", "tide",
                 "interprocess", "ws", "express", "fastify", "koa"}


def allowed_loopback(cfg, path_rel, line):
    for a in cfg["allow"].get("loopback_mentions", []):
        if fnmatch.fnmatch(path_rel, a["path"]) and re.search(a["pattern"], line):
            return True
    return False


def check_listeners(repo, cfg, rep):
    before = rep.count("FAIL")
    scanned = 0
    locknames = ("Cargo.lock", "package-lock.json", "pnpm-lock.yaml", "yarn.lock")
    for p in iter_files(repo, cfg["scan_roots"], cfg["exclude_dirs"]):
        text = read_text(p)
        if text is None:
            continue
        scanned += 1
        pr = rel(repo, p)
        is_lock = p.name in locknames
        for n, line in enumerate(text.splitlines(), 1):
            if is_comment_line(line):
                continue
            loc = pr + ":" + str(n)
            if is_lock:
                m = re.match(r'\s*name = "([^"]+)"', line) or re.match(r'\s*"node_modules/([^"]+)":', line)
                if m and m.group(1) in SERVER_CRATES:
                    rep.warn("listeners", "server-capable package '" + m.group(1) + "' present in lockfile "
                             "(may be transitive via Tauri; direct declarations are checked in manifests)", loc)
                continue
            for label, rx in LISTENER_PATTERNS:
                if rx.search(line):
                    rep.fail("listeners", label + ": " + line.strip()[:140], loc)
            if LOOPBACK.search(line) and not allowed_loopback(cfg, pr, line):
                rep.fail("listeners", "loopback/any-address host mentioned: " + line.strip()[:140], loc)
        if p.name == "Cargo.toml":
            check_manifest_deps(text, pr, rep)
        if p.name == "package.json":
            try:
                pkg = json.loads(text)
            except json.JSONDecodeError:
                continue
            deps = {}
            for k in ("dependencies", "devDependencies", "optionalDependencies"):
                deps.update(pkg.get(k) or {})
            for d in sorted(set(deps) & SERVER_CRATES):
                rep.fail("listeners", "server package '" + d + "' declared in package.json", pr)
    if rep.count("FAIL") == before:
        rep.ok("listeners", "no listeners/loopback binds found in " + str(scanned) + " files under " + ", ".join(cfg["scan_roots"]))


def check_manifest_deps(text, pr, rep):
    section = ""
    for n, line in enumerate(text.splitlines(), 1):
        s = line.strip()
        if s.startswith("["):
            section = s.strip("[]").strip()
            continue
        if "dependencies" not in section:
            continue
        m = re.match(r'\s*([A-Za-z0-9_-]+)\s*=', line)
        if not m:
            continue
        pm = re.search(r'package\s*=\s*"([^"]+)"', line)
        real = pm.group(1) if pm else m.group(1)
        if real in SERVER_CRATES:
            rep.fail("listeners", "server-capable crate '" + real + "' declared as a direct dependency ([" + section + "])",
                     pr + ":" + str(n))


def check_legacy(repo, cfg, rep):
    present = [x for x in cfg.get("legacy_out_of_scope", []) if (repo / x).exists()]
    if not present:
        return
    hits = []
    pats = [re.compile(r"webSecurity\s*:\s*(useViteDevServer|false)"),
            re.compile(r"(?<!\d)8765(?!\d)"), re.compile(r"setPermissionRequestHandler")]
    for p in iter_files(repo, present, cfg["exclude_dirs"]):
        text = read_text(p)
        if text is None:
            continue
        for n, line in enumerate(text.splitlines(), 1):
            if any(rx.search(line) for rx in pats):
                hits.append(rel(repo, p) + ":" + str(n))
    msg = "V1 legacy paths present at repo root (out of scope, being removed): " + ", ".join(present)
    if hits:
        msg += "; " + str(len(hits)) + " V1-hole marker(s), e.g. " + ", ".join(hits[:4])
    rep.warn("legacy-v1", msg)


# ---------------------------------------------------------------- tauri config
ALLOWED_CONNECT = {"'self'", "'none'", "ipc:", "http://ipc.localhost", "https://ipc.localhost",
                   "tauri:", "http://tauri.localhost", "https://tauri.localhost"}
ALLOWED_SCRIPT = {"'self'", "'none'", "'wasm-unsafe-eval'", "'strict-dynamic'"}


def parse_csp(csp):
    out = {}
    for part in csp.split(";"):
        toks = part.split()
        if toks:
            out[toks[0].lower()] = toks[1:]
    return out


def truthy(v):
    return v is True or (isinstance(v, str) and v.lower() == "true")


def find_key(obj, key, path=""):
    found = []
    if isinstance(obj, dict):
        for k, v in obj.items():
            if k == key:
                found.append((path + "/" + k, v))
            found.extend(find_key(v, key, path + "/" + k))
    elif isinstance(obj, list):
        for i, v in enumerate(obj):
            found.extend(find_key(v, key, path + "[" + str(i) + "]"))
    return found


def check_tauri_conf(repo, cfg, rep):
    confs = []
    for d in cfg["tauri_dirs"]:
        base = repo / d
        if base.is_dir():
            confs.extend(sorted(base.glob("tauri*.conf.json")))
            confs.extend(sorted(base.glob("Tauri*.toml")))
    if not confs:
        rep.fail("tauri-config", "no tauri*.conf.json found in " + ", ".join(cfg["tauri_dirs"]))
        return
    for conf in confs:
        pr = rel(repo, conf)
        if conf.suffix == ".toml":
            rep.warn("tauri-config", "TOML Tauri config found; review manually (JSON expected)", pr)
            continue
        try:
            c = load_json(conf)
        except Exception as e:
            rep.fail("tauri-config", "cannot parse: " + str(e), pr)
            continue
        raw = conf.read_text(encoding="utf-8")

        def loc_of(key):
            m = re.search('"' + re.escape(key) + '"', raw)
            return pr + ":" + str(line_of(raw, m.start())) if m else pr

        app = c.get("app", {}) if isinstance(c, dict) else {}
        sec = app.get("security", {}) or {}
        if "csp" not in sec or sec.get("csp") is None:
            rep.fail("csp", "app.security.csp is missing or null", loc_of("csp") if '"csp"' in raw else pr)
        else:
            csp = sec["csp"]
            directives = {}
            if isinstance(csp, str):
                directives = parse_csp(csp)
            elif isinstance(csp, dict):
                for k, v in csp.items():
                    directives[k.lower()] = v.split() if isinstance(v, str) else list(v)
            elif isinstance(csp, list):
                directives = parse_csp("; ".join(csp))
            problems = []
            flat = [t for v in directives.values() for t in v]
            if any(t.lower() == "'unsafe-eval'" for t in flat):
                problems.append("'unsafe-eval' present")
            script = directives.get("script-src", directives.get("default-src"))
            if script is None:
                problems.append("no script-src or default-src (scripts unrestricted)")
            else:
                for t in script:
                    tl = t.lower()
                    if tl in ("'unsafe-inline'", "'unsafe-eval'"):
                        if tl == "'unsafe-inline'":
                            problems.append("script source not allowed: " + t)
                    elif t not in ALLOWED_SCRIPT and not t.startswith("'nonce-") and not t.startswith("'sha"):
                        problems.append("script source not allowed: " + t)
            default = directives.get("default-src")
            connect = directives.get("connect-src", default)
            if connect is None:
                problems.append("no connect-src or default-src")
            for t in connect or []:
                if t not in ALLOWED_CONNECT:
                    problems.append("connect-src source not allowed: " + t)
            if problems:
                for pb in problems:
                    rep.fail("csp", pb, loc_of("csp"))
            else:
                rep.ok("csp", "CSP present; no unsafe-eval; script/connect sources restricted", loc_of("csp"))
            if any(t == "'unsafe-inline'" for t in directives.get("style-src", [])):
                rep.warn("csp", "style-src allows 'unsafe-inline' (known, accepted for now)", loc_of("csp"))
        for key in ("dangerousDisableAssetCspModification", "dangerousRemoteDomainIpcAccess"):
            for path, v in find_key(c, key):
                if v not in (False, None, [], {}):
                    rep.fail("tauri-flags", key + " is set (" + json.dumps(v) + ")", loc_of(key))
        for path, v in find_key(c, "withGlobalTauri"):
            if truthy(v):
                rep.fail("tauri-flags", "withGlobalTauri is true", loc_of("withGlobalTauri"))
        for path, v in find_key(c, "devtools"):
            if truthy(v):
                rep.fail("devtools", "devtools enabled in config at " + path, loc_of("devtools"))
        for w in app.get("windows", []) or []:
            url = w.get("url") if isinstance(w, dict) else None
            if isinstance(url, str) and re.match(r"^[a-z]+://", url) and not url.startswith("tauri://"):
                rep.fail("remote-content", "window loads remote URL " + url, loc_of("url"))
        fd = (c.get("build", {}) or {}).get("frontendDist")
        if isinstance(fd, str) and re.match(r"^https?://", fd):
            rep.fail("remote-content", "frontendDist is a remote URL " + fd, loc_of("frontendDist"))
        if isinstance(fd, dict) and any(re.match(r"^https?://", str(x)) for x in fd.values()):
            rep.fail("remote-content", "frontendDist is a remote URL", loc_of("frontendDist"))
        ap = sec.get("assetProtocol")
        if isinstance(ap, dict) and truthy(ap.get("enable")):
            scope = ap.get("scope")
            if scope in (None, [], {}) or "**" in json.dumps(scope):
                rep.fail("asset-protocol", "assetProtocol enabled with empty or '**' scope", loc_of("assetProtocol"))
            else:
                rep.warn("asset-protocol", "assetProtocol enabled with scope " + json.dumps(scope) + "; review", loc_of("assetProtocol"))
        rep.ok("tauri-config", "checked dangerous flags, global Tauri, devtools, remote content", pr)

    tauri_prefixes = [d.rstrip("/") + "/" for d in cfg["tauri_dirs"]]
    for p in iter_files(repo, cfg["tauri_dirs"], cfg["exclude_dirs"]):
        text = read_text(p)
        if text is None:
            continue
        pr = rel(repo, p)
        for n, line in enumerate(text.splitlines(), 1):
            if is_comment_line(line):
                continue
            if p.name == "Cargo.toml" and re.search(r'"devtools"', line):
                rep.fail("devtools", "tauri 'devtools' feature enabled (turns devtools on in release)", pr + ":" + str(n))
    for p in iter_files(repo, cfg["scan_roots"], cfg["exclude_dirs"]):
        text = read_text(p)
        if text is None or p.suffix.lower() not in (FRONT_EXT | {".json", ".json5", ".rs", ".toml"}):
            continue
        pr = rel(repo, p)
        for n, line in enumerate(text.splitlines(), 1):
            if is_comment_line(line):
                continue
            if re.search(r"\bwebSecurity\s*[:=]\s*(false|0)\b", line):
                rep.fail("websecurity", "webSecurity disabled: " + line.strip()[:120], pr + ":" + str(n))
            elif re.search(r"\bwebSecurity\s*:\s*(?!(true)\b)[A-Za-z_!]", line):
                rep.fail("websecurity", "webSecurity set from a variable/expression (V1 pattern): " + line.strip()[:120],
                         pr + ":" + str(n))


# ---------------------------------------------------------------- capabilities
SENSITIVE_PREFIXES = ("shell:", "fs:", "http:", "opener:", "process:", "clipboard-manager:", "sql:", "upload:")
BROAD_SCOPE = re.compile(r'"\*\*?"|\*\*/')


def check_capabilities(repo, cfg, rep):
    files = []
    for d in cfg["tauri_dirs"]:
        base = repo / d / "capabilities"
        if base.is_dir():
            files.extend(sorted(x for x in base.rglob("*") if x.suffix in (".json", ".toml")))
    if not files:
        rep.warn("capabilities", "no capability files found")
    allow = cfg["allow"].get("capabilities", [])

    def allowed(pr, perm):
        for a in allow:
            if fnmatch.fnmatch(pr, a.get("path", "*")) and fnmatch.fnmatch(perm, a.get("permission", "\x00")):
                return True
        return False

    def check_perm_list(pr, perms, raw):
        for perm in perms:
            ident = perm if isinstance(perm, str) else (perm.get("identifier", "") if isinstance(perm, dict) else "")
            loc = pr
            m = re.search(re.escape(ident), raw) if ident else None
            if m:
                loc = pr + ":" + str(line_of(raw, m.start()))
            if ident.startswith(SENSITIVE_PREFIXES) and not allowed(pr, ident):
                rep.fail("capabilities", "sensitive permission '" + ident + "' not in allowlist", loc)
            if isinstance(perm, dict):
                blob = json.dumps(perm)
                if BROAD_SCOPE.search(blob) and not allowed(pr, ident):
                    rep.fail("capabilities", "broad scope ('**' or '*') on '" + ident + "' not in allowlist", loc)
            if ident in ("core:webview:allow-create-webview-window", "core:webview:allow-create-webview") and not allowed(pr, ident):
                rep.fail("capabilities", "'" + ident + "' allows creating webviews; not in allowlist", loc)

    for f in files:
        pr = rel(repo, f)
        raw = f.read_text(encoding="utf-8")
        if f.suffix == ".toml":
            rep.warn("capabilities", "TOML capability file; review manually", pr)
            continue
        try:
            c = json.loads(raw)
        except json.JSONDecodeError as e:
            rep.fail("capabilities", "cannot parse: " + str(e), pr)
            continue
        caps = c if isinstance(c, list) else [c]
        for cap in caps:
            if not isinstance(cap, dict):
                continue
            if cap.get("remote"):
                rep.fail("capabilities", "capability grants remote URLs: " + json.dumps(cap["remote"]), pr)
            check_perm_list(pr, cap.get("permissions", []) or [], raw)
        rep.ok("capabilities", "capability file checked", pr)
    for d in cfg["tauri_dirs"]:
        base = repo / d
        if not base.is_dir():
            continue
        for conf in sorted(base.glob("tauri*.conf.json")):
            try:
                c = load_json(conf)
            except Exception:
                continue
            caps = ((c.get("app") or {}).get("security") or {}).get("capabilities") or []
            for cap in caps:
                if isinstance(cap, dict):
                    if cap.get("remote"):
                        rep.fail("capabilities", "inline capability grants remote URLs", rel(repo, conf))
                    check_perm_list(rel(repo, conf), cap.get("permissions", []) or [], conf.read_text(encoding="utf-8"))


# ---------------------------------------------------------------- frontend sinks
SINK_PATTERNS = [
    ("eval()", re.compile(r"(?<![\w.$])eval\s*\(")),
    ("new Function", re.compile(r"\bnew\s+Function\s*\(")),
    ("Function() constructor", re.compile(r"(?<![\w.$])Function\s*\(\s*[\"']")),
    ("dangerouslySetInnerHTML", re.compile(r"dangerouslySetInnerHTML")),
    ("document.write", re.compile(r"\bdocument\.write(ln)?\s*\(")),
]


def check_frontend(repo, cfg, rep):
    before = rep.count("FAIL")
    allow = cfg["allow"].get("frontend_sinks", [])
    n_files = 0
    for d in cfg["frontend_dirs"]:
        for p in iter_files(repo, [d], cfg["exclude_dirs"] + ["src-tauri"]):
            if p.suffix.lower() not in FRONT_EXT:
                continue
            text = read_text(p)
            if text is None:
                continue
            n_files += 1
            pr = rel(repo, p)
            for n, line in enumerate(text.splitlines(), 1):
                for label, rx in SINK_PATTERNS:
                    if rx.search(line):
                        if any(fnmatch.fnmatch(pr, a.get("path", "\x00")) and a.get("sink", label) in (label, "*") for a in allow):
                            rep.warn("frontend-sinks", label + " allowed by allowlist: " + line.strip()[:120], pr + ":" + str(n))
                        else:
                            rep.fail("frontend-sinks", label + ": " + line.strip()[:120], pr + ":" + str(n))
            if p.suffix.lower() in (".html", ".htm"):
                for m in re.finditer(r"<script[^>]+src=[\"'](https?:)?//", text, flags=re.I):
                    rep.fail("frontend-sinks", "remote script loaded from HTML", pr + ":" + str(line_of(text, m.start())))
    if rep.count("FAIL") == before:
        rep.ok("frontend-sinks", "no eval/new Function/dangerouslySetInnerHTML/remote scripts in " + str(n_files) + " front-end files")


# ---------------------------------------------------------------- release.yml (mini YAML)
def parse_workflow_permissions(text):
    lines = text.splitlines()

    def indent(s):
        return len(s) - len(s.lstrip(" "))

    def parse_perm_block(i, base_indent):
        line = lines[i]
        after = line.split(":", 1)[1].split("#")[0].strip()
        if after:
            return after.strip("'\""), i + 1
        perms = {}
        j = i + 1
        while j < len(lines):
            l = lines[j]
            if not l.strip() or l.lstrip().startswith("#"):
                j += 1
                continue
            if indent(l) <= base_indent:
                break
            if ":" in l:
                k, v = l.split(":", 1)
                perms[k.strip()] = v.split("#")[0].strip().strip("'\"")
            j += 1
        return perms, j

    wf_perms = None
    jobs = {}
    order = []
    i = 0
    in_jobs = False
    job_indent = None
    current_job = None
    while i < len(lines):
        l = lines[i]
        if not l.strip() or l.lstrip().startswith("#"):
            i += 1
            continue
        ind = indent(l)
        if ind == 0:
            in_jobs = l.startswith("jobs:")
            if l.startswith("permissions:"):
                wf_perms, i = parse_perm_block(i, 0)
                continue
            i += 1
            continue
        if in_jobs:
            m = re.match(r"\s*([A-Za-z0-9_-]+):\s*(#.*)?$", l)
            if m and (job_indent is None or ind == job_indent):
                job_indent = ind
                current_job = m.group(1)
                jobs[current_job] = None
                order.append(current_job)
                i += 1
                continue
            if current_job and l.strip().startswith("permissions:") and ind > (job_indent or 0):
                jobs[current_job], i = parse_perm_block(i, ind)
                continue
        i += 1
    return wf_perms, jobs, order


def grants_write(perms):
    if perms is None:
        return False
    if isinstance(perms, str):
        return perms == "write-all"
    return any(str(v) == "write" for v in perms.values())


def check_release(repo, cfg, rep):
    wf_dir = repo / ".github" / "workflows"
    rel_files = []
    if wf_dir.is_dir():
        rel_files = sorted(list(wf_dir.glob("release*.yml")) + list(wf_dir.glob("release*.yaml")))
    if not rel_files:
        rep.skip("release-permissions", "no .github/workflows/release*.yml (nothing to check)")
    publish_jobs = set(cfg.get("release_publish_jobs", ["publish"]))
    for f in rel_files:
        pr = rel(repo, f)
        text = f.read_text(encoding="utf-8")
        wf, jobs, order = parse_workflow_permissions(text)
        bad = False
        if grants_write(wf):
            ln = next((n for n, l in enumerate(text.splitlines(), 1) if l.startswith("permissions:")), 0)
            rep.fail("release-permissions", "workflow-level permissions grant write (" + json.dumps(wf) + "); "
                     "every job, including builds, gets a write token", pr + ":" + str(ln))
            bad = True
        lines = text.splitlines()
        for job, perms in jobs.items():
            if grants_write(perms) and job not in publish_jobs:
                start = next((n for n, l in enumerate(lines) if re.match(r"\s*" + re.escape(job) + r":\s*(#.*)?$", l)), 0)
                ln = start + 1
                for n in range(start + 1, len(lines)):
                    if lines[n].strip().startswith("permissions:"):
                        ln = n + 1
                        break
                rep.fail("release-permissions", "job '" + job + "' has write permissions (" + json.dumps(perms) + "); only "
                         + ", ".join(sorted(publish_jobs)) + " may write", pr + ":" + str(ln))
                bad = True
        if not bad:
            rep.ok("release-permissions", "contents: write limited to publish job(s) (jobs: " + ", ".join(order) + ")", pr)
        signing = re.search(r"TAURI_SIGNING_PRIVATE_KEY|WINDOWS_CERTIFICATE|APPLE_CERTIFICATE|trusted-signing|signCommand", text)
        if not signing:
            rep.warn("release-signing", "signing is not configured in the release workflow (known and documented; not a failure)", pr)
        else:
            rep.ok("release-signing", "signing configuration referenced", pr)
    if wf_dir.is_dir():
        for f in sorted(list(wf_dir.glob("*.yml")) + list(wf_dir.glob("*.yaml"))):
            if f in rel_files:
                continue
            text = f.read_text(encoding="utf-8")
            wf, jobs, _ = parse_workflow_permissions(text)
            if wf is None and not any(v is not None for v in jobs.values()):
                rep.warn("workflow-permissions", "no explicit permissions: block; repo default GITHUB_TOKEN scope applies", rel(repo, f))


# ---------------------------------------------------------------- external tools
def tool_missing(rep, strict, check, tool, hint):
    if strict:
        rep.fail(check, tool + " is not installed (strict/CI mode treats missing tools as failures). " + hint)
    else:
        rep.warn(check, tool + " is not installed; skipped. " + hint + " Use --strict (or run in GitHub Actions) to fail instead.")


def run(cmd, cwd, timeout=900):
    try:
        r = subprocess.run(cmd, cwd=str(cwd), stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                           timeout=timeout, text=True, errors="replace", shell=False)
        return r.returncode, r.stdout, r.stderr
    except subprocess.TimeoutExpired:
        return 124, "", "timeout"
    except OSError as e:
        return 127, "", str(e)


def which(name):
    p = shutil.which(name)
    if p:
        return p
    for extra in (Path.home() / ".cargo" / "bin", Path.home() / ".local" / "bin"):
        for cand in (extra / name, extra / (name + ".exe")):
            if cand.exists():
                return str(cand)
    return None


def check_tools(repo, cfg, rep, strict, deny_config):
    cargo = which("cargo")
    # cargo audit
    if not (repo / "Cargo.lock").exists():
        rep.skip("cargo-audit", "no Cargo.lock")
    else:
        have = False
        if cargo:
            code, _, _ = run([cargo, "audit", "--version"], repo, 60)
            have = code == 0
        if not have:
            tool_missing(rep, strict, "cargo-audit", "cargo-audit", "Install: cargo install cargo-audit --locked")
        else:
            code, out, err = run([cargo, "audit"], repo)
            if code == 0:
                rep.ok("cargo-audit", "no known vulnerabilities in Cargo.lock")
            else:
                hits = [l.strip() for l in (out + err).splitlines() if "RUSTSEC" in l or l.strip().startswith("Crate:")]
                rep.fail("cargo-audit", "cargo audit exited " + str(code) + ": " + " | ".join(hits[:6])[:600])

    # cargo deny
    if not (repo / "Cargo.lock").exists():
        rep.skip("cargo-deny", "no Cargo.lock")
    else:
        have = False
        if cargo:
            code, _, _ = run([cargo, "deny", "--version"], repo, 60)
            have = code == 0
        if not have:
            tool_missing(rep, strict, "cargo-deny", "cargo-deny", "Install: cargo install cargo-deny --locked")
        else:
            conf = repo / "deny.toml"
            note = ""
            if not conf.exists():
                conf = Path(deny_config) if deny_config else HERE / "deny.toml"
                note = " (repo has no deny.toml; used starter " + conf.name + ")"
            if not conf.exists():
                rep.fail("cargo-deny", "no deny.toml in repo and no starter config at " + str(conf))
            else:
                code, out, err = run([cargo, "deny", "--config", str(conf), "check", "advisories", "bans", "sources"], repo)
                if code == 0:
                    warns = sum(1 for l in (out + err).splitlines() if "warning[" in l)
                    rep.ok("cargo-deny", "advisories/bans/sources ok" + note + (" (" + str(warns) + " warning lines)" if warns else ""))
                else:
                    errs = [l.strip() for l in (out + err).splitlines() if "error[" in l]
                    rep.fail("cargo-deny", "cargo deny exited " + str(code) + note + ": " + " | ".join(errs[:6])[:600])

    # npm / pnpm audit
    for d in cfg.get("npm_audit_dirs", []):
        base = repo / d
        if not (base / "package.json").exists():
            rep.skip("npm-audit", "no package.json in " + d)
            continue
        if (base / "pnpm-lock.yaml").exists():
            tool, args = "pnpm", ["audit", "--prod", "--audit-level", "high"]
        else:
            tool, args = "npm", ["audit", "--omit=dev", "--audit-level=high", "--json"]
            if not (base / "node_modules").exists():
                args.append("--package-lock-only")
        exe = which(tool)
        if not exe:
            tool_missing(rep, strict, "npm-audit", tool, "")
            continue
        code, out, err = run([exe] + args, base, 300)
        if code == 0:
            rep.ok("npm-audit", tool + " audit (" + d + ", production deps, high+) clean")
        elif "ENOTFOUND" in out + err or "EAI_AGAIN" in out + err:
            (rep.fail if strict else rep.warn)("npm-audit", tool + " audit could not reach the registry")
        else:
            summary = ""
            try:
                j = json.loads(out)
                summary = json.dumps(j.get("metadata", {}).get("vulnerabilities", {}))
            except Exception:
                tail = (out + err).strip().splitlines()
                summary = tail[-1][:300] if tail else ""
            rep.fail("npm-audit", tool + " audit (" + d + ") found high/critical production advisories or errored (exit "
                     + str(code) + "): " + summary)

    # gitleaks
    gl = which("gitleaks")
    if not gl:
        tool_missing(rep, strict, "gitleaks", "gitleaks", "Install from https://github.com/gitleaks/gitleaks/releases")
    else:
        code, out, err = run([gl, "dir", ".", "--no-banner", "--redact", "--exit-code", "3"], repo, 600)
        if code != 0 and "unknown command" in (err + out).lower():
            code, out, err = run([gl, "detect", "--no-git", "--source", ".", "--no-banner", "--redact", "--exit-code", "3"], repo, 600)
        if code == 0:
            rep.ok("gitleaks", "no secrets found")
        elif code == 3:
            leaks = [l.strip() for l in (out + err).splitlines() if "leaks found" in l]
            rep.fail("gitleaks", "secrets detected (redacted): " + " | ".join(leaks[:3]))
        else:
            rep.fail("gitleaks", "gitleaks exited " + str(code) + ": " + (err or out).strip()[:300])


# ---------------------------------------------------------------- main
def main(argv=None):
    ap = argparse.ArgumentParser(description="RXTerm V2 security-baseline check")
    ap.add_argument("--repo", default=".", help="repository root to check (default: current directory)")
    ap.add_argument("--strict", action="store_true", help="CI mode: missing external tools are failures")
    ap.add_argument("--skip-tools", action="store_true", help="skip cargo audit / cargo deny / npm audit / gitleaks")
    ap.add_argument("--config", help="allowlist/config JSON (default: security-baseline.allowlist.json next to this script)")
    ap.add_argument("--deny-config", help="starter deny.toml to use when the repo has none")
    ap.add_argument("--json", help="write machine-readable results to this file")
    args = ap.parse_args(argv)

    repo = Path(args.repo).resolve()
    if not repo.is_dir():
        print("error: --repo " + str(repo) + " is not a directory", file=sys.stderr)
        return 2
    cfg = json.loads(json.dumps(DEFAULT_CONFIG))
    cfg_path = Path(args.config) if args.config else HERE / "security-baseline.allowlist.json"
    if cfg_path.exists():
        try:
            user = json.loads(cfg_path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as e:
            print("error: cannot parse " + str(cfg_path) + ": " + str(e), file=sys.stderr)
            return 2
        for k, v in user.items():
            if k.startswith("_"):
                continue
            if k == "allow" and isinstance(v, dict):
                cfg["allow"].update(v)
            else:
                cfg[k] = v
    strict = args.strict or os.environ.get("GITHUB_ACTIONS") == "true" or os.environ.get("RXTERM_SECURITY_STRICT") == "1"

    rep = Report()
    check_listeners(repo, cfg, rep)
    check_legacy(repo, cfg, rep)
    check_tauri_conf(repo, cfg, rep)
    check_capabilities(repo, cfg, rep)
    check_frontend(repo, cfg, rep)
    check_release(repo, cfg, rep)
    if args.skip_tools:
        rep.skip("tools", "external tool checks skipped (--skip-tools)")
    else:
        check_tools(repo, cfg, rep, strict, args.deny_config)

    print("RXTerm security baseline - repo: " + str(repo))
    print("mode: " + ("strict (missing tools fail)" if strict else "local (missing tools warn)")
          + "; config: " + (str(cfg_path) if cfg_path.exists() else "built-in defaults"))
    print("-" * 78)
    order = {"FAIL": 0, "WARN": 1, "SKIP": 2, "PASS": 3}
    for level, check, msg, loc in sorted(rep.items, key=lambda x: (order[x[0]], x[1])):
        where = "  [" + loc + "]" if loc else ""
        print(level.ljust(5) + " " + check.ljust(20) + " " + msg + where)
    print("-" * 78)
    f, w = rep.count("FAIL"), rep.count("WARN")
    print("Summary: " + str(f) + " fail, " + str(w) + " warn, " + str(rep.count("PASS")) + " pass, "
          + str(rep.count("SKIP")) + " skip -> " + ("FAIL" if f else "PASS"))
    if args.json:
        Path(args.json).write_text(json.dumps({
            "repo": str(repo), "strict": strict, "failures": f, "warnings": w,
            "results": [{"level": a, "check": b, "message": c, "location": d} for a, b, c, d in rep.items],
        }, indent=2), encoding="utf-8")
    return 1 if f else 0


if __name__ == "__main__":
    sys.exit(main())
