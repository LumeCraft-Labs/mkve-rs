//! App-level i18n initialization and locale loading.

use std::collections::HashMap;

use serde_json::Value;

/// All supported app locales — embedded at compile time.
const LOCALE_EN: &str = include_str!("../locales/en.json");
const LOCALE_ZH_CN: &str = include_str!("../locales/zh-CN.json");
const LOCALE_ZH_TW: &str = include_str!("../locales/zh-TW.json");

#[derive(Clone, Debug)]
pub struct I18n {
    locale: &'static str,
    translations: HashMap<String, String>,
}

/// Initialize i18n with the detected system locale.
pub fn init_i18n() -> I18n {
    let system_tag = detect_system_locale();
    let locale = resolve_locale(&system_tag);
    let mut translations =
        parse_json(LOCALE_EN).expect("embedded English translations must be valid");
    if locale != "en" {
        translations.extend(
            parse_json(locale_json(locale)).unwrap_or_else(|error| {
                panic!("embedded {locale} translations are invalid: {error}")
            }),
        );
    }
    I18n {
        locale,
        translations,
    }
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
fn resolve_locale(system_tag: &str) -> &'static str {
    let tag = system_tag.to_lowercase();

    if tag.starts_with("zh-tw")
        || tag.starts_with("zh-hant")
        || tag.starts_with("zh-hk")
        || tag.starts_with("zh-mo")
    {
        "zh-TW"
    } else if tag.starts_with("zh") {
        "zh-CN"
    } else {
        "en"
    }
}

fn locale_json(locale: &str) -> &'static str {
    match locale {
        "zh-CN" => LOCALE_ZH_CN,
        "zh-TW" => LOCALE_ZH_TW,
        _ => LOCALE_EN,
    }
}

impl I18n {
    pub fn t(&self, key: &str) -> String {
        self.translations
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub fn t_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut value = self.t(key);
        for (name, replacement) in args {
            value = value.replace(&format!("{{{name}}}"), replacement);
        }
        value
    }

    pub fn cpui_locale(&self) -> cpui::Locale {
        match self.locale {
            "zh-CN" => cpui::Locale::zh_cn(),
            "zh-TW" => cpui::Locale::zh_tw(),
            _ => cpui::Locale::en(),
        }
    }
}

fn parse_json(json: &str) -> Result<HashMap<String, String>, String> {
    let value: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut translations = HashMap::new();
    flatten_json("", value, &mut translations)?;
    Ok(translations)
}

fn flatten_json(
    prefix: &str,
    value: Value,
    translations: &mut HashMap<String, String>,
) -> Result<(), String> {
    match value {
        Value::Object(obj) => {
            for (key, val) in obj {
                let full_key = if prefix.is_empty() {
                    key
                } else {
                    format!("{prefix}.{key}")
                };
                flatten_json(&full_key, val, translations)?;
            }
        }
        Value::String(value) => {
            translations.insert(prefix.to_string(), value);
        }
        _ => return Err(format!("translation {prefix:?} is not a string or object")),
    }
    Ok(())
}
