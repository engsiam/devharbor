//! DevHarbor core — listening ports, processes, .env files and PATH.
//!
//! Everything the desktop app and the CLI show comes from here, so the
//! parsing and safety rules are unit-tested once and shared everywhere.
//!
//! By Md. Shohrab Hossain / INFINISOFT TECHNOLOGY — https://infinisoftech.com

use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PortEntry {
    pub protocol: String, // "TCP" | "UDP"
    pub local_addr: String,
    pub port: u16,
    pub state: String,
    pub pid: u32,
    pub process: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub exe: String,
    pub ports: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EnvEntry {
    pub key: String,
    pub value: String,
    pub masked: String,
    pub secret: bool,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PathEntry {
    pub dir: String,
    pub exists: bool,
    pub duplicate: bool,
}

// ---------- Ports ----------

/// Listening sockets with the owning process name filled in.
pub fn listening_ports() -> Result<Vec<PortEntry>, String> {
    let mut entries = raw_listening_ports()?;
    let names = process_names();
    for e in &mut entries {
        if e.process.is_empty() {
            e.process = names.get(&e.pid).cloned().unwrap_or_default();
        }
    }
    entries.sort_by_key(|e| (e.port, e.pid));
    entries.dedup_by(|a, b| a.port == b.port && a.pid == b.pid && a.protocol == b.protocol);
    Ok(entries)
}

fn raw_listening_ports() -> Result<Vec<PortEntry>, String> {
    #[cfg(target_os = "windows")]
    {
        let out = run("netstat", &["-ano"])?;
        Ok(parse_netstat_windows(&out))
    }
    #[cfg(target_os = "macos")]
    {
        let out = run("lsof", &["-nP", "-iTCP", "-sTCP:LISTEN", "-F", "pcn"]).unwrap_or_default();
        let mut v = parse_lsof(&out);
        let udp = run("lsof", &["-nP", "-iUDP", "-F", "pcn"]).unwrap_or_default();
        v.extend(parse_lsof_udp(&udp));
        Ok(v)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        // Linux: ss first, netstat fallback.
        if let Ok(out) = run("ss", &["-tulnp"]) {
            let v = parse_ss(&out);
            if !v.is_empty() {
                return Ok(v);
            }
        }
        let out = run("netstat", &["-tulnp"]).map_err(|e| format!("ss/netstat failed: {e}"))?;
        Ok(parse_netstat_linux(&out))
    }
}

fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn split_addr_port(s: &str) -> Option<(String, u16)> {
    let s = s.trim();
    let (addr, port) = s.rsplit_once(':')?;
    let port: u16 = port.trim().parse().ok()?;
    Some((addr.trim_matches(['[', ']']).to_string(), port))
}

/// Windows `netstat -ano` output. Only LISTENING TCP + all UDP endpoints.
pub fn parse_netstat_windows(text: &str) -> Vec<PortEntry> {
    let mut v = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 4 {
            continue;
        }
        match f[0] {
            "TCP" if f.len() >= 5 && f[3] == "LISTENING" => {
                if let (Some((addr, port)), Ok(pid)) = (split_addr_port(f[1]), f[4].parse::<u32>())
                {
                    v.push(PortEntry {
                        protocol: "TCP".into(),
                        local_addr: addr,
                        port,
                        state: "LISTENING".into(),
                        pid,
                        process: String::new(),
                    });
                }
            }
            "UDP" => {
                if let (Some((addr, port)), Ok(pid)) = (split_addr_port(f[1]), f[3].parse::<u32>())
                {
                    v.push(PortEntry {
                        protocol: "UDP".into(),
                        local_addr: addr,
                        port,
                        state: "OPEN".into(),
                        pid,
                        process: String::new(),
                    });
                }
            }
            _ => {}
        }
    }
    v
}

/// Linux `ss -tulnp` output.
pub fn parse_ss(text: &str) -> Vec<PortEntry> {
    let mut v = Vec::new();
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 5 {
            continue;
        }
        let proto = match f[0] {
            "tcp" => "TCP",
            "udp" => "UDP",
            _ => continue,
        };
        let Some((addr, port)) = split_addr_port(f[4]) else {
            continue;
        };
        // users:(("node",pid=1234,fd=20))
        let (mut pid, mut process) = (0u32, String::new());
        if let Some(u) = f.iter().find(|x| x.starts_with("users:")) {
            if let Some(p) = u.split("pid=").nth(1) {
                pid = p
                    .trim_matches(|c: char| !c.is_ascii_digit())
                    .parse()
                    .unwrap_or(0);
                // trim_matches above eats trailing digits boundary safely for "1234,fd=20"
                let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
                pid = digits.parse().unwrap_or(pid);
            }
            if let Some(name) = u.split('"').nth(1) {
                process = name.to_string();
            }
        }
        v.push(PortEntry {
            protocol: proto.into(),
            local_addr: addr,
            port,
            state: if proto == "TCP" { "LISTENING" } else { "OPEN" }.into(),
            pid,
            process,
        });
    }
    v
}

/// Linux `netstat -tulnp` output.
pub fn parse_netstat_linux(text: &str) -> Vec<PortEntry> {
    let mut v = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 {
            continue;
        }
        let proto = match f[0] {
            "tcp" | "tcp6" => "TCP",
            "udp" | "udp6" => "UDP",
            _ => continue,
        };
        if proto == "TCP" && !line.contains("LISTEN") {
            continue;
        }
        let Some((addr, port)) = split_addr_port(f[3]) else {
            continue;
        };
        let last = f[f.len() - 1];
        let (pid, process) = match last.split_once('/') {
            Some((p, n)) => (p.parse().unwrap_or(0), n.to_string()),
            None => (0, String::new()),
        };
        v.push(PortEntry {
            protocol: proto.into(),
            local_addr: addr,
            port,
            state: if proto == "TCP" { "LISTENING" } else { "OPEN" }.into(),
            pid,
            process,
        });
    }
    v
}

/// macOS `lsof -F pcn` (TCP LISTEN) output.
pub fn parse_lsof(text: &str) -> Vec<PortEntry> {
    parse_lsof_proto(text, "TCP", "LISTENING")
}

pub fn parse_lsof_udp(text: &str) -> Vec<PortEntry> {
    parse_lsof_proto(text, "UDP", "OPEN")
}

fn parse_lsof_proto(text: &str, proto: &str, state: &str) -> Vec<PortEntry> {
    let mut v = Vec::new();
    let (mut pid, mut process) = (0u32, String::new());
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix('p') {
            pid = rest.parse().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix('c') {
            process = rest.to_string();
        } else if let Some(rest) = line.strip_prefix('n') {
            // "*:3000" or "127.0.0.1:3000" (TCP may append " (LISTEN)")
            let addr_part = rest.split_whitespace().next().unwrap_or(rest);
            if let Some((addr, port)) = split_addr_port(addr_part) {
                v.push(PortEntry {
                    protocol: proto.into(),
                    local_addr: if addr == "*" { "0.0.0.0".into() } else { addr },
                    port,
                    state: state.into(),
                    pid,
                    process: process.clone(),
                });
            }
        }
    }
    v
}

// ---------- Processes ----------

fn process_names() -> HashMap<u32, String> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys.processes()
        .iter()
        .map(|(pid, p)| (pid.as_u32(), p.name().to_string_lossy().into_owned()))
        .collect()
}

/// All processes with CPU/RAM and the ports each one listens on.
/// CPU needs two samples, so this refreshes twice with a short gap.
pub fn processes() -> Vec<ProcessEntry> {
    let ports = listening_ports().unwrap_or_default();
    let mut by_pid: HashMap<u32, Vec<u16>> = HashMap::new();
    for p in &ports {
        by_pid.entry(p.pid).or_default().push(p.port);
    }
    let mut sys = System::new();
    let kind = ProcessRefreshKind::everything();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    std::thread::sleep(std::time::Duration::from_millis(250));
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    let mut v: Vec<ProcessEntry> = sys
        .processes()
        .iter()
        .map(|(pid, p)| {
            let mut ps = by_pid.get(&pid.as_u32()).cloned().unwrap_or_default();
            ps.sort_unstable();
            ps.dedup();
            ProcessEntry {
                pid: pid.as_u32(),
                name: p.name().to_string_lossy().into_owned(),
                cpu_percent: p.cpu_usage(),
                memory_bytes: p.memory(),
                exe: p
                    .exe()
                    .map(|e| e.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                ports: ps,
            }
        })
        .collect();
    v.sort_by_key(|p| std::cmp::Reverse(p.memory_bytes));
    v
}

/// Kill a process by PID. Refuses PID 0/1 and DevHarbor itself.
pub fn kill_process(pid: u32) -> Result<String, String> {
    if pid <= 1 {
        return Err("Refusing to kill a system process (PID 0/1).".into());
    }
    if pid == std::process::id() {
        return Err("Refusing to kill DevHarbor itself.".into());
    }
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[Pid::from_u32(pid)]),
        true,
        ProcessRefreshKind::nothing(),
    );
    match sys.process(Pid::from_u32(pid)) {
        Some(p) => {
            let name = p.name().to_string_lossy().into_owned();
            if p.kill() {
                Ok(format!("Killed {name} (PID {pid})"))
            } else {
                Err(format!(
                    "Could not kill {name} (PID {pid}) — it may need administrator rights."
                ))
            }
        }
        None => Err(format!("No process with PID {pid} (already gone?).")),
    }
}

// ---------- .env ----------

const SECRET_HINTS: &[&str] = &[
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "TOKEN",
    "API_KEY",
    "APIKEY",
    "PRIVATE",
    "AUTH",
    "CREDENTIAL",
    "DSN",
    "DATABASE_URL",
    "MONGO",
    "REDIS_URL",
    "ACCESS_KEY",
    "SESSION",
    "JWT",
    "ENCRYPT",
    "SIGNING",
];

pub fn is_secret_key(key: &str) -> bool {
    let k = key.to_ascii_uppercase();
    SECRET_HINTS.iter().any(|h| k.contains(h))
}

pub fn mask_value(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 4 {
        return "••••".into();
    }
    format!("{}••••{}", chars[0], chars[chars.len() - 1])
}

/// Parse .env text. Comments/blank lines skipped; quotes stripped.
pub fn parse_env(text: &str) -> Vec<EnvEntry> {
    let mut v = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((k, val)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim().to_string();
        if key.is_empty() {
            continue;
        }
        let mut value = val.trim().to_string();
        if value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')))
        {
            value = value[1..value.len() - 1].to_string();
        }
        let secret = is_secret_key(&key);
        v.push(EnvEntry {
            masked: mask_value(&value),
            key,
            value,
            secret,
            line: i + 1,
        });
    }
    v
}

pub fn read_env(path: &Path) -> Result<Vec<EnvEntry>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(parse_env(&text))
}

/// Rewrite a .env file from edited entries, keeping a `.bak` backup first.
/// Comments are preserved by editing values in place line-by-line.
pub fn write_env(path: &Path, edits: &[(String, String)]) -> Result<PathBuf, String> {
    let original = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let backup = path.with_extension("env.bak");
    let backup = if backup == path {
        PathBuf::from(format!("{}.bak", path.display()))
    } else {
        backup
    };
    std::fs::write(&backup, &original).map_err(|e| format!("backup: {e}"))?;

    let edit_map: HashMap<&str, &str> = edits
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    for raw in original.lines() {
        let trimmed = raw.trim();
        let body = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        if let Some((k, _)) = body.split_once('=') {
            let key = k.trim();
            if let Some(new_val) = edit_map.get(key) {
                out.push(format!("{key}={new_val}"));
                seen.push(key.to_string());
                continue;
            }
        }
        out.push(raw.to_string());
    }
    for (k, v) in edits {
        if !seen.contains(k) {
            out.push(format!("{k}={v}"));
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(backup)
}

// ---------- PATH ----------

pub fn path_entries() -> Vec<PathEntry> {
    let raw = std::env::var_os("PATH").unwrap_or_default();
    path_entries_from(&raw.to_string_lossy())
}

pub fn path_entries_from(raw: &str) -> Vec<PathEntry> {
    let sep = if cfg!(windows) { ';' } else { ':' };
    let mut seen: HashMap<String, usize> = HashMap::new();
    let dirs: Vec<&str> = raw.split(sep).filter(|s| !s.trim().is_empty()).collect();
    for d in &dirs {
        *seen.entry(normalize_dir(d)).or_default() += 1;
    }
    dirs.iter()
        .map(|d| PathEntry {
            dir: d.to_string(),
            exists: Path::new(d).is_dir(),
            duplicate: seen.get(&normalize_dir(d)).copied().unwrap_or(0) > 1,
        })
        .collect()
}

fn normalize_dir(d: &str) -> String {
    let t = d.trim().trim_end_matches(['/', '\\']);
    if cfg!(windows) {
        t.to_ascii_lowercase()
    } else {
        t.to_string()
    }
}

/// Open a terminal in `dir` (best-effort per OS).
pub fn open_terminal(dir: &Path) -> Result<(), String> {
    let dir = if dir.is_dir() {
        dir.to_path_buf()
    } else {
        std::env::home_dir().unwrap_or_else(|| PathBuf::from("."))
    };
    #[cfg(target_os = "windows")]
    {
        // Windows Terminal if present, else PowerShell.
        if Command::new("wt.exe").arg("-d").arg(&dir).spawn().is_ok() {
            return Ok(());
        }
        Command::new("powershell.exe")
            .arg("-NoExit")
            .current_dir(&dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-a", "Terminal"])
            .arg(&dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        for term in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"] {
            if Command::new(term).current_dir(&dir).spawn().is_ok() {
                return Ok(());
            }
        }
        Err("No terminal emulator found.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_netstat_listening_only() {
        let text = "\
  Proto  Local Address          Foreign Address        State           PID
  TCP    0.0.0.0:3000           0.0.0.0:0              LISTENING       1234
  TCP    127.0.0.1:5432         0.0.0.0:0              LISTENING       555
  TCP    192.168.1.5:51000      93.184.216.34:443      ESTABLISHED     1234
  TCP    [::]:8080              [::]:0                 LISTENING       999
  UDP    0.0.0.0:5353           *:*                                    777";
        let v = parse_netstat_windows(text);
        assert_eq!(v.len(), 4);
        assert_eq!(v[0].port, 3000);
        assert_eq!(v[0].pid, 1234);
        assert_eq!(v[2].port, 8080);
        assert_eq!(v[3].protocol, "UDP");
    }

    #[test]
    fn linux_ss_parsing() {
        let text = "\
Netid State  Recv-Q Send-Q Local Address:Port  Peer Address:Port Process
tcp   LISTEN 0      511    0.0.0.0:3000        0.0.0.0:*         users:((\"node\",pid=4242,fd=20))
tcp   LISTEN 0      4096   [::]:5432           [::]:*            users:((\"postgres\",pid=888,fd=7))
udp   UNCONN 0      0      127.0.0.53:53       0.0.0.0:*         users:((\"systemd-resolve\",pid=600,fd=13))";
        let v = parse_ss(text);
        assert_eq!(v.len(), 3);
        assert_eq!(
            (v[0].port, v[0].pid, v[0].process.as_str()),
            (3000, 4242, "node")
        );
        assert_eq!(v[1].port, 5432);
        assert_eq!(v[2].protocol, "UDP");
    }

    #[test]
    fn linux_netstat_parsing() {
        let text = "\
tcp        0      0 0.0.0.0:3000            0.0.0.0:*               LISTEN      4242/node
tcp6       0      0 :::8080                 :::*                    LISTEN      99/java
udp        0      0 0.0.0.0:5353            0.0.0.0:*                           777/avahi";
        let v = parse_netstat_linux(text);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].process, "node");
        assert_eq!(v[1].port, 8080);
    }

    #[test]
    fn macos_lsof_parsing() {
        let text = "p4242\ncnode\nn*:3000\np888\ncpostgres\nn127.0.0.1:5432\n";
        let v = parse_lsof(text);
        assert_eq!(v.len(), 2);
        assert_eq!(
            (v[0].port, v[0].pid, v[0].process.as_str()),
            (3000, 4242, "node")
        );
        assert_eq!(v[0].local_addr, "0.0.0.0");
    }

    #[test]
    fn env_parse_mask_secret() {
        let v = parse_env(
            "# comment\nPORT=3000\nexport API_KEY=\"sk-live-123456\"\nDATABASE_URL=mongodb://u:p@host/db\nEMPTY=\nBAD LINE\nNAME='Dev Harbor'\n",
        );
        assert_eq!(v.len(), 5);
        assert_eq!(v[0].key, "PORT");
        assert!(!v[0].secret);
        assert!(v[1].secret);
        assert_eq!(v[1].value, "sk-live-123456");
        assert!(v[1].masked.starts_with('s') && !v[1].masked.contains("live"));
        assert!(v[2].secret);
        assert_eq!(v[4].value, "Dev Harbor");
    }

    #[test]
    fn env_write_keeps_comments_and_backup() {
        let dir = std::env::temp_dir().join(format!("devharbor-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(".env");
        std::fs::write(&f, "# keep me\nPORT=3000\nAPI_KEY=old\n").unwrap();
        let backup = write_env(
            &f,
            &[
                ("PORT".into(), "4000".into()),
                ("NEW_KEY".into(), "hello".into()),
            ],
        )
        .unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.contains("# keep me"));
        assert!(text.contains("PORT=4000"));
        assert!(text.contains("API_KEY=old"));
        assert!(text.contains("NEW_KEY=hello"));
        assert!(std::fs::read_to_string(&backup)
            .unwrap()
            .contains("PORT=3000"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn path_duplicates_and_missing() {
        let sep = if cfg!(windows) { ";" } else { ":" };
        let raw = format!("/usr/bin{sep}/no/such/dir-xyz{sep}/usr/bin");
        let v = path_entries_from(&raw);
        assert_eq!(v.len(), 3);
        assert!(v[0].duplicate && v[2].duplicate);
        assert!(!v[1].exists);
    }

    #[test]
    fn kill_refuses_system_and_self() {
        assert!(kill_process(0).is_err());
        assert!(kill_process(1).is_err());
        assert!(kill_process(std::process::id()).is_err());
    }

    #[test]
    fn real_ports_and_processes() {
        // Smoke: on the test machine these must not error/panic.
        let ports = listening_ports().expect("ports");
        for p in &ports {
            assert!(p.port > 0);
        }
        let procs = processes();
        assert!(procs.iter().any(|p| p.pid == std::process::id()));
    }
}
