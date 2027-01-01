use std::io;

#[derive(Clone, Copy)]
pub struct MigrationStep {
    pub version: &'static str,
    pub apply: fn() -> io::Result<()>,
}

pub const MIGRATION_STEPS: &[MigrationStep] = &[];

pub fn run_steps(
    recorded_version: Option<&str>,
    steps: &[MigrationStep],
    mut save_record: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    for step in steps {
        if recorded_version.is_none_or(|recorded| step.version > recorded) {
            (step.apply)()?;
            save_record(step.version)?;
        }
    }
    Ok(())
}

pub fn run(
    recorded_version: Option<&str>,
    save_record: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    run_steps(recorded_version, MIGRATION_STEPS, save_record)
}

#[cfg(test)]
mod tests {
    use super::{MIGRATION_STEPS, MigrationStep, run_steps};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static FIXTURE_RUNS: AtomicUsize = AtomicUsize::new(0);

    fn fixture_apply() -> std::io::Result<()> {
        FIXTURE_RUNS.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    #[test]
    fn empty_application_list_does_nothing() {
        run_steps(Some("202601010000"), MIGRATION_STEPS, |_| Ok(()))
            .expect("empty migration list should succeed");
        assert!(MIGRATION_STEPS.is_empty());
    }

    #[test]
    fn runner_applies_fixture_steps_newer_than_the_record() {
        let fixture = [
            MigrationStep {
                version: "202601010000",
                apply: fixture_apply,
            },
            MigrationStep {
                version: "202701010000",
                apply: fixture_apply,
            },
        ];
        FIXTURE_RUNS.store(0, Ordering::Relaxed);
        let mut record = None;
        run_steps(Some("202612010000"), &fixture, |version| {
            record = Some(version.to_owned());
            Ok(())
        })
        .expect("fixture migration should succeed");
        assert_eq!(FIXTURE_RUNS.load(Ordering::Relaxed), 1);
        assert_eq!(record.as_deref(), Some("202701010000"));
    }

    #[test]
    fn failed_step_does_not_advance_the_record() {
        fn fail() -> std::io::Result<()> {
            Err(std::io::Error::other("fixture failure"))
        }

        let fixture = [MigrationStep {
            version: "202701010000",
            apply: fail,
        }];
        let mut record = None;
        assert!(
            run_steps(None, &fixture, |version| {
                record = Some(version.to_owned());
                Ok(())
            })
            .is_err()
        );
        assert_eq!(record, None);
    }
}
