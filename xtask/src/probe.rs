//! Dual-host hardware probe (`blade` local + `<2s` non-blocking Tailscale check on `olo-g15`).

use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::boundaries::repo_root;

#[derive(Serialize)]
struct BladeReport {
    host_id: String,
    data_mount: String,
    data_fstype: Option<String>,
    data_ext4_ok: bool,
    data_visible: bool,
    z3_present: bool,
    kani_present: bool,
}

#[derive(Serialize)]
struct G15Report {
    host_id: String,
    tailscale_ip: String,
    ssh_port: u16,
    reachable: bool,
    tcp_detail: String,
    elapsed_ms: f64,
    within_2s_budget: bool,
    isolation_spec_present: bool,
}

#[derive(Serialize)]
struct CombinedProbe {
    hosts_config: String,
    blade: Option<BladeReport>,
    g15: Option<G15Report>,
}

pub fn run(host: &str, json_out: bool) -> Result<(), String> {
    let root = repo_root()?;
    let hosts_raw = fs::read_to_string(root.join("workflow/hosts.json"))
        .map_err(|e| format!("failed reading workflow/hosts.json: {e}"))?;
    let cfg: serde_json::Value =
        serde_json::from_str(&hosts_raw).map_err(|e| format!("invalid hosts.json: {e}"))?;
    let probe_script = root.join("workflow/probe-hosts");
    if !probe_script.is_file() {
        return Err("missing workflow/probe-hosts".into());
    }

    let blade = if host == "all" || host == "blade" {
        Some(probe_blade(&cfg["hosts"]["blade"]))
    } else {
        None
    };
    let g15 = if host == "all" || host == "g15" {
        Some(probe_g15(&root, &cfg["hosts"]["g15"])?)
    } else {
        None
    };

    let report = CombinedProbe {
        hosts_config: "workflow/hosts.json".into(),
        blade,
        g15,
    };
    if json_out {
        let s = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        println!("{s}");
    } else {
        if let Some(b) = &report.blade {
            println!(
                "blade ({}) data_mount={} fstype={:?} ext4_ok={} data_visible={} z3={} kani={}",
                b.host_id,
                b.data_mount,
                b.data_fstype,
                b.data_ext4_ok,
                b.data_visible,
                b.z3_present,
                b.kani_present
            );
        }
        if let Some(g) = &report.g15 {
            println!(
                "g15 ({}) ip={}:{} reachable={} elapsed_ms={:.2} (<2s={}) spec_present={} ({})",
                g.host_id,
                g.tailscale_ip,
                g.ssh_port,
                g.reachable,
                g.elapsed_ms,
                g.within_2s_budget,
                g.isolation_spec_present,
                g.tcp_detail
            );
        }
    }
    Ok(())
}

fn probe_blade(cfg: &serde_json::Value) -> BladeReport {
    let mount = cfg["data_mount"].as_str().unwrap_or("/data");
    let expected_fs = cfg["data_fstype"].as_str().unwrap_or("ext4");
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let fstype = mounts.lines().find_map(|line| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        (parts.len() >= 3 && parts[1] == mount).then(|| parts[2].to_string())
    });
    let data_ext4_ok = fstype.as_deref() == Some(expected_fs);
    let data_visible = Path::new(mount).is_dir();
    let z3_present = Path::new("/usr/bin/z3").is_file() || has_cmd("z3");
    let kani_present =
        Path::new("/home/kmosoti/.cargo/bin/kani").is_file() || has_cmd("kani");
    BladeReport {
        host_id: cfg["host_id"].as_str().unwrap_or("fedora-blade").into(),
        data_mount: mount.into(),
        data_fstype: fstype,
        data_ext4_ok,
        data_visible,
        z3_present,
        kani_present,
    }
}

fn probe_g15(root: &Path, cfg: &serde_json::Value) -> Result<G15Report, String> {
    let ip = cfg["tailscale_ip"].as_str().unwrap_or("100.118.189.41");
    let port = u16::try_from(cfg["ssh_port"].as_u64().unwrap_or(22)).unwrap_or(22);
    let spec_rel = cfg["isolation_spec"]
        .as_str()
        .unwrap_or("experiments/X-34/g15-isolation-spec.md");
    let spec_present = root.join(spec_rel).is_file();
    let addr: SocketAddr = format!("{ip}:{port}")
        .parse()
        .map_err(|e| format!("invalid tailscale socket addr: {e}"))?;

    let t0 = Instant::now();
    let (reachable, tcp_detail) = match TcpStream::connect_timeout(&addr, Duration::from_millis(1200)) {
        Ok(_) => (true, "connected".into()),
        Err(err) => (false, format!("non-blocking probe: {err}")),
    };
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    Ok(G15Report {
        host_id: cfg["host_id"].as_str().unwrap_or("olo-g15").into(),
        tailscale_ip: ip.into(),
        ssh_port: port,
        reachable,
        tcp_detail,
        elapsed_ms,
        within_2s_budget: elapsed_ms < 2000.0,
        isolation_spec_present: spec_present,
    })
}

fn has_cmd(cmd: &str) -> bool {
    Command::new("which")
        .arg(cmd)
        .output()
        .is_ok_and(|o| o.status.success())
}
