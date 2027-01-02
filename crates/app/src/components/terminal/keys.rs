//! What each key and paste sends to the shell.

use std::iter;

use gpui_kit::Keystroke;

/// `Core` accepts up to 64 KiB per write.
const WRITE_CHUNK: usize = 64 * 1024;

/// The bytes of a key that is not plain text, as xterm sends them. `None`
/// leaves it to the input handler, which also composes accents.
pub fn key_bytes(key: &Keystroke, app_cursor: bool) -> Option<Vec<u8>> {
    let m = key.modifiers;
    let modifier = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.control);
    // Cursor keys and the like: ESC [ A, ESC O A or ESC [ 1 ; 5 A.
    let letter = |c: char| {
        if modifier > 1 {
            format!("\x1b[1;{modifier}{c}")
        } else if app_cursor {
            format!("\x1bO{c}")
        } else {
            format!("\x1b[{c}")
        }
    };
    let number = |n: u8| {
        if modifier > 1 {
            format!("\x1b[{n};{modifier}~")
        } else {
            format!("\x1b[{n}~")
        }
    };
    let escape = if m.alt { "\x1b" } else { "" };
    let text = match key.key.as_str() {
        "enter" => format!("{escape}\r"),
        "backspace" if m.control => "\x08".into(),
        "backspace" => format!("{escape}\x7f"),
        "tab" if m.shift => "\x1b[Z".into(),
        "tab" => "\t".into(),
        "escape" => "\x1b".into(),
        // Option+arrow moves by words, as in the other macOS terminals.
        "left" if m.alt && cfg!(target_os = "macos") => "\x1bb".into(),
        "right" if m.alt && cfg!(target_os = "macos") => "\x1bf".into(),
        "up" => letter('A'),
        "down" => letter('B'),
        "right" => letter('C'),
        "left" => letter('D'),
        "home" => letter('H'),
        "end" => letter('F'),
        "insert" => number(2),
        "delete" => number(3),
        "pageup" => number(5),
        "pagedown" => number(6),
        "f1" if modifier == 1 => "\x1bOP".into(),
        "f2" if modifier == 1 => "\x1bOQ".into(),
        "f3" if modifier == 1 => "\x1bOR".into(),
        "f4" if modifier == 1 => "\x1bOS".into(),
        "f5" => number(15),
        "f6" => number(17),
        "f7" => number(18),
        "f8" => number(19),
        "f9" => number(20),
        "f10" => number(21),
        "f11" => number(23),
        "f12" => number(24),
        "space" if m.control => "\0".into(),
        other if m.control => {
            let mut chars = other.chars();
            let c = chars.next()?.to_ascii_uppercase();
            if chars.next().is_some() || !('@'..='_').contains(&c) {
                return None;
            }
            format!("{escape}{}", (c as u8 & 0x1f) as char)
        }
        _ => return None,
    };
    Some(text.into_bytes())
}

/// Pasted text as a program expects it.
pub fn paste(text: &str, bracketed: bool) -> String {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        // An escape could end the brackets and run what follows.
        format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', ""))
    } else {
        text
    }
}

/// `text` in pieces that `Core` accepts, never splitting a character.
pub fn chunks(mut text: &str) -> impl Iterator<Item = &str> {
    iter::from_fn(move || {
        let mut end = text.len().min(WRITE_CHUNK);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let (chunk, rest) = text.split_at(end);
        text = rest;
        (!chunk.is_empty()).then_some(chunk)
    })
}

#[cfg(test)]
mod tests {
    use super::{chunks, key_bytes, paste, WRITE_CHUNK};
    use gpui_kit::Keystroke;

    fn bytes(key: &'static str) -> Option<String> {
        key_bytes(&Keystroke::parse(key).unwrap(), false).map(|b| String::from_utf8(b).unwrap())
    }

    #[test]
    fn keys_send_what_xterm_sends() {
        for (key, expected) in [
            ("enter", "\r"),
            ("backspace", "\x7f"),
            ("shift-tab", "\x1b[Z"),
            ("up", "\x1b[A"),
            ("ctrl-right", "\x1b[1;5C"),
            ("shift-f5", "\x1b[15;2~"),
            ("delete", "\x1b[3~"),
            ("ctrl-c", "\x03"),
            ("ctrl-[", "\x1b"),
            ("ctrl-space", "\0"),
        ] {
            assert_eq!(bytes(key).as_deref(), Some(expected), "{key}");
        }
        let up = Keystroke::parse("up").unwrap();
        assert_eq!(key_bytes(&up, true).unwrap(), b"\x1bOA");
    }

    #[test]
    fn plain_text_is_left_to_the_input_handler() {
        for key in ["a", "shift-a", "alt-g", "ñ", "ctrl-1"] {
            assert_eq!(bytes(key), None, "{key}");
        }
    }

    #[test]
    fn a_paste_cannot_leave_its_brackets() {
        assert_eq!(paste("a\nb\r\nc", false), "a\rb\rc");
        assert_eq!(paste("x\x1b[201~rm", true), "\x1b[200~x[201~rm\x1b[201~");
    }

    #[test]
    fn long_text_is_split_between_characters() {
        let text = format!("a{}", "ñ".repeat(WRITE_CHUNK));
        assert_eq!(chunks(&text).count(), 3);
        assert!(chunks(&text).all(|part| part.len() <= WRITE_CHUNK));
        assert_eq!(chunks(&text).collect::<String>(), text);
        assert_eq!(chunks("").count(), 0);
    }
}
