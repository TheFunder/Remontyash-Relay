use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;

use chrono::Local;
use parking_lot::Mutex;

use crate::win_sys::ProcessJob;
use crate::{LogEntry, LogLevel, ZapretPreset, paths};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_LOG_LINES: usize = 600;

pub type LogBuffer = Arc<Mutex<VecDeque<LogEntry>>>;

pub fn push_log(buf: &LogBuffer, source: &str, level: LogLevel, message: impl Into<String>) {
    let msg = message.into();
    let mut guard = buf.lock();
    if let Some(last) = guard.back_mut() {
        if last.source == source && last.level == level {
            if last.message == msg {
                last.timestamp = Local::now().format("%H:%M:%S").to_string();
                last.message = format!("{msg} (×2)");
                return;
            }
            let prefix = format!("{msg} (×");
            if let Some(rest) = last.message.strip_prefix(&prefix) {
                if let Some(num_str) = rest.strip_suffix(')') {
                    if let Ok(n) = num_str.parse::<u32>() {
                        last.timestamp = Local::now().format("%H:%M:%S").to_string();
                        last.message = format!("{msg} (×{})", n + 1);
                        return;
                    }
                }
            }
        }
    }
    if guard.len() >= MAX_LOG_LINES {
        guard.pop_front();
    }
    guard.push_back(LogEntry {
        timestamp: Local::now().format("%H:%M:%S").to_string(),
        source: source.to_string(),
        level,
        message: msg,
    });
}

pub struct ProcessRunner {
    job: Arc<ProcessJob>,
    citrus: Option<Child>,
    zapret: Option<Child>,
    logs: LogBuffer,
}

impl ProcessRunner {
    pub fn new(job: Arc<ProcessJob>, logs: LogBuffer) -> Self {
        Self {
            job,
            citrus: None,
            zapret: None,
            logs,
        }
    }

    pub fn is_citrus_running(&mut self) -> bool {
        if let Some(child) = self.citrus.as_mut() {
            match child.try_wait() {
                Ok(None) => return true,
                Ok(Some(_)) | Err(_) => {
                    self.citrus = None;
                }
            }
        }
        false
    }

    pub fn is_zapret_running(&mut self) -> bool {
        if let Some(child) = self.zapret.as_mut() {
            match child.try_wait() {
                Ok(None) => return true,
                Ok(Some(_)) | Err(_) => {
                    self.zapret = None;
                }
            }
        }
        false
    }

    pub fn start_citrus(&mut self, config_file: &Path) -> Result<(), String> {
        self.stop_citrus();
        let exe = paths::citrus_exe();
        let core_dir = paths::core_dir();
        if !exe.is_file() {
            let msg = format!("Ядро не найдено: {}", exe.to_string_lossy());
            push_log(&self.logs, "citrus", LogLevel::Error, &msg);
            return Err(msg);
        }
        if !config_file.is_file() {
            let msg = format!("Файл конфигурации не найден: {}", config_file.display());
            push_log(&self.logs, "citrus", LogLevel::Error, &msg);
            return Err(msg);
        }

        push_log(
            &self.logs,
            "citrus",
            LogLevel::Info,
            format!("Запуск Citrus ({})", config_file.display()),
        );

        let mut cmd = Command::new(&exe);
        cmd.arg("-d")
            .arg(&core_dir)
            .arg("-f")
            .arg(config_file)
            .current_dir(&core_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| {
            let msg = if e.raw_os_error() == Some(740) {
                "Для запуска ядра требуются права администратора (UAC)".to_string()
            } else {
                format!("Не удалось запустить citrus.exe: {e}")
            };
            push_log(&self.logs, "citrus", LogLevel::Error, &msg);
            msg
        })?;

        if let Err(e) = self.job.assign(&child) {
            push_log(&self.logs, "sys", LogLevel::Warn, e);
        }

        if let Some(out) = child.stdout.take() {
            spawn_pipe_reader(out, "citrus", LogLevel::Info, Arc::clone(&self.logs));
        }
        if let Some(err) = child.stderr.take() {
            spawn_pipe_reader(err, "citrus", LogLevel::Warn, Arc::clone(&self.logs));
        }

        push_log(
            &self.logs,
            "citrus",
            LogLevel::Info,
            "Ядро Citrus запущено".to_string(),
        );
        self.citrus = Some(child);
        Ok(())
    }

    pub fn stop_citrus(&mut self) {
        if let Some(mut child) = self.citrus.take() {
            let _ = child.kill();
            let _ = child.wait();
            push_log(&self.logs, "citrus", LogLevel::Info, "Ядро остановлено");
        }
    }

    pub fn start_zapret(&mut self, preset_id: &str, game_filter: bool) -> Result<(), String> {
        self.stop_zapret();
        if !crate::win_sys::is_elevated() {
            return Err("Для запуска Zapret 2.0.0 требуются права администратора (UAC)".to_string());
        }
        let zdir = paths::zapret_dir();
        let winws = find_winws_exe(&zdir).ok_or_else(|| {
            format!("Zapret (winws2.exe/winws.exe) не найден в {}", zdir.display())
        })?;

        let presets = discover_zapret_presets();
        let preset = presets
            .iter()
            .find(|p| p.id == preset_id)
            .or_else(|| presets.first())
            .ok_or_else(|| "Не найден ни один пресет Zapret".to_string())?;

        let content = fs::read_to_string(&preset.file_path)
            .map_err(|e| format!("Ошибка чтения пресета {}: {e}", preset.name))?;
        ensure_zapret_user_lists(&zdir);
        let args = parse_zapret_args(&content, &zdir, game_filter);
        if args.is_empty() {
            return Err(format!("В пресете {} не найдены параметры winws", preset.name));
        }

        let mut cmd = Command::new(&winws);
        cmd.args(&args)
            .current_dir(&zdir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| {
            if e.raw_os_error() == Some(740) {
                "Для запуска Zapret 2.0.0 требуются права администратора (UAC)".to_string()
            } else {
                format!("Не удалось запустить {}: {e}", winws.display())
            }
        })?;

        if let Err(e) = self.job.assign(&child) {
            push_log(&self.logs, "zapret", LogLevel::Warn, e);
        }

        if let Some(out) = child.stdout.take() {
            spawn_pipe_reader(out, "zapret", LogLevel::Info, Arc::clone(&self.logs));
        }
        if let Some(err) = child.stderr.take() {
            spawn_pipe_reader(err, "zapret", LogLevel::Warn, Arc::clone(&self.logs));
        }

        push_log(
            &self.logs,
            "zapret",
            LogLevel::Info,
            format!("Zapret запущен: {}", preset.name),
        );
        self.zapret = Some(child);
        Ok(())
    }

    pub fn stop_zapret(&mut self) {
        if let Some(mut child) = self.zapret.take() {
            let _ = child.kill();
            let _ = child.wait();
            push_log(&self.logs, "zapret", LogLevel::Info, "Zapret остановлен");
        }
    }
}

fn spawn_pipe_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    source: &'static str,
    default_level: LogLevel,
    logs: LogBuffer,
) {
    thread::spawn(move || {
        let br = BufReader::new(reader);
        for line in br.lines().map_while(Result::ok) {
            let clean = line.trim();
            if !clean.is_empty() {
                let lower = clean.to_ascii_lowercase();
                let level = if lower.contains("level=fatal")
                    || lower.contains("level=error")
                    || lower.starts_with("panic:")
                {
                    LogLevel::Error
                } else if lower.contains("level=warn") {
                    LogLevel::Warn
                } else {
                    default_level
                };
                push_log(&logs, source, level, clean);
            }
        }
    });
}

fn find_winws_exe(zdir: &Path) -> Option<PathBuf> {
    for rel in ["bin/winws2.exe", "bin/winws.exe", "exe/winws2.exe", "winws2.exe", "winws.exe"] {
        let p = zdir.join(rel);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Discovers Flowseal Zapret 2.0.0 `.bat` / `.txt` strategy presets in `<exe_dir>/zapret`.
pub fn discover_zapret_presets() -> Vec<ZapretPreset> {
    let zdir = paths::zapret_dir();
    let mut found = Vec::new();

    for dir in [zdir.clone(), zdir.join("presets")] {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !ext.eq_ignore_ascii_case("bat") && !ext.eq_ignore_ascii_case("txt") {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let lower = stem.to_ascii_lowercase();
            if !lower.starts_with("general") {
                continue;
            }
            if found.iter().any(|p: &ZapretPreset| p.id == stem) {
                continue;
            }
            let content = fs::read_to_string(&path).unwrap_or_default();
            let desc = content
                .lines()
                .find_map(|l| l.trim().strip_prefix("# Description:"))
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| format!("Стратегия Flowseal ({stem})"));

            found.push(ZapretPreset {
                id: stem.clone(),
                name: stem,
                description: desc,
                file_path: path.to_string_lossy().to_string(),
            });
        }
    }

    found.sort_by(|a, b| {
        let a_main = a.id.eq_ignore_ascii_case("general");
        let b_main = b.id.eq_ignore_ascii_case("general");
        b_main.cmp(&a_main).then_with(|| a.id.cmp(&b.id))
    });
    found
}

fn ensure_zapret_user_lists(zdir: &Path) {
    let lists_dir = zdir.join("lists");
    let _ = fs::create_dir_all(&lists_dir);
    let stubs = [
        ("ipset-exclude-user.txt", "203.0.113.113/32\n"),
        ("list-general-user.txt", "domain.example.abc\n"),
        ("list-exclude-user.txt", "domain.example.abc\n"),
    ];
    for (file, body) in stubs {
        let p = lists_dir.join(file);
        if !p.is_file() {
            let _ = fs::write(p, body);
        }
    }
}

/// Parses either a Flowseal `.bat` file (finding `winws*.exe` invocation + `^` continuations)
/// or an extracted multi-line CLI flag `.txt` preset into clean `winws` arguments.
pub fn parse_zapret_args(content: &str, zdir: &Path, game_filter: bool) -> Vec<String> {
    let gf_all = if game_filter { "1024-65535" } else { "12" };
    let gf_tcp = if game_filter { "1024-65535" } else { "12" };
    let gf_udp = if game_filter { "1024-65535" } else { "12" };
    let bin_dir = if zdir.join("bin").is_dir() { "bin\\" } else { "exe\\" };
    let lists_dir = if zdir.join("lists").is_dir() { "lists\\" } else { "" };
    let lua_dir = if zdir.join("lua").is_dir() { "lua\\" } else { "" };

    let expand_vars = |s: &str| -> String {
        s.replace("%BIN%", bin_dir)
            .replace("%LISTS%", lists_dir)
            .replace("%LUA%", if lua_dir.is_empty() { "lua\\" } else { lua_dir })
            .replace("%~dp0", "")
            .replace("%GameFilter%", gf_all)
            .replace("%GameFilterTCP%", gf_tcp)
            .replace("%GameFilterUDP%", gf_udp)
            .replace("%YoutubeWSOptions%", "")
            .replace("%YoutubeWSProfile%", "")
    };

    // Case 1: BAT command script with `winws` invocation
    if content.to_ascii_lowercase().contains("winws") {
        let mut joined = Vec::new();
        let mut collecting = false;
        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with("::") || line.to_ascii_lowercase().starts_with("rem ") {
                continue;
            }
            if !collecting {
                if let Some(pos) = find_winws_token(line) {
                    collecting = true;
                    let after = line[pos..].trim_end_matches('^').trim();
                    joined.push(after.to_string());
                    if !line.trim_end().ends_with('^') {
                        break;
                    }
                }
            } else {
                let cont = line.trim_end().ends_with('^');
                joined.push(line.trim_end_matches('^').trim().to_string());
                if !cont {
                    break;
                }
            }
        }
        if !joined.is_empty() {
            let combined = expand_vars(&joined.join(" "));
            return split_shell_tokens(&combined);
        }
    }

    // Case 2: line-by-line flag file
    let mut args = Vec::new();
    for raw in content.lines() {
        let t = raw.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let expanded = expand_vars(t);
        args.extend(split_shell_tokens(&expanded));
    }
    args
}

fn find_winws_token(line: &str) -> Option<usize> {
    let lower = line.to_ascii_lowercase();
    for pat in ["winws2.exe\"", "winws.exe\"", "winws2.exe", "winws.exe"] {
        if let Some(idx) = lower.find(pat) {
            return Some(idx + pat.len());
        }
    }
    None
}

fn split_shell_tokens(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in input.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flowseal_bat_multiline_flags() {
        let sample = r#"
@echo off
start "zapret: general" /min "%BIN%winws2.exe" --wf-tcp=80,443,%GameFilterTCP% ^
--lua-init=@"%LUA%blobs.lua" ^
--wf-udp=443,%GameFilterUDP% ^
--filter-tcp=443 --hostlist="%LISTS%list-general.txt" --new
"#;
        let args = parse_zapret_args(sample, Path::new("."), true);
        assert!(args.iter().any(|a| a == "--wf-tcp=80,443,1024-65535"));
        assert!(args.iter().any(|a| a.contains("blobs.lua") && !a.contains('%')));
        assert!(args.iter().any(|a| a.contains("list-general.txt")));
        assert!(!args.iter().any(|a| a.contains('%')));
    }
}
