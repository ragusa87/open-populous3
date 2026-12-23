//! The small markup of the Encyclopaedia's texts (rev/menus.md "Encyclopaedia"): `<t>` a title, `<r>` a line break,
//! `<b>` emphasis, `<a N>` a link to topic N, `<i N>` an inline picture. Parsed into lines of words, ready to flow in a
//! box; words without a space between them stay together.

/// How a run of text reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Title,
    Body,
    Bold,
    /// To this topic; `nth` tells the text's links apart.
    Link {
        topic: usize,
        nth: usize,
    },
    /// Inline picture `n` (`picture_sprite`), its text what stands for it without the original files.
    Picture(usize),
}

/// A run of characters of one style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub style: Style,
}

/// What stands between two spaces.
pub type Word = Vec<Piece>;

/// The words up to a line break; an empty one is a blank line.
pub type Line = Vec<Word>;

/// `text` as lines. Unknown tags are left out; `<a/>` closes a link as `</a>` does (the original's command list has it).
pub fn parse(text: &str) -> Vec<Line> {
    let mut out = Lines::default();
    let mut style = Style::Body;
    let mut links = 0;
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.text(&rest[..open], style);
        let Some(close) = rest[open..].find('>') else {
            rest = &rest[open..];
            break;
        };
        let tag = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        let (name, arg) = tag.split_once(' ').unwrap_or((tag, ""));
        let number = arg.trim().parse::<usize>().ok();
        match (name, number) {
            ("t", _) => style = Style::Title,
            ("b", _) => style = Style::Bold,
            ("a", Some(topic)) => {
                style = Style::Link { topic, nth: links };
                links += 1;
            }
            ("/t", _) => {
                style = Style::Body;
                out.end_line();
            }
            ("/b" | "/a" | "a/", _) => style = Style::Body,
            ("r", _) => out.new_line(),
            ("i", Some(n)) => out.picture(n),
            _ => {}
        }
    }
    out.text(rest, style);
    out.finish()
}

/// The install's sprite (`hfx0-0.dat`) of inline picture `n` (rev/ui.md "Encyclopaedia: the query button, inline
/// pictures, the site's area" [exe]): 9 to 20 the 12-step bar, rising; 16 repeats 15's.
pub fn picture_sprite(n: usize) -> Option<usize> {
    const TABLE: [usize; 21] = [
        1598, 1599, 1601, 1602, 1600, 1595, 1596, 1597, 1594, 1603, 1604, 1605, 1606, 1607, 1608,
        1609, 1609, 1611, 1612, 1613, 1614,
    ];
    TABLE.get(n).copied()
}

/// What stands for inline picture `n` without the original files: 9 to 20 a rating in 12 steps, the others nothing.
fn picture(n: usize) -> String {
    match n {
        9..=20 => {
            let full = n - 8;
            format!("{}{}", "|".repeat(full), ".".repeat(12 - full))
        }
        _ => String::new(),
    }
}

#[derive(Default)]
struct Lines {
    done: Vec<Line>,
    line: Line,
    /// The next character continues the last word.
    glued: bool,
}

impl Lines {
    fn text(&mut self, text: &str, style: Style) {
        for c in text.chars() {
            if c.is_whitespace() {
                self.glued = false;
                continue;
            }
            if !std::mem::replace(&mut self.glued, true) {
                self.line.push(Vec::new());
            }
            let word = self.line.last_mut().expect("a word was started");
            match word.last_mut() {
                Some(p) if p.style == style => p.text.push(c),
                _ => word.push(Piece {
                    text: c.into(),
                    style,
                }),
            }
        }
    }

    /// Inline picture `n`, a word of its own.
    fn picture(&mut self, n: usize) {
        self.line.push(vec![Piece {
            text: picture(n),
            style: Style::Picture(n),
        }]);
        self.glued = false;
    }

    fn new_line(&mut self) {
        self.done.push(std::mem::take(&mut self.line));
        self.glued = false;
    }

    /// Ends the line if it holds anything.
    fn end_line(&mut self) {
        if !self.line.is_empty() {
            self.new_line();
        }
    }

    fn finish(mut self) -> Vec<Line> {
        self.end_line();
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(text: &str, style: Style) -> Piece {
        Piece {
            text: text.into(),
            style,
        }
    }

    #[test]
    fn a_text_becomes_lines_of_words() {
        let link = |nth| Style::Link { topic: 13, nth };
        assert_eq!(
            parse("<t>My hut</t>A <a 13>big hut</a>, <b>warm</b>.<r><r>End"),
            vec![
                vec![
                    vec![piece("My", Style::Title)],
                    vec![piece("hut", Style::Title)]
                ],
                vec![
                    vec![piece("A", Style::Body)],
                    vec![piece("big", link(0))],
                    vec![piece("hut", link(0)), piece(",", Style::Body)],
                    vec![piece("warm", Style::Bold), piece(".", Style::Body)],
                ],
                vec![],
                vec![vec![piece("End", Style::Body)]],
            ]
        );
    }

    #[test]
    fn odd_tags_do_no_harm() {
        assert_eq!(
            parse("<a 5>go<a/> on"),
            vec![vec![
                vec![piece("go", Style::Link { topic: 5, nth: 0 })],
                vec![piece("on", Style::Body)]
            ]]
        );
        assert_eq!(parse("a <zz 3>b"), parse("a b"));
        assert_eq!(parse("1 < 2").len(), 1);
        assert_eq!(parse("<i 0>x")[0][0][0].style, Style::Picture(0));
        assert_eq!(parse("<i 0>x")[0][1][0].text, "x", "a word of its own");
        assert_eq!(parse("<i 11>")[0][0][0].text, "|||.........");
        assert_eq!(picture_sprite(9), Some(1603));
        assert_eq!(picture_sprite(16), picture_sprite(15), "a data quirk");
        assert_eq!(picture_sprite(20), Some(1614));
        assert_eq!(picture_sprite(21), None);
        assert!(parse("").is_empty());
    }
}
