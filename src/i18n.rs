use std::sync::OnceLock;

use serde_json::Value;

const CATALOGS: [(&str, &str); 6] = [
    ("en", include_str!("common/i18n/locales/en.json")),
    ("es", include_str!("common/i18n/locales/es.json")),
    ("fr", include_str!("common/i18n/locales/fr.json")),
    ("de", include_str!("common/i18n/locales/de.json")),
    ("it", include_str!("common/i18n/locales/it.json")),
    ("ar", include_str!("common/i18n/locales/ar.json")),
];

fn locale() -> &'static str {
    static LOCALE: OnceLock<&'static str> = OnceLock::new();
    LOCALE.get_or_init(|| {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find_map(|value| {
                let language = value.split(['_', '-', '.']).next()?.to_ascii_lowercase();
                CATALOGS
                    .iter()
                    .find(|(code, _)| *code == language)
                    .map(|(code, _)| *code)
            })
            .unwrap_or("en")
    })
}

fn catalog(language: &str) -> &'static Value {
    static VALUES: OnceLock<Vec<(&'static str, Value)>> = OnceLock::new();
    let values = VALUES.get_or_init(|| {
        CATALOGS
            .iter()
            .map(|(code, source)| {
                let value = serde_json::from_str(source)
                    .expect("embedded locale catalog must be valid JSON");
                (*code, value)
            })
            .collect()
    });
    &values
        .iter()
        .find(|(code, _)| *code == language)
        .expect("supported locale must exist")
        .1
}

pub fn text(key: &str) -> &'static str {
    find_text(locale(), key)
        .or_else(|| find_text("en", key))
        .unwrap_or_else(|| panic!("missing locale message: {key}"))
}

fn find_text(language: &str, key: &str) -> Option<&'static str> {
    key.split('.')
        .try_fold(catalog(language), |value, segment| value.get(segment))
        .and_then(Value::as_str)
}

pub fn plural(key: &str, count: u64) -> &'static str {
    let category = plural_category(locale(), count);
    let full_key = format!("plurals.{key}.{category}");
    let fallback_key = format!("plurals.{key}.other");
    find_text(locale(), &full_key)
        .or_else(|| find_text(locale(), &fallback_key))
        .or_else(|| find_text("en", &full_key))
        .or_else(|| find_text("en", &fallback_key))
        .unwrap_or_else(|| panic!("missing plural message: {key}"))
}

pub fn render(key: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(text(key).to_owned(), |message, (name, value)| {
            message.replace(&format!("{{{name}}}"), value)
        })
}

pub fn theme_name(value: &str) -> &'static str {
    match value {
        "Dark" => text("common.dark"),
        "Light" => text("common.light"),
        "Auto" => text("common.auto"),
        _ => "Unknown",
    }
}

pub fn duration(seconds: u64) -> String {
    let (units, mut remaining) = if seconds >= 86_400 {
        ([("day", 86_400), ("hour", 3_600)], seconds)
    } else if seconds >= 3_600 {
        ([("hour", 3_600), ("minute", 60)], seconds)
    } else if seconds >= 60 {
        ([("minute", 60), ("second", 1)], seconds)
    } else {
        ([("second", 1), ("second", 1)], seconds)
    };
    let mut parts = Vec::new();
    for (unit, size) in units {
        let amount = remaining / size;
        remaining %= size;
        if amount > 0 {
            parts.push(render_plural(unit, amount));
        }
    }
    if parts.is_empty() {
        parts.push(render_plural("second", 0));
    }
    parts.join(" ")
}

pub fn size(bytes: u64) -> String {
    let mut amount = bytes as f64;
    let mut unit = "byte";
    for candidate in ["kilobyte", "megabyte", "gigabyte", "terabyte"] {
        if amount < 1024.0 {
            break;
        }
        amount /= 1024.0;
        unit = candidate;
    }
    let rounded = (amount * 10.0).round() / 10.0;
    let number = if rounded.fract() == 0.0 {
        format!("{}", rounded as u64)
    } else {
        format!("{rounded:.1}")
    };
    let decimal = match locale() {
        "de" | "es" | "fr" | "it" => ",",
        "ar" => "٫",
        _ => ".",
    };
    let number = number.replace('.', decimal);
    let number = if locale() == "ar" {
        number
            .chars()
            .map(|character| match character {
                '0'..='9' => char::from_u32(character as u32 + 0x0660 - 0x0030)
                    .expect("Arabic-Indic digit is valid"),
                _ => character,
            })
            .collect()
    } else {
        number
    };
    render_plural(unit, rounded as u64).replacen(&grouped_count(rounded as u64), &number, 1)
}

fn render_plural(unit: &str, count: u64) -> String {
    plural(&format!("format.{unit}"), count).replace("{count}", &grouped_count(count))
}

pub fn datetime(epoch_seconds: i64) -> Result<String, String> {
    let timestamp = time::OffsetDateTime::from_unix_timestamp(epoch_seconds)
        .map_err(|error| error.to_string())?;
    let offset = time::UtcOffset::local_offset_at(timestamp).unwrap_or(time::UtcOffset::UTC);
    let zoned = timestamp.to_offset(offset);
    let description = time::format_description::parse_borrowed::<1>(text("format.datetime"))
        .map_err(|error| error.to_string())?;
    let mut formatted = zoned
        .format(&description)
        .map_err(|error| error.to_string())?;
    let month = zoned.month() as usize - 1;
    let english_months = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    if let Some(months) = catalog(locale())
        .pointer("/format/months")
        .and_then(Value::as_array)
        && let Some(local_month) = months.get(month).and_then(Value::as_str)
    {
        formatted = formatted.replace(english_months[month], local_month);
    }
    if locale() == "ar" {
        formatted = formatted
            .chars()
            .map(|character| match character {
                '0'..='9' => char::from_u32(character as u32 + 0x0660 - 0x0030)
                    .expect("Arabic-Indic digit is valid"),
                _ => character,
            })
            .collect();
    }
    Ok(formatted)
}

fn plural_category(language: &str, count: u64) -> &'static str {
    match language {
        "ar" => match count {
            0 => "zero",
            1 => "one",
            2 => "two",
            n if n % 100 >= 3 && n % 100 <= 10 => "few",
            n if n % 100 >= 11 && n % 100 <= 99 => "many",
            _ => "other",
        },
        "fr" if count == 0 || count == 1 => "one",
        "es" | "fr" | "it" if count == 1 => "one",
        "es" | "fr" | "it" if count > 1 => "many",
        _ if count == 1 => "one",
        _ => "other",
    }
}

pub fn grouped_count(count: u64) -> String {
    let separator = match locale() {
        "fr" => " ",
        "de" | "it" | "es" => ".",
        "ar" => "٬",
        _ => ",",
    };
    let digits = count.to_string();
    let first = digits.len() % 3;
    let mut result = String::with_capacity(digits.len() + digits.len() / 3);
    if first != 0 {
        result.push_str(&digits[..first]);
    }
    for (index, chunk) in digits.as_bytes()[first..].chunks(3).enumerate() {
        if first != 0 || index != 0 {
            result.push_str(separator);
        }
        result.push_str(std::str::from_utf8(chunk).expect("ASCII digits are UTF-8"));
    }
    if locale() == "ar" {
        result
            .chars()
            .map(|character| match character {
                '0'..='9' => char::from_u32(character as u32 + 0x0660 - 0x0030)
                    .expect("Arabic-Indic digit is valid"),
                _ => character,
            })
            .collect()
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::Value;

    use super::{CATALOGS, plural_category};

    fn keys(value: &Value, prefix: &str, output: &mut BTreeSet<String>) {
        if let Some(object) = value.as_object() {
            if prefix.starts_with("plurals.")
                && object.keys().any(|key| {
                    matches!(
                        key.as_str(),
                        "zero" | "one" | "two" | "few" | "many" | "other"
                    )
                })
            {
                output.insert(prefix.to_owned());
                return;
            }
            for (name, child) in object {
                let key = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}.{name}")
                };
                if child.is_object() {
                    keys(child, &key, output);
                } else {
                    output.insert(key);
                }
            }
        }
    }

    #[test]
    fn shipped_catalogs_have_matching_message_keys() {
        let reference: BTreeSet<_> = {
            let value: Value = serde_json::from_str(CATALOGS[0].1).unwrap();
            let mut output = BTreeSet::new();
            keys(&value, "", &mut output);
            output
        };
        for (language, source) in CATALOGS {
            let value: Value = serde_json::from_str(source).unwrap();
            let mut found = BTreeSet::new();
            keys(&value, "", &mut found);
            assert_eq!(reference, found, "message keys differ for {language}");
        }
    }

    #[test]
    fn plural_categories_follow_shipped_cldr_rules() {
        assert_eq!(plural_category("en", 1), "one");
        assert_eq!(plural_category("es", 2), "many");
        assert_eq!(plural_category("fr", 0), "one");
        assert_eq!(plural_category("de", 2), "other");
        assert_eq!(plural_category("ar", 0), "zero");
        assert_eq!(plural_category("ar", 2), "two");
        assert_eq!(plural_category("ar", 5), "few");
        assert_eq!(plural_category("ar", 15), "many");
        assert_eq!(plural_category("ar", 100), "other");
    }

    #[test]
    fn catalogs_declare_metadata_formats_and_required_plural_categories() {
        for (language, source) in CATALOGS {
            let value: Value = serde_json::from_str(source).unwrap();
            assert_eq!(value["meta"]["language"], language);
            assert!(!value["meta"]["name"].as_str().unwrap().is_empty());
            assert!(!value["meta"]["native_name"].as_str().unwrap().is_empty());
            assert!(matches!(
                value["meta"]["direction"].as_str(),
                Some("ltr" | "rtl")
            ));
            for field in ["date", "time", "datetime"] {
                assert!(!value["format"][field].as_str().unwrap().is_empty());
            }
            assert_eq!(value["format"]["months"].as_array().unwrap().len(), 12);
            let required: &[&str] = match language {
                "ar" => &["zero", "one", "two", "few", "many", "other"],
                "es" | "fr" | "it" => &["one", "many", "other"],
                _ => &["one", "other"],
            };
            fn check(value: &Value, required: &[&str], path: &str) {
                if let Some(object) = value.as_object() {
                    if object.keys().any(|key| {
                        matches!(
                            key.as_str(),
                            "zero" | "one" | "two" | "few" | "many" | "other"
                        )
                    }) {
                        for category in required {
                            assert!(object.contains_key(*category), "missing {path}.{category}");
                        }
                    } else {
                        for (key, child) in object {
                            check(child, required, &format!("{path}.{key}"));
                        }
                    }
                }
            }
            check(&value["plurals"], required, "plurals");
        }
    }

    #[test]
    fn plural_placeholders_match_across_catalogs() {
        fn collect(value: &Value, prefix: &str, out: &mut Vec<(String, String)>) {
            if let Some(object) = value.as_object() {
                for (key, child) in object {
                    let path = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}.{key}")
                    };
                    if let Some(message) = child.as_str() {
                        let mut variables: Vec<_> = message
                            .split('{')
                            .skip(1)
                            .filter_map(|part| part.split_once('}').map(|(name, _)| name))
                            .filter(|name| *name != "count")
                            .collect();
                        variables.sort_unstable();
                        out.push((path, variables.join(",")));
                    } else {
                        collect(child, &path, out);
                    }
                }
            }
        }
        let reference = |source: &str| {
            let value: Value = serde_json::from_str(source).unwrap();
            let mut found = Vec::new();
            collect(&value, "", &mut found);
            found.sort();
            found
        };
        let expected: BTreeSet<_> = reference(CATALOGS[0].1).into_iter().collect();
        for (language, source) in CATALOGS {
            let actual: BTreeSet<_> = reference(source).into_iter().collect();
            let expected_keys: BTreeSet<_> = expected
                .iter()
                .filter(|(key, _)| !key.starts_with("plurals."))
                .cloned()
                .collect();
            let actual_keys: BTreeSet<_> = actual
                .iter()
                .filter(|(key, _)| !key.starts_with("plurals."))
                .cloned()
                .collect();
            assert_eq!(
                expected_keys, actual_keys,
                "message keys differ for {language}"
            );
            let expected_plural: BTreeSet<_> = expected
                .iter()
                .filter(|(key, _)| key.starts_with("plurals."))
                .map(|(key, variables)| {
                    (
                        key.rsplit_once('.').unwrap().0.to_owned(),
                        variables.clone(),
                    )
                })
                .collect();
            let actual_plural: BTreeSet<_> = actual
                .iter()
                .filter(|(key, _)| key.starts_with("plurals."))
                .map(|(key, variables)| {
                    (
                        key.rsplit_once('.').unwrap().0.to_owned(),
                        variables.clone(),
                    )
                })
                .collect();
            assert_eq!(
                expected_plural, actual_plural,
                "plural placeholders differ for {language}"
            );
        }
    }

    #[test]
    fn every_literal_locale_key_used_by_rust_is_shipped() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for entry in walkdir(&root) {
            if entry.extension().and_then(|extension| extension.to_str()) != Some("rs")
                || entry.file_name().and_then(|name| name.to_str()) == Some("i18n.rs")
            {
                continue;
            }
            let source = std::fs::read_to_string(&entry).unwrap();
            for call in ["i18n::text(", "i18n::render(", "i18n::plural("] {
                for remainder in source.split(call).skip(1) {
                    let argument = remainder.trim_start();
                    let Some(argument) = argument.strip_prefix('"') else {
                        continue;
                    };
                    let Some((key, _)) = argument.split_once('"') else {
                        continue;
                    };
                    if key.is_empty() {
                        continue;
                    }
                    for (language, _) in CATALOGS {
                        assert!(
                            super::find_text(language, key).is_some(),
                            "{entry:?} references missing {language} message {key}"
                        );
                    }
                }
            }
        }
    }

    fn walkdir(directory: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut paths = Vec::new();
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                paths.extend(walkdir(&path));
            } else {
                paths.push(path);
            }
        }
        paths
    }

    #[test]
    fn unix_timestamps_round_trip_as_64_bit_values() {
        for epoch in [
            2_147_483_647_i64,
            2_147_483_648,
            2_208_988_800,
            253_402_300_799,
        ] {
            let timestamp = time::OffsetDateTime::from_unix_timestamp(epoch).unwrap();
            let serialized = serde_json::to_string(&epoch).unwrap();
            let parsed: i64 = serde_json::from_str(&serialized).unwrap();
            assert_eq!(parsed, epoch);
            assert_eq!(
                time::OffsetDateTime::from_unix_timestamp(parsed).unwrap(),
                timestamp
            );
            let formatted = timestamp
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap();
            let reparsed = time::OffsetDateTime::parse(
                &formatted,
                &time::format_description::well_known::Rfc3339,
            )
            .unwrap();
            assert_eq!(reparsed.unix_timestamp(), epoch);
            assert!(!super::datetime(epoch).unwrap().is_empty());
        }
    }

    #[test]
    fn every_locale_uses_valid_time_format_descriptions() {
        let timestamp = time::OffsetDateTime::from_unix_timestamp(1_767_600_000).unwrap();
        for (language, _) in CATALOGS {
            let format = super::catalog(language).get("format").unwrap();
            for key in ["date", "time", "datetime"] {
                let source = format.get(key).and_then(Value::as_str).unwrap();
                let description = time::format_description::parse_borrowed::<1>(source)
                    .unwrap_or_else(|error| panic!("{language}.{key} is invalid: {error}"));
                timestamp
                    .format(&description)
                    .unwrap_or_else(|error| panic!("{language}.{key} failed: {error}"));
            }
        }
    }

    #[test]
    fn human_readable_formatters_use_large_units_and_two_unit_limit() {
        assert_eq!(super::duration(65), "1 minute 5 seconds");
        assert_eq!(super::duration(90_061), "1 day 1 hour");
        assert_eq!(super::size(1), "1 byte");
        assert_eq!(super::size(2_621_440), "2.5 megabytes");
        assert_eq!(super::grouped_count(12_847), "12,847");
    }
}
