use std::{env, fs, path::Path};

#[path = "src/runtime.rs"]
#[allow(dead_code)]
mod runtime;

fn main() {
    println!("cargo:rerun-if-changed=site.txt");
    println!("cargo:rerun-if-changed=AI.md");
    println!("cargo:rerun-if-changed=SPEC.md");

    let specification = read_required("AI.md");
    let project_specification = fs::read_to_string("SPEC.md").unwrap_or_default();
    let title_version = title_version(&specification);
    let ai_cutoff = ai_reset_cutoff(&specification);
    let (app_reset, spec_cutoff, spec_floor) = app_reset_settings(&project_specification);
    if let Some(cutoff) = &spec_cutoff {
        assert!(
            valid_stamp(cutoff),
            "SPEC.md reset_cutoff must be twelve digits"
        );
    }
    let cutoff = spec_cutoff
        .as_deref()
        .filter(|_| app_reset)
        .filter(|value| *value > ai_cutoff.as_str())
        .unwrap_or(&ai_cutoff);
    let generated = format!(
        "#[allow(non_upper_case_globals)]\npub const AppReset: bool = {app_reset};\n#[allow(non_upper_case_globals)]\npub const AppResetCutoff: &str = {cutoff:?};\n#[allow(non_upper_case_globals)]\npub const AppResetFloor: Option<&str> = {floor:?};\npub const DEFAULT_APP_RESET_CUTOFF: &str = {ai_cutoff:?};\npub const CASCOLOR_SPEC_VERSION: &str = {title_version:?};\n",
        floor = spec_floor.as_deref(),
    );
    let output_dir = env::var_os("OUT_DIR").expect("Cargo must set OUT_DIR");
    fs::write(Path::new(&output_dir).join("startup_policy.rs"), generated)
        .expect("startup policy constants should be written");

    if Path::new("site.txt").exists() {
        let site = match fs::read_to_string("site.txt") {
            Ok(site) => site,
            Err(error) => {
                eprintln!("error: could not read site.txt: {error}");
                std::process::exit(1);
            }
        };
        println!(
            "cargo:rustc-env=APP_OFFICIAL_SITE={}",
            site.lines().next().unwrap_or("").trim()
        );
    }

    for (source, target) in [
        ("VERSION", "APP_VERSION"),
        ("COMMIT_ID", "APP_COMMIT_ID"),
        ("BUILD_EPOCH", "APP_BUILD_EPOCH"),
    ] {
        println!("cargo:rerun-if-env-changed={source}");
        if let Ok(value) = env::var(source) {
            println!("cargo:rustc-env={target}={}", value.trim());
        }
    }
}

fn read_required(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| {
        eprintln!("error: could not read {path}: {error}");
        std::process::exit(1);
    })
}

fn title_version(specification: &str) -> String {
    let version = specification
        .lines()
        .next()
        .and_then(|line| line.rsplit_once(" - ").map(|(_, version)| version))
        .and_then(|version| version.rsplit('.').next())
        .expect("AI.md title must contain its template version");
    assert!(
        valid_stamp(version),
        "AI.md title version must end in twelve digits"
    );
    version.to_owned()
}

fn ai_reset_cutoff(specification: &str) -> String {
    let cutoff = specification
        .split_once("**The reset cutoff** is `")
        .and_then(|(_, tail)| tail.split_once('`').map(|(value, _)| value))
        .expect("AI.md must define the reset cutoff");
    assert!(
        valid_stamp(cutoff),
        "AI.md reset cutoff must be twelve digits"
    );
    cutoff.to_owned()
}

fn app_reset_settings(specification: &str) -> (bool, Option<String>, Option<String>) {
    let mut in_fence = false;
    let mut in_comment = false;
    let mut in_reset_section = false;
    let mut reset_values = Vec::new();
    let mut cutoff_values = Vec::new();
    let mut floor_values = Vec::new();

    for line in specification.lines() {
        let mut line = line;
        if in_comment {
            let Some((_, remainder)) = line.split_once("-->") else {
                continue;
            };
            in_comment = false;
            line = remainder;
        }
        if let Some((before_comment, _)) = line.split_once("<!--") {
            in_comment = !line.contains("-->");
            line = before_comment;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if trimmed.starts_with("## ") {
            in_reset_section = trimmed == "## App reset";
            continue;
        }
        if !in_reset_section {
            continue;
        }
        if let Some(value) = trimmed.strip_prefix("app_reset:") {
            reset_values.push(runtime::parse_bool(value));
        }
        if let Some(value) = trimmed.strip_prefix("reset_cutoff:") {
            cutoff_values.push(value.trim().to_owned());
        }
        if let Some(value) = trimmed.strip_prefix("reset_floor:") {
            floor_values.push(value.trim().to_owned());
        }
    }

    let app_reset = reset_values.first().is_some_and(|first| {
        *first == Some(true) && reset_values.iter().all(|value| value == first)
    });
    for value in cutoff_values.iter().chain(floor_values.iter()) {
        assert!(
            valid_stamp(value),
            "SPEC.md reset timestamps must be twelve digits"
        );
    }
    assert!(
        cutoff_values.iter().all(|value| value == &cutoff_values[0]),
        "SPEC.md reset_cutoff values must not disagree"
    );
    assert!(
        floor_values.iter().all(|value| value == &floor_values[0]),
        "SPEC.md reset_floor values must not disagree"
    );
    (
        app_reset,
        cutoff_values.into_iter().next(),
        floor_values.into_iter().next(),
    )
}

fn valid_stamp(value: &str) -> bool {
    value.len() == 12 && value.bytes().all(|byte| byte.is_ascii_digit())
}
