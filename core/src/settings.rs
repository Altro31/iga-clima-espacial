//! Ajustes de la app, guardados en la cola local.
use crate::aggregate::Resolution;
use crate::queue::{Queue, QueueError};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    pub auto_upload: bool,
    pub resolution: Resolution,
    pub watch_dir: Option<String>,
}

impl Settings {
    pub fn load(q: &Queue) -> Self {
        let get = |k: &str| q.setting(k).ok().flatten();
        Self {
            auto_upload: get("auto_upload").map(|v| v == "1").unwrap_or(true),
            resolution: if get("resolution").as_deref() == Some("original") { Resolution::Original } else { Resolution::Hour },
            watch_dir: get("watch_dir").filter(|s| !s.is_empty()),
        }
    }

    pub fn save(&self, q: &Queue) -> Result<(), QueueError> {
        q.set_setting("auto_upload", if self.auto_upload { "1" } else { "0" })?;
        q.set_setting("resolution", if self.resolution == Resolution::Original { "original" } else { "hour" })?;
        q.set_setting("watch_dir", self.watch_dir.as_deref().unwrap_or(""))
    }
}
