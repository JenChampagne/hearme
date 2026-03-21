use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

use crate::Result;

#[derive(Debug, Serialize, Deserialize)]
pub struct State {
    pub pid: u32,
    pub started: DateTime<Utc>,
    pub recording_path: PathBuf,
}

impl State {
    pub fn state_path() -> PathBuf {
        let base = dirs::runtime_dir().unwrap_or_else(std::env::temp_dir);
        base.join("hearme").join("state.json")
    }

    pub fn load() -> Result<Option<State>> {
        let path = Self::state_path();
        if !path.exists() {
            return Ok(None);
        }
        let contents = std::fs::read_to_string(&path)?;
        let state: State = serde_json::from_str(&contents)?;
        Ok(Some(state))
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::state_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, json)?;
        Ok(())
    }

    pub fn clear() -> Result<()> {
        let path = Self::state_path();
        if path.exists() {
            std::fs::remove_file(&path)?;
        }
        Ok(())
    }

    pub fn is_stale(&self) -> bool {
        !is_process_alive(self.pid)
    }

    #[cfg(unix)]
    pub fn signal_stop(&self) -> Result<()> {
        let ret = unsafe { libc::kill(self.pid as i32, libc::SIGTERM) };
        if ret == 0 {
            Ok(())
        } else {
            Err(format!("failed to signal PID {}", self.pid).into())
        }
    }

    #[cfg(not(unix))]
    pub fn signal_stop(&self) -> Result<()> {
        Err("signal_stop is not supported on this platform".into())
    }

    pub fn wait_for_exit(&self, timeout: Duration) -> Result<()> {
        let start = std::time::Instant::now();
        while start.elapsed() < timeout {
            if !is_process_alive(self.pid) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(format!("PID {} did not exit within {:?}", self.pid, timeout).into())
    }
}

#[cfg(unix)]
pub fn is_process_alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

#[cfg(not(unix))]
pub fn is_process_alive(_pid: u32) -> bool {
    true
}
