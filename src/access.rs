//! Passive port checks. Opening a UART just to test access can reset a board.
use std::process::Command;

#[cfg(unix)]
pub fn denied(port: &str) -> bool {
    use nix::{
        errno::Errno,
        unistd::{AccessFlags, access},
    };
    matches!(
        access(port, AccessFlags::R_OK | AccessFlags::W_OK),
        Err(Errno::EACCES | Errno::EPERM)
    )
}

#[cfg(not(unix))]
pub fn denied(_: &str) -> bool {
    // Windows COM devices have to be opened exclusively. Do not probe them.
    false
}

pub fn advice() -> &'static str {
    if cfg!(target_os = "linux") {
        "Check the port's group or udev rules with your administrator. Close other serial tools and refresh the port list with P."
    } else if cfg!(target_os = "macos") {
        "Check USB accessory approval, close other serial tools and choose the matching /dev/cu.* device with P."
    } else if cfg!(windows) {
        "Close other serial monitors and IDEs. Check the COM number in Device Manager and reselect the port with P."
    } else {
        "Check device access with your administrator and close other serial monitors. Refresh the port list with P."
    }
}

pub struct Review {
    pub description: String,
    pub request: Option<Request>,
}

impl Review {
    pub fn new(port: &str) -> Self {
        let mut description = port.to_owned();
        #[cfg(unix)]
        {
            use nix::unistd::{Gid, Group};
            use std::os::unix::fs::MetadataExt;
            if let Ok(meta) = std::fs::metadata(port)
                && let Ok(Some(group)) = Group::from_gid(Gid::from_raw(meta.gid()))
            {
                description.push_str(&format!("  /  group {}", group.name));
            }
        }
        #[cfg(not(unix))]
        description.push_str("  /  COM port");
        Self {
            description,
            request: Request::for_port(port),
        }
    }
}

#[derive(PartialEq)]
pub struct Request {
    #[cfg(target_os = "linux")]
    device: String,
    #[cfg(target_os = "linux")]
    inode: u64,
    #[cfg(target_os = "linux")]
    rdev: u64,
    #[cfg(target_os = "linux")]
    uid: u32,
}

impl Request {
    #[cfg(target_os = "linux")]
    fn for_port(port: &str) -> Option<Self> {
        use nix::{sys::stat::major, unistd::getuid};
        use std::{
            fs,
            os::unix::fs::{FileTypeExt, MetadataExt},
            path::Path,
        };
        let path = fs::canonicalize(port).ok()?;
        let device = path.to_str()?;
        let meta = path.symlink_metadata().ok()?;
        if !valid_device(device, major(meta.rdev()))
            || !meta.file_type().is_char_device()
            || meta.uid() != 0
            || meta.mode() & 0o060 != 0o060
            || !denied(device)
            || !Path::new("/usr/bin/pkexec").is_file()
            || !Path::new("/usr/bin/setfacl").is_file()
        {
            return None;
        }
        Some(Self {
            device: device.into(),
            inode: meta.ino(),
            rdev: meta.rdev(),
            uid: getuid().as_raw(),
        })
    }

    #[cfg(not(target_os = "linux"))]
    fn for_port(_: &str) -> Option<Self> {
        None
    }

    pub fn command(&self, port: &str) -> Result<Command, String> {
        if Self::for_port(port).as_ref() != Some(self) {
            return Err("Port or permissions changed. Select the device again.".into());
        }
        #[cfg(target_os = "linux")]
        return Ok(self.build_command());
        #[cfg(not(target_os = "linux"))]
        Err("Ask your administrator for access.".into())
    }

    #[cfg(target_os = "linux")]
    fn build_command(&self) -> Command {
        // Only the system ACL utility runs via the OS authorization agent.
        // Never elevate Wirebench, Cargo, a shell, or the flashing tool.
        // Note: /usr/bin/setfacl accepts a path (not an fd), so Request binds
        // both inode and rdev and re-validates immediately before spawning.
        let mut cmd = Command::new("/usr/bin/pkexec");
        cmd.args([
            "--disable-internal-agent",
            "/usr/bin/setfacl",
            "--no-mask",
            "-m",
        ])
        .arg(format!("u:{}:rw", self.uid))
        .arg("--")
        .arg(&self.device);
        cmd
    }
}

#[cfg(target_os = "linux")]
fn valid_device(device: &str, major: u64) -> bool {
    let prefix = match major {
        166 => "/dev/ttyACM",
        188 => "/dev/ttyUSB",
        _ => return false,
    };
    device
        .strip_prefix(prefix)
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    #[test]
    fn requests_only_allow_usb_serial_devices() {
        assert!(valid_device("/dev/ttyACM2", 166));
        assert!(valid_device("/dev/ttyUSB13", 188));
        for path in [
            "/tmp/ttyACM0",
            "/dev/ttyACM",
            "/dev/ttyACM0/../sda",
            "/dev/ttyACM0;id",
            "/dev/null",
            "/dev/ttyUSB0",
        ] {
            assert!(!valid_device(path, 166));
        }
        assert!(!valid_device("/dev/ttyUSB0", 1));
        assert!(Request::for_port("/dev/null").is_none());
    }
    #[test]
    fn review_never_trusts_a_replaced_or_unrelated_port() {
        let request = Request {
            device: "/dev/ttyACM4".into(),
            inode: 7,
            rdev: 166 << 8,
            uid: 1234,
        };
        assert!(request.command("/dev/null").is_err());
        let cmd = request.build_command();
        assert_eq!(cmd.get_program(), "/usr/bin/pkexec");
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            [
                "--disable-internal-agent",
                "/usr/bin/setfacl",
                "--no-mask",
                "-m",
                "u:1234:rw",
                "--",
                "/dev/ttyACM4"
            ]
        );
    }
}
