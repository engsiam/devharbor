import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";

type Port = { protocol: string; local_addr: string; port: number; state: string; pid: number; process: string };
type Proc = { pid: number; name: string; cpu_percent: number; memory_bytes: number; exe: string; ports: number[] };
type Env = { key: string; value: string; masked: string; secret: boolean; line: number };
type PathE = { dir: string; exists: boolean; duplicate: boolean };
type Tab = "ports" | "processes" | "env" | "path" | "about";

const inTauri = "__TAURI_INTERNALS__" in window;

const DEMO_PORTS: Port[] = [
  { protocol: "TCP", local_addr: "0.0.0.0", port: 3000, state: "LISTENING", pid: 12480, process: "node.exe" },
  { protocol: "TCP", local_addr: "127.0.0.1", port: 5432, state: "LISTENING", pid: 5212, process: "postgres.exe" },
  { protocol: "TCP", local_addr: "0.0.0.0", port: 5173, state: "LISTENING", pid: 13104, process: "node.exe" },
  { protocol: "TCP", local_addr: "127.0.0.1", port: 27017, state: "LISTENING", pid: 6100, process: "mongod.exe" },
  { protocol: "TCP", local_addr: "0.0.0.0", port: 8080, state: "LISTENING", pid: 9024, process: "java.exe" },
  { protocol: "UDP", local_addr: "0.0.0.0", port: 5353, state: "OPEN", pid: 4480, process: "svchost.exe" },
];
const DEMO_PROCS: Proc[] = [
  { pid: 12480, name: "node.exe", cpu_percent: 12.4, memory_bytes: 412_000_000, exe: "C:\\Program Files\\nodejs\\node.exe", ports: [3000] },
  { pid: 5212, name: "postgres.exe", cpu_percent: 2.1, memory_bytes: 188_000_000, exe: "C:\\Program Files\\PostgreSQL\\16\\bin\\postgres.exe", ports: [5432] },
  { pid: 13104, name: "node.exe", cpu_percent: 6.8, memory_bytes: 296_000_000, exe: "C:\\Program Files\\nodejs\\node.exe", ports: [5173] },
];

const T = {
  en: { ports: "Ports", processes: "Processes", env: ".env", path: "PATH", about: "About", search: "Search port, process or PID…", refresh: "Refresh", kill: "Kill", copy: "Copy", terminal: "Terminal here", listening: "listening sockets", tagline: "Which process owns which port? Now you know." },
  bn: { ports: "পোর্ট", processes: "প্রসেস", env: ".env", path: "PATH", about: "সম্পর্কে", search: "পোর্ট, প্রসেস বা PID খুঁজুন…", refresh: "রিফ্রেশ", kill: "বন্ধ করুন", copy: "কপি", terminal: "এখানে টার্মিনাল", listening: "টি সকেট চলছে", tagline: "কোন পোর্টে কোন প্রসেস? এখন জানা সহজ।" },
} as const;

function fmtBytes(b: number) {
  const u = ["B", "KB", "MB", "GB"]; let v = b, i = 0;
  while (v >= 1024 && i < 3) { v /= 1024; i++; }
  return `${v.toFixed(1)} ${u[i]}`;
}

export default function App() {
  const [tab, setTab] = useState<Tab>("ports");
  const [lang, setLang] = useState<"en" | "bn">(() => (localStorage.getItem("dh-lang") as "en" | "bn") || "en");
  const [theme, setTheme] = useState(() => localStorage.getItem("dh-theme") || "dark");
  const [ports, setPorts] = useState<Port[]>(inTauri ? [] : DEMO_PORTS);
  const [procs, setProcs] = useState<Proc[]>(inTauri ? [] : DEMO_PROCS);
  const [paths, setPaths] = useState<PathE[]>([]);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<"port" | "process">("port");
  const [psort, setPsort] = useState<"mem" | "cpu" | "name">("mem");
  const [confirm, setConfirm] = useState<{ pid: number; name: string } | null>(null);
  const [toast, setToast] = useState("");
  const [envPath, setEnvPath] = useState("");
  const [envs, setEnvs] = useState<Env[]>([]);
  const [revealed, setRevealed] = useState<Set<string>>(new Set());
  const [edits, setEdits] = useState<Record<string, string>>({});
  const t = T[lang];

  useEffect(() => { document.documentElement.dataset.theme = theme; localStorage.setItem("dh-theme", theme); }, [theme]);
  useEffect(() => { localStorage.setItem("dh-lang", lang); }, [lang]);

  const say = (m: string) => { setToast(m); setTimeout(() => setToast(""), 3200); };

  const load = useCallback(async () => {
    if (!inTauri) return;
    try {
      const [p, pr, pa] = await Promise.all([
        invoke<Port[]>("get_ports"), invoke<Proc[]>("get_processes"), invoke<PathE[]>("get_path_entries"),
      ]);
      setPorts(p); setProcs(pr); setPaths(pa);
    } catch (e) { say(String(e)); }
  }, []);
  useEffect(() => { load(); }, [load]);

  const shownPorts = useMemo(() => {
    const q = query.toLowerCase();
    const f = ports.filter(p => !q || `${p.port} ${p.process} ${p.pid}`.toLowerCase().includes(q));
    return [...f].sort((a, b) => sort === "port" ? a.port - b.port : a.process.localeCompare(b.process));
  }, [ports, query, sort]);

  const shownProcs = useMemo(() => {
    const q = query.toLowerCase();
    const f = procs.filter(p => !q || `${p.name} ${p.pid}`.toLowerCase().includes(q));
    return [...f].sort((a, b) => psort === "mem" ? b.memory_bytes - a.memory_bytes : psort === "cpu" ? b.cpu_percent - a.cpu_percent : a.name.localeCompare(b.name));
  }, [procs, query, psort]);

  const doKill = async () => {
    if (!confirm) return;
    try {
      const msg = inTauri ? await invoke<string>("kill", { pid: confirm.pid }) : `Killed ${confirm.name} (PID ${confirm.pid})`;
      say(msg); setConfirm(null); load();
    } catch (e) { say(String(e)); setConfirm(null); }
  };

  const pickEnv = async () => {
    if (!inTauri) { say("Open the desktop app to load a .env file"); return; }
    const f = await open({ multiple: false, filters: [{ name: "env", extensions: ["env", "local", "example"] }] });
    if (typeof f !== "string") return;
    setEnvPath(f); setEdits({}); setRevealed(new Set());
    try { setEnvs(await invoke<Env[]>("read_env_file", { path: f })); } catch (e) { say(String(e)); }
  };

  const saveEnv = async () => {
    const list = Object.entries(edits);
    if (!list.length) return;
    try {
      const backup = await invoke<string>("write_env_file", { path: envPath, edits: list });
      say(`Saved. Backup: ${backup}`); setEdits({});
      setEnvs(await invoke<Env[]>("read_env_file", { path: envPath }));
    } catch (e) { say(String(e)); }
  };

  const win = (fn: "minimize" | "toggleMaximize" | "close") => { if (inTauri) getCurrentWindow()[fn](); };

  return (
    <div className="shell">
      <header className="titlebar" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region>
          <span className="logo">⚓</span>
          <div><strong>DevHarbor</strong><small>{t.tagline}</small></div>
        </div>
        <div className="title-actions">
          <button className="chip" onClick={() => setLang(lang === "en" ? "bn" : "en")}>{lang === "en" ? "বাংলা" : "English"}</button>
          <button className="chip" onClick={() => setTheme(theme === "dark" ? "light" : "dark")}>{theme === "dark" ? "☀" : "☾"}</button>
          <button className="wbtn" onClick={() => win("minimize")}>–</button>
          <button className="wbtn" onClick={() => win("toggleMaximize")}>▢</button>
          <button className="wbtn close" onClick={() => win("close")}>✕</button>
        </div>
      </header>

      <div className="body">
        <nav className="rail">
          {(["ports", "processes", "env", "path", "about"] as Tab[]).map(x => (
            <button key={x} className={tab === x ? "nav active" : "nav"} onClick={() => setTab(x)}>
              <span>{x === "ports" ? "⇄" : x === "processes" ? "▦" : x === "env" ? "⚿" : x === "path" ? "⛏" : "ⓘ"}</span>{t[x]}
            </button>
          ))}
          <div className="rail-foot">v0.1.0<br />INFINISOFT</div>
        </nav>

        <main className="main">
          {(tab === "ports" || tab === "processes") && (
            <div className="toolbar">
              <input className="search" placeholder={t.search} value={query} onChange={e => setQuery(e.target.value)} />
              <button className="btn" onClick={load}>⟳ {t.refresh}</button>
              <span className="count">{tab === "ports" ? `${shownPorts.length} ${t.listening}` : `${shownProcs.length} processes`}</span>
            </div>
          )}

          {tab === "ports" && (
            <table className="table">
              <thead><tr>
                <th>Proto</th>
                <th className="sortable" onClick={() => setSort("port")}>Port {sort === "port" ? "↓" : ""}</th>
                <th>Address</th><th>PID</th>
                <th className="sortable" onClick={() => setSort("process")}>Process {sort === "process" ? "↓" : ""}</th>
                <th></th>
              </tr></thead>
              <tbody>
                {shownPorts.map((p, i) => (
                  <tr key={i}>
                    <td><span className={`badge ${p.protocol.toLowerCase()}`}>{p.protocol}</span></td>
                    <td className="port">:{p.port}</td>
                    <td className="mono dim">{p.local_addr}</td>
                    <td className="mono">{p.pid || "—"}</td>
                    <td className="proc">{p.process || <span className="dim">unknown (needs admin?)</span>}</td>
                    <td className="actions">
                      <button className="mini" onClick={() => { navigator.clipboard.writeText(String(p.port)); say(`Port ${p.port} copied`); }}>{t.copy}</button>
                      {p.pid > 1 && <button className="mini danger" onClick={() => setConfirm({ pid: p.pid, name: p.process })}>{t.kill}</button>}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          {tab === "processes" && (
            <table className="table">
              <thead><tr><th>PID</th>
                <th className="sortable" onClick={() => setPsort("name")}>Name</th>
                <th className="sortable" onClick={() => setPsort("cpu")}>CPU {psort === "cpu" ? "↓" : ""}</th>
                <th className="sortable" onClick={() => setPsort("mem")}>RAM {psort === "mem" ? "↓" : ""}</th>
                <th>Ports</th><th></th></tr></thead>
              <tbody>
                {shownProcs.slice(0, 200).map(p => (
                  <tr key={p.pid}>
                    <td className="mono">{p.pid}</td>
                    <td className="proc" title={p.exe}>{p.name}</td>
                    <td className="mono">{p.cpu_percent.toFixed(1)}%</td>
                    <td className="mono">{fmtBytes(p.memory_bytes)}</td>
                    <td>{p.ports.map(x => <span key={x} className="badge tcp">:{x}</span>)}</td>
                    <td className="actions">
                      <button className="mini" onClick={() => { navigator.clipboard.writeText(String(p.pid)); say(`PID ${p.pid} copied`); }}>{t.copy} PID</button>
                      {p.pid > 1 && <button className="mini danger" onClick={() => setConfirm({ pid: p.pid, name: p.name })}>{t.kill}</button>}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          {tab === "env" && (
            <div>
              <div className="toolbar">
                <button className="btn primary" onClick={pickEnv}>Open .env file…</button>
                <span className="mono dim">{envPath || "Secrets are masked. Saving keeps comments and writes a .bak backup first."}</span>
                {Object.keys(edits).length > 0 && <button className="btn primary" onClick={saveEnv}>Save {Object.keys(edits).length} change(s)</button>}
              </div>
              <table className="table">
                <thead><tr><th>Key</th><th>Value</th><th></th></tr></thead>
                <tbody>
                  {envs.map(e => (
                    <tr key={e.line}>
                      <td className="mono proc">{e.key} {e.secret && <span className="badge secret">secret</span>}</td>
                      <td><input className="env-input mono" value={edits[e.key] ?? (e.secret && !revealed.has(e.key) ? e.masked : e.value)}
                        onChange={ev => setEdits({ ...edits, [e.key]: ev.target.value })} /></td>
                      <td className="actions">
                        {e.secret && <button className="mini" onClick={() => { const s = new Set(revealed); s.has(e.key) ? s.delete(e.key) : s.add(e.key); setRevealed(s); }}>{revealed.has(e.key) ? "Hide" : "Reveal"}</button>}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              {!envs.length && <div className="empty">⚿<p>No .env loaded yet.</p></div>}
            </div>
          )}

          {tab === "path" && (
            <div>
              <div className="toolbar"><button className="btn" onClick={load}>⟳ {t.refresh}</button>
                <span className="count">{paths.length} entries · {paths.filter(p => !p.exists).length} missing · {paths.filter(p => p.duplicate).length} duplicates</span></div>
              <table className="table"><tbody>
                {paths.map((p, i) => (
                  <tr key={i} className={!p.exists ? "row-bad" : ""}>
                    <td className="mono">{p.dir}</td>
                    <td>{!p.exists && <span className="badge secret">missing</span>} {p.duplicate && <span className="badge udp">duplicate</span>}</td>
                    <td className="actions"><button className="mini" onClick={() => { navigator.clipboard.writeText(p.dir); say("Copied"); }}>{t.copy}</button></td>
                  </tr>
                ))}
              </tbody></table>
            </div>
          )}

          {tab === "about" && (
            <div className="about">
              <span className="logo big">⚓</span>
              <h1>DevHarbor</h1>
              <p>Ports, processes, .env and PATH — the developer's harbor.<br />Free and open source (MIT). No ads, no telemetry.</p>
              <div className="about-card">
                <p><strong>Md. Shohrab Hossain</strong> · INFINISOFT TECHNOLOGY</p>
                <p className="dim">infinisoftech.com · github.com/engsiam · linkedin.com/in/md-shohrab-hossain-dev</p>
                <p className="dim">Version 0.1.0 · © 2026 Md. Shohrab Hossain / INFINISOFT TECHNOLOGY</p>
              </div>
              <button className="btn" onClick={async () => { if (inTauri) { const h = await invoke<string>("home_dir"); await invoke("open_terminal", { dir: h }); } }}>{t.terminal} (home)</button>
            </div>
          )}
        </main>
      </div>

      {confirm && (
        <div className="overlay">
          <div className="modal">
            <h2>Kill {confirm.name || "process"}?</h2>
            <p>PID {confirm.pid} will be terminated immediately. Unsaved work in that process will be lost.</p>
            <div className="modal-actions">
              <button className="btn" onClick={() => setConfirm(null)}>Cancel</button>
              <button className="btn danger-solid" onClick={doKill}>{t.kill} PID {confirm.pid}</button>
            </div>
          </div>
        </div>
      )}
      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
