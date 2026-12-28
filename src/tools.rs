//! Tool catalogue and command builders. Keep device-specific details out of the UI.
use object::{Architecture, Object, ObjectKind, ObjectSection, ObjectSegment};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Build,
    Inspect,
    Flash,
    Monitor,
    Info,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Project,
    Target,
    Profile,
    Elf,
    Port,
    Baud,
    Action,
    Send,
}

pub struct Spec {
    pub name: &'static str,
    pub hint: &'static str,
    pub action: &'static str,
    pub fields: &'static [Field],
    pub lesson: &'static str,
}

impl Tool {
    pub const ALL: [Self; 5] = [
        Self::Build,
        Self::Inspect,
        Self::Flash,
        Self::Monitor,
        Self::Info,
    ];

    pub fn spec(self) -> Spec {
        use Field::*;
        match self {
            Self::Build => Spec {
                name: "Build firmware",
                hint: "Compile a Rust project with Cargo.",
                action: "Build project",
                fields: &[Project, Target, Profile, Action],
                lesson: "Cargo reads Cargo.toml and compiles your Rust code. Use an existing ESP project with a board-specific linker script. Leave Target empty to use its .cargo/config.toml. Without a configured target, Cargo builds for this computer. Release optimizes the code. A successful build selects the executable for inspection.",
            },
            Self::Inspect => Spec {
                name: "Inspect ELF",
                hint: "Explore a compiled executable offline.",
                action: "Inspect file",
                fields: &[Elf, Action],
                lesson: "ELF is a container for executable code, data and metadata. Rust binaries often have no filename extension. The entry address is where execution starts. .text contains instructions, .rodata holds constants, .data holds initialized variables and .bss reserves zeroed memory. File size includes debug information and differs from flash usage.",
            },
            Self::Flash => Spec {
                name: "Flash ESP",
                hint: "Write an ELF to a connected Espressif chip.",
                action: "Review flash",
                fields: &[Elf, Port, Baud, Action],
                lesson: "Check that the firmware was built for your exact board. espflash reads the ELF and prepares the device image. You do not need a raw flash offset. Review the file and port before writing. Keep the device connected until the operation finishes.",
            },
            Self::Monitor => Spec {
                name: "Serial monitor",
                hint: "Read device output and send lines over UART.",
                action: "Open monitor",
                fields: &[Port, Baud, Action],
                lesson: "Set the baud rate to match your firmware. The monitor uses 8 data bits, no parity and 1 stop bit. Enter sends a line ending in LF. Stop the monitor before using another tool on this port. Opening a port may reset some boards.",
            },
            Self::Info => Spec {
                name: "Board info",
                hint: "Identify the connected ESP before flashing.",
                action: "Read board info",
                fields: &[Port, Baud, Action],
                lesson: "espflash queries the chip, flash capacity and other board information. It may reset the board. Use this information to choose a matching Rust target and project configuration. A USB adapter name alone cannot identify your chip.",
            },
        }
    }
}

impl Field {
    pub fn name(self) -> &'static str {
        match self {
            Self::Project => "Project",
            Self::Target => "Target",
            Self::Profile => "Profile",
            Self::Elf => "ELF file",
            Self::Port => "Port",
            Self::Baud => "Baud rate",
            Self::Send => "Send line",
            Self::Action => "Run",
        }
    }
}

pub struct Settings {
    pub project: PathBuf,
    pub target: String,
    pub release: bool,
    pub elf: PathBuf,
    pub port: String,
    pub baud: String,
    pub flash_baud: String,
}

impl Settings {
    pub fn new(project: PathBuf) -> Self {
        Self {
            project,
            target: String::new(),
            release: true,
            elf: PathBuf::new(),
            port: String::new(),
            baud: "115200".into(),
            flash_baud: "115200".into(),
        }
    }

    pub fn value(&self, tool: Tool, field: Field) -> String {
        match field {
            Field::Project => self.project.display().to_string(),
            Field::Target => self.target.clone(),
            Field::Profile => if self.release { "Release" } else { "Debug" }.into(),
            Field::Elf => self.elf.display().to_string(),
            Field::Port => self.port.clone(),
            Field::Baud if tool == Tool::Monitor => self.baud.clone(),
            Field::Baud => self.flash_baud.clone(),
            _ => String::new(),
        }
    }

    pub fn build(&self) -> Result<Command, String> {
        if !self.project.join("Cargo.toml").is_file() {
            return Err("Select a directory containing Cargo.toml.".into());
        }
        let mut cmd = Command::new("cargo");
        cmd.current_dir(&self.project)
            .args(["build", "--message-format=json-render-diagnostics"]);
        if self.release {
            cmd.arg("--release");
        }
        if !self.target.is_empty() {
            cmd.arg("--target").arg(&self.target);
        }
        Ok(cmd)
    }

    pub fn connection(&self, tool: Tool) -> Result<u32, String> {
        if self.port.is_empty() {
            return Err("Select a serial port with P first.".into());
        }
        self.value(tool, Field::Baud)
            .parse::<u32>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or("Enter a positive baud rate.".into())
    }

    pub fn esp(&self, tool: Tool) -> Result<(Command, Option<FlashReview>), String> {
        let baud = self.connection(tool)?;
        let mut cmd = Command::new(espflash_program());
        cmd.env("ESPFLASH_SKIP_UPDATE_CHECK", "true")
            .env("NO_COLOR", "1")
            .arg(if tool == Tool::Flash {
                "flash"
            } else {
                "board-info"
            })
            .args([
                "--non-interactive",
                "--port",
                &self.port,
                "--baud",
                &baud.to_string(),
            ]);
        if tool == Tool::Flash {
            let report = inspect(&self.elf)?;
            if !report.esp_candidate {
                return Err(report.flash_error(&self.elf));
            }
            cmd.arg("--").arg(&self.elf);
            return Ok((cmd, Some(report.review)));
        }
        Ok((cmd, None))
    }
}

#[derive(PartialEq)]
pub struct FlashReview {
    pub summary: String,
    modified: Option<std::time::SystemTime>,
    sha256: [u8; 32],
}

pub struct Report {
    pub review: FlashReview,
    pub esp_candidate: bool,
    pub lines: Vec<String>,
    pub sections: Vec<(&'static str, u64)>,
}

impl Report {
    pub fn flash_error(&self, path: &Path) -> String {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        format!(
            "Cannot flash {name} ({}). ESP needs a 32-bit RISC-V or Xtensa firmware ELF. Press 1 to choose the firmware project and rebuild, or F to select its ELF.",
            self.review.summary
        )
    }
}

pub fn inspect(path: &Path) -> Result<Report, String> {
    if path.as_os_str().is_empty() {
        return Err("Build a project or select an ELF file first.".into());
    }
    let meta = path.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 256 * 1024 * 1024 {
        return Err("Choose a regular ELF file up to 256 MiB.".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let file = object::File::parse(&*bytes).map_err(|e| format!("Cannot read ELF: {e}"))?;
    let arch = file.architecture();
    let candidate = !file.is_64()
        && file.is_little_endian()
        && file.kind() == ObjectKind::Executable
        && matches!(arch, Architecture::Riscv32 | Architecture::Xtensa)
        && file.segments().any(|s| s.file_range().1 > 0);
    let mut lines = vec![
        format!(
            "ELF{}  /  {arch:?}  /  {:?}  /  {} bytes",
            if file.is_64() { 64 } else { 32 },
            file.kind(),
            bytes.len()
        ),
        format!(
            "Entry  0x{:08x}    Load segments  {}",
            file.entry(),
            file.segments().count()
        ),
    ];
    let mut sections = Vec::new();
    for name in [".text", ".rodata", ".data", ".bss"] {
        if let Some(section) = file.section_by_name(name) {
            sections.push((name, section.size()));
            lines.push(format!(
                "{name:8}  0x{:08x}  {:>10} bytes",
                section.address(),
                section.size()
            ));
        }
    }
    lines.push(
        if candidate {
            "ESP architecture match. Verify the exact chip before flashing."
        } else {
            "This file is unsuitable for ESP flashing. Check your Cargo target."
        }
        .into(),
    );
    Ok(Report {
        review: FlashReview {
            summary: lines[0].clone(),
            modified: meta.modified().ok(),
            sha256: sha256(&bytes),
        },
        esp_candidate: candidate,
        sections,
        lines,
    })
}

/// Pure-Rust SHA-256 (FIPS 180-4) used to bind flash confirmation to exact ELF bytes.
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (acc, val) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *acc = acc.wrapping_add(val);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn artifact(line: &str) -> Option<PathBuf> {
    let msg: serde_json::Value = serde_json::from_str(line).ok()?;
    if msg["reason"] != "compiler-artifact" || msg["target"]["kind"][0] != "bin" {
        return None;
    }
    Some(PathBuf::from(msg["executable"].as_str()?))
}

// GUI terminals may start without Cargo's bin directory on PATH.
fn espflash_program() -> PathBuf {
    let name = format!("espflash{}", std::env::consts::EXE_SUFFIX);
    // The Windows ZIP ships espflash alongside Wirebench. Resolve it from
    // the executable directory even when the working directory is elsewhere.
    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe() {
        let bundled = exe.with_file_name(&name);
        if bundled.is_file() {
            return bundled;
        }
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|dir| dir.join(".cargo")));
    find_program(&name, &path, cargo_home.as_deref())
}

fn find_program(name: &str, path: &std::ffi::OsStr, cargo_home: Option<&Path>) -> PathBuf {
    if !std::env::split_paths(path).any(|dir| dir.join(name).is_file())
        && let Some(home) = cargo_home
        && home.is_absolute()
    {
        let installed = home.join("bin").join(name);
        if installed.is_file() {
            return installed;
        }
    }
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_fips_vector() {
        let digest = sha256(b"abc");
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn espflash_path_prefers_path_and_supports_custom_cargo_home() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let home =
            std::env::temp_dir().join(format!("wirebench-lookup-{}-{nanos}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let bin = home.join("bin");
        fs::create_dir(&bin).unwrap();
        let name = format!("espflash{}", std::env::consts::EXE_SUFFIX);
        let installed = bin.join(&name);
        fs::File::create_new(&installed).unwrap();
        assert_eq!(
            find_program(&name, bin.as_os_str(), Some(&home)),
            PathBuf::from(&name)
        );
        assert_eq!(
            find_program(&name, home.as_os_str(), Some(&home)),
            installed
        );
        fs::remove_file(installed).unwrap();
        fs::remove_dir(bin).unwrap();
        fs::remove_dir(home).unwrap();
    }
}
