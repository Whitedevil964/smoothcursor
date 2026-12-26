use std::process::Command;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Update this with your GitHub "owner/repo" once created (e.g. "zaid/smooth-cursor")
pub const GITHUB_REPO: &str = "Whitedevil964/smoothcursor";

#[derive(Clone, Debug)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available { tag: String, url: String },
    Error(String),
}

fn parse_version(tag: &str) -> (u32, u32, u32) {
    let clean = tag.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

/// Checks GitHub Releases API using Windows built-in PowerShell (zero extra crates!).
/// Runs synchronously — call from a background thread.
pub fn check_latest_release() -> UpdateStatus {
    if GITHUB_REPO.starts_with("YOUR_USERNAME/") {
        return UpdateStatus::Error("Set GITHUB_REPO in src/updater.rs first".to_string());
    }

    let api_url = format!("https://api.github.com/repos/{}/releases/latest", GITHUB_REPO);
    let script = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         $r = Invoke-RestMethod -Uri '{}' -Headers @{{'User-Agent'='smooth-cursor'}} -TimeoutSec 10; \
         $exe = ($r.assets | Where-Object {{ $_.name -like '*.exe' }} | Select-Object -First 1).browser_download_url; \
         Write-Output ($r.tag_name + '|' + $exe)",
        api_url
    );

    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .output();

    match out {
        Ok(res) if res.status.success() => {
            let text = String::from_utf8_lossy(&res.stdout).trim().to_string();
            let mut split = text.splitn(2, '|');
            let tag = split.next().unwrap_or("").trim().to_string();
            let url = split.next().unwrap_or("").trim().to_string();
            if tag.is_empty() {
                return UpdateStatus::Error("No releases found yet".to_string());
            }
            if parse_version(&tag) > parse_version(APP_VERSION) {
                UpdateStatus::Available { tag, url }
            } else {
                UpdateStatus::UpToDate
            }
        }
        Ok(_) => UpdateStatus::Error("GitHub check failed (offline or no release)".to_string()),
        Err(e) => UpdateStatus::Error(format!("Update check error: {}", e)),
    }
}

/// Downloads the latest exe and schedules a clean self-swap + relaunch via a temp batch script.
pub fn download_and_install(download_url: &str) -> Result<(), String> {
    let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_dir = exe_path.parent().ok_or("Invalid exe path")?;
    let new_exe = exe_dir.join("smooth-cursor.new.exe");
    let bat_path = exe_dir.join("update-smooth-cursor.bat");

    let dl_script = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing",
        download_url,
        new_exe.display()
    );
    let status = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &dl_script])
        .status()
        .map_err(|e| e.to_string())?;

    if !status.success() {
        return Err("Download failed".to_string());
    }

    let bat = format!(
        "@echo off\r\ntimeout /t 2 /nobreak >nul\r\nmove /Y \"{}\" \"{}\"\r\nstart \"\" \"{}\"\r\ndel \"%~f0\"\r\n",
        new_exe.display(),
        exe_path.display(),
        exe_path.display()
    );
    std::fs::write(&bat_path, bat).map_err(|e| e.to_string())?;
    Command::new("cmd")
        .args(["/C", &bat_path.to_string_lossy()])
        .spawn()
        .map_err(|e| e.to_string())?;

    Ok(())
}
