use std::process::Command;

use chrono::{DateTime, Local, TimeZone};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TimeRange {
    All,
    Last5m,
    Last15m,
    Last1h,
    Last6h,
    Last24h,
    Last7d,
}

impl TimeRange {
    pub const ALL: [TimeRange; 7] = [
        Self::All,
        Self::Last5m,
        Self::Last15m,
        Self::Last1h,
        Self::Last6h,
        Self::Last24h,
        Self::Last7d,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All time",
            Self::Last5m => "Last 5m",
            Self::Last15m => "Last 15m",
            Self::Last1h => "Last 1h",
            Self::Last6h => "Last 6h",
            Self::Last24h => "Last 24h",
            Self::Last7d => "Last 7d",
        }
    }

    pub fn since(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Last5m => Some("-5 min"),
            Self::Last15m => Some("-15 min"),
            Self::Last1h => Some("-1 hour"),
            Self::Last6h => Some("-6 hours"),
            Self::Last24h => Some("-1 day"),
            Self::Last7d => Some("-7 days"),
        }
    }

    pub fn cycle(self, dir: i32) -> Self {
        let len = Self::ALL.len() as i32;
        let idx = Self::ALL.iter().position(|&x| x == self).unwrap_or(0) as i32;
        Self::ALL[(idx + dir).rem_euclid(len) as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Priority {
    All,
    Emerg,
    Alert,
    Crit,
    Err,
    Warning,
    Notice,
    Info,
    Debug,
}

impl Priority {
    pub const ALL: [Priority; 9] = [
        Self::All,
        Self::Emerg,
        Self::Alert,
        Self::Crit,
        Self::Err,
        Self::Warning,
        Self::Notice,
        Self::Info,
        Self::Debug,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Emerg => "emerg",
            Self::Alert => "alert",
            Self::Crit => "crit",
            Self::Err => "err",
            Self::Warning => "warning",
            Self::Notice => "notice",
            Self::Info => "info",
            Self::Debug => "debug",
        }
    }

    pub fn arg(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            other => Some(other.label()),
        }
    }

    pub fn cycle(self, dir: i32) -> Self {
        let len = Self::ALL.len() as i32;
        let idx = Self::ALL.iter().position(|&x| x == self).unwrap_or(0) as i32;
        Self::ALL[(idx + dir).rem_euclid(len) as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    All,
    Kernel,
    User,
}

impl Source {
    pub const ALL: [Source; 3] = [Self::All, Self::Kernel, Self::User];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Kernel => "Kernel",
            Self::User => "User",
        }
    }

    pub fn cycle(self, dir: i32) -> Self {
        let len = Self::ALL.len() as i32;
        let idx = Self::ALL.iter().position(|&x| x == self).unwrap_or(0) as i32;
        Self::ALL[(idx + dir).rem_euclid(len) as usize]
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub time: TimeRange,
    pub priority: Priority,
    pub source: Source,
    pub unit: Option<String>,
    pub boot: Option<String>,
    pub lines: usize,
    pub newest_first: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            time: TimeRange::All,
            priority: Priority::All,
            source: Source::All,
            unit: None,
            boot: None,
            lines: 500,
            newest_first: true,
        }
    }
}

impl Options {
    pub fn args(&self) -> Vec<String> {
        let mut args = vec![
            "--no-pager".to_string(),
            "-o".to_string(),
            "json".to_string(),
            "-n".to_string(),
            self.lines.to_string(),
        ];
        if let Some(since) = self.time.since() {
            args.push("--since".to_string());
            args.push(since.to_string());
        }
        if let Some(priority) = self.priority.arg() {
            args.push("-p".to_string());
            args.push(priority.to_string());
        }
        match self.source {
            Source::All => {}
            Source::Kernel => args.push("-k".to_string()),
            Source::User => args.push("--user".to_string()),
        }
        if let Some(unit) = &self.unit {
            args.push("-u".to_string());
            args.push(unit.clone());
        }
        if let Some(boot) = &self.boot {
            args.push("-b".to_string());
            args.push(boot.clone());
        }
        if self.newest_first {
            args.push("-r".to_string());
        }
        args
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub timestamp: Option<DateTime<Local>>,
    pub raw_timestamp: String,
    pub level: u8,
    pub source: String,
    pub message: String,
    pub fields: Vec<(String, String)>,
    pub search_text: String,
}

pub struct FetchResult {
    pub entries: Vec<Entry>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boot {
    pub arg: String,
    pub label: String,
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(items) => {
            let bytes: Option<Vec<u8>> = items
                .iter()
                .map(|item| item.as_u64().and_then(|n| u8::try_from(n).ok()))
                .collect();
            match bytes {
                Some(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                None => items
                    .iter()
                    .map(value_to_string)
                    .collect::<Vec<_>>()
                    .join(" "),
            }
        }
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub fn parse_line(line: &str) -> Option<Entry> {
    let value: Value = serde_json::from_str(line).ok()?;
    let obj = value.as_object()?;
    let get = |key: &str| obj.get(key).map(value_to_string);

    let raw_timestamp = get("__REALTIME_TIMESTAMP").unwrap_or_default();
    let timestamp = raw_timestamp
        .parse::<i64>()
        .ok()
        .and_then(|micros| Local.timestamp_micros(micros).single());

    let level = get("PRIORITY")
        .and_then(|p| p.parse::<u8>().ok())
        .unwrap_or(6)
        .min(7);

    let source = ["_SYSTEMD_UNIT", "SYSLOG_IDENTIFIER", "_COMM", "_TRANSPORT"]
        .iter()
        .find_map(|key| get(key).filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "journal".to_string());

    let message = get("MESSAGE").unwrap_or_default();

    let mut fields: Vec<(String, String)> = obj
        .iter()
        .map(|(key, value)| (key.clone(), value_to_string(value)))
        .collect();
    fields.sort_by(|a, b| a.0.cmp(&b.0));

    let mut search_text = format!("{source} {message}").to_lowercase();
    for (key, value) in &fields {
        search_text.push(' ');
        search_text.push_str(&key.to_lowercase());
        search_text.push(' ');
        search_text.push_str(&value.to_lowercase());
    }

    Some(Entry {
        timestamp,
        raw_timestamp,
        level,
        source,
        message,
        fields,
        search_text,
    })
}

pub fn fetch_entries(opts: &Options) -> FetchResult {
    match Command::new("journalctl").args(opts.args()).output() {
        Err(err) => FetchResult {
            entries: Vec::new(),
            error: Some(format!("Could not run journalctl: {err}")),
        },
        Ok(output) if !output.status.success() => {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let msg = if stderr.is_empty() {
                format!("journalctl exited with {}", output.status)
            } else {
                stderr
            };
            FetchResult {
                entries: Vec::new(),
                error: Some(msg),
            }
        }
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let entries = stdout
                .lines()
                .filter(|line| !line.trim().is_empty())
                .filter_map(parse_line)
                .collect();
            FetchResult {
                entries,
                error: None,
            }
        }
    }
}

pub fn fetch_units() -> Vec<String> {
    let Ok(output) = Command::new("journalctl")
        .args(["--no-pager", "-F", "_SYSTEMD_UNIT"])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let mut units: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    units.sort();
    units.dedup();
    units
}

pub fn parse_boot_lines(output: &str) -> Vec<Boot> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let idx = parts.next()?;
            if idx == "IDX" {
                return None;
            }
            let _boot_id = parts.next()?;
            let rest = parts.collect::<Vec<_>>().join(" ");
            Some(Boot {
                arg: idx.to_string(),
                label: format!("{idx:>4}  {rest}"),
            })
        })
        .collect()
}

pub fn fetch_boots() -> Vec<Boot> {
    let Ok(output) = Command::new("journalctl")
        .args(["--no-pager", "--list-boots"])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    parse_boot_lines(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_args_use_json_limit_and_reverse() {
        let args = Options::default().args();
        assert!(args.windows(2).any(|w| w == ["-o", "json"]));
        assert!(args.windows(2).any(|w| w == ["-n", "500"]));
        assert!(args.contains(&"-r".to_string()));
        assert!(!args.contains(&"--since".to_string()));
        assert!(!args.contains(&"-p".to_string()));
    }

    #[test]
    fn filter_args_are_built() {
        let opts = Options {
            time: TimeRange::Last1h,
            priority: Priority::Err,
            source: Source::Kernel,
            unit: Some("sshd.service".to_string()),
            boot: Some("-1".to_string()),
            lines: 1000,
            newest_first: false,
        };
        let args = opts.args();
        assert!(args.windows(2).any(|w| w == ["--since", "-1 hour"]));
        assert!(args.windows(2).any(|w| w == ["-p", "err"]));
        assert!(args.contains(&"-k".to_string()));
        assert!(args.windows(2).any(|w| w == ["-u", "sshd.service"]));
        assert!(args.windows(2).any(|w| w == ["-b", "-1"]));
        assert!(!args.contains(&"-r".to_string()));
    }

    #[test]
    fn parses_journal_json_line() {
        let line = r#"{"__REALTIME_TIMESTAMP":"1765931000000000","PRIORITY":"3","_SYSTEMD_UNIT":"sshd.service","MESSAGE":"Failed password for root","_PID":"1234"}"#;
        let entry = parse_line(line).unwrap();
        assert_eq!(entry.level, 3);
        assert_eq!(entry.source, "sshd.service");
        assert_eq!(entry.message, "Failed password for root");
        assert!(entry.timestamp.is_some());
        assert!(entry.search_text.contains("failed password"));
        assert!(entry.fields.iter().any(|(k, v)| k == "_PID" && v == "1234"));
    }

    #[test]
    fn decodes_byte_array_message() {
        let line = r#"{"PRIORITY":"6","SYSLOG_IDENTIFIER":"app","MESSAGE":[72,105]}"#;
        let entry = parse_line(line).unwrap();
        assert_eq!(entry.message, "Hi");
        assert_eq!(entry.source, "app");
    }

    #[test]
    fn parses_boot_list() {
        let output = "IDX BOOT ID                          FIRST ENTRY                 LAST ENTRY\n\
                      -1  abcdef1234 Fri 2026-11-13 10:00:00 WIB Fri 2026-11-13 11:00:00 WIB\n\
                       0  fedcba5678 Sat 2026-11-14 09:00:00 WIB Sat 2026-11-14 10:00:00 WIB\n";
        let boots = parse_boot_lines(output);
        assert_eq!(boots.len(), 2);
        assert_eq!(boots[0].arg, "-1");
        assert!(boots[0].label.contains("2026-11-13"));
        assert_eq!(boots[1].arg, "0");
    }
}
