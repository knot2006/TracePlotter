//! Trace state and native session documents; painting has no role in applying samples.

use super::*;
use crate::logic::{Settings, Stats, stats};
use serde_json::{Value, json};
use std::collections::VecDeque;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Config {
    pub session_id: String,
    pub host: String,
    pub protocol: String,
    pub port: u16,
    pub interval_ms: u64,
    pub timeout_ms: u64,
    pub packet_size: u16,
    pub alert_latency_ms: u64,
    pub alert_loss_pct: u64,
    pub alert_seconds: u64,
    pub paused: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            session_id: String::new(),
            host: String::new(),
            protocol: "icmp".into(),
            port: 0,
            interval_ms: 1000,
            timeout_ms: 1000,
            packet_size: 84,
            alert_latency_ms: 0,
            alert_loss_pct: 0,
            alert_seconds: 30,
            paused: false,
        }
    }
}
impl Config {
    pub fn new(host: String, s: &Settings) -> Self {
        Self {
            session_id: uuid::Uuid::new_v4().to_string(),
            host: host.trim().to_lowercase(),
            protocol: s.protocol.clone(),
            port: match s.protocol.as_str() {
                "tcp" => 443,
                "udp" => 33434,
                _ => 0,
            },
            interval_ms: s.interval_ms,
            timeout_ms: s.timeout_ms,
            packet_size: s.packet_size,
            alert_latency_ms: s.alert_latency_ms,
            alert_loss_pct: s.alert_loss_pct,
            alert_seconds: s.alert_seconds,
            paused: false,
        }
    }
    pub fn validate(&mut self) -> Result<(), String> {
        self.host = self.host.trim().to_lowercase();
        if self.host.is_empty() {
            return Err("a target needs a host".into());
        }
        if self.session_id.is_empty()
            || file_safe(&self.session_id) != self.session_id
            || [".", ".."].contains(&self.session_id.as_str())
        {
            return Err("invalid session id".into());
        }
        if !["icmp", "winicmp", "udp", "tcp"].contains(&self.protocol.as_str()) {
            return Err(format!("unknown protocol {}", self.protocol));
        }
        self.interval_ms = self.interval_ms.clamp(100, 60000);
        self.timeout_ms = self.timeout_ms.clamp(100, 10000);
        self.packet_size = self.packet_size.clamp(48, 1024);
        self.alert_seconds = self.alert_seconds.clamp(1, 3600);
        self.alert_latency_ms = self.alert_latency_ms.min(60000);
        self.alert_loss_pct = self.alert_loss_pct.min(100);
        Ok(())
    }
    pub fn probe(&self, with_history: bool) -> ProbeConfig {
        ProbeConfig {
            cancel: None,
            session: self.session_id.clone(),
            host: self.host.clone(),
            protocol: self.protocol.clone(),
            port: self.port,
            interval_ms: self.interval_ms,
            timeout_ms: self.timeout_ms,
            packet_size: self.packet_size,
            with_history,
        }
    }
}

/// Optional hop-table columns with the detailed statistics added in 0.1.13.
pub(super) const EXTRA_COLUMNS: [&str; 4] = ["median", "p95", "p99", "lossBurst"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum GraphStyle {
    Straight,
    Dots,
    #[default]
    #[serde(other)]
    Steps,
}

impl GraphStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Steps => "Steps",
            Self::Straight => "Straight",
            Self::Dots => "Dots",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum TraceLayout {
    Stacked,
    Split,
    #[default]
    #[serde(other)]
    Table,
}

impl TraceLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::Table => "Table",
            Self::Stacked => "Stacked all hops",
            Self::Split => "Split",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Session {
    pub version: u32,
    pub theme: Theme,
    /// How much of the desktop shows through Glass's panels, from 0 to 0.7.
    pub transparency: f32,
    /// Dark keeps a lighter frost independently of Glass's transparency.
    pub dark_transparency: f32,
    pub settings: Settings,
    pub targets: Vec<Config>,
    pub active: String,
    pub hidden_columns: Vec<String>,
    pub column_order: Vec<String>,
    pub column_widths: BTreeMap<String, f32>,
    pub table_height: Option<f32>,
    pub span: f64,
    pub compare: Vec<String>,
    pub check_updates: bool,
    pub mcp: bool,
    /// Sessions saved before the detailed columns existed get them hidden once.
    #[serde(default)]
    pub extra_columns_added: bool,
    /// Whether the latency graph marks route changes, alerts and recoveries.
    pub show_events: bool,
    pub graph_style: GraphStyle,
    pub trace_layout: TraceLayout,
    pub spark_span: Option<f64>,
    pub show_round_trip: bool,
    pub stacked_meta_width: Option<f32>,
}
impl Default for Session {
    fn default() -> Self {
        let mut settings = Settings::default();
        if cfg!(any(windows, target_os = "linux")) {
            settings.protocol = "winicmp".into();
        }
        Self {
            version: 1,
            theme: Theme::default(),
            transparency: 0.45,
            dark_transparency: 0.15,
            settings,
            targets: Vec::new(),
            active: "summary".into(),
            hidden_columns: std::iter::once("mos")
                .chain(EXTRA_COLUMNS)
                .map(String::from)
                .collect(),
            column_order: vec![],
            column_widths: BTreeMap::new(),
            table_height: None,
            span: 600.0,
            compare: vec![],
            check_updates: true,
            mcp: false,
            extra_columns_added: true,
            show_events: false,
            graph_style: GraphStyle::default(),
            trace_layout: TraceLayout::default(),
            spark_span: None,
            show_round_trip: false,
            stacked_meta_width: None,
        }
    }
}
impl Session {
    pub fn load() -> Result<Self, String> {
        Self::load_in(data_dir())
    }
    fn load_in(dir: &Path) -> Result<Self, String> {
        let path = dir.join("native-state.json");
        let state = match fs::read_to_string(&path) {
            Ok(text) => Self::decode(&text)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if let Some(state) = migration::load(dir)? {
                    state.save_in(dir)?;
                    state
                } else {
                    Self::default()
                }
            }
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        migration::remove(dir);
        Ok(state)
    }
    pub fn decode(text: &str) -> Result<Self, String> {
        let mut state: Self =
            serde_json::from_str(text).map_err(|e| format!("invalid native session: {e}"))?;
        if state.version != 1 {
            return Err(format!(
                "unsupported native session version {}",
                state.version
            ));
        }
        let mut ids = HashSet::new();
        for target in &mut state.targets {
            target.validate()?;
            if !ids.insert(target.session_id.clone()) {
                return Err("duplicate session id".into());
            }
        }
        state.settings = crate::logic::clean_settings(
            &serde_json::to_value(&state.settings).map_err(|e| e.to_string())?,
            cfg!(any(windows, target_os = "linux")),
        );
        if !state.span.is_finite() || state.span < 0.0 {
            return Err("invalid time span".into());
        }
        if let Some(s) = state.spark_span
            && (!s.is_finite() || s < 0.0)
        {
            state.spark_span = None;
        }
        if let Some(w) = state.stacked_meta_width
            && (!w.is_finite() || w <= 0.0)
        {
            state.stacked_meta_width = None;
        }
        if !state.extra_columns_added {
            for column in EXTRA_COLUMNS {
                if !state.hidden_columns.iter().any(|c| c == column) {
                    state.hidden_columns.push(column.into());
                }
            }
            state.extra_columns_added = true;
        }
        Ok(state)
    }
    pub fn save(&self) -> Result<(), String> {
        self.save_in(data_dir())
    }
    fn save_in(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join("native-state.json");
        let mut stored = self.clone();
        if stored.active == "settings" {
            stored.active = stored
                .targets
                .first()
                .map_or_else(|| "summary".into(), |t| t.session_id.clone());
        }
        let bytes = serde_json::to_vec_pretty(&stored).map_err(|e| e.to_string())?;
        // Validate before replacing a good session, including values changed by the UI.
        Self::decode(std::str::from_utf8(&bytes).map_err(|e| e.to_string())?)?;
        if path.exists() {
            fs::copy(&path, path.with_extension("json.bak"))
                .map_err(|e| format!("cannot back up session: {e}"))?;
        }
        atomic_write(&path, &bytes)
    }
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let temp = path.with_extension("json.new");
    let mut file = fs::File::create(&temp).map_err(|e| e.to_string())?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    #[cfg(not(windows))]
    fs::rename(&temp, path).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
        };
        let from: Vec<u16> = temp.as_os_str().encode_wide().chain([0]).collect();
        let to: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: both paths are valid, zero-terminated UTF-16 buffers for this call.
        if unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    Ok(())
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Hop {
    pub ttl: u8,
    pub addr: Option<IpAddr>,
    pub name: Option<String>,
    pub times: Vec<f64>,
    pub rtts: Vec<Option<f64>>,
}
impl Hop {
    fn record(&mut self, t: f64, rtt: Option<f64>, max: usize) {
        self.times.push(t);
        self.rtts.push(rtt);
        if self.times.len() >= max + 1000 {
            let count = self.times.len() - max;
            self.times.drain(..count);
            self.rtts.drain(..count);
        }
    }
    pub fn bounds(&self, from: f64, to: f64) -> std::ops::Range<usize> {
        self.times.partition_point(|t| *t < from)..self.times.partition_point(|t| *t <= to)
    }
    pub fn stats(&self, from: f64, to: f64) -> Stats {
        stats(&self.rtts[self.bounds(from, to)])
    }
}

#[derive(Clone)]
pub(super) struct Trace {
    pub config: Config,
    pub paused: bool,
    pub addr: Option<IpAddr>,
    pub run: Option<u32>,
    pub generation: u64,
    pub cancel: Option<Arc<AtomicBool>>,
    pub loaded: bool,
    pub error: Option<String>,
    pub hops: Vec<Hop>,
    pub target: Hop,
    pub path_length: u8,
    pub path_end: u8,
    lengths: VecDeque<(u8, bool)>,
    pub events: Vec<Value>,
    route_notified: f64,
    pub alerting: bool,
    pub disk_start: Option<u64>,
}
impl Trace {
    pub fn new(config: Config) -> Self {
        Self {
            paused: config.paused,
            config,
            addr: None,
            run: None,
            generation: 0,
            cancel: None,
            loaded: false,
            error: None,
            hops: vec![],
            target: Hop::default(),
            path_length: 0,
            path_end: 0,
            lengths: VecDeque::new(),
            events: vec![],
            route_notified: 0.0,
            alerting: false,
            disk_start: None,
        }
    }
    pub fn restore(&mut self, replay: Self) {
        self.hops = replay.hops;
        self.target = replay.target;
        self.path_length = replay.path_length;
        self.path_end = replay.path_end;
        self.lengths = replay.lengths;
        self.events = replay.events;
        self.disk_start = replay.disk_start;
        self.loaded = true;
    }
    pub fn period(&self, span: f64) -> (f64, f64) {
        let to = self.target.times.last().copied().unwrap_or(0.0);
        let held = self.target.times.first().copied().unwrap_or(0.0);
        let from = if span > 0.0 {
            to - span
        } else {
            self.disk_start
                .map_or(held, |t| held.min(t as f64 / 1000.0))
        };
        (from, to)
    }
    pub fn apply(&mut self, sample: Sample, live: bool) -> Vec<Value> {
        self.disk_start.get_or_insert(sample.t);
        let t = sample.t as f64 / 1000.0;
        let mut changes = vec![];
        let last = sample.hops.last();
        if let Some(last) = last.filter(|h| h.rtt.is_some()) {
            if self.path_length != 0 && last.ttl != self.path_length {
                changes.push(json!({"t":t,"kind":"length","from":self.path_length,"to":last.ttl}));
            }
            self.path_length = last.ttl;
            self.target.ttl = last.ttl;
        }
        if sample.hops.iter().any(|h| h.rtt.is_some()) {
            self.lengths.push_back((
                sample.hops.iter().map(|h| h.ttl).max().unwrap_or(0),
                last.is_some_and(|h| h.rtt.is_some()),
            ));
            if self.lengths.len() > 10 {
                self.lengths.pop_front();
            }
            let settled =
                self.lengths.len() >= 2 && self.lengths.iter().rev().take(2).all(|(_, r)| *r);
            self.path_end = self
                .lengths
                .iter()
                .rev()
                .take(if settled { 2 } else { 10 })
                .map(|(n, _)| *n)
                .max()
                .unwrap_or(0);
        }
        let max = history_rounds(self.config.interval_ms);
        self.target.record(t, last.and_then(|h| h.rtt), max);
        for probe in sample.hops {
            if probe.ttl == 0 {
                continue;
            }
            while self.hops.len() < usize::from(probe.ttl) {
                self.hops.push(Hop {
                    ttl: (self.hops.len() + 1) as u8,
                    ..Hop::default()
                });
            }
            let hop = &mut self.hops[usize::from(probe.ttl) - 1];
            if let Some(addr) = probe.addr.filter(|a| Some(*a) != hop.addr) {
                if let Some(old) = hop.addr {
                    changes.push(json!({"t":t,"kind":"hop","ttl":hop.ttl,"from":old,"to":addr}));
                }
                hop.addr = Some(addr);
                hop.name = None;
            }
            hop.record(t, probe.rtt, max);
        }
        if live {
            self.error = None;
            self.check_alert(t, &mut changes);
        }
        for e in &changes {
            self.events.push(e.clone());
        }
        if self.events.len() > 500 {
            self.events.drain(..self.events.len() - 500);
        }
        changes
    }
    fn check_alert(&mut self, t: f64, changes: &mut Vec<Value>) {
        let probes = crate::logic::alert_probes(self.config.alert_seconds, self.config.interval_ms);
        let s = stats(&self.target.rtts[self.target.rtts.len().saturating_sub(probes)..]);
        let alert = crate::logic::breaches(
            &self.target.rtts,
            probes,
            self.config.alert_latency_ms as f64,
            self.config.alert_loss_pct as f64,
        );
        if alert == self.alerting {
            return;
        }
        self.alerting = alert;
        let text = if alert {
            format!(
                "Last {} probes: {}, {:.0}% loss",
                s.sent,
                s.avg
                    .map_or_else(|| "no replies".into(), |v| format!("{v:.1} ms average")),
                s.loss_pct
            )
        } else {
            "Back within alert thresholds".into()
        };
        changes.push(json!({"t":t,"kind":if alert {"alert"} else {"recover"},"text":text}));
    }
    pub fn notification(&mut self, changes: &[Value]) -> Option<String> {
        if let Some(e) = changes.iter().find(|e| e["kind"] == "alert") {
            return e["text"].as_str().map(str::to_owned);
        }
        let routes: Vec<_> = changes
            .iter()
            .filter(|e| e["kind"] == "hop" || e["kind"] == "length")
            .collect();
        let e = *routes.first()?;
        let t = e["t"].as_f64()?;
        if t - self.route_notified < 60.0 {
            return None;
        }
        self.route_notified = t;
        let mut text = if e["kind"] == "hop" {
            format!(
                "Hop {} changed: {} → {}",
                e["ttl"],
                e["from"].as_str().unwrap_or_default(),
                e["to"].as_str().unwrap_or_default()
            )
        } else {
            format!("Path length changed: {} → {} hops", e["from"], e["to"])
        };
        if routes.len() > 1 {
            text.push_str(&format!(" (+{} more)", routes.len() - 1));
        }
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn graph_styles_survive_saving_and_old_sessions_keep_steps() {
        assert_eq!(
            Session::decode(r#"{"version":1}"#).unwrap().graph_style,
            GraphStyle::Steps
        );
        assert_eq!(
            Session::decode(r#"{"graphStyle":"future"}"#)
                .unwrap()
                .graph_style,
            GraphStyle::Steps
        );
        let dir = tempfile::tempdir().unwrap();
        for style in [GraphStyle::Steps, GraphStyle::Straight, GraphStyle::Dots] {
            let session = Session {
                graph_style: style,
                ..Session::default()
            };
            session.save_in(dir.path()).unwrap();
            assert_eq!(Session::load_in(dir.path()).unwrap().graph_style, style);
        }
    }

    #[test]
    fn native_theme_survives_session_roundtrip_and_defaults_for_older_sessions() {
        let older = Session::decode(r#"{"version":1}"#).unwrap();
        assert_eq!(older.theme, Theme::Dark);
        assert_eq!(older.transparency, 0.45);
        assert_eq!(older.dark_transparency, 0.15);
        let ink = Session::decode(r#"{"version":1,"theme":"ink"}"#).unwrap();
        assert_eq!(ink.theme, Theme::Dark);
        let glass = Session::decode(r#"{"version":1,"theme":"glass"}"#).unwrap();
        assert_eq!(glass.theme, Theme::Glass);
        assert_eq!(
            Session::decode(r#"{"version":1,"theme":"future"}"#)
                .unwrap()
                .theme,
            Theme::Dark
        );
        let session = Session {
            theme: Theme::Dark,
            transparency: 0.0,
            dark_transparency: 0.2,
            ..Session::default()
        };
        let saved = serde_json::to_string(&session).unwrap();
        assert!(saved.contains(r#""theme":"dark""#));
        let back = Session::decode(&saved).unwrap();
        assert_eq!((back.theme, back.transparency), (Theme::Dark, 0.0));
        assert_eq!(back.dark_transparency, 0.2);
        let removed =
            Session::decode(r#"{"version":1,"theme":"glassNew","transparency":0.3}"#).unwrap();
        assert_eq!((removed.theme, removed.transparency), (Theme::Dark, 0.3));
    }
    #[test]
    fn sessions_from_before_the_detailed_columns_get_them_hidden_once() {
        let old = Session::decode(r#"{"version":1,"hiddenColumns":["name"]}"#).unwrap();
        assert!(old.extra_columns_added);
        for column in EXTRA_COLUMNS {
            assert!(old.hidden_columns.iter().any(|c| c == column));
        }
        let mut shown = old.clone();
        shown.hidden_columns.retain(|c| c != "median");
        let again = Session::decode(&serde_json::to_string(&shown).unwrap()).unwrap();
        assert!(!again.hidden_columns.iter().any(|c| c == "median"));
    }
    fn sample(t: u64, rtts: &[Option<f64>]) -> Sample {
        Sample {
            t,
            hops: rtts
                .iter()
                .enumerate()
                .map(|(i, rtt)| HopSample {
                    ttl: (i + 1) as u8,
                    addr: rtt.map(|_| "192.0.2.1".parse().unwrap()),
                    rtt: *rtt,
                })
                .collect(),
        }
    }
    #[test]
    fn route_shortening_needs_two_completed_rounds() {
        let mut trace = Trace::new(Config::default());
        trace.apply(sample(1000, &[Some(1.0), Some(2.0), Some(3.0)]), false);
        trace.apply(sample(2000, &[Some(1.0), Some(2.0)]), false);
        assert_eq!(trace.path_end, 3);
        trace.apply(sample(3000, &[Some(1.0), Some(2.0)]), false);
        assert_eq!(trace.path_end, 2);
        assert_eq!(trace.target.rtts, vec![Some(3.0), Some(2.0), Some(2.0)]);
    }
    #[test]
    fn replay_does_not_raise_alerts_but_live_samples_do() {
        let mut trace = Trace::new(Config {
            alert_loss_pct: 50,
            alert_seconds: 1,
            ..Config::default()
        });
        assert!(trace.apply(sample(1000, &[None]), false).is_empty());
        assert!(!trace.alerting);
        let changes = trace.apply(sample(2000, &[None]), true);
        assert_eq!(changes[0]["kind"], "alert");
        assert!(trace.alerting);
        assert_eq!(
            trace
                .apply(sample(3000, &[Some(1.0)]), true)
                .last()
                .unwrap()["kind"],
            "recover"
        );
    }
    #[test]
    fn duplicate_hosts_keep_distinct_session_ids() {
        let a = Config::new("example.com".into(), &Settings::default());
        let b = Config::new("example.com".into(), &Settings::default());
        assert_ne!(a.session_id, b.session_id);
    }
    #[test]
    fn invalid_session_is_not_reset_silently() {
        assert!(Session::decode("broken").is_err());
        assert!(Session::decode(r#"{"version":99}"#).is_err());
        assert!(
            Session::decode(r#"{"targets":[{"sessionId":"..","host":"example.com"}]}"#).is_err()
        );
    }
    #[test]
    fn session_writes_keep_a_backup_and_reject_bad_replacements() {
        let dir =
            std::env::temp_dir().join(format!("traceplotter-session-{}", uuid::Uuid::new_v4()));
        let mut state = Session::default();
        state.save_in(&dir).unwrap();
        let path = dir.join("native-state.json");
        let first = fs::read(&path).unwrap();
        state.span = 3600.0;
        state.save_in(&dir).unwrap();
        assert_eq!(fs::read(path.with_extension("json.bak")).unwrap(), first);
        let good = fs::read(&path).unwrap();
        state.span = f64::NAN;
        assert!(state.save_in(&dir).is_err());
        assert_eq!(fs::read(&path).unwrap(), good);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn startup_imports_sqlite_once_including_pending_wal_writes() {
        let dir = tempfile::tempdir().unwrap();
        let storage = dir.path().join("webview/localstorage");
        fs::create_dir_all(&storage).unwrap();
        let path = storage.join("tauri_localhost_0.localstorage");
        let database = rusqlite::Connection::open(&path).unwrap();
        database.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE ItemTable (key TEXT UNIQUE, value BLOB NOT NULL);").unwrap();
        let source = r#"[{"sessionId":"original-id","host":"example.com","paused":true}]"#;
        let encoded: Vec<u8> = source.encode_utf16().flat_map(u16::to_le_bytes).collect();
        database
            .execute(
                "INSERT INTO ItemTable VALUES (?1, ?2)",
                rusqlite::params!["traceplotter.session", encoded],
            )
            .unwrap();
        let before = fs::read(&path).unwrap();
        let wal = path.with_file_name("tauri_localhost_0.localstorage-wal");
        let before_wal = fs::read(&wal).unwrap();
        let history = dir.path().join("history/original-id");
        fs::create_dir_all(&history).unwrap();
        fs::write(history.join("1.jsonl"), "kept history").unwrap();

        let imported = migration::load(dir.path()).unwrap().unwrap();
        assert_eq!(imported.targets[0].session_id, "original-id");
        assert!(imported.targets[0].paused);
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(fs::read(&wal).unwrap(), before_wal);
        drop(database);

        let state = Session::load_in(dir.path()).unwrap();
        assert_eq!(state.targets[0].session_id, "original-id");
        assert!(state.targets[0].paused);
        assert!(dir.path().join("native-state.json").exists());
        assert!(!dir.path().join("webview").exists());
        assert_eq!(
            fs::read_to_string(history.join("1.jsonl")).unwrap(),
            "kept history"
        );

        let dummy_storage = dir.path().join("webview/localstorage");
        fs::create_dir_all(&dummy_storage).unwrap();
        fs::write(dummy_storage.join("marker"), "leftover").unwrap();
        assert_eq!(
            Session::load_in(dir.path()).unwrap().targets[0].session_id,
            "original-id"
        );
        assert!(!dir.path().join("webview").exists());

        fs::write(dir.path().join("native-state.json"), "broken").unwrap();
        let webview = dir.path().join("webview");
        fs::create_dir_all(&webview).unwrap();
        fs::write(webview.join("marker"), "kept").unwrap();
        assert!(Session::load_in(dir.path()).is_err());
        assert!(webview.exists());
    }

    #[test]
    fn corrupt_browser_session_is_not_saved_as_an_empty_session() {
        let dir = tempfile::tempdir().unwrap();
        let storage = dir.path().join("webview/localstorage");
        fs::create_dir_all(&storage).unwrap();
        let database =
            rusqlite::Connection::open(storage.join("tauri_localhost_0.localstorage")).unwrap();
        database.execute_batch("CREATE TABLE ItemTable (key TEXT UNIQUE, value BLOB NOT NULL); INSERT INTO ItemTable VALUES ('traceplotter.session', 'broken');").unwrap();
        assert!(Session::load_in(dir.path()).is_err());
        assert!(!dir.path().join("native-state.json").exists());
        assert!(dir.path().join("webview").exists());
    }

    #[test]
    fn existing_native_session_removes_leftover_webview_folder() {
        let dir = tempfile::tempdir().unwrap();
        Session::default().save_in(dir.path()).unwrap();
        let profile = dir.path().join("webview/EBWebView/Default");
        fs::create_dir_all(&profile).unwrap();
        fs::write(profile.join("Preferences"), "{}").unwrap();

        Session::load_in(dir.path()).unwrap();
        assert!(dir.path().join("native-state.json").exists());
        assert!(!dir.path().join("webview").exists());
    }

    #[test]
    fn a_new_trace_remembers_its_first_recorded_sample_for_older_history() {
        let mut trace = Trace::new(Config::default());
        trace.apply(sample(1000, &[Some(10.0)]), true);
        trace.apply(sample(2000, &[Some(12.0)]), true);
        assert_eq!(trace.disk_start, Some(1000));
        assert_eq!(trace.period(0.0), (1.0, 2.0));
    }

    #[test]
    fn session_decodes_trace_layout_with_default_and_round_trip() {
        let legacy = Session::decode(r#"{"version":1}"#).unwrap();
        assert_eq!(legacy.trace_layout, TraceLayout::Table);

        for layout in [TraceLayout::Table, TraceLayout::Stacked, TraceLayout::Split] {
            let session = Session {
                trace_layout: layout,
                spark_span: Some(60.0),
                ..Session::default()
            };
            let encoded = serde_json::to_string(&session).unwrap();
            let decoded = Session::decode(&encoded).unwrap();
            assert_eq!(decoded.trace_layout, layout);
            assert_eq!(decoded.spark_span, Some(60.0));
        }

        assert_eq!(legacy.spark_span, None);
        assert!(!legacy.show_round_trip);
        let follow = Session {
            spark_span: Some(0.0),
            show_round_trip: true,
            ..Session::default()
        };
        let decoded_follow = Session::decode(&serde_json::to_string(&follow).unwrap()).unwrap();
        assert_eq!(decoded_follow.spark_span, Some(0.0));
        assert!(decoded_follow.show_round_trip);
        let invalid = Session::decode(r#"{"version":1,"sparkSpan":-5.0}"#).unwrap();
        assert_eq!(invalid.spark_span, None);
    }
}
