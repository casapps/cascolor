use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, anyhow};

static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn install_signal_handler() -> Result<()> {
    ctrlc::set_handler(|| {
        SHUTDOWN_REQUESTED.store(true, Ordering::Release);
    })
    .map_err(|error| anyhow!("could not install interrupt handler: {error}"))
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
    use super::SHUTDOWN_REQUESTED;
    use std::sync::atomic::Ordering;

    #[test]
    fn shutdown_flag_starts_clear() {
        assert!(!SHUTDOWN_REQUESTED.load(Ordering::Acquire));
    }
}
