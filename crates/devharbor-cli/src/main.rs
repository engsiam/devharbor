//! DevHarbor CLI — the same core as the desktop app, in your terminal.
//! By Md. Shohrab Hossain / INFINISOFT TECHNOLOGY

use devharbor_core::*;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("help");
    let code = match cmd {
        "ports" => cmd_ports(args.get(1).map(|s| s.as_str())),
        "ps" => cmd_ps(args.get(1).map(|s| s.as_str())),
        "kill" => match args.get(1).and_then(|s| s.parse::<u32>().ok()) {
            Some(pid) => match kill_process(pid) {
                Ok(msg) => {
                    println!("{msg}");
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            },
            None => {
                eprintln!("usage: devharbor kill <pid>");
                2
            }
        },
        "env" => cmd_env(args.get(1).map(|s| s.as_str()).unwrap_or(".env")),
        "path" => cmd_path(),
        "--version" | "-V" => {
            println!("devharbor {}", env!("CARGO_PKG_VERSION"));
            0
        }
        _ => {
            println!(
                "DevHarbor — ports, processes, .env and PATH for developers\n\n\
                 USAGE:\n  devharbor ports [filter]   listening ports + owning process\n  \
                 devharbor ps [filter]      processes by memory (CPU/RAM/ports)\n  \
                 devharbor kill <pid>       kill a process\n  \
                 devharbor env [file]       show .env (secrets masked)\n  \
                 devharbor path             PATH entries (missing/duplicates flagged)\n\n\
                 By Md. Shohrab Hossain / INFINISOFT TECHNOLOGY — https://infinisoftech.com"
            );
            0
        }
    };
    std::process::exit(code);
}

fn cmd_ports(filter: Option<&str>) -> i32 {
    match listening_ports() {
        Ok(ports) => {
            println!(
                "{:<5} {:<8} {:<22} {:<8} PROCESS",
                "PROTO", "PORT", "ADDRESS", "PID"
            );
            let mut n = 0;
            for p in &ports {
                if let Some(f) = filter {
                    let hay = format!("{} {} {}", p.port, p.process, p.pid).to_lowercase();
                    if !hay.contains(&f.to_lowercase()) {
                        continue;
                    }
                }
                println!(
                    "{:<5} {:<8} {:<22} {:<8} {}",
                    p.protocol, p.port, p.local_addr, p.pid, p.process
                );
                n += 1;
            }
            println!("\n{n} listening socket(s)");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn cmd_ps(filter: Option<&str>) -> i32 {
    let procs = processes();
    println!(
        "{:<8} {:<28} {:>7} {:>10}  PORTS",
        "PID", "NAME", "CPU%", "RAM"
    );
    let mut n = 0;
    for p in &procs {
        if let Some(f) = filter {
            if !p.name.to_lowercase().contains(&f.to_lowercase()) && p.pid.to_string() != f {
                continue;
            }
        }
        let ports = p
            .ports
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{:<8} {:<28} {:>6.1}% {:>9}  {}",
            p.pid,
            truncate(&p.name, 28),
            p.cpu_percent,
            fmt_bytes(p.memory_bytes),
            ports
        );
        n += 1;
        if filter.is_none() && n >= 40 {
            break;
        }
    }
    println!("\n{n} process(es) shown of {}", procs.len());
    0
}

fn cmd_env(file: &str) -> i32 {
    match read_env(Path::new(file)) {
        Ok(entries) => {
            for e in &entries {
                let shown = if e.secret { &e.masked } else { &e.value };
                println!(
                    "{}={}{}",
                    e.key,
                    shown,
                    if e.secret { "  (secret)" } else { "" }
                );
            }
            println!("\n{} variable(s), secrets masked", entries.len());
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn cmd_path() -> i32 {
    let entries = path_entries();
    for e in &entries {
        let flags = match (e.exists, e.duplicate) {
            (false, true) => "  [missing, duplicate]",
            (false, false) => "  [missing]",
            (true, true) => "  [duplicate]",
            (true, false) => "",
        };
        println!("{}{}", e.dir, flags);
    }
    println!("\n{} PATH entries", entries.len());
    0
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max - 1).collect::<String>())
    }
}

fn fmt_bytes(b: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1024.0 && u < 3 {
        v /= 1024.0;
        u += 1;
    }
    format!("{v:.1}{}", UNITS[u])
}
