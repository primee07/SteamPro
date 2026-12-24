use std::fs::OpenOptions;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

fn log_path() -> std::path::PathBuf {
    crate::store::data_dir().join("logs").join("steambro.log")
}

fn timestamp() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = secs / 86400;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let mut y = 1970i64;
    let mut d = days as i64;
    loop {
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let year_len = if leap { 366 } else { 365 };
        if d < year_len {
            break;
        }
        d -= year_len;
        y += 1;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let month_lens = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut mo = 1u32;
    for len in month_lens {
        if d < len {
            break;
        }
        d -= len;
        mo += 1;
    }
    format!("{y:04}-{mo:02}-{:02} {h:02}:{m:02}:{s:02}", d + 1)
}

pub struct AddLog {
    label: String,
    lines: Vec<String>,
}

impl AddLog {
    pub fn new(appid: u64) -> Self {
        Self::for_task(format!("add-game, appid={appid}"))
    }

    pub fn for_task(label: impl Into<String>) -> Self {
        let label = label.into();
        let mut l = Self { label, lines: Vec::new() };
        l.step(format!("=== {} start ===", l.label));
        l
    }

    pub fn step(&mut self, msg: impl Into<String>) {
        self.lines.push(msg.into());
    }

    pub fn flush(&mut self) {
        self.step(format!("=== {} end ===", self.label));
        let path = log_path();
        if std::fs::create_dir_all(path.parent().unwrap()).is_err() {
            return;
        }
        let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) else {
            return;
        };
        for line in self.lines.drain(..) {
            let _ = writeln!(f, "[{}] {line}", timestamp());
        }
    }
}

impl Drop for AddLog {
    fn drop(&mut self) {
        if !self.lines.is_empty() {
            self.flush();
        }
    }
}
