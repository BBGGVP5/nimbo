use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::EnvFilter;

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Clone)]
struct AppLogFactory {
    path: PathBuf,
    write_lock: Arc<Mutex<()>>,
}

struct AppLogWriter {
    path: PathBuf,
    write_lock: Arc<Mutex<()>>,
    buffer: Vec<u8>,
}

impl Write for AppLogWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for AppLogWriter {
    fn drop(&mut self) {
        if self.buffer.is_empty() {
            return;
        }

        let Ok(_guard) = self.write_lock.lock() else {
            return;
        };
        let _ = rotate_if_needed(&self.path);
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = file.write_all(&self.buffer);
            let _ = file.flush();
        }
    }
}

impl<'a> MakeWriter<'a> for AppLogFactory {
    type Writer = AppLogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        AppLogWriter {
            path: self.path.clone(),
            write_lock: Arc::clone(&self.write_lock),
            buffer: Vec::with_capacity(512),
        }
    }
}

pub fn app_log_path() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("NIMBO_DATA_DIR") {
        return Some(PathBuf::from(dir).join("logs").join("nimbo.log"));
    }
    dirs::data_dir().map(|base| base.join("Nimbo").join("logs").join("nimbo.log"))
}

pub fn init() {
    let Some(path) = app_log_path() else {
        eprintln!("failed to resolve Nimbo log directory");
        return;
    };

    if let Some(parent) = path.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            eprintln!("failed to create Nimbo log directory: {error}");
            return;
        }
    }
    let _ = rotate_if_needed(&path);

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            "warn,nimbo_ui=info,nimbo_desktop=info,nimbo_desktop_core=info,nimbo_subscription=info,nimbo_device=info",
        )
    });
    let crash_dir = path.parent().map(Path::to_path_buf);
    let log_file_path = path.clone();
    let factory = AppLogFactory {
        path,
        write_lock: Arc::new(Mutex::new(())),
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_target(true)
        .compact()
        .with_writer(factory)
        .try_init();

    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let report = format!(
            "=== NIMBO PANIC (unix={ts}, thread={thread_name}) ===\n{info}\nBacktrace:\n{bt}\n\n"
        );
        if let Some(dir) = &crash_dir {
            let crash_path = dir.join("crash.log");
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&crash_path)
            {
                let _ = file.write_all(report.as_bytes());
                let _ = file.flush();
            }
        }
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_file_path)
        {
            let _ = file.write_all(report.as_bytes());
            let _ = file.flush();
        }
        tracing::error!(panic = %info, "unhandled panic");
        previous_hook(info);
    }));
}

fn rotate_if_needed(path: &Path) -> io::Result<()> {
    let Ok(metadata) = std::fs::metadata(path) else {
        return Ok(());
    };
    if metadata.len() < MAX_LOG_BYTES {
        return Ok(());
    }

    let rotated = path.with_extension("log.1");
    if rotated.exists() {
        std::fs::remove_file(&rotated)?;
    }
    std::fs::rename(path, rotated)
}
