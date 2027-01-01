//! Bug reports: written here, read by the player, sent only by the player.
use crate::config::{REPOSITORY, VERSION};
use std::path::Path;

/// Takes out what a stranger has no business reading: the player's name, home folder, sign-in tokens, network addresses.
pub fn clean(s: &str) -> String {
    #[cfg(windows)]
    let (home, user) = (std::env::var("USERPROFILE").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    #[cfg(not(windows))]
    let (home, user) = (std::env::var("HOME").unwrap_or_default(), std::env::var("USER").unwrap_or_default());
    clean_for(s, &home, &user)
}
fn clean_for(s: &str, home: &str, user: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for line in s.split('\n') {
        let mut l = line.to_string();
        if !home.is_empty() {
            for h in [home.to_string(), home.replace('\\', "/"), home.replace('\\', "\\\\")] {
                l = l.replace(&h, "~");
            }
        }
        if user.len() > 2 {
            l = l.split_inclusive(|c: char| !c.is_alphanumeric()).map(|w| {
                let word = w.trim_end_matches(|c: char| !c.is_alphanumeric());
                if word.eq_ignore_ascii_case(user) { format!("someone{}", &w[word.len()..]) } else { w.into() }
            }).collect();
        }
        let mut hide = false;
        let words: Vec<String> = l.split(' ').map(|w| {
            let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
            let secret = std::mem::take(&mut hide) || bare.starts_with("eyJ") || bare.starts_with("token:") || (bare.len() > 60 && bare.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) && !bare.contains(".jar"));
            let low = w.to_ascii_lowercase();
            hide = matches!(low.trim_end_matches([':', '=', ',']), "--accesstoken" | "accesstoken" | "--clientid" | "--xuid" | "--uuid");
            let ip = bare.split(':').next().unwrap_or("");
            let address = ip.split('.').count() == 4 && ip.split('.').all(|p| p.parse::<u8>().is_ok()) && !ip.starts_with("127.") && !ip.starts_with("0.");
            if secret { "[removed]".into() } else if address { w.replace(ip, "[address]") } else { w.into() }
        }).collect();
        out += &words.join(" ");
        out.push('\n');
    }
    out.pop();
    out
}
pub fn write(what: &str, instance: &str, log: &str) -> String {
    let system = os_name();
    let tail: Vec<&str> = log.lines().rev().take(45).collect();
    let mut s = format!("**What happened**\n{}\n\n**About this PC**\nOvergrove {VERSION}, {system}\n{instance}\n", clean(what.trim()));
    if !tail.is_empty() {
        s += "\n**Last lines of the log**\n```\n";
        let mut lines: Vec<String> = vec![];
        let mut room = 4200usize;
        for l in tail {
            let l: String = clean(l).chars().take(300).collect();
            if l.len() > room {
                break;
            }
            room -= l.len();
            lines.push(l);
        }
        lines.reverse();
        s += &lines.join("\n").replace("```", "'''");
        s += "\n```\n";
    }
    s
}
/// A new issue, filled in but not sent.
pub fn address(what: &str, body: &str) -> Option<String> {
    let title: String = what.trim().chars().take(70).collect();
    (!REPOSITORY.is_empty()).then(|| format!("https://github.com/{REPOSITORY}/issues/new?title={}&body={}", crate::net::escape(&clean(&title)), crate::net::escape(body)))
}
/// The system Overgrove runs on, for the report.
#[cfg(windows)]
fn os_name() -> String {
    let mut v = windows::Win32::System::SystemInformation::OSVERSIONINFOW { dwOSVersionInfoSize: 276, ..Default::default() };
    let ok = unsafe { windows::Wdk::System::SystemServices::RtlGetVersion(&mut v) }.is_ok();
    if ok { format!("Windows {}.{}.{}", v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber) } else { "Windows 10 or 11".into() }
}
#[cfg(not(windows))]
fn os_name() -> String {
    std::fs::read_to_string("/etc/os-release").ok().and_then(|s| s.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string()))).map(|d| format!("Linux {d}")).unwrap_or_else(|| "Linux".into())
}
/// If Overgrove itself fails, the reason waits here for the next start.
pub fn watch(root: &Path) {
    let to = root.join("crash.txt");
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let _ = std::fs::write(&to, clean(&p.to_string()));
        before(p);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_things_leave() {
        let s = clean_for("C:\\Users\\Mira\\mods for mira, --accessToken abc.def --version 1 at 81.2.69.160:25565 eyJhbGciOi", "C:\\Users\\Mira", "Mira");
        assert_eq!(s, "~\\mods for someone, --accessToken [removed] --version 1 at [address]:25565 [removed]");
        assert_eq!(clean_for("Loaded sodium-fabric-0.6.0+mc1.21.jar\nFine", "", ""), "Loaded sodium-fabric-0.6.0+mc1.21.jar\nFine");
    }
}
