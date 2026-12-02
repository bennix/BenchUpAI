use serde_json::Value;
use std::{collections::BTreeMap, env, fmt::Write, fs, path::PathBuf};

fn extract_placeholders(template: &str) -> (Vec<String>, Vec<String>) {
    let bytes = template.as_bytes();
    let mut positional = Vec::new();
    let mut named = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if bytes.get(i + 1) == Some(&b'{') {
                i += 2;
                continue;
            }
            if let Some(end) = template[i + 1..].find('}') {
                let inner = &template[i + 1..i + 1 + end];
                if inner.is_empty() || inner.starts_with(':') {
                    positional.push(inner.to_owned());
                } else {
                    let name = inner.split(':').next().unwrap_or(inner);
                    if !named.iter().any(|n| n == name) {
                        named.push(name.to_owned());
                    }
                }
                i += end + 2;
                continue;
            }
        }
        i += 1;
    }
    named.sort();
    (positional, named)
}

fn check_placeholders(key: &str, en: &str, zh: &str) {
    assert_eq!(
        extract_placeholders(en),
        extract_placeholders(zh),
        "{key}: placeholder mismatch between en.json ({en:?}) and zh.json ({zh:?})"
    );
}

fn main() {
    const EN_CATALOG: &str = "../../assets/i18n/en.json";
    const ZH_CATALOG: &str = "../../assets/i18n/zh.json";
    println!("cargo:rerun-if-changed={EN_CATALOG}");
    println!("cargo:rerun-if-changed={ZH_CATALOG}");

    let en_raw = fs::read_to_string(EN_CATALOG).expect("read the English message catalog");
    let en_messages: BTreeMap<String, Value> =
        serde_json::from_str(&en_raw).expect("parse the English message catalog");

    let zh_raw = fs::read_to_string(ZH_CATALOG).expect("read the Chinese message catalog");
    let zh_messages: BTreeMap<String, Value> =
        serde_json::from_str(&zh_raw).expect("parse the Chinese message catalog");

    // Keep plain labels usable as &'static str and let Rust check formatted arguments.
    let mut code = String::from(
        "#[doc = \"Look up a localized application message in the active UI locale.\"]\n\
         #[macro_export]\nmacro_rules! tr {\n",
    );
    for (key, message) in en_messages {
        let zh_entry = zh_messages
            .get(&key)
            .unwrap_or_else(|| panic!("{key}: missing translation in zh.json"));
        match message {
            Value::String(text) => {
                let zh_text = zh_entry
                    .as_str()
                    .unwrap_or_else(|| panic!("{key}: expected string in zh.json"));
                check_placeholders(&key, &text, zh_text);
                if text.contains('{') {
                    writeln!(
                        code,
                        "    ({key:?}, $($args:tt)+) => {{ match $crate::i18n::locale() {{ \
                         $crate::i18n::Locale::En => ::std::format!({text:?}, $($args)+), \
                         $crate::i18n::Locale::Zh => ::std::format!({zh_text:?}, $($args)+), \
                         }} }};",
                    )
                    .unwrap();
                } else {
                    writeln!(
                        code,
                        "    ({key:?}) => {{ match $crate::i18n::locale() {{ \
                         $crate::i18n::Locale::En => {text:?}, \
                         $crate::i18n::Locale::Zh => {zh_text:?}, \
                         }} }};",
                    )
                    .unwrap();
                }
            }
            Value::Object(forms) => {
                assert_eq!(forms.len(), 2, "{key}: expected one and other forms");
                let form = |category| {
                    forms
                        .get(category)
                        .and_then(Value::as_str)
                        .unwrap_or_else(|| panic!("{key}: missing {category} form"))
                };
                let one = form("one");
                let other = form("other");
                let (zh_one, zh_other) = match zh_entry {
                    Value::String(s) => (s.as_str(), s.as_str()),
                    Value::Object(zh_forms) => (
                        zh_forms
                            .get("one")
                            .and_then(Value::as_str)
                            .unwrap_or_else(|| panic!("{key}: missing one form in zh.json")),
                        zh_forms
                            .get("other")
                            .and_then(Value::as_str)
                            .unwrap_or_else(|| panic!("{key}: missing other form in zh.json")),
                    ),
                    _ => panic!("{key}: expected string or plural forms in zh.json"),
                };
                check_placeholders(&key, one, zh_one);
                check_placeholders(&key, other, zh_other);
                writeln!(
                    code,
                    r#"    ({key:?}, count = $count:expr $(, $($args:tt)*)?) => {{{{
        let count = $count;
        match $crate::i18n::locale() {{
            $crate::i18n::Locale::En => if count as f64 == 1.0 {{
                ::std::format!({one:?}, count = count $(, $($args)*)?)
            }} else {{
                ::std::format!({other:?}, count = count $(, $($args)*)?)
            }},
            $crate::i18n::Locale::Zh => if count as f64 == 1.0 {{
                ::std::format!({zh_one:?}, count = count $(, $($args)*)?)
            }} else {{
                ::std::format!({zh_other:?}, count = count $(, $($args)*)?)
            }},
        }}
    }}}};"#,
                )
                .unwrap();
            }
            _ => panic!("{key}: expected a string or plural forms"),
        }
    }
    code.push_str("}\n");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    fs::write(output.join("messages.rs"), code).expect("write the generated messages");
}
