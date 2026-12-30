//! Adapter for the Windows x64 build of upstream winws2.

use sha2::{Digest, Sha256};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::Duration;

use crate::commands;
use crate::dpi_bypass::YT_DISCORD_DOMAINS;
use crate::state::AppState;

mod telegram;
pub(crate) use telegram::TelegramProxy;

const REVISION: &str = "12ca9245f2bac518ad412268e1387698f12e89d5";
const SHA256: &str = "4f6da3edf39760a0bf90682bc27d2724b1f67a17a9c0428dd1a496e1486cb498";
const FILES: &[&str] = &[
    "winws2.exe",
    "WinDivert.dll",
    "WinDivert64.sys",
    "cygwin1.dll",
    "lua/zapret-lib.lua",
    "lua/zapret-antidpi.lua",
];
const STRATEGIES: &[&str] = &["multisplit:pos=1,midsld", "multidisorder:pos=1,midsld"];

fn install_dir() -> Result<PathBuf, String> {
    Ok(commands::nimbo_data_dir()?.join("zapret2").join(REVISION))
}

fn installed_at(dir: &Path) -> bool {
    FILES.iter().all(|file| dir.join(file).is_file())
}

pub fn installed() -> bool {
    install_dir().is_ok_and(|dir| installed_at(&dir))
}

pub async fn install() -> Result<PathBuf, String> {
    let dest = install_dir()?;
    if installed_at(&dest) {
        return Ok(dest.join("winws2.exe"));
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|error| error.to_string())?;
    let archive = client
        .get(format!(
            "https://codeload.github.com/bol-van/zapret-win-bundle/zip/{REVISION}"
        ))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| error.to_string())?
        .bytes()
        .await
        .map_err(|error| error.to_string())?;
    if format!("{:x}", Sha256::digest(&archive)) != SHA256 {
        return Err("Zapret 2 archive SHA-256 mismatch".into());
    }

    tokio::task::spawn_blocking(move || {
        let stage = dest.with_extension(uuid::Uuid::new_v4().simple().to_string());
        let result = (|| -> anyhow::Result<()> {
            std::fs::create_dir_all(stage.join("lua"))?;
            let mut zip = zip::ZipArchive::new(Cursor::new(archive))?;
            for name in FILES {
                let entry = format!("zapret-win-bundle-{REVISION}/zapret-winws/{name}");
                let mut file = zip.by_name(&entry)?;
                let mut output = std::fs::File::create(stage.join(name))?;
                std::io::copy(&mut file, &mut output)?;
            }
            match std::fs::rename(&stage, &dest) {
                Ok(()) => Ok(()),
                Err(_) if installed_at(&dest) => Ok(()),
                Err(error) => Err(error.into()),
            }
        })();
        let _ = std::fs::remove_dir_all(&stage);
        result
            .map(|()| dest.join("winws2.exe"))
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

struct Trial(Option<Child>, Option<TelegramProxy>);

impl Drop for Trial {
    fn drop(&mut self) {
        drop(self.1.take());
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Trial {
    async fn start(directory: &Path, strategy: &str, with_telegram: bool) -> Result<Self, String> {
        let exe = directory.join("winws2.exe");
        let mut command = commands::hidden_output_path_command(&exe);
        let hosts = YT_DISCORD_DOMAINS.join(",").replace("domain:", "");
        command.current_dir(directory);
        if with_telegram {
            // Telegram's native transport need not have TLS SNI. Match its DCs
            // by address and split only the initial data packet at a byte offset.
            command.arg(format!("--wf-tcp-out={}", telegram::PORTS));
        } else {
            command.arg("--wf-tcp-out=443");
        }
        command.args([
            "--lua-init=@lua/zapret-lib.lua",
            "--lua-init=@lua/zapret-antidpi.lua",
        ]);
        if with_telegram {
            command
                .arg(format!("--filter-tcp={}", telegram::PORTS))
                .arg(format!("--ipset-ip={}", telegram::NETWORKS))
                .arg("--out-range=-d1")
                .arg(format!(
                    "--lua-desync={}",
                    strategy.trim_end_matches(",midsld")
                ))
                .arg("--new");
        }
        command
            .args([
                "--filter-tcp=443",
                "--filter-l7=tls",
                "--payload=tls_client_hello",
                "--out-range=-d10",
            ])
            .arg(format!("--hostlist-domains={hosts}"))
            .arg(format!("--lua-desync={strategy}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut trial = Self(
            Some(command.spawn().map_err(|error| {
                if error.raw_os_error() == Some(740) {
                    "ZAPRET2_ADMIN_REQUIRED".to_owned()
                } else {
                    format!("winws2.exe: {error}")
                }
            })?),
            None,
        );
        tokio::time::sleep(Duration::from_millis(350)).await;
        if !trial.running() {
            return Err(
                "winws2.exe stopped during startup. Check WinDivert and administrator privileges."
                    .into(),
            );
        }
        if with_telegram {
            trial.1 = Some(TelegramProxy::start().await?);
        }
        Ok(trial)
    }

    fn running(&mut self) -> bool {
        self.0
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    fn activate(mut self, state: &AppState, selected: &'static str) -> Result<(), String> {
        state.transaction(|snapshot| {
            if snapshot.connected {
                return Err("ZAPRET2_DISCONNECT_VPN".into());
            }
            snapshot.preferences.bypass_yt_discord = true;
            Ok(())
        })?;
        state.runtime(|runtime| {
            runtime.bypass_child = self.0.take();
            runtime.telegram_proxy = self.1.take();
            runtime.bypass_active = true;
            runtime.zapret2_strategy = Some(selected);
        });
        Ok(())
    }
}

#[cfg(test)]
async fn telegram_probe(port: u16) -> bool {
    let Ok(proxy) = reqwest::Proxy::https(format!("socks5h://127.0.0.1:{port}")) else {
        return false;
    };
    let Ok(client) = reqwest::Client::builder()
        .proxy(proxy)
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return false;
    };
    client
        .get("https://web.telegram.org/")
        .send()
        .await
        .is_ok_and(|r| r.status().is_success() || r.status().is_redirection())
}

pub async fn start(state: &AppState, id: &str) -> Result<(), String> {
    let dir = install_dir()?;
    if !installed_at(&dir) {
        return Err("ZAPRET2_NOT_INSTALLED".into());
    }
    let auto = id == "zapret2_auto";
    let with_telegram = state.read(|snapshot| snapshot.preferences.zapret2_telegram);
    if state.read(|snapshot| snapshot.connected) {
        return Err("ZAPRET2_DISCONNECT_VPN".into());
    }
    let plugin = state.read(|s| s.preferences.service_checks.active());
    state.runtime(|r| r.checks_report = None);
    super::dpi_bypass::stop_standalone_bypass(state)?;
    state.transaction(|snapshot| {
        snapshot.preferences.bypass_yt_discord = false;
        Ok(())
    })?;

    let candidates: &[&str] = match id {
        "zapret2_split" => &STRATEGIES[..1],
        "zapret2_disorder" => &STRATEGIES[1..],
        _ => STRATEGIES,
    };
    if !auto {
        let trial = Trial::start(&dir, candidates[0], with_telegram).await?;
        return trial.activate(state, candidates[0]);
    }

    use crate::service_checks::{Report, ResultRow, check};
    let mut report = Report {
        plugin: plugin.name.clone(),
        ..Report::default()
    };
    let mut last_error = None;
    // Run one process at a time. Drop the first trial (and its local proxy)
    // before comparing the second, so it cannot affect those measurements.
    let mut current = None;
    for (i, &candidate) in candidates.iter().enumerate() {
        if state.read(|s| s.connected) {
            return Err("ZAPRET2_DISCONNECT_VPN".into());
        }
        match Trial::start(&dir, candidate, with_telegram).await {
            Ok(mut trial) => {
                let mut row = check(&plugin, with_telegram, candidate).await;
                row.available &= trial.running();
                report.rows.push(row);
                if i + 1 == candidates.len() {
                    current = Some((candidate, trial));
                }
            }
            Err(e) => {
                last_error = Some(e);
                report.rows.push(ResultRow {
                    strategy: candidate,
                    checks: vec![],
                    available: false,
                });
            }
        }
        state.runtime(|r| r.checks_report = Some(report.clone()));
    }
    let mut eligible: Vec<_> = report
        .rows
        .iter()
        .filter_map(|row| row.rank().map(|rank| (rank, row.strategy)))
        .collect();
    eligible.sort_by_key(|r| r.0);
    for (_, winner) in eligible {
        if state.read(|s| s.connected) {
            return Err("ZAPRET2_DISCONNECT_VPN".into());
        }
        let restarting = current.as_ref().is_none_or(|(name, _)| *name != winner);
        let mut trial = match current.take() {
            Some((name, trial)) if name == winner => trial,
            other => {
                drop(other);
                match Trial::start(&dir, winner, with_telegram).await {
                    Ok(trial) => trial,
                    Err(e) => {
                        last_error = Some(e);
                        report.failed_restarts.push(winner);
                        state.runtime(|r| r.checks_report = Some(report.clone()));
                        continue;
                    }
                }
            }
        };
        // Measurements describe the original process. Confirm a fresh instance
        // before making it active, then try the next qualified strategy on error.
        let confirmed = if restarting {
            let probe = crate::service_checks::Plugin {
                rounds: 1,
                ..plugin.clone()
            };
            check(&probe, with_telegram, winner).await.rank().is_some()
        } else {
            true
        };
        if !confirmed || !trial.running() || trial.1.as_ref().is_some_and(|p| !p.running()) {
            report.failed_restarts.push(winner);
            state.runtime(|r| r.checks_report = Some(report.clone()));
            continue;
        }
        trial.activate(state, winner)?;
        report.selected = Some(winner);
        state.runtime(|r| r.checks_report = Some(report));
        return Ok(());
    }
    if report.rows.iter().all(|row| !row.available) {
        if let Some(message) = last_error {
            return Err(message);
        }
    }
    Err(if with_telegram {
        "ZAPRET2_TELEGRAM_NO_MATCH"
    } else {
        "ZAPRET2_AUTO_NO_MATCH"
    }
    .into())
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires internet access to Telegram Web"]
async fn telegram_socks_https_probe() {
    let _proxy = TelegramProxy::start().await.unwrap();
    assert!(telegram_probe(crate::dpi_bypass::TELEGRAM_PROXY_PORT).await);
}
