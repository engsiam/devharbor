//! DevHarbor desktop shell — thin Tauri commands over devharbor-core.
//! By Md. Shohrab Hossain / INFINISOFT TECHNOLOGY

use devharbor_core::{EnvEntry, PathEntry, PortEntry, ProcessEntry};
use std::path::{Path, PathBuf};

#[tauri::command]
fn get_ports() -> Result<Vec<PortEntry>, String> {
    devharbor_core::listening_ports()
}

#[tauri::command]
fn get_processes() -> Vec<ProcessEntry> {
    devharbor_core::processes()
}

#[tauri::command]
fn kill(pid: u32) -> Result<String, String> {
    devharbor_core::kill_process(pid)
}

#[tauri::command]
fn read_env_file(path: String) -> Result<Vec<EnvEntry>, String> {
    devharbor_core::read_env(Path::new(&path))
}

#[tauri::command]
fn write_env_file(path: String, edits: Vec<(String, String)>) -> Result<String, String> {
    devharbor_core::write_env(Path::new(&path), &edits)
        .map(|b| b.to_string_lossy().into_owned())
}

#[tauri::command]
fn get_path_entries() -> Vec<PathEntry> {
    devharbor_core::path_entries()
}

#[tauri::command]
fn open_terminal(dir: String) -> Result<(), String> {
    devharbor_core::open_terminal(&PathBuf::from(dir))
}

#[tauri::command]
fn home_dir() -> String {
    std::env::home_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_ports,
            get_processes,
            kill,
            read_env_file,
            write_env_file,
            get_path_entries,
            open_terminal,
            home_dir
        ])
        .run(tauri::generate_context!())
        .expect("error while running DevHarbor");
}
