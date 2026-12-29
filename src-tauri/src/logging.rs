use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;

use crate::error::{Error, Result};

/// Logs to `<data>/logs`, one file per day, keeping a week. `WPM_LOG` overrides the level.
/// The returned guard flushes the log when dropped.
pub fn init(data_dir: &Path) -> Result<WorkerGuard> {
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("wpmanager")
        .filename_suffix("log")
        .max_log_files(7)
        .build(data_dir.join("logs"))
        .map_err(|e| Error::msg(format!("Could not create the log file: {e}")))?;
    let (writer, guard) = tracing_appender::non_blocking(file);
    let filter = EnvFilter::try_from_env("WPM_LOG")
        .unwrap_or_else(|_| EnvFilter::new("warn,wpmanager_lib=info"));
    tracing_subscriber::fmt().with_writer(writer).with_ansi(false).with_env_filter(filter).init();
    Ok(guard)
}
