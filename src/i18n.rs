//! App-level i18n initialization and locale loading.

use std::collections::HashMap;

use serde_json::Value;
use yororen_ui::i18n::{I18n, Locale, TranslationMap};

/// All supported app locales — embedded at compile time.
const LOCALE_EN: &str = include_str!("../locales/en.json");
const LOCALE_ZH_CN: &str = include_str!("../locales/zh-CN.json");
const LOCALE_ZH_TW: &str = include_str!("../locales/zh-TW.json");

/// Supported locale tags and their JSON content.
const LOCALES: &[(&str, &str)] = &[
    ("en", LOCALE_EN),
    ("zh-CN", LOCALE_ZH_CN),
    ("zh-TW", LOCALE_ZH_TW),
];

/// Initialize i18n with the detected system locale.
pub fn init_i18n() -> I18n {
    let system_tag = detect_system_locale();
    let locale = resolve_locale(&system_tag);
    let mut i18n = I18n::with_locale(locale);

    for &(tag, json) in LOCALES {
        if let Ok(loc) = Locale::new(tag) {
            if let Ok(map) = parse_json(json) {
                i18n.load_translations(loc, map);
            }
        }
    }

    i18n
}

/// Detect the system's preferred language tag (BCP 47).
fn detect_system_locale() -> String {
    #[cfg(target_os = "windows")]
    {
        let mut buf = [0u16; 85];
        let len = unsafe {
            windows_sys::Win32::Globalization::GetUserDefaultLocaleName(
                buf.as_mut_ptr(),
                buf.len() as i32,
            )
        };
        if len > 0 {
            return String::from_utf16_lossy(&buf[..len as usize - 1]);
        }
    }

    // Fallback: check LANG / LC_ALL environment variables
    if let Ok(lang) = std::env::var("LANG").or_else(|_| std::env::var("LC_ALL")) {
        // Strip encoding suffix like ".UTF-8"
        let tag = lang.split('.').next().unwrap_or("en");
        return tag.replace('_', "-");
    }

    "en".to_string()
}

/// Map a system locale tag to one of our supported Locale values.
fn resolve_locale(system_tag: &str) -> Locale {
    let tag = system_tag.to_lowercase();

    if tag.starts_with("zh-tw")
        || tag.starts_with("zh-hant")
        || tag.starts_with("zh-hk")
        || tag.starts_with("zh-mo")
    {
        Locale::new("zh-TW").unwrap()
    } else if tag.starts_with("zh") {
        Locale::new("zh-CN").unwrap()
    } else {
        Locale::new("en").unwrap()
    }
}

/// Helper: translate a key with placeholder arguments.
pub fn t_args(cx: &gpui::App, key: &str, args: &[(&str, &str)]) -> String {
    let map: HashMap<&str, &str> = args.iter().copied().collect();
    use yororen_ui::i18n::Translate;
    cx.t_with_args(key, &map).to_string()
}

fn parse_json(json: &str) -> Result<TranslationMap, String> {
    let value: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    parse_json_value(value)
}

fn parse_json_value(value: Value) -> Result<TranslationMap, String> {
    let mut map = TranslationMap::new();
    match value {
        Value::Object(obj) => {
            for (key, val) in obj {
                match val {
                    Value::String(s) => map.insert(&key, &s),
                    Value::Object(nested) => {
                        let nested_map = parse_json_value(Value::Object(nested))?;
                        map.insert_nested(&key, nested_map);
                    }
                    _ => {}
                }
            }
        }
        _ => return Err("Expected JSON object".to_string()),
    }
    Ok(map)
}
