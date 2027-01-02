//! What the editor suggests: the keywords and types exercises use most, and
//! every word already in the document.

use std::collections::BTreeSet;

use codearena_core::exercises::templates::Language;

const JAVA: &str = "abstract boolean break byte case catch char class continue default do double \
    else enum extends final finally float for if implements import instanceof int interface long \
    new null package private protected public return short static super switch this throw throws \
    true false try var void while record \
    String StringBuilder Integer Long Double Boolean Character Math Object System List ArrayList \
    LinkedList Map HashMap TreeMap Set HashSet TreeSet Deque ArrayDeque Queue PriorityQueue \
    Arrays Collections Optional Stream Collectors Iterator Comparator";

const TYPESCRIPT: &str = "any as async await bigint boolean break case catch class const continue \
    default delete do else enum export extends false finally for function if implements import in \
    instanceof interface keyof let never new null number of private protected public readonly \
    return static string super switch this throw true try type typeof undefined unknown var void \
    while yield \
    Array Boolean Date Error Infinity JSON Map Math NaN Number Object Promise Record RegExp Set \
    String console";

/// Letters a word can have in both languages.
pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The words that complete the one before `offset`, the fixed ones first.
pub fn suggestions(text: &str, offset: usize, language: Language) -> Vec<String> {
    let before = &text[..offset];
    let start = before.trim_end_matches(is_word).len();
    let prefix = &before[start..];
    if prefix.is_empty() || in_literal(before, language) {
        return Vec::new();
    }
    let fixed = match language {
        Language::Java => JAVA,
        Language::Typescript => TYPESCRIPT,
    };
    let fixed: Vec<&str> = fixed.split_whitespace().collect();
    // The word being written is not a suggestion, unless it is somewhere else.
    let rest = text[offset..].trim_start_matches(is_word);
    let written: BTreeSet<&str> = [&before[..start], rest]
        .into_iter()
        .flat_map(|part| part.split(|c| !is_word(c)))
        .filter(|word| !word.starts_with(|c: char| c.is_ascii_digit()))
        .filter(|word| !fixed.contains(word))
        .collect();
    let wanted = prefix.to_lowercase();
    fixed
        .iter()
        .copied()
        .chain(written)
        .filter(|word| *word != prefix && word.to_lowercase().starts_with(&wanted))
        .map(String::from)
        .collect()
}

/// Whether the end of `text` is inside a comment or a string, where
/// suggestions would only get in the way.
fn in_literal(text: &str, language: Language) -> bool {
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let (open, close, escapes) = if rest.starts_with("//") {
            ("//", "\n", false)
        } else if rest.starts_with("/*") {
            ("/*", "*/", false)
        } else if rest.starts_with("\"\"\"") && language == Language::Java {
            ("\"\"\"", "\"\"\"", true)
        } else if c == '"' {
            ("\"", "\"", true)
        } else if c == '\'' {
            ("'", "'", true)
        } else if c == '`' && language == Language::Typescript {
            ("`", "`", true)
        } else {
            rest = &rest[c.len_utf8()..];
            continue;
        };
        rest = &rest[open.len()..];
        // A string that is not closed ends with its line.
        let one_line = matches!(close, "\"" | "'");
        loop {
            let Some(c) = rest.chars().next() else {
                return true;
            };
            if rest.starts_with(close) {
                rest = &rest[close.len()..];
                break;
            }
            rest = &rest[c.len_utf8()..];
            if one_line && c == '\n' {
                break;
            }
            if escapes && c == '\\' {
                rest = rest
                    .get(rest.chars().next().map_or(0, char::len_utf8)..)
                    .unwrap_or("");
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The suggestions at `|`, or at the end of `text`.
    fn at(text: &str) -> Vec<String> {
        let offset = text.find('|').unwrap_or(text.len());
        suggestions(&text.replace('|', ""), offset, Language::Java)
    }

    fn has(list: &[String], word: &str) -> bool {
        list.iter().any(|w| w == word)
    }

    #[test]
    fn suggests_keywords_and_common_types() {
        assert!(has(&at("class A { void f() { ret"), "return"));
        assert!(has(&at("class A { void f() { Str"), "StringBuilder"));
    }

    #[test]
    fn suggests_words_already_written_in_the_document() {
        assert!(has(
            &at("class A { int contador; void f() { cont"),
            "contador"
        ));
        assert!(has(&at("void f() { cont| } int contador;"), "contador"));
    }

    #[test]
    fn offers_each_word_only_once() {
        let list = at("class A { String s; void f() { Str");
        assert_eq!(list.iter().filter(|w| *w == "String").count(), 1);
    }

    #[test]
    fn stays_quiet_inside_strings_and_comments() {
        for text in [
            r#"class A { String s = "ret|"; }"#,
            r#"String s = "a\" ret|";"#,
            "class A { // ret",
            "/* ret| */",
            "String s = \"\"\"\n ret|\n\"\"\";",
        ] {
            assert!(at(text).is_empty(), "{text}");
        }
        assert!(has(&at("String s = \"x\"; // y\n ret"), "return"));
    }

    #[test]
    fn knows_typescript_too() {
        let text = "const total = 1; con";
        let list = suggestions(text, text.len(), Language::Typescript);
        assert!(has(&list, "const") && has(&list, "continue"));
        assert!(suggestions("`ret", 4, Language::Typescript).is_empty());
    }
}
