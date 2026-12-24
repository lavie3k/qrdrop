//! Optional network smoke test for the web receiver host:
//!   cargo run -p qrdrop-sender --example host_smoke
//! Requires Internet, curl and either cloudflared or permission to auto-download it.

use qrdrop_sender::host::{HostController, HostStatus};
use std::process::Command;
use std::time::{Duration, Instant};

const HTML: &[u8] = include_bytes!("../assets/qrdrop-receiver.html");

fn main() {
    let mut host = HostController::new();
    host.start(HTML);
    let started = Instant::now();
    let public_url = loop {
        match host.status() {
            HostStatus::Running { public_url, .. } => {
                println!(
                    "tunnel running in {:.1}s: {public_url}",
                    started.elapsed().as_secs_f64()
                );
                break public_url;
            }
            HostStatus::Error { message, .. } => {
                eprintln!("host error: {message}");
                host.stop();
                std::process::exit(1);
            }
            other => {
                if started.elapsed() > Duration::from_secs(180) {
                    eprintln!("timeout, last status: {other:?}");
                    host.stop();
                    std::process::exit(2);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    };

    let mut last_err = String::new();
    let mut out = None;
    // Fresh Quick Tunnel hostnames need a few seconds for public DNS to appear. Some local
    // resolvers cache the initial NXDOMAIN, so the smoke test resolves through DNS-over-HTTPS.
    for attempt in 1..=16 {
        let mut cmd = Command::new("curl");
        cmd.args([
            "-sS",
            "-m",
            "20",
            "-L",
            "--retry",
            "2",
            "--retry-delay",
            "2",
            "--retry-all-errors",
        ]);
        if attempt > 2 {
            cmd.args(["--doh-url", "https://cloudflare-dns.com/dns-query"]);
        }
        cmd.arg(&public_url);
        let r = cmd.output().expect("curl must be available");
        if r.status.success() && !r.stdout.is_empty() {
            out = Some(r);
            break;
        }
        last_err = if r.status.success() {
            "empty response".to_string()
        } else {
            String::from_utf8_lossy(&r.stderr).trim().to_string()
        };
        eprintln!("curl attempt {attempt} failed: {last_err}");
        std::thread::sleep(Duration::from_secs(2));
    }
    let Some(out) = out else {
        eprintln!("curl failed: {last_err}");
        host.stop();
        std::process::exit(3);
    };
    let body = String::from_utf8_lossy(&out.stdout);
    let ok = body.contains("QRDrop Receiver")
        && body.contains("secviva.com")
        && body.contains("qbeamReceiver")
        && body.contains("footer class=\"credit\"");
    println!(
        "public GET: {} bytes, receiver html ok = {ok}",
        out.stdout.len()
    );
    host.stop();
    println!("after stop: {:?}", host.status());
    if !ok {
        std::process::exit(4);
    }
}
