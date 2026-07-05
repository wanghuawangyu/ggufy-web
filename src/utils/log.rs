use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing_subscriber::fmt::MakeWriter;

use zip::ZipWriter;
use zip::write::FileOptions;

/// 带大小绕接 + zip 压缩的日志写入器
pub struct RotatingLogWriter {
    inner: Arc<Mutex<Inner>>,
}

struct Inner {
    file: File,
    written: u64,
    max_size: u64,
    base_path: PathBuf,
}

impl RotatingLogWriter {
    /// 创建一个新的日志写入器
    ///
    /// * `base_path` - 日志文件路径（如 `/var/log/ggufy-web.log`）
    /// * `max_size`  - 单个日志文件最大字节数（默认 20MB = 20 * 1024 * 1024）
    pub fn new(base_path: impl Into<PathBuf>, max_size: u64) -> Self {
        let base_path = base_path.into();
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&base_path)
            .expect("Failed to open log file");
        let written = file.metadata().map(|m| m.len()).unwrap_or(0);
        Self {
            inner: Arc::new(Mutex::new(Inner {
                file,
                written,
                max_size,
                base_path,
            })),
        }
    }
}

impl MakeWriter<'_> for RotatingLogWriter {
    type Writer = SharedWriter;

    fn make_writer(&self) -> Self::Writer {
        SharedWriter {
            inner: self.inner.clone(),
        }
    }
}

pub struct SharedWriter {
    inner: Arc<Mutex<Inner>>,
}

impl Write for SharedWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut inner = self.inner.lock().map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::Other, e.to_string())
        })?;
        if inner.written + buf.len() as u64 > inner.max_size {
            inner.rotate()?;
        }
        let n = inner.file.write(buf)?;
        inner.written += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let mut inner = self.inner.lock().map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::Other, e.to_string())
        })?;
        inner.file.flush()
    }
}

impl Inner {
    fn rotate(&mut self) -> std::io::Result<()> {
        // 刷新并关闭当前文件
        self.file.flush()?;
        let old_path = self.base_path.clone();

        // 生成时间戳
        let timestamp = format_timestamp();

        // 构造 zip 文件名：xxx.log-时间字符串.zip
        let stem = old_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let zip_name = format!("{}-{}.zip", stem, timestamp);
        let zip_path = old_path.parent().unwrap_or(Path::new(".")).join(&zip_name);

        // 读取当前日志内容
        let content = fs::read(&old_path)?;

        // 创建 zip 文件
        let zip_file = File::create(&zip_path)?;
        let mut zip = ZipWriter::new(zip_file);
        let options: FileOptions<'_, ()> = FileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(stem.to_string(), options)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        zip.write_all(&content)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        zip.finish()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        // 清空原日志文件
        self.file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&old_path)?;
        self.written = 0;

        Ok(())
    }
}

/// 生成时间戳字符串，格式：YYYYMMDD_HHMMSS
fn format_timestamp() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let total_secs = duration.as_secs();

    // 从 Unix 时间戳计算年月日时分秒
    // 使用简单算法（不考虑闰秒）
    const SECS_PER_DAY: u64 = 86400;
    const DAYS_PER_YEAR: u64 = 365;
    const DAYS_PER_LEAP_YEAR: u64 = 366;

    let days = total_secs / SECS_PER_DAY;
    let day_secs = total_secs % SECS_PER_DAY;
    let hours = day_secs / 3600;
    let minutes = (day_secs % 3600) / 60;
    let seconds = day_secs % 60;

    // 计算年份（从 1970 年开始）
    let mut year = 1970u64;
    let mut remaining_days = days;
    loop {
        let days_in_year = if is_leap_year(year) {
            DAYS_PER_LEAP_YEAR
        } else {
            DAYS_PER_YEAR
        };
        if remaining_days < days_in_year {
            break;
        }
        remaining_days -= days_in_year;
        year += 1;
    }

    // 计算月份和日期
    let month_days = if is_leap_year(year) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };

    let mut month = 1u64;
    let mut day = remaining_days + 1;
    for &md in &month_days {
        if day <= md {
            break;
        }
        day -= md;
        month += 1;
    }

    format!(
        "{:04}{:02}{:02}_{:02}{:02}{:02}",
        year, month, day, hours, minutes, seconds
    )
}

fn is_leap_year(y: u64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timestamp_format() {
        let ts = format_timestamp();
        // 格式应为：20260705_183000 共15个字符
        assert_eq!(ts.len(), 15);
        assert!(ts.contains('_'));
        // 应为纯数字和下划线
        assert!(ts.chars().all(|c| c.is_ascii_digit() || c == '_'));
    }
}
