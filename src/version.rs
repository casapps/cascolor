pub const VERSION: &str = match option_env!("APP_VERSION") {
    Some(value) => value,
    None => "devel",
};
pub const OFFICIAL_SITE: &str = match option_env!("APP_OFFICIAL_SITE") {
    Some(value) => value,
    None => "",
};
pub const COMMIT_ID: &str = match option_env!("APP_COMMIT_ID") {
    Some(value) => value,
    None => "N/A",
};
pub const BUILD_EPOCH: &str = match option_env!("APP_BUILD_EPOCH") {
    Some(value) => value,
    None => "0",
};

pub fn print_version() {
    println!("cascolor {VERSION}");
    println!("Commit: {COMMIT_ID}");
    let date = build_date();
    if date != "N/A" {
        println!("Built: {date}");
    }
    if !OFFICIAL_SITE.is_empty() {
        println!("Website: {OFFICIAL_SITE}");
    }
}

pub fn get_version() -> &'static str {
    VERSION
}

pub fn get_commit() -> &'static str {
    COMMIT_ID
}

pub fn build_date() -> String {
    match BUILD_EPOCH.parse::<i64>() {
        Ok(epoch) if epoch > 0 => jiff::Timestamp::from_second(epoch)
            .map(|timestamp| timestamp.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
            .unwrap_or_else(|_| "N/A".into()),
        _ => "N/A".into(),
    }
}
