//  Copyright 2022 Google LLC
//
//  Licensed under the Apache License, Version 2.0 (the "License");
//  you may not use this file except in compliance with the License.
//  You may obtain a copy of the License at
//
//      https://www.apache.org/licenses/LICENSE-2.0
//
//  Unless required by applicable law or agreed to in writing, software
//  distributed under the License is distributed on an "AS IS" BASIS,
//  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//  See the License for the specific language governing permissions and
//  limitations under the License.

#![warn(clippy::all)]

//! Keeps one saved game: in a file on the desktop, and in the browser's storage on the web.

#[cfg(not(target_arch = "wasm32"))]
mod backend {
    use std::path::PathBuf;
    use std::{env, fs, io};

    fn path() -> io::Result<PathBuf> {
        let var = |name| {
            env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let folder = if cfg!(windows) {
            var("APPDATA")
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|home| home.join("Library/Application Support"))
        } else {
            var("XDG_DATA_HOME").or_else(|| var("HOME").map(|home| home.join(".local/share")))
        };
        let folder = folder.ok_or_else(|| io::Error::other("no home folder"))?;
        Ok(folder.join("miner").join("save.txt"))
    }

    pub fn read() -> Option<String> {
        fs::read_to_string(path().ok()?).ok()
    }

    pub fn write(text: &str) -> Result<(), String> {
        let write = || {
            let path = path()?;
            fs::create_dir_all(path.with_file_name(""))?;
            // Never leave half a file behind.
            let new = path.with_extension("new");
            fs::write(&new, text)?;
            fs::rename(new, path)
        };
        write().map_err(|e| e.to_string())
    }

    pub fn delete() {
        if let Ok(path) = path() {
            // It is fine if there wasn't one.
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod backend {
    const KEY: &str = "miner-save";

    fn storage() -> Option<web_sys::Storage> {
        // Browsers can be set up to refuse this.
        web_sys::window()?.local_storage().ok()?
    }

    pub fn read() -> Option<String> {
        storage()?.get_item(KEY).ok()?
    }

    pub fn write(text: &str) -> Result<(), String> {
        storage()
            .ok_or("no browser storage")?
            .set_item(KEY, text)
            .map_err(|e| format!("{e:?}"))
    }

    pub fn delete() {
        if let Some(storage) = storage() {
            let _ = storage.remove_item(KEY);
        }
    }
}

pub use backend::*;
