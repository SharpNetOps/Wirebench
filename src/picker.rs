use crate::tools::Field;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub struct Item {
    pub label: String,
    pub value: PathBuf,
    pub directory: bool,
}

pub struct Picker {
    pub field: Field,
    pub title: String,
    pub items: Vec<Item>,
    pub index: usize,
}

impl Picker {
    pub fn ports() -> Result<Self, String> {
        let mut items: Vec<_> = serialport::available_ports()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|p| {
                let mut label = p.port_name.clone();
                if crate::access::denied(&p.port_name) {
                    label.push_str("   [permission denied]");
                }
                if let serialport::SerialPortType::UsbPort(info) = p.port_type {
                    label.push_str(&format!(
                        "   USB {:04x}:{:04x}  {}",
                        info.vid,
                        info.pid,
                        info.product.unwrap_or_default()
                    ));
                }
                Item {
                    label,
                    value: p.port_name.into(),
                    directory: false,
                }
            })
            .collect();
        items.sort_by(|a, b| a.value.cmp(&b.value));
        Ok(Self {
            field: Field::Port,
            title: "Serial ports  /  R refresh   E manual".into(),
            items,
            index: 0,
        })
    }

    pub fn files(field: Field, path: &Path) -> Result<Self, String> {
        let dir = path.canonicalize().map_err(|e| e.to_string())?;
        let mut items = Vec::new();
        if field == Field::Project && dir.join("Cargo.toml").is_file() {
            items.push(Item {
                label: "Select this Cargo project".into(),
                value: dir.clone(),
                directory: false,
            });
        }
        if let Some(parent) = dir.parent() {
            items.push(Item {
                label: "../".into(),
                value: parent.into(),
                directory: true,
            });
        }
        let mut entries = Vec::new();
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let path = entry.path();
            let directory = path.is_dir();
            if !directory && (field == Field::Project || !path.is_file()) {
                continue;
            }
            let mut label = entry.file_name().to_string_lossy().into_owned();
            if directory {
                label.push('/');
            }
            entries.push(Item {
                label,
                value: path,
                directory,
            });
        }
        entries.sort_by(|a, b| b.directory.cmp(&a.directory).then(a.label.cmp(&b.label)));
        items.extend(entries);
        Ok(Self {
            field,
            title: dir.display().to_string(),
            items,
            index: 0,
        })
    }

    pub fn binaries(paths: Vec<PathBuf>) -> Self {
        Self {
            field: Field::Elf,
            title: "Choose a Cargo binary".into(),
            index: 0,
            items: paths
                .into_iter()
                .map(|value| Item {
                    label: value.display().to_string(),
                    value,
                    directory: false,
                })
                .collect(),
        }
    }
}
