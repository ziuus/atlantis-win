//! Local configuration I/O for explicit CLI commands. No OS setting actions.

use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static SAVE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn read(path: &Path) -> io::Result<Value> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(invalid("configuration is not a regular file"));
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(serde_json::json!({}));
        }
        Err(error) => return Err(error),
    }

    let bytes = fs::read(path)?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if !value.is_object() {
        return Err(invalid("configuration must contain a JSON object"));
    }
    Ok(value)
}

pub fn write(path: &Path, value: &Value) -> io::Result<()> {
    if !value.is_object() {
        return Err(invalid("configuration must contain a JSON object"));
    }
    let parent = path
        .parent()
        .ok_or_else(|| invalid("configuration has no parent directory"))?;
    fs::create_dir_all(parent)?;

    // Do not replace a link, directory or other non-regular path.
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(invalid("configuration is not a regular file"));
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;

    for _ in 0..32 {
        let sequence = SAVE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(
            ".config.json.{}.{sequence}.tmp",
            std::process::id()
        ));
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };

        let written = file.write_all(&bytes).and_then(|()| file.sync_all());
        drop(file);
        // The temp file is beside the destination. A failed replace does not
        // truncate the existing configuration; report the failure to the caller.
        let result = written.and_then(|()| fs::rename(&temporary, path));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        return result;
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate configuration temporary file",
    ))
}
