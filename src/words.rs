//! The words this crate puts on screen (a guide's callout, the default a tooltip names): written
//! in English, shown in the app's language through the translation it registers once at start
//! ([`set_translation`]). Without one, English.
//!
//! A sentence with values in it is one text, its values named or numbered in it (`{}`, `{0}`,
//! `{name}`), so a translation puts them where its own order wants them. The English texts are
//! Gear Render's, so its tables translate them as they are.

use std::fmt::Display;
#[cfg(not(test))]
use std::sync::RwLock;

/// A translation: the text in the language shown, or None (left in English).
pub type Translation = fn(&str) -> Option<&'static str>;

#[cfg(not(test))]
static TRANSLATION: RwLock<Option<Translation>> = RwLock::new(None);

// (A test's own: one that translates does not change what the tests beside it draw.)
#[cfg(test)]
thread_local!(static TRANSLATION: std::cell::Cell<Option<Translation>> = const { std::cell::Cell::new(None) });

/// The app's translation from now on (None: English). Its language can change after: the
/// function is asked each time a text is drawn.
pub fn set_translation(f: Option<Translation>) {
    #[cfg(not(test))]
    if let Ok(mut t) = TRANSLATION.write() {
        *t = f;
    }
    #[cfg(test)]
    TRANSLATION.set(f);
}

fn translation() -> Option<Translation> {
    #[cfg(not(test))]
    return TRANSLATION.read().ok().and_then(|t| *t);
    #[cfg(test)]
    return TRANSLATION.get();
}

/// `en` in the language shown (one the translation lacks: as written).
pub fn t(en: &str) -> &str {
    translation().and_then(|f| f(en)).unwrap_or(en)
}

/// `template` with its values in: `{name}` from `named`, `{}` the next of `given`, `{2}` its
/// third; `{{` and `}}` a brace. One it has no value for stays as written. (Gear Render's.)
pub fn fill(template: &str, named: &[(&str, &dyn Display)], given: &[&dyn Display]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(template.len() + 16);
    let mut next = 0;
    let mut rest = template;
    while let Some(k) = rest.find(['{', '}']) {
        out.push_str(&rest[..k]);
        let brace = rest.as_bytes()[k];
        let after = &rest[k + 1..];
        if after.as_bytes().first() == Some(&brace) {
            out.push(brace as char);
            rest = &after[1..];
            continue;
        }
        let end = if brace == b'{' { after.find('}') } else { None };
        let Some(end) = end else {
            out.push(brace as char);
            rest = after;
            continue;
        };
        let name = &after[..end];
        let value = if name.is_empty() {
            next += 1;
            given.get(next - 1).copied()
        } else if let Ok(n) = name.parse::<usize>() {
            given.get(n).copied()
        } else {
            named.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
        };
        match value {
            Some(v) => {
                let _ = write!(out, "{v}");
            }
            None => {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// A sentence with values in it, in the language shown: `tf!("{n} keys", n = count)` or
/// `tf!("{} keys", count)`. The sentence is what is translated, its values put in after.
macro_rules! tf {
    ($en:literal $(, $k:ident = $v:expr)+ $(,)?) => {
        $crate::words::fill($crate::words::t($en), &[$((stringify!($k), &$v as &dyn std::fmt::Display)),+], &[])
    };
    ($en:literal $(, $v:expr)* $(,)?) => {
        $crate::words::fill($crate::words::t($en), &[], &[$(&$v as &dyn std::fmt::Display),*])
    };
}
pub(crate) use tf;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_go_where_the_translation_puts_them() {
        assert_eq!(fill("{} of {}", &[], &[&1, &3]), "1 of 3");
        assert_eq!(fill("{1}, {0}", &[], &[&"a", &"b"]), "b, a");
        assert_eq!(fill("{n} keys {{x}} {gone}", &[("n", &4)], &[]), "4 keys {x} {gone}");
        assert_eq!(tf!("First open « {} ».", "Render"), "First open « Render ».");
        set_translation(Some(|en| (en == "First open « {} ».").then_some("Ouvrez d’abord « {} ».")));
        assert_eq!(tf!("First open « {} ».", "Rendu"), "Ouvrez d’abord « Rendu ».");
        assert_eq!(t("Next"), "Next");
        set_translation(None);
        assert_eq!(t("First open « {} »."), "First open « {} ».");
    }
}
