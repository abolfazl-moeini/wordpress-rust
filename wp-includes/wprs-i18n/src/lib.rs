#![forbid(unsafe_code)]
//! WordPress Rust internationalization (`wprs-i18n`): binary `.mo` catalog
//! loading, GNU gettext plural forms, `WP_Locale`, and BCP 47 formatting.

pub mod cache;
pub mod locale;
pub mod mo;

pub use cache::{LoadedLocale, load_default_locale};
pub use locale::{WpLocale, locale_to_bcp47};
pub use mo::{MoCatalog, eval_plural_expr};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plural_expressions_for_english_german_and_arabic() {
        // German / English: n != 1
        assert_eq!(eval_plural_expr("n != 1", 0), Some(1));
        assert_eq!(eval_plural_expr("n != 1", 1), Some(0));
        assert_eq!(eval_plural_expr("n != 1", 2), Some(1));

        // Arabic 6-form plural expression from WordPress ar.mo
        let ar = "(n == 0) ? 0 : ((n == 1) ? 1 : ((n == 2) ? 2 : ((n % 100 >= 3 && n % 100 <= 10) ? 3 : ((n % 100 >= 11 && n % 100 <= 99) ? 4 : 5))))";
        assert_eq!(eval_plural_expr(ar, 0), Some(0));
        assert_eq!(eval_plural_expr(ar, 1), Some(1));
        assert_eq!(eval_plural_expr(ar, 2), Some(2));
        assert_eq!(eval_plural_expr(ar, 5), Some(3));
        assert_eq!(eval_plural_expr(ar, 15), Some(4));
        assert_eq!(eval_plural_expr(ar, 100), Some(5));
    }

    #[test]
    fn bcp47_formatting() {
        assert_eq!(locale_to_bcp47(""), "en-US");
        assert_eq!(locale_to_bcp47("en_US"), "en-US");
        assert_eq!(locale_to_bcp47("de_DE"), "de-DE");
        assert_eq!(locale_to_bcp47("ar"), "ar");
    }

    #[test]
    fn round_trip_minimal_mo_binary_with_context_and_rtl() {
        // Build a tiny valid LE .mo file containing header + rtl text direction + January.
        let pairs: Vec<(&[u8], &[u8])> = vec![
            (b"", b"Plural-Forms: nplurals=2; plural=n != 1;\n"),
            (b"January", "Januar".as_bytes()),
            (b"text direction\x04ltr", b"rtl"),
        ];
        let count = pairs.len() as u32;
        let orig_table = 28u32;
        let trans_table = orig_table + 8 * count;
        let mut cursor = trans_table + 8 * count;

        let mut orig_meta = Vec::new();
        let mut orig_data = Vec::new();
        for (k, _) in &pairs {
            orig_meta.push((k.len() as u32, cursor));
            orig_data.extend_from_slice(k);
            orig_data.push(0);
            cursor += k.len() as u32 + 1;
        }
        let mut trans_meta = Vec::new();
        let mut trans_data = Vec::new();
        for (_, v) in &pairs {
            trans_meta.push((v.len() as u32, cursor));
            trans_data.extend_from_slice(v);
            trans_data.push(0);
            cursor += v.len() as u32 + 1;
        }

        let mut mo = Vec::new();
        for word in [0x9504_12deu32, 0, count, orig_table, trans_table, 0, 0] {
            mo.extend_from_slice(&word.to_le_bytes());
        }
        for (len, off) in orig_meta {
            mo.extend_from_slice(&len.to_le_bytes());
            mo.extend_from_slice(&off.to_le_bytes());
        }
        for (len, off) in trans_meta {
            mo.extend_from_slice(&len.to_le_bytes());
            mo.extend_from_slice(&off.to_le_bytes());
        }
        mo.extend_from_slice(&orig_data);
        mo.extend_from_slice(&trans_data);

        let catalog = MoCatalog::from_bytes(&mo).expect("parse synthetic .mo");
        assert_eq!(catalog.translate("January", None), "Januar");
        assert_eq!(catalog.translate("ltr", Some("text direction")), "rtl");
        let loc = WpLocale::from_catalog(&catalog);
        assert!(loc.is_rtl());
        assert_eq!(loc.get_month(1), "Januar");
    }
}
