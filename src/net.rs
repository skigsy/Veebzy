// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    process::Command,
    time::Instant,
};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remote {
    url: String,
    #[serde(default = "default_env")]
    token_env: String,
}
fn default_env() -> String {
    "VEEBZY_TOKEN".into()
}
pub fn remote(root: Option<&Path>, url: Option<&str>) -> Result<Option<Remote>> {
    if let Some(url) = url {
        return Ok(Some(Remote {
            url: url.into(),
            token_env: default_env(),
        }));
    }
    if let Some(root) = root {
        let file = root.join(".veebzy/remote.json");
        if file.try_exists()? {
            ensure!(
                !root.join(DB).try_exists()?,
                "use a separate thin-client folder without a local ledger"
            );
            return Ok(Some(serde_json::from_slice(&fs::read(file)?)?));
        }
    }
    Ok(None)
}
pub fn supported(cmd: &Action) -> bool {
    if let Action::Review(options) = cmd {
        return options.readonly();
    }
    matches!(
        cmd,
        Action::Brief
            | Action::Automation(
                automation::Command::Events
                    | automation::Command::Threads
                    | automation::Command::Routes
                    | automation::Command::Dispatch { .. }
            )
            | Action::Find { .. }
            | Action::Report
            | Action::Impact { .. }
            | Action::History { .. }
            | Action::HandoffRead { .. }
            | Action::Work(_)
    ) && !matches!(
        cmd,
        Action::Work(
            work::Work::Run { .. }
                | work::Work::Reconcile { .. }
                | work::Work::Snapshot { .. }
                | work::Work::Snapshots { .. }
                | work::Work::Recover { .. }
        )
    )
}
fn token(key: &str) -> Result<String> {
    let value = env::var(key).with_context(|| format!("set {key}"))?;
    ensure!(
        value.len() >= 16 && value.bytes().all(|b| b.is_ascii_graphic()),
        "use at least 16 printable non-space ASCII characters"
    );
    Ok(value)
}
fn address(addr: SocketAddr) -> Result<()> {
    ensure!(
        addr.ip().is_loopback()
            || matches!(addr.ip(),std::net::IpAddr::V4(v) if v.octets()[0]==100 && (64..128).contains(&v.octets()[1])),
        "use loopback or an encrypted overlay address"
    );
    Ok(())
}
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
pub fn client(remote: &Remote) -> Result<()> {
    let addr: SocketAddr = remote
        .url
        .strip_prefix("http://")
        .context("expected http://IP:PORT")?
        .parse()?;
    address(addr)?;
    let secret = token(&remote.token_env)?;
    let mut args = vec![];
    let mut iter = env::args().skip(1);
    let mut seen_subcommand = false;
    while let Some(a) = iter.next() {
        if a == "--" {
            args.push(a);
            args.extend(iter);
            break;
        }
        if !seen_subcommand && (a == "-C" || a == "--remote") {
            iter.next();
            continue;
        }
        if !seen_subcommand && (a.starts_with("-C=") || a.starts_with("--remote=")) {
            continue;
        }
        if !a.starts_with('-') {
            seen_subcommand = true;
        }
        args.push(a);
    }
    let data = serde_json::to_string(&args)?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    write!(
        stream,
        "POST /v1 HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {secret}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{data}",
        data.len()
    )?;
    let (header, body) = message(&stream, 16 * 1024 * 1024, Duration::from_secs(65))?;
    ensure!(
        header.starts_with("HTTP/1.1 200 "),
        "host rejected request: {}",
        header.lines().next().unwrap_or_default()
    );
    let response: Value = serde_json::from_slice(&body)?;
    print!("{}", response["stdout"].as_str().context("missing stdout")?);
    eprint!("{}", response["stderr"].as_str().context("missing stderr")?);
    ensure!(response["ok"] == true, "host command failed");
    Ok(())
}
fn message(stream: &TcpStream, limit: usize, total_timeout: Duration) -> Result<(String, Vec<u8>)> {
    let deadline = Instant::now() + total_timeout;
    let mut reader = BufReader::new(stream);
    let mut header = String::new();
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .context("HTTP request timed out")?;
        ensure!(!remaining.is_zero(), "HTTP request timed out");
        stream.set_read_timeout(Some(remaining))?;
        let len = header.len();
        ensure!(
            (&mut reader).take(8192).read_line(&mut header)? > 0 && header.len() <= 8192,
            "invalid HTTP header"
        );
        if &header[len..] == "\r\n" {
            break;
        }
    }
    let length = header
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .map(|(_, n)| n.trim().parse::<usize>())
        .transpose()?
        .unwrap_or(0);
    ensure!(length <= limit, "body too large");
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .context("HTTP request timed out")?;
    ensure!(!remaining.is_zero(), "HTTP request timed out");
    stream.set_read_timeout(Some(remaining))?;
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    Ok((header, bytes))
}
pub fn listen(
    bind: SocketAddr,
    handler: impl Fn(SocketAddr, &str, &[u8]) -> Result<(&'static str, String)>,
) -> Result<()> {
    let listener = TcpListener::bind(bind)?;
    let local_addr = listener.local_addr()?;
    println!("Listening on http://{local_addr}");
    std::io::stdout().flush()?;
    for client in listener.incoming() {
        let mut stream = match client {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Accept error: {e}");
                continue;
            }
        };
        if let Err(e) = stream.set_read_timeout(Some(Duration::from_secs(5))) {
            eprintln!("Socket timeout: {e}");
            continue;
        }
        if let Err(e) = stream.set_write_timeout(Some(Duration::from_secs(10))) {
            eprintln!("Socket timeout: {e}");
            continue;
        }
        let result = message(&stream, 65536, Duration::from_secs(10))
            .and_then(|(h, b)| handler(local_addr, &h, &b));
        let (status, kind, body) = match result {
            Ok((kind, body)) => ("200 OK", kind, body),
            Err(e) => {
                eprintln!("Rejected request: {e}");
                ("400 Bad Request", "text/plain", "Request rejected".into())
            }
        };
        if let Err(e) = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ) {
            eprintln!("Response: {e}");
        }
    }
    Ok(())
}
pub fn serve(root: &Path, bind: SocketAddr, key: &str, allow_dispatch: bool) -> Result<()> {
    address(bind)?;
    if !bind.ip().is_loopback() {
        eprintln!(
            "Warning: HTTP has no TLS. Only bind 100.64.0.0/10 on an encrypted overlay (Tailscale/WireGuard), never ISP CGNAT."
        );
    }
    let expected = format!("Bearer {}", token(key)?);
    listen(bind, |_, header, body| {
        let authorized = header
            .lines()
            .filter_map(|l| l.split_once(':'))
            .any(|(k, v)| {
                k.eq_ignore_ascii_case("authorization")
                    && ct_eq(v.trim().as_bytes(), expected.as_bytes())
            });
        ensure!(
            header.starts_with("POST /v1 HTTP/1.1\r\n") && authorized,
            "unauthorized request"
        );
        let args: Vec<String> = serde_json::from_slice(body)?;
        let cli =
            Cli::try_parse_from(std::iter::once("veebzy").chain(args.iter().map(String::as_str)))
                .map_err(|_| anyhow::anyhow!("invalid arguments"))?;
        ensure!(
            cli.root.is_none() && cli.remote.is_none() && supported(&cli.command),
            "unsupported host command"
        );
        ensure!(
            allow_dispatch
                || !matches!(
                    cli.command,
                    Action::Automation(
                        automation::Command::Routes | automation::Command::Dispatch { .. }
                    )
                ),
            "dispatch is disabled on this host"
        );
        let mut cmd = Command::new(env::current_exe()?);
        cmd.arg("-C").arg(root).args(args).env_remove(key);
        let output = fsutil::output_with_timeout(&mut cmd, Duration::from_secs(60))?;
        Ok(("application/json",json!({"ok":output.status.success(),"stdout":String::from_utf8(output.stdout)?,"stderr":String::from_utf8(output.stderr)?}).to_string()))
    })
}
