//! DPI bypass for Discord & YouTube (without spending VPN traffic) + Gemini
//! routing rules.
//!
//! Local Xray fragmentation and Windows Zapret strategies share one catalog.
//! - Built-in Xray local DPI fragmentation (`freedom` + `fragment`) that works
//!   out of the box with zero third-party executables.
//! - Windows Zapret (`winws.exe` + WinDivert) when installed under
//!   `%LOCALAPPDATA%\Nimbo\zapret\` or a user-chosen folder.

use std::path::PathBuf;
#[cfg(windows)]
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use nimbo_xray_config::outbound::outbound_direct;
use nimbo_xray_config::routing::Routing;
use nimbo_xray_config::{ConfigBuilder, ProxyPorts};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::commands;
use crate::platform::AppHandle;
use crate::state::AppPreferences;
use crate::state::AppState;

pub const DIRECT_DPI_BYPASS_TAG: &str = "direct-dpi-bypass";

pub const YT_DISCORD_DOMAINS: &[&str] = &[
    "domain:youtube.com",
    "domain:youtu.be",
    "domain:googlevideo.com",
    "domain:ytimg.com",
    "domain:ggpht.com",
    "domain:yt3.ggpht.com",
    "domain:youtubei.googleapis.com",
    "domain:youtube-nocookie.com",
    "domain:discord.com",
    "domain:discordapp.com",
    "domain:discord.gg",
    "domain:discordapp.net",
    "domain:discord.media",
    "domain:discordstatus.com",
    "domain:discord-attachments-uploads-prd.storage.googleapis.com",
];

pub const GEMINI_DOMAINS: &[&str] = &[
    "domain:gemini.google.com",
    "domain:aistudio.google.com",
    "domain:generativelanguage.googleapis.com",
    "domain:alkalimakersuite-pa.clients6.google.com",
    "domain:proactivebackend-pa.googleapis.com",
    "domain:bard.google.com",
    "domain:notebooklm.google.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BypassEngine {
    XrayFragment,
    Zapret,
    Zapret2,
}

#[derive(Debug, Clone, Copy)]
pub struct BypassStrategy {
    pub id: &'static str,
    pub label_ru: &'static str,
    pub label_en: &'static str,
    pub engine: BypassEngine,
    pub packets: &'static str,
    pub length: &'static str,
    pub interval: &'static str,
    pub winws_args: &'static [&'static str],
}

pub const ZAPRET2_SUPPORTED: bool = cfg!(all(windows, target_arch = "x86_64"));
pub const TELEGRAM_PROXY_PORT: u16 = 20818;

pub fn telegram_proxy_link() -> String {
    format!("tg://socks?server=127.0.0.1&port={TELEGRAM_PROXY_PORT}")
}

pub const STRATEGIES: &[BypassStrategy] = &[
    // 5 built-in Xray strategies (no external binaries needed)
    BypassStrategy {
        id: "xray_fragment_tls",
        label_ru: "Встроенный · TLS Hello (100-200)",
        label_en: "Built-in · TLS Hello (100-200)",
        engine: BypassEngine::XrayFragment,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[],
    },
    BypassStrategy {
        id: "xray_fragment_short",
        label_ru: "Встроенный · Короткий TLS (20-50)",
        label_en: "Built-in · Short TLS (20-50)",
        engine: BypassEngine::XrayFragment,
        packets: "tlshello",
        length: "20-50",
        interval: "5-15",
        winws_args: &[],
    },
    BypassStrategy {
        id: "xray_fragment_split13",
        label_ru: "Встроенный · TCP 1-3 + TLS Split",
        label_en: "Built-in · TCP 1-3 + TLS Split",
        engine: BypassEngine::XrayFragment,
        packets: "1-3",
        length: "10-30",
        interval: "5-15",
        winws_args: &[],
    },
    BypassStrategy {
        id: "xray_fragment_aggressive",
        label_ru: "Встроенный · Агрессивный (1-5)",
        label_en: "Built-in · Aggressive (1-5)",
        engine: BypassEngine::XrayFragment,
        packets: "1-5",
        length: "8-20",
        interval: "2-8",
        winws_args: &[],
    },
    BypassStrategy {
        id: "xray_fragment_direct",
        label_ru: "Встроенный · Прямой обход (без фрагм.)",
        label_en: "Built-in · Direct split (no fragment)",
        engine: BypassEngine::XrayFragment,
        packets: "",
        length: "",
        interval: "",
        winws_args: &[],
    },
    // 17 Windows Zapret (winws.exe) strategies (22 total)
    BypassStrategy {
        id: "zapret_general",
        label_ru: "Zapret · General",
        label_en: "Zapret · General",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443,2053,2083,2087,2096,8443",
            "--wf-udp=443,19294-19344,50000-50100",
            "--filter-udp=443",
            "--dpi-desync=fake",
            "--dpi-desync-repeats=6",
            "--new",
            "--filter-tcp=80,443",
            "--dpi-desync=multisplit",
            "--dpi-desync-split-seqovl=652",
            "--dpi-desync-split-pos=2",
        ],
    },
    BypassStrategy {
        id: "zapret_alt",
        label_ru: "Zapret · ALT",
        label_en: "Zapret · ALT",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-udp=443",
            "--dpi-desync=fake",
            "--dpi-desync-repeats=8",
            "--new",
            "--filter-tcp=443",
            "--dpi-desync=fake,fakedsplit",
            "--dpi-desync-repeats=6",
            "--dpi-desync-fooling=ts",
        ],
    },
    BypassStrategy {
        id: "zapret_alt2",
        label_ru: "Zapret · ALT 2",
        label_en: "Zapret · ALT 2",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=multisplit",
            "--dpi-desync-split-seqovl=652",
            "--dpi-desync-split-pos=2",
        ],
    },
    BypassStrategy {
        id: "zapret_alt3",
        label_ru: "Zapret · ALT 3",
        label_en: "Zapret · ALT 3",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake,multisplit",
            "--dpi-desync-split-seqovl=664",
            "--dpi-desync-split-pos=1",
            "--dpi-desync-repeats=6",
        ],
    },
    BypassStrategy {
        id: "zapret_alt4",
        label_ru: "Zapret · ALT 4",
        label_en: "Zapret · ALT 4",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake,multisplit",
            "--dpi-desync-repeats=6",
            "--dpi-desync-fooling=badseq",
        ],
    },
    BypassStrategy {
        id: "zapret_alt5",
        label_ru: "Zapret · ALT 5",
        label_en: "Zapret · ALT 5",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake",
            "--dpi-desync-ttl=5",
            "--dpi-desync-repeats=8",
        ],
    },
    BypassStrategy {
        id: "zapret_alt6",
        label_ru: "Zapret · ALT 6",
        label_en: "Zapret · ALT 6",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=multisplit",
            "--dpi-desync-split-pos=1,sniext+1",
        ],
    },
    BypassStrategy {
        id: "zapret_alt7",
        label_ru: "Zapret · ALT 7",
        label_en: "Zapret · ALT 7",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake,fakeddisorder",
            "--dpi-desync-repeats=6",
            "--dpi-desync-fooling=badseq,md5sig",
        ],
    },
    BypassStrategy {
        id: "zapret_alt8",
        label_ru: "Zapret · ALT 8",
        label_en: "Zapret · ALT 8",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake",
            "--dpi-desync-autottl=2",
            "--dpi-desync-repeats=6",
        ],
    },
    BypassStrategy {
        id: "zapret_alt9",
        label_ru: "Zapret · ALT 9",
        label_en: "Zapret · ALT 9",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake,split2",
            "--dpi-desync-split-pos=3",
            "--dpi-desync-fooling=ts",
        ],
    },
    BypassStrategy {
        id: "zapret_alt10",
        label_ru: "Zapret · ALT 10",
        label_en: "Zapret · ALT 10",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=hostfakesplit",
            "--dpi-desync-repeats=6",
            "--dpi-desync-fooling=ts",
        ],
    },
    BypassStrategy {
        id: "zapret_alt11",
        label_ru: "Zapret · ALT 11",
        label_en: "Zapret · ALT 11",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake,multisplit",
            "--dpi-desync-split-pos=2,midsld",
            "--dpi-desync-fooling=ts",
        ],
    },
    BypassStrategy {
        id: "zapret_fake_tls",
        label_ru: "Zapret · Fake TLS Auto",
        label_en: "Zapret · Fake TLS Auto",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake,multidisorder",
            "--dpi-desync-split-pos=1,midsld",
            "--dpi-desync-repeats=11",
            "--dpi-desync-fooling=badseq",
        ],
    },
    BypassStrategy {
        id: "zapret_fake_tls_alt",
        label_ru: "Zapret · Fake TLS Auto ALT",
        label_en: "Zapret · Fake TLS Auto ALT",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake,multidisorder",
            "--dpi-desync-split-pos=1,midsld",
            "--dpi-desync-repeats=11",
            "--dpi-desync-fooling=ts,badseq",
        ],
    },
    BypassStrategy {
        id: "zapret_fake_tls_alt2",
        label_ru: "Zapret · Fake TLS Auto ALT 2",
        label_en: "Zapret · Fake TLS Auto ALT 2",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake,multisplit",
            "--dpi-desync-split-seqovl=652",
            "--dpi-desync-split-pos=2",
            "--dpi-desync-repeats=8",
        ],
    },
    BypassStrategy {
        id: "zapret_fake_tls_alt3",
        label_ru: "Zapret · Fake TLS Auto ALT 3",
        label_en: "Zapret · Fake TLS Auto ALT 3",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake,fakedsplit",
            "--dpi-desync-repeats=10",
            "--dpi-desync-fooling=badseq",
        ],
    },
    BypassStrategy {
        id: "zapret_simple_fake",
        label_ru: "Zapret · Simple Fake",
        label_en: "Zapret · Simple Fake",
        engine: BypassEngine::Zapret,
        packets: "tlshello",
        length: "100-200",
        interval: "10-20",
        winws_args: &[
            "--wf-tcp=80,443",
            "--wf-udp=443,50000-50100",
            "--filter-tcp=443",
            "--dpi-desync=fake",
            "--dpi-desync-repeats=6",
            "--dpi-desync-fooling=ts",
        ],
    },
    BypassStrategy {
        id: "zapret2_auto",
        label_ru: "Zapret 2 · Автоподбор",
        label_en: "Zapret 2 · Auto",
        engine: BypassEngine::Zapret2,
        packets: "",
        length: "",
        interval: "",
        winws_args: &[],
    },
    BypassStrategy {
        id: "zapret2_split",
        label_ru: "Zapret 2 · Split",
        label_en: "Zapret 2 · Split",
        engine: BypassEngine::Zapret2,
        packets: "",
        length: "",
        interval: "",
        winws_args: &[],
    },
    BypassStrategy {
        id: "zapret2_disorder",
        label_ru: "Zapret 2 · Disorder",
        label_en: "Zapret 2 · Disorder",
        engine: BypassEngine::Zapret2,
        packets: "",
        length: "",
        interval: "",
        winws_args: &[],
    },
];

pub fn strategy_by_id(id: &str) -> &'static BypassStrategy {
    STRATEGIES
        .iter()
        .find(|s| s.id == id.trim())
        .unwrap_or(&STRATEGIES[0])
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BypassStatus {
    pub active: bool,
    pub running_standalone: bool,
    pub zapret_installed: bool,
    pub zapret2_installed: bool,
    pub zapret2_strategy: Option<&'static str>,
    pub telegram_running: bool,
    pub strategy_id: String,
    pub engine: Option<BypassEngine>,
}

type CachedZapretExe = (String, Instant, Option<PathBuf>);
static ZAPRET_EXE_CACHE: OnceLock<Mutex<Option<CachedZapretExe>>> = OnceLock::new();

const ZAPRET_CACHE_TTL: Duration = Duration::from_secs(15);

pub fn invalidate_zapret_cache() {
    if let Some(lock) = ZAPRET_EXE_CACHE.get() {
        *lock.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

pub fn find_zapret_exe(custom_path: &str) -> Option<PathBuf> {
    let trimmed = custom_path.trim();
    let cache = ZAPRET_EXE_CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((cached_key, cached_at, cached_path)) = guard.as_ref() {
            if cached_key == trimmed && cached_at.elapsed() < ZAPRET_CACHE_TTL {
                return cached_path.clone();
            }
        }
    }
    let found = zapret_candidates(trimmed).into_iter().find(|p| p.is_file());
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some((trimmed.to_owned(), Instant::now(), found.clone()));
    found
}

fn zapret_candidates(custom_path: &str) -> Vec<PathBuf> {
    let mut list = Vec::new();
    let trimmed = custom_path.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.is_dir() {
            list.push(p.join("winws.exe"));
            list.push(p.join("bin").join("winws.exe"));
        } else {
            list.push(p);
        }
    }
    if let Ok(data) = commands::nimbo_data_dir() {
        list.push(data.join("zapret").join("winws.exe"));
        list.push(data.join("zapret").join("bin").join("winws.exe"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            list.push(dir.join("zapret").join("winws.exe"));
            list.push(dir.join("resources").join("zapret").join("winws.exe"));
        }
    }
    list
}

fn make_bypass_outbound(strategy: &BypassStrategy) -> Value {
    if strategy.packets.is_empty() {
        json!({
            "tag": DIRECT_DPI_BYPASS_TAG,
            "protocol": "freedom",
            "settings": { "domainStrategy": "AsIs" }
        })
    } else {
        json!({
            "tag": DIRECT_DPI_BYPASS_TAG,
            "protocol": "freedom",
            "settings": {
                "domainStrategy": "AsIs",
                "fragment": {
                    "packets": strategy.packets,
                    "length": strategy.length,
                    "interval": strategy.interval
                }
            }
        })
    }
}

/// Injects Discord & YouTube DPI-bypass routing + Gemini AI routing into any
/// built Xray config JSON. Safe & idempotent.
pub fn apply_runtime_bypass_and_gemini(config: &mut Value, prefs: &AppPreferences) {
    let strategy = strategy_by_id(&prefs.bypass_strategy);
    let inject_bypass = prefs.bypass_yt_discord && strategy.engine != BypassEngine::Zapret2;

    if let Some(outbounds) = config.get_mut("outbounds").and_then(Value::as_array_mut) {
        outbounds.retain(|o| o.get("tag").and_then(Value::as_str) != Some(DIRECT_DPI_BYPASS_TAG));
        if inject_bypass {
            outbounds.push(make_bypass_outbound(strategy));
        }
    }

    let has_proxy = config
        .get("outbounds")
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|o| o.get("tag").and_then(Value::as_str) == Some("proxy"))
        });

    let Some(rules) = config
        .pointer_mut("/routing/rules")
        .and_then(Value::as_array_mut)
    else {
        return;
    };

    rules.retain(|r| {
        let tag = r.get("outboundTag").and_then(Value::as_str);
        if tag == Some(DIRECT_DPI_BYPASS_TAG) {
            return false;
        }
        if tag == Some("proxy")
            && r.get("domain").and_then(Value::as_array).is_some_and(|d| {
                d.first().and_then(Value::as_str) == Some("domain:gemini.google.com")
            })
        {
            return false;
        }
        true
    });

    // Keep rule 0 (api) first; insert Gemini / YT-Discord rules right after api.
    let insert_at = usize::from(!rules.is_empty());

    if inject_bypass {
        rules.insert(
            insert_at,
            json!({
                "type": "field",
                "domain": YT_DISCORD_DOMAINS,
                "outboundTag": DIRECT_DPI_BYPASS_TAG
            }),
        );
    }

    if prefs.gemini_routing_enabled && has_proxy {
        rules.insert(
            insert_at,
            json!({
                "type": "field",
                "domain": GEMINI_DOMAINS,
                "outboundTag": "proxy"
            }),
        );
    }
}

pub fn build_standalone_bypass_xray_config(prefs: &AppPreferences, ports: ProxyPorts) -> Value {
    let strategy = strategy_by_id(&prefs.bypass_strategy);
    let mut cfg = ConfigBuilder::new(ports).build();
    cfg.routing = Routing {
        domain_strategy: "AsIs".into(),
        rules: vec![],
    };
    cfg.outbounds = vec![outbound_direct("direct")];
    let mut val = serde_json::to_value(&cfg).unwrap_or_else(|_| json!({}));
    if let Some(outbounds) = val.get_mut("outbounds").and_then(Value::as_array_mut) {
        outbounds.push(make_bypass_outbound(strategy));
    }
    if let Some(routing) = val.get_mut("routing").and_then(Value::as_object_mut) {
        routing.insert(
            "rules".into(),
            json!([
                {
                    "type": "field",
                    "inboundTag": ["api"],
                    "outboundTag": "api"
                },
                {
                    "type": "field",
                    "domain": YT_DISCORD_DOMAINS,
                    "outboundTag": DIRECT_DPI_BYPASS_TAG
                },
                {
                    "type": "field",
                    "network": "tcp,udp",
                    "outboundTag": "direct"
                }
            ]),
        );
    }
    val
}

pub fn stop_standalone_bypass(state: &AppState) -> Result<(), String> {
    let proxy_snapshot = state.runtime(|r| {
        #[cfg(all(windows, target_arch = "x86_64"))]
        drop(r.telegram_proxy.take());
        if let Some(mut child) = r.bypass_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        r.bypass_active = false;
        r.zapret2_strategy = None;
        r.bypass_proxy_snapshot.take()
    });
    if proxy_snapshot.is_some() {
        commands::restore_system_proxy(proxy_snapshot)?;
    }
    Ok(())
}

pub fn standalone_status(state: &AppState) -> (bool, Option<&'static str>, bool) {
    state.runtime(|r| {
        let running = if let Some(child) = r.bypass_child.as_mut() {
            matches!(child.try_wait(), Ok(None))
        } else {
            false
        };
        #[cfg(all(windows, target_arch = "x86_64"))]
        let telegram = {
            if !running {
                drop(r.telegram_proxy.take());
            }
            r.telegram_proxy
                .as_ref()
                .is_some_and(crate::zapret2::TelegramProxy::running)
        };
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        let telegram = false;
        (running, r.zapret2_strategy.filter(|_| running), telegram)
    })
}

pub fn current_status(state: &AppState) -> BypassStatus {
    let snapshot = state.snapshot();
    let strategy = strategy_by_id(&snapshot.preferences.bypass_strategy);
    let (running_standalone, zapret2_strategy, telegram_running) = standalone_status(state);
    #[cfg(all(windows, target_arch = "x86_64"))]
    let zapret2_installed = crate::zapret2::installed();
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    let zapret2_installed = false;
    BypassStatus {
        active: snapshot.preferences.bypass_yt_discord
            && (strategy.engine != BypassEngine::Zapret2 || zapret2_strategy.is_some()),
        running_standalone,
        zapret_installed: find_zapret_exe(&snapshot.preferences.zapret_path).is_some(),
        zapret2_installed,
        zapret2_strategy,
        telegram_running,
        strategy_id: strategy.id.to_owned(),
        engine: Some(strategy.engine),
    }
}

pub async fn apply_bypass_state(
    app: &AppHandle,
    state: &AppState,
    enable: bool,
) -> Result<BypassStatus, String> {
    static APPLY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _operation = APPLY.lock().await;
    let strategy = strategy_by_id(&state.read(|s| s.preferences.bypass_strategy.clone()));
    if enable && strategy.engine == BypassEngine::Zapret2 {
        #[cfg(all(windows, target_arch = "x86_64"))]
        {
            crate::zapret2::start(state, strategy.id).await?;
            return Ok(current_status(state));
        }
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        return Err("Zapret 2 requires Windows x64".into());
    }

    state.transaction(|s| {
        s.preferences.bypass_yt_discord = enable;
        Ok(())
    })?;

    if !enable {
        stop_standalone_bypass(state)?;
        return Ok(current_status(state));
    }

    let snapshot = state.snapshot();
    let strategy = strategy_by_id(&snapshot.preferences.bypass_strategy);

    // When main VPN is already connected:
    // - Zapret strategies can still run cleanly alongside VPN if installed;
    // - Built-in Xray bypass rule takes effect inside the Xray config automatically.
    if snapshot.connected && strategy.engine == BypassEngine::XrayFragment {
        stop_standalone_bypass(state)?;
        return Ok(current_status(state));
    }

    start_standalone_bypass(app, state, &snapshot.preferences, strategy).await?;
    Ok(current_status(state))
}

async fn start_standalone_bypass(
    app: &AppHandle,
    state: &AppState,
    prefs: &AppPreferences,
    strategy: &BypassStrategy,
) -> Result<(), String> {
    stop_standalone_bypass(state)?;

    match strategy.engine {
        BypassEngine::Zapret2 => unreachable!("Zapret 2 has its own startup path"),
        BypassEngine::Zapret => {
            #[cfg(windows)]
            {
                let Some(exe) = find_zapret_exe(&prefs.zapret_path) else {
                    return Err("ZAPRET_NOT_INSTALLED".into());
                };
                let mut cmd = commands::hidden_output_path_command(&exe);
                if let Some(parent) = exe.parent() {
                    cmd.current_dir(parent);
                }
                cmd.args(strategy.winws_args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                let mut child = cmd
                    .spawn()
                    .map_err(|e| format!("Не удалось запустить winws.exe: {e}"))?;
                std::thread::sleep(std::time::Duration::from_millis(250));
                if let Ok(Some(status)) = child.try_wait() {
                    return Err(format!(
                        "winws.exe завершился сразу ({status}). Запустите Nimbo от имени администратора для WinDivert."
                    ));
                }
                state.runtime(|r| {
                    r.bypass_child = Some(child);
                    r.bypass_active = true;
                });
                Ok(())
            }
            #[cfg(not(windows))]
            {
                let _ = prefs;
                Err("Zapret winws.exe поддерживается только на Windows".into())
            }
        }
        BypassEngine::XrayFragment => {
            let xray_path = commands::ensure_xray_binary(app).await?;
            let ports = ProxyPorts::default();
            let config = build_standalone_bypass_xray_config(prefs, ports);
            let config_path = commands::nimbo_data_dir()?
                .join("runtime")
                .join("bypass-xray.json");
            if let Some(parent) = config_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Не удалось создать runtime папку: {e}"))?;
            }
            let text = serde_json::to_string_pretty(&config)
                .map_err(|e| format!("Не удалось сериализовать конфиг обхода: {e}"))?;
            std::fs::write(&config_path, text)
                .map_err(|e| format!("Не удалось записать конфиг обхода: {e}"))?;

            let child = commands::spawn_xray(&xray_path, &config_path)?;
            #[cfg(windows)]
            let proxy_snapshot = commands::apply_system_proxy(ports)?;
            #[cfg(not(windows))]
            let proxy_snapshot = None;
            state.runtime(|r| {
                r.bypass_child = Some(child);
                r.bypass_proxy_snapshot = proxy_snapshot;
                r.bypass_active = true;
            });
            Ok(())
        }
    }
}

pub async fn download_zapret2() -> Result<PathBuf, String> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    return crate::zapret2::install().await;
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    Err("Zapret 2 requires Windows x64".into())
}

/// Downloads the latest official `Flowseal/zapret-discord-youtube` archive into
/// `%LOCALAPPDATA%\Nimbo\zapret` when requested explicitly by the user.
pub async fn download_official_zapret(state: &AppState) -> Result<PathBuf, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("Nimbo/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let release_bytes = client
        .get("https://api.github.com/repos/Flowseal/zapret-discord-youtube/releases/latest")
        .send()
        .await
        .map_err(|e| format!("Не удалось получить релиз Zapret: {e}"))?
        .error_for_status()
        .map_err(|e| format!("GitHub API ошибка: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения ответа GitHub API: {e}"))?;
    let release: Value = serde_json::from_slice(&release_bytes)
        .map_err(|e| format!("Неверный ответ GitHub API: {e}"))?;

    let asset_url = release
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|assets| {
            assets.iter().find_map(|a| {
                let name = a.get("name")?.as_str()?;
                if name.ends_with(".zip") {
                    a.get("browser_download_url")?.as_str().map(str::to_owned)
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| "В последнем релизе Zapret не найден .zip архив".to_owned())?;

    let bytes = client
        .get(&asset_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки Zapret: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Ошибка загрузки Zapret: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения архива Zapret: {e}"))?;

    let target_dir = commands::nimbo_data_dir()?.join("zapret");
    std::fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Не удалось создать папку Zapret: {e}"))?;

    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| format!("Не удалось открыть архив Zapret: {e}"))?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = file.enclosed_name() else {
            continue;
        };
        let out_path = target_dir.join(rel);
        if file.is_dir() {
            let _ = std::fs::create_dir_all(&out_path);
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut file, &mut out).map_err(|e| e.to_string())?;
        }
    }

    invalidate_zapret_cache();
    let exe = find_zapret_exe(target_dir.to_string_lossy().as_ref())
        .ok_or_else(|| "winws.exe не найден после распаковки Zapret".to_owned())?;
    let exe_dir = exe.parent().unwrap_or(&target_dir).to_path_buf();
    state.transaction(|s| {
        s.preferences.zapret_path = exe_dir.to_string_lossy().into_owned();
        Ok(())
    })?;
    Ok(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_unique_strategies() {
        let ids: std::collections::HashSet<&str> = STRATEGIES.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), STRATEGIES.len());
    }

    #[test]
    fn standalone_zapret2_does_not_create_direct_rules_inside_the_vpn() {
        let prefs = AppPreferences {
            bypass_strategy: "zapret2_auto".into(),
            bypass_yt_discord: true,
            ..AppPreferences::default()
        };
        let mut config = json!({
            "outbounds": [{"tag": "proxy"}],
            "routing": {"rules": [{"outboundTag": "proxy"}]}
        });
        let original = config.clone();
        apply_runtime_bypass_and_gemini(&mut config, &prefs);
        assert_eq!(config, original);
    }

    #[test]
    fn standalone_xray_config_routes_yt_discord_via_fragment_and_rest_direct() {
        let prefs = AppPreferences::default();
        let cfg = build_standalone_bypass_xray_config(&prefs, ProxyPorts::default());
        let outbounds = cfg["outbounds"].as_array().unwrap();
        assert!(outbounds.iter().any(|o| o["tag"] == DIRECT_DPI_BYPASS_TAG
            && o["settings"]["fragment"]["packets"] == "tlshello"));
        let rules = cfg["routing"]["rules"].as_array().unwrap();
        assert_eq!(rules[1]["outboundTag"], DIRECT_DPI_BYPASS_TAG);
        assert_eq!(rules[2]["outboundTag"], "direct");
    }

    #[test]
    fn apply_runtime_injects_gemini_and_yt_discord_idempotently() {
        let prefs = AppPreferences {
            bypass_yt_discord: true,
            gemini_routing_enabled: true,
            ..Default::default()
        };
        let mut cfg = json!({
            "outbounds": [
                {"tag": "proxy", "protocol": "vless"},
                {"tag": "direct", "protocol": "freedom"}
            ],
            "routing": {
                "domainStrategy": "IPIfNonMatch",
                "rules": [
                    {"type": "field", "inboundTag": ["api"], "outboundTag": "api"}
                ]
            }
        });
        apply_runtime_bypass_and_gemini(&mut cfg, &prefs);
        apply_runtime_bypass_and_gemini(&mut cfg, &prefs);
        let rules = cfg["routing"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 3);
        let bypass_count = cfg["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["tag"] == DIRECT_DPI_BYPASS_TAG)
            .count();
        assert_eq!(bypass_count, 1);
    }
}
