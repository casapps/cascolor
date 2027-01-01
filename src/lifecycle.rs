use std::sync::atomic::{AtomicBool, Ordering};
use std::{fs::File, path::PathBuf};

use anyhow::{Result, anyhow};

static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn run_startup_steps<Reset, Config, Error>(
    reset: impl FnOnce() -> Result<Reset, Error>,
    initialize_logging: impl FnOnce(),
    record_reset: impl FnOnce(&Reset),
    load_config: impl FnOnce() -> Result<Config, Error>,
) -> Result<(Reset, Config), Error> {
    let reset = reset()?;
    initialize_logging();
    record_reset(&reset);
    let config = load_config()?;
    Ok((reset, config))
}

pub fn install_signal_handler() -> Result<()> {
    ctrlc::set_handler(|| {
        SHUTDOWN_REQUESTED.store(true, Ordering::Release);
    })
    .map_err(|error| anyhow!("could not install interrupt handler: {error}"))
}

pub fn application_runtime_directory() -> Result<PathBuf> {
    let runtime_root = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(dirs::runtime_dir)
        .or_else(|| dirs::home_dir().map(|home| home.join(".local/state")))
        .ok_or_else(|| anyhow!("could not resolve an application runtime directory"))?;
    let directory = runtime_root.join("casapps/cascolor");
    match std::fs::symlink_metadata(&directory) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return Err(anyhow!(
                "application runtime path is not a regular directory: {}",
                directory.display()
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(&directory)
                .map_err(|error| anyhow!("could not create runtime directory: {error}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))
                    .map_err(|error| anyhow!("could not secure runtime directory: {error}"))?;
            }
        }
        Err(error) => {
            return Err(anyhow!("could not inspect runtime directory: {error}"));
        }
    }
    Ok(directory)
}

pub fn acquire_instance_lock() -> Result<File> {
    let path = application_runtime_directory()?.join("instance.lock");
    let file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(|error| anyhow!("could not open application instance lock: {error}"))?;
    file.try_lock()
        .map_err(|error| anyhow!("another cascolor instance is already running: {error}"))?;
    Ok(file)
}

pub fn shutdown_requested() -> bool {
    SHUTDOWN_REQUESTED.load(Ordering::Acquire)
}

pub fn drop_container_privileges() -> Result<()> {
    #[cfg(unix)]
    {
        use nix::unistd::{Gid, Uid};

        let requested_uid = std::env::var("APP_UID").ok();
        let requested_gid = std::env::var("APP_GID").ok();
        if requested_uid.is_none() && requested_gid.is_none() {
            if Uid::current().is_root() {
                return Err(anyhow!(
                    "APP_UID and APP_GID are required when running as root"
                ));
            }
            return Ok(());
        }
        let uid = requested_uid
            .as_deref()
            .ok_or_else(|| anyhow!("APP_UID is required with APP_GID"))?
            .parse::<u32>()
            .map_err(|_| anyhow!("APP_UID must be a numeric user id"))?;
        let gid = requested_gid
            .as_deref()
            .ok_or_else(|| anyhow!("APP_GID is required with APP_UID"))?
            .parse::<u32>()
            .map_err(|_| anyhow!("APP_GID must be a numeric group id"))?;
        if uid == 0 || gid == 0 {
            return Err(anyhow!(
                "APP_UID and APP_GID must select a non-root identity"
            ));
        }
        if Uid::current().as_raw() == uid && Gid::current().as_raw() == gid {
            return Ok(());
        }
        if !Uid::current().is_root() {
            return Err(anyhow!("cannot change identity from a non-root process"));
        }
        #[cfg(target_vendor = "apple")]
        {
            Err(anyhow!(
                "cannot safely change identity on Apple platforms because supplementary groups cannot be cleared"
            ))
        }
        #[cfg(not(target_vendor = "apple"))]
        {
            use nix::unistd::{setgid, setgroups, setuid};

            setgroups(&[])
                .map_err(|error| anyhow!("could not clear supplementary groups: {error}"))?;
            setgid(Gid::from_raw(gid))
                .map_err(|error| anyhow!("could not drop group privileges: {error}"))?;
            setuid(Uid::from_raw(uid))
                .map_err(|error| anyhow!("could not drop user privileges: {error}"))?;
            Ok(())
        }
    }
    #[cfg(not(unix))]
    {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{SHUTDOWN_REQUESTED, run_startup_steps};
    use std::cell::RefCell;
    use std::sync::atomic::Ordering;

    #[test]
    fn shutdown_flag_starts_clear() {
        assert!(!SHUTDOWN_REQUESTED.load(Ordering::Acquire));
    }

    #[test]
    fn startup_runs_step_zero_before_logging_and_config_loading() {
        let steps = RefCell::new(Vec::new());
        let result = run_startup_steps(
            || {
                steps.borrow_mut().push("reset");
                Ok::<_, ()>(())
            },
            || steps.borrow_mut().push("logging"),
            |_| steps.borrow_mut().push("reset_warning"),
            || {
                steps.borrow_mut().push("config");
                Ok::<_, ()>(())
            },
        );
        assert!(result.is_ok());
        assert_eq!(
            *steps.borrow(),
            ["reset", "logging", "reset_warning", "config"]
        );
    }
}
