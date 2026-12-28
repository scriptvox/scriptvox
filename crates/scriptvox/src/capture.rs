//! `scriptvox capture <url>` (MILESTONE-RIVALS M2, docs/specs/capture.md): a live page of the user's own as a picture,
//! and on request a clip that scrolls it, for scene `media`. A product video from your own pages, as video-shotcraft
//! claims (idea only).
//!
//! The page is on the network, so this is a separate mode with the guards of `fetch`: its opt-in notice, https only,
//! and each host checked to have only public addresses. Chrome then resolves those hosts to the addresses checked here
//! and the route refuses a request to any other host before it is sent, so the page cannot reach another machine, and a
//! name that changes its address between
//! the check and the load (DNS rebinding) is not followed.

use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::provision as p;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

pub struct Args {
    pub url: String,
    pub out: PathBuf,
    pub size: String,
    pub also: Vec<String>,
    pub scroll: Option<f64>,
    pub use_system: bool,
}

const MAX_SCROLL_S: f64 = 30.0;
const FPS: u32 = 30;

fn usage(msg: impl Into<String>, fix: &str) -> Envelope {
    Envelope::fail("capture", Exit::Usage, msg.into(), Some(fix.into()))
}

/// `1080x1920` to (w, h): even numbers, each 240 to 3840.
fn size_of(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once('x')?;
    let (w, h): (u32, u32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    let ok = |v: u32| (240..=3840).contains(&v) && v.is_multiple_of(2);
    (ok(w) && ok(h)).then_some((w, h))
}

/// The host of an https address, lower case.
pub(crate) fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let auth = rest.split(['/', '?', '#']).next()?;
    let host = auth.rsplit('@').next()?.split(':').next()?;
    (!host.is_empty()).then(|| host.trim_end_matches('.').to_ascii_lowercase())
}

/// The public address Chrome will use for `host`. None when the host is local by its form or by any of its addresses.
#[derive(Debug)]
pub(crate) enum PinError {
    Private(String),
    Lookup(String),
}
impl PinError {
    pub(crate) fn failure(self, cmd: &str) -> Envelope {
        match self {
            Self::Private(e) => Envelope::fail(
                cmd,
                Exit::Usage,
                e,
                Some("Give a public HTTPS address.".into()),
            ),
            Self::Lookup(e) => Envelope::fail(
                cmd,
                Exit::ProviderRetryable,
                e,
                Some("Check the host name and network, then try again.".into()),
            ),
        }
    }
}
pub(crate) fn pin(host: &str) -> Result<String, PinError> {
    if crate::http_rows::local_host(&format!("https://{host}/")) {
        return Err(PinError::Private(format!(
            "{host} is not on the public internet"
        )));
    }
    let addrs: Vec<std::net::IpAddr> = std::net::ToSocketAddrs::to_socket_addrs(&(host, 443))
        .map_err(|e| PinError::Lookup(format!("{host}: {e}")))?
        .map(|a| a.ip())
        .collect();
    pinned_address(host, &addrs).map_err(if addrs.is_empty() {
        PinError::Lookup
    } else {
        PinError::Private
    })
}

/// The address to pin, from the one lookup that is pinned: a second lookup (DNS rebinding) could give a private
/// address after an earlier check passed. One private address in the answer refuses the host.
fn pinned_address(host: &str, addrs: &[std::net::IpAddr]) -> Result<String, String> {
    if addrs.iter().any(|a| crate::http_rows::local_ip(*a)) {
        return Err(format!("{host} is not on the public internet"));
    }
    addrs
        .iter()
        .find(|a| a.is_ipv4())
        .or(addrs.first())
        .map(|a| match a {
            std::net::IpAddr::V6(v6) => format!("[{v6}]"),
            v4 => v4.to_string(),
        })
        .ok_or_else(|| format!("{host} has no address"))
}

pub fn run(a: Args) -> Envelope {
    if !crate::fetch::ready() {
        return Envelope::fail(
            "capture",
            Exit::NeedsInput,
            "capture is off: it reads pages from the network, as `fetch` does",
            Some("Run `scriptvox setup fetch` one time and read the notice.".into()),
        );
    }
    if !crate::browser::ready() {
        let mut env = Envelope::fail(
            "capture",
            Exit::NeedsInput,
            "capture needs the browser part",
            Some("Run `scriptvox setup browser` one time.".into()),
        );
        env.next = vec!["scriptvox setup browser".into()];
        return env;
    }
    let url = a.url.trim();
    let Some(host) = host_of(url) else {
        return usage(
            "capture reads https addresses only",
            "Give an address that starts with https://.",
        );
    };
    let Some((w, h)) = size_of(&a.size) else {
        return usage(
            format!("size {} is not WxH", a.size),
            "For example --size 1080x1920 (even numbers, 240 to 3840).",
        );
    };
    let scroll = a.scroll.unwrap_or(0.0);
    if !(0.0..=MAX_SCROLL_S).contains(&scroll) {
        return usage(
            format!("--scroll is 0 to {MAX_SCROLL_S} seconds"),
            "For example --scroll 6.",
        );
    }
    if a.out.exists() {
        return usage(
            format!("{} is there already", a.out.display()),
            "Give --out a folder that does not exist.",
        );
    }
    let mut hosts = serde_json::Map::new();
    for name in
        std::iter::once(host.clone()).chain(a.also.iter().map(|h| h.trim().to_ascii_lowercase()))
    {
        match pin(&name) {
            Ok(ip) => {
                hosts.insert(name, json!(ip));
            }
            Err(e) => return e.failure("capture"),
        }
    }
    let ff = match crate::engine_ffmpeg::Ffmpeg::locate(a.use_system, true) {
        Ok(f) => f,
        Err(e) => return crate::engine_ffmpeg::locate_failure("capture", e),
    };
    match go(&ff, url, &hosts, (w, h), scroll, &a.out) {
        Ok(env) => env,
        Err(e) => Envelope::fail("capture", Exit::Error, e, Some("Open the page in a browser; a page that needs a sign-in or a script from another host may not load. Add a host with --also.".into())),
    }
}

/// One page job for the browser plugin (`mode` capture or browse): its last line of JSON, or why it failed.
pub(crate) fn plugin(job: &Value) -> Result<Value, String> {
    let d = crate::browser::dir();
    let mut c = p::plugin_command(&d, "scriptvox_browser")?;
    c.env("PYTHONPATH", &d);
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start the browser plugin: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("no stdin")?
        .write_all(job.to_string().as_bytes())
        .map_err(|e| e.to_string())?;
    let o = child.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        let tail: String = String::from_utf8_lossy(&o.stderr)
            .lines()
            .rev()
            .take(2)
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(format!("the page did not load: {tail}"));
    }
    Ok(String::from_utf8_lossy(&o.stdout)
        .lines()
        .last()
        .and_then(|l| serde_json::from_str(l).ok())
        .unwrap_or_default())
}

fn go(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    url: &str,
    hosts: &serde_json::Map<String, Value>,
    (w, h): (u32, u32),
    scroll: f64,
    out: &Path,
) -> Result<Envelope, String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let job = json!({"mode": "capture", "url": url, "hosts": hosts, "width": w, "height": h,
        "out": std::path::absolute(out).map_err(|e| e.to_string())?, "scroll": scroll, "fps": FPS,
        "chrome": crate::browser::chrome().ok_or("the browser is not set up")?});
    let said = plugin(&job)?;
    let mut env = Envelope::ok("capture").with("hosts", json!(hosts));
    // Hosts the page asked for and did not get: its styles or pictures may be missing.
    if let Some(b) = said["blocked"].as_array().filter(|b| !b.is_empty()) {
        let names: Vec<&str> = b.iter().filter_map(|x| x.as_str()).collect();
        env.findings.push(json!({"gate": "capture_hosts", "status": "warn",
            "detail": format!("the page asked for {} other hosts and got nothing from them: {}", names.len(), names.join(", ")),
            "fix": format!("If the picture looks bare, capture again with --also for the public ones, for example --also {}.", names[0])}));
        env = env.with("blocked_hosts", json!(names));
    }
    env.artifacts
        .insert("page".into(), json!(out.join("page.png")));
    if scroll > 0.0 {
        let clip = out.join("scroll.mp4");
        let args: Vec<String> = vec![
            "-f".into(),
            "image2".into(),
            "-framerate".into(),
            FPS.to_string(),
            "-i".into(),
            std::path::absolute(out.join("s%06d.png"))
                .map_err(|e| e.to_string())?
                .display()
                .to_string(),
            "-c:v".into(),
            "libx264".into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
            "-crf".into(),
            "18".into(),
            std::path::absolute(&clip)
                .map_err(|e| e.to_string())?
                .display()
                .to_string(),
        ];
        let made = ff.run(Path::new("."), &args, None);
        for f in std::fs::read_dir(out).map_err(|e| e.to_string())?.flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if n.starts_with('s') && n.ends_with(".png") {
                let _ = std::fs::remove_file(f.path());
            }
        }
        made.map_err(|e| format!("the scroll frames did not encode: {e}"))?;
        env.artifacts.insert("scroll".into(), json!(clip));
    }
    env.next = vec![format!(
        "Use {} as a scene `media` in a brief, then `scriptvox plan`.",
        out.join(if scroll > 0.0 {
            "scroll.mp4"
        } else {
            "page.png"
        })
        .display()
    )];
    Ok(env)
}

#[cfg(test)]
mod tests {

    /// The pinned address comes from the same lookup it is checked in: an answer with a private address is refused.
    #[test]
    fn a_lookup_with_a_private_address_is_not_pinned() {
        assert_eq!(
            PinError::Lookup("dns".into()).failure("browse").exit,
            Exit::ProviderRetryable
        );
        let ip = |s: &str| s.parse::<std::net::IpAddr>().unwrap();
        assert_eq!(
            super::pinned_address("x.example", &[ip("93.184.215.14")]).unwrap(),
            "93.184.215.14"
        );
        assert!(
            super::pinned_address("x.example", &[ip("93.184.215.14"), ip("10.0.0.5")]).is_err()
        );
        assert!(super::pinned_address("x.example", &[ip("127.0.0.1")]).is_err());
        assert!(super::pinned_address("x.example", &[ip("::1")]).is_err());
        assert!(super::pinned_address("x.example", &[]).is_err());
    }

    use super::*;

    #[test]
    fn sizes_hosts_and_local_pages() {
        assert_eq!(size_of("1080x1920"), Some((1080, 1920)));
        assert_eq!(size_of("1081x1920"), None);
        assert_eq!(size_of("100x100"), None);
        assert_eq!(
            host_of("https://User@Example.com.:443/a?b"),
            Some("example.com".into())
        );
        assert_eq!(host_of("http://example.com/"), None);
        assert!(pin("localhost").is_err());
        assert!(pin("10.0.0.7").is_err());
        assert!(pin("printer.local").is_err());
    }
}
