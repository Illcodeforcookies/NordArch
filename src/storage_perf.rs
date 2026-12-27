use super::storage_write::StorageError;
use crate::schema::PerfReport;
use std::path::Path;

pub fn load_perf_report(project_root: &Path) -> Result<Option<PerfReport>, StorageError> {
    let path = project_root.join(".nordarch").join("perf.json");
    if !path.is_file() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| {
        StorageError::new(format!(
            "Kunde inte läsa perf.json ({}): {e}",
            path.display()
        ))
    })?;
    let report = PerfReport::from_json_str(&raw)
        .map_err(|e| StorageError::new(format!("{}: {e}", path.display())))?;
    Ok(Some(report))
}
