use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=site.txt");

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
