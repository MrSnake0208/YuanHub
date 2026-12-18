//! Jackson's UTF-8 generator writes non-BMP characters as uppercase surrogate escapes.
use serde_json::ser::{CharEscape, Formatter};
use std::io::{self, Write};

pub(crate) struct Jackson {
    pub(crate) byte_generator: bool,
}
impl Formatter for Jackson {
    fn write_string_fragment<W: Write + ?Sized>(&mut self, w: &mut W, t: &str) -> io::Result<()> {
        if !self.byte_generator {
            return w.write_all(t.as_bytes());
        }
        let mut start = 0;
        for (i, c) in t.char_indices().filter(|(_, c)| c.len_utf16() == 2) {
            w.write_all(&t.as_bytes()[start..i])?;
            for unit in c.encode_utf16(&mut [0; 2]) {
                write!(w, "\\u{unit:04X}")?
            }
            start = i + c.len_utf8();
        }
        w.write_all(&t.as_bytes()[start..])
    }
    fn write_char_escape<W: Write + ?Sized>(&mut self, w: &mut W, c: CharEscape) -> io::Result<()> {
        if let CharEscape::AsciiControl(n) = c {
            write!(w, "\\u{n:04X}")
        } else {
            serde_json::ser::CompactFormatter.write_char_escape(w, c)
        }
    }
    fn write_f64<W: Write + ?Sized>(&mut self, w: &mut W, v: f64) -> io::Result<()> {
        if v != 0.0 && !(0.001..1e7).contains(&v.abs()) {
            let value = format!("{v:E}");
            let (m, e) = value.split_once('E').ok_or(io::ErrorKind::InvalidData)?;
            write!(w, "{m}{}E{e}", if m.contains('.') { "" } else { ".0" })
        } else {
            write!(w, "{v:?}")
        }
    }
}
