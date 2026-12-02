use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Locale {
    #[default]
    En,
    Zh,
}

impl Locale {
    pub fn from_code(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "zh" | "zh-cn" | "zh_cn" | "zh-hans" | "zh_hans" => Self::Zh,
            _ => Self::En,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Zh => "zh",
        }
    }

    pub const fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Zh => "简体中文",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Zh => "中文",
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::En => Self::Zh,
            Self::Zh => Self::En,
        }
    }
}

static ACTIVE_LOCALE: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static THREAD_LOCALE: Cell<Option<Locale>> = const { Cell::new(None) };
}

pub fn locale() -> Locale {
    if let Some(override_locale) = THREAD_LOCALE.with(Cell::get) {
        return override_locale;
    }
    match ACTIVE_LOCALE.load(Ordering::Relaxed) {
        1 => Locale::Zh,
        _ => Locale::En,
    }
}

pub fn set_locale(locale: Locale) {
    let raw = match locale {
        Locale::En => 0,
        Locale::Zh => 1,
    };
    ACTIVE_LOCALE.store(raw, Ordering::Relaxed);
}

pub fn set_thread_locale(locale: Option<Locale>) {
    THREAD_LOCALE.with(|cell| cell.set(locale));
}

pub fn with_locale<R>(locale: Locale, f: impl FnOnce() -> R) -> R {
    struct Reset(Option<Locale>);
    impl Drop for Reset {
        fn drop(&mut self) {
            THREAD_LOCALE.with(|cell| cell.set(self.0));
        }
    }
    let previous = THREAD_LOCALE.with(|cell| {
        let prev = cell.get();
        cell.set(Some(locale));
        prev
    });
    let _reset = Reset(previous);
    f()
}

include!(concat!(env!("OUT_DIR"), "/messages.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_labels_and_named_format_arguments() {
        let label: &'static str = tr!("common.cancel");
        assert_eq!(label, "Cancel");
        assert_eq!(
            tr!("app.tool_with_shortcut", shortcut = "L", tool = "Line"),
            "Line (L)"
        );
    }

    #[test]
    fn selects_complete_plural_messages_and_evaluates_count_once() {
        assert_eq!(tr!("app.selection_entities", count = 0), "0 entities");
        let mut count = 0;
        assert_eq!(
            tr!(
                "app.selection_entities",
                count = {
                    count += 1;
                    count
                }
            ),
            "1 entity"
        );
        assert_eq!(count, 1);
        assert_eq!(
            tr!("cutting_plan.stock_required", count = 2, kerf = "3 mm"),
            "Stock required: 2 stock pieces | Saw kerf: 3 mm"
        );
    }

    #[test]
    fn locale_codes_and_toggle_work() {
        assert_eq!(Locale::from_code("en"), Locale::En);
        assert_eq!(Locale::from_code("zh"), Locale::Zh);
        assert_eq!(Locale::from_code("zh-CN"), Locale::Zh);
        assert_eq!(Locale::from_code("zh-Hans"), Locale::Zh);
        assert_eq!(Locale::from_code("unknown"), Locale::En);
        assert_eq!(Locale::En.toggle(), Locale::Zh);
        assert_eq!(Locale::Zh.toggle(), Locale::En);
    }
}
