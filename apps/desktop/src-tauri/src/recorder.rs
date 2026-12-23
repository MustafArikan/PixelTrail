use std::fs::File;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use pixeltrail_engine::{Result, capture, data_dir, exclusively};
use pixeltrail_storage::Storage;

pub const ARGUMENT: &str = "track";

/// Starts a detached recorder and waits until it runs or fails.
pub fn start() -> Result<()> {
    if capture::is_running()? {
        return Ok(());
    }
    let dir = data_dir()?;
    std::fs::create_dir_all(&dir)?;
    // A file, not a pipe: the recorder must survive this process.
    let log = dir.join("recorder.log");
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg(ARGUMENT)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(File::create(&log)?);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    {
        const DETACHED_PROCESS: u32 = 0x8;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP,
        );
    }
    let mut child = command.spawn()?;
    // Long enough to answer a keyring unlock prompt.
    for _ in 0..600 {
        if child.try_wait()?.is_some() {
            return Err(std::fs::read_to_string(&log)?.trim().into());
        }
        if capture::is_running()? {
            // Collects the exit status if the recorder stops before this window closes.
            thread::spawn(move || child.wait());
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    child.kill()?;
    child.wait()?;
    Err("the recorder did not start within a minute".into())
}

/// Pauses a running recorder for a change to stored history, then starts it again.
pub fn while_stopped(
    change: impl FnOnce(&mut Storage) -> pixeltrail_storage::Result<()>,
) -> Result<()> {
    let running = capture::is_running()?;
    if running {
        capture::stop()?;
    }
    let changed = exclusively(change);
    if running {
        start()?;
    }
    changed
}
