//! Check the default route before each restricted request. If the machine or
//! sandbox cannot identify the interface, the core leaves the request queued.
#[cfg(target_os = "linux")]
pub fn wifi() -> bool {
    let Ok(routes) = std::fs::read_to_string("/proc/net/route") else {
        return false;
    };
    let Ok(ipv6) = std::fs::read_to_string("/proc/net/ipv6_route") else {
        return false;
    };
    let wireless = |name: &str| {
        let interface = std::path::Path::new("/sys/class/net").join(name);
        interface.join("wireless").is_dir() || interface.join("phy80211").exists()
    };
    linux_route(&routes, wireless) && v6_allowed(&ipv6, wireless)
}

#[cfg(any(test, target_os = "linux"))]
fn v6_allowed(routes: &str, wireless: impl Fn(&str) -> bool) -> bool {
    routes.lines().all(|line| {
        let fields: Vec<_> = line.split_whitespace().collect();
        fields.len() == 10 && (fields[1] != "00" || fields[9] == "lo" || wireless(fields[9]))
    })
}

#[cfg(any(test, target_os = "linux"))]
fn linux_route(routes: &str, wireless: impl Fn(&str) -> bool) -> bool {
    let mut found = false;
    for line in routes.lines() {
        let mut fields = line.split_whitespace();
        let Some(name) = fields.next() else { continue };
        if fields.next() == Some("00000000") && fields.nth(5) == Some("00000000") {
            if !wireless(name) {
                return false;
            }
            found = true;
        }
    }
    found
}

#[cfg(any(target_os = "macos", windows))]
fn probe(cmd: &mut std::process::Command) -> Option<String> {
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let mut child = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use std::io::Read;
        let mut output = String::new();
        let result = stdout.take(4_194_305).read_to_string(&mut output);
        if matches!(result, Ok(0..=4_194_304)) {
            let _ = send.send(output);
        }
    });
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return receive
                    .recv_timeout(Duration::from_secs(5).saturating_sub(start.elapsed()))
                    .ok()
            }
            Ok(Some(_)) => return None,
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

#[cfg(target_os = "macos")]
pub fn wifi() -> bool {
    fn output(tool: &str, args: &[&str]) -> Option<String> {
        probe(std::process::Command::new(tool).args(args))
    }
    let Some(route) = output("/sbin/route", &["-n", "get", "default"]) else {
        return false;
    };
    let Some(interface) = route
        .lines()
        .find_map(|s| s.trim().strip_prefix("interface: "))
    else {
        return false;
    };
    let Some(v6) = output("/usr/sbin/netstat", &["-rn", "-f", "inet6"]) else {
        return false;
    };
    if v6.lines().any(|line| {
        line.starts_with("default ") && line.split_whitespace().nth(3) != Some(interface)
    }) {
        return false;
    }
    let Some(ports) = output("/usr/sbin/networksetup", &["-listallhardwareports"]) else {
        return false;
    };
    ports.split("\n\n").any(|block| {
        block.lines().any(|s| s == "Hardware Port: Wi-Fi")
            && block
                .lines()
                .any(|s| s.strip_prefix("Device: ") == Some(interface))
    })
}

#[cfg(windows)]
pub fn wifi() -> bool {
    use std::os::windows::process::CommandExt;
    let Some(root) = std::env::var_os("SystemRoot") else {
        return false;
    };
    probe(
        std::process::Command::new(
            std::path::Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
        )
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            r#"
          $ErrorActionPreference = 'Stop'
          $routes = @(Get-NetRoute | Where-Object { $_.DestinationPrefix -in '0.0.0.0/0','::/0' })
          if (!$routes.Count) { exit 1 }
          foreach ($route in $routes) {
            $nic = Get-NetAdapter -InterfaceIndex $route.InterfaceIndex
            if ($nic.InterfaceType -ne 71) { exit 1 }
          }
          exit 0"#,
        ]),
    )
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    #[test]
    fn probe_drains_a_large_table() {
        let table = probe(std::process::Command::new("/usr/bin/seq").arg("50000")).unwrap();
        assert!(table.ends_with("50000\n"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn stalled_probe_returns_without_waiting_for_the_program() {
        let start = std::time::Instant::now();
        assert!(probe(std::process::Command::new("/bin/sleep").arg("30")).is_none());
        assert!(start.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn only_a_known_wireless_default_allows_restricted_lookups() {
        let route = "wlan0 00000000 01010101 0003 0 0 600 00000000 0 0 0";
        let wired = route.replace("wlan0", "eth0");
        let is_wifi = |name: &str| name == "wlan0";
        assert!(linux_route(route, is_wifi));
        assert!(!v6_allowed("0 00 0 00 0 0 0 0 0 eth0", is_wifi));
        assert!(v6_allowed("0 00 0 00 0 0 0 0 0 wlan0", is_wifi));
        assert!(!linux_route("", is_wifi));
        assert!(!linux_route(&wired, is_wifi));
        assert!(!linux_route(&format!("{route}\n{wired}"), is_wifi));
    }
}
