#![forbid(unsafe_code)]

//! SigmaOS-system76-power — thin CLI entry point.
//!
//! Usage:
//!   sigmaos-power get [--json]
//!   sigmaos-power set <battery|balanced|performance> [--dry-run]
//!   sigmaos-power gpu <integrated|hybrid|nvidia> [--dry-run]
//!   sigmaos-power auto [--dry-run]        apply AC-state policy once
//!   sigmaos-power daemon [--interval SECS] poll AC state, auto-apply
//!
//! `--sysroot PATH` redirects all sysfs access (tests, containers).

use sigmaos_system76_power_lib::power::{self, GpuMode, PowerProfile, SysFs};
use sigmaos_system76_power_lib::{Component, ComponentLifecycle};

const USAGE: &str = "\
sigmaos-power — SigmaOS power & GPU profile manager

Usage:
  sigmaos-power get [--json]
  sigmaos-power set <battery|balanced|performance> [--dry-run]
  sigmaos-power gpu <integrated|hybrid|nvidia> [--dry-run]
  sigmaos-power auto [--dry-run]
  sigmaos-power daemon [--interval SECS]

Options:
  --json       machine-readable output
  --dry-run    show what would change, write nothing
  --sysroot P  sysfs root (default /; tests/containers)
  --help       this text
  --version    version
";

struct Cli {
    sysroot: String,
    json: bool,
    dry_run: bool,
    interval: u64,
    positional: Vec<String>,
}

fn parse_cli(args: &[String]) -> Result<Cli, String> {
    let mut c = Cli {
        sysroot: "/".into(),
        json: false,
        dry_run: false,
        interval: 30,
        positional: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => c.json = true,
            "--dry-run" => c.dry_run = true,
            "--help" | "-h" => return Err("__help".into()),
            "--version" | "-V" => return Err("__version".into()),
            "--sysroot" => {
                i += 1;
                c.sysroot = args.get(i).ok_or("--sysroot requires a path")?.clone();
            }
            "--interval" => {
                i += 1;
                c.interval = args
                    .get(i)
                    .and_then(|v| v.parse().ok())
                    .ok_or("--interval requires seconds")?;
            }
            s if s.starts_with('-') => return Err(format!("unknown option: {s}")),
            s => c.positional.push(s.to_string()),
        }
        i += 1;
    }
    Ok(c)
}

fn main() {
    let mut component = Component::new();
    if let Err(e) = component.init() {
        eprintln!("sigmaos-power: {e}");
        std::process::exit(1);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_cli(&args) {
        Ok(c) => c,
        Err(e) => {
            match e.as_str() {
                "__help" => print!("{USAGE}"),
                "__version" => println!("sigmaos-power {}", env!("CARGO_PKG_VERSION")),
                _ => {
                    eprintln!("sigmaos-power: {e}");
                    eprint!("{USAGE}");
                    std::process::exit(2);
                }
            }
            return;
        }
    };
    let s = SysFs::at(&cli.sysroot);
    let cmd = cli.positional.first().map(String::as_str).unwrap_or("get");
    let code = match cmd {
        "get" | "status" => {
            if cli.json {
                println!("{}", power::status_json(&s));
            } else {
                let cap = power::detect(&s);
                let cur = power::current_profile(&s);
                println!(
                    "platform profiles: {}",
                    if cap.platform_profiles.is_empty() {
                        "(unsupported)".into()
                    } else {
                        cap.platform_profiles
                            .iter()
                            .map(|p| p.as_str())
                            .collect::<Vec<_>>()
                            .join(" ")
                    }
                );
                println!(
                    "current profile:   {}",
                    cur.map(|p| p.as_str()).unwrap_or("unknown")
                );
                println!(
                    "power:              {}",
                    if cap.on_ac {
                        "AC"
                    } else if cap.has_battery {
                        "battery"
                    } else {
                        "unknown"
                    }
                );
                println!(
                    "gpu:                {}",
                    if cap.has_dgpu && cap.has_igpu {
                        "hybrid-capable"
                    } else if cap.has_dgpu {
                        "discrete-only"
                    } else {
                        "integrated-only"
                    }
                );
            }
            0
        }
        "set" => {
            let arg = cli.positional.get(1).map(String::as_str).unwrap_or("");
            match PowerProfile::parse(arg) {
                Some(p) => match power::set_profile(&s, p, cli.dry_run) {
                    Ok(()) => {
                        if cli.json {
                            println!(
                                "{{\"profile\":\"{}\",\"dry_run\":{}}}",
                                p.as_str(),
                                cli.dry_run
                            );
                        } else {
                            println!(
                                "{}profile -> {}{}",
                                if cli.dry_run { "would set " } else { "set " },
                                p.as_str(),
                                if cli.dry_run { " (dry-run)" } else { "" }
                            );
                        }
                        0
                    }
                    Err(e) => {
                        eprintln!("sigmaos-power: {e}");
                        1
                    }
                },
                None => {
                    eprintln!(
                        "sigmaos-power: unknown profile '{arg}' (battery|balanced|performance)"
                    );
                    2
                }
            }
        }
        "gpu" => {
            let arg = cli.positional.get(1).map(String::as_str).unwrap_or("");
            match GpuMode::parse(arg) {
                Some(m) => match power::set_gpu_mode(&s, m, cli.dry_run) {
                    Ok(()) => {
                        if cli.json {
                            println!(
                                "{{\"gpu_mode\":\"{}\",\"dry_run\":{}}}",
                                m.as_str(),
                                cli.dry_run
                            );
                        } else {
                            println!(
                                "{}gpu mode -> {}{}",
                                if cli.dry_run { "would set " } else { "set " },
                                m.as_str(),
                                if cli.dry_run { " (dry-run)" } else { "" }
                            );
                        }
                        0
                    }
                    Err(e) => {
                        eprintln!("sigmaos-power: {e}");
                        1
                    }
                },
                None => {
                    eprintln!("sigmaos-power: unknown gpu mode '{arg}' (integrated|hybrid|nvidia)");
                    2
                }
            }
        }
        "auto" => {
            let cap = power::detect(&s);
            match power::auto_profile(&cap) {
                Some(p) => match power::set_profile(&s, p, cli.dry_run) {
                    Ok(()) => {
                        if cli.json {
                            println!(
                                "{{\"auto_profile\":\"{}\",\"on_ac\":{},\"dry_run\":{}}}",
                                p.as_str(),
                                cap.on_ac,
                                cli.dry_run
                            );
                        } else {
                            println!(
                                "auto: on {} -> {}{}",
                                if cap.on_ac { "AC" } else { "battery" },
                                p.as_str(),
                                if cli.dry_run { " (dry-run)" } else { "" }
                            );
                        }
                        0
                    }
                    Err(e) => {
                        eprintln!("sigmaos-power: {e}");
                        1
                    }
                },
                None => {
                    eprintln!("sigmaos-power: no platform profiles offered");
                    1
                }
            }
        }
        "daemon" => loop {
            let cap = power::detect(&s);
            if let Some(p) = power::auto_profile(&cap) {
                if power::current_profile(&s) != Some(p) {
                    let _ = power::set_profile(&s, p, false);
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(cli.interval.max(1)));
        },
        other => {
            eprintln!("sigmaos-power: unknown command '{other}'");
            eprint!("{USAGE}");
            2
        }
    };
    std::process::exit(code);
}
