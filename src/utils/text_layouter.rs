//! Width-aware, Unicode grapheme-safe text layout builder.
//!
//! This module provides [`TextLayouter`] and [`ListBuilder`] for assembling
//! structured text (lines, paragraphs, indented blocks, horizontal separators,
//! and nested bulleted lists) and wrapping it at render time to arbitrary
//! column widths.

use nemesis::NemesisError;
use thoth::Thoth;

use crate::utils::text_layouter::bullet_chars::ascii::MINUS;

const DEFAULT_SPACES_PER_TAB: u8 = 4;

/// Popular characters to use as bullets in lists, ready for use with [`ListBuilder::set_symbol`].
///
/// # Examples
///
/// ```
/// use athena::text_layouter::{TextLayouter, bullet_chars::ascii::ASTERISK};
/// use thoth::Thoth;
///
/// let thoth = Thoth::new().unwrap();
/// let mut layout = TextLayouter::new(24);
/// layout.list(|l| {
///     l.list_member("Parent").sublist(|sub| {
///         sub.set_symbol(ASTERISK).list_member("Child");
///     });
/// });
///
/// assert_eq!(layout.render(&thoth).unwrap(), "- Parent\n    * Child\n");
/// ```
pub mod bullet_chars {
    /// ASCII characters for bullets in lists
    pub mod ascii {
        /// The '*' character
        pub const ASTERISK: char = '*';
        /// The '-' character
        pub const MINUS: char = '-';
        /// The '+' character
        pub const PLUS: char = '+';
    }

    /// Unicode characters for bullets in lists
    pub mod unicode {
        /// The '•' character
        pub const BULLET: char = '•';
        /// The '‣' character
        pub const TRIANGULAR_BULLET: char = '‣';
        /// The '⁃' character
        pub const HYPEN_BULLET: char = '⁃';
        /// The '⁌' character
        pub const BLACK_LEFTWARDS_BULLET: char = '⁌';
        /// The '⁍' character
        pub const BLACK_RIGHTWARDS_BULLET: char = '⁍';
        /// The '◘' character
        pub const INVERSE_BULLET: char = '◘';
        /// The '◦' character
        pub const WHITE_BULLET: char = '◦';
        /// The '⦾' character
        pub const CIRCLED_WHITE_BULLET: char = '⦾';
        /// The '⦿' character
        pub const CIRCLED_BULLET: char = '⦿';
        /// The '◉' character
        pub const FISHEYE: char = '◉';
    }
}

#[derive(Debug, Clone)]
enum LayoutNode {
    Text {
        text: String,
        indent: u8,
    },
    ListItem {
        symbol: char,
        text: String,
        indent: u8,
    },
    Newline,
    BlankLine,
    Separator {
        ch: char,
        indent: u8,
    },
}

struct LinePrefix<'a> {
    text: &'a str,
    width: usize,
}

/// A width-aware, Unicode grapheme-safe text layout builder.
///
/// `TextLayouter` stores semantic layout nodes (text, line breaks, separators,
/// and list items) and performs word wrapping at render time via
/// [`TextLayouter::render`] or [`TextLayouter::render_at`]. Because wrapping is
/// deferred until rendering, a single layout can be rendered cleanly at
/// multiple target widths.
///
/// # Defaults
///
/// - **Spaces per tab stop**: `4` (configurable via [`TextLayouter::set_spaces_per_tab`])
/// - **Separator character**: `'-'` (configurable via [`TextLayouter::set_separator`])
/// - **Indentation level**: `0`
/// - **List bullet symbol**: `'-'` (configurable per list via [`ListBuilder::set_symbol`])
///
/// # Examples
///
/// ```
/// use athena::text_layouter::TextLayouter;
/// use thoth::Thoth;
///
/// let thoth = Thoth::new().unwrap();
/// let mut layout = TextLayouter::new(24);
/// layout
///     .line("Report")
///     .separator()
///     .list(|l| {
///         l.list_member("All checks passed");
///     });
///
/// assert_eq!(
///     layout.render(&thoth).unwrap(),
///     "Report\n------------------------\n- All checks passed\n"
/// );
/// ```
pub struct TextLayouter {
    nodes: Vec<LayoutNode>,
    max_width: u16,
    spaces_per_tab: u8,
    separator: char,
    current_indent: u8,
}

impl TextLayouter {
    /// Creates a new [`TextLayouter`] with the given default maximum line width.
    ///
    /// Uses default settings of `4` spaces per indentation level, `'-'` as the
    /// default separator character, and an initial indentation level of `0`.
    ///
    /// # Arguments
    ///
    /// - `max_width`: The default maximum line width, measured in Unicode graphemes,
    ///   used by [`TextLayouter::render`].
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.line("Hello, world!");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Hello, world!\n");
    /// ```
    pub fn new(max_width: u16) -> Self {
        Self {
            nodes: Vec::with_capacity(32),
            max_width,
            spaces_per_tab: DEFAULT_SPACES_PER_TAB,
            separator: MINUS,
            current_indent: 0,
        }
    }

    /// Sets the default maximum column width used by [`TextLayouter::render`].
    ///
    /// Overwrites the width passed to [`TextLayouter::new`]. Because wrapping is
    /// performed at render time, this applies to all nodes already added as well
    /// as future nodes.
    ///
    /// # Arguments
    ///
    /// - `width`: The new default maximum line width in Unicode graphemes.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(40);
    /// layout.push("Hello from Athena").set_max_width(10);
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Hello from\nAthena");
    /// ```
    pub fn set_max_width(&mut self, width: u16) -> &mut Self {
        self.max_width = width;
        self
    }

    /// Sets how many spaces each indentation level emits (default: `4`).
    ///
    /// Applied at render time to all indented text, list items, and separators.
    ///
    /// # Arguments
    ///
    /// - `spaces`: The number of space characters emitted per indentation level.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.set_spaces_per_tab(2).indent().line("Indented");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "  Indented\n");
    /// ```
    pub fn set_spaces_per_tab(&mut self, spaces: u8) -> &mut Self {
        self.spaces_per_tab = spaces;
        self
    }

    /// Sets the default character used by subsequent [`TextLayouter::separator`] calls (default: `'-'`).
    ///
    /// Separators already added to the layout retain the character that was active
    /// when they were emitted.
    ///
    /// # Arguments
    ///
    /// - `ch`: The character to repeat for default horizontal separators.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(5);
    /// layout.set_separator('=').separator();
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "=====\n");
    /// ```
    pub fn set_separator(&mut self, ch: char) -> &mut Self {
        self.separator = ch;
        self
    }

    /// Reserves capacity for at least `additional` more layout nodes.
    ///
    /// Use this when building large documents to avoid repeated internal
    /// reallocations.
    ///
    /// # Arguments
    ///
    /// - `additional`: The minimum number of extra layout nodes to reserve space for.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.reserve(16).line("Ready");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Ready\n");
    /// ```
    pub fn reserve(&mut self, additional: usize) -> &mut Self {
        self.nodes.reserve(additional);
        self
    }

    /// Clears all layout nodes and resets indentation back to `0`.
    ///
    /// Preserves configuration (`max_width`, `spaces_per_tab`, `separator`) and
    /// previously allocated node capacity so the layouter can be reused.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.indent().line("Old").clear().line("New");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "New\n");
    /// ```
    pub fn clear(&mut self) -> &mut Self {
        self.nodes.clear();
        self.current_indent = 0;
        self
    }

    /// Appends inline text at the current indentation level without a trailing newline.
    ///
    /// Consecutive `push` calls continue on the same line until wrapped or broken
    /// by a newline or block element. Embedded `\n` and `\r\n` line breaks inside
    /// `text` are honored.
    ///
    /// # Arguments
    ///
    /// - `text`: The text slice or string to append.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.push("Hello, ").push("world and\na new line!");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Hello, world and\na new line!");
    /// ```
    pub fn push(&mut self, text: impl AsRef<str>) -> &mut Self {
        self.nodes.push(LayoutNode::Text {
            text: text.as_ref().to_string(),
            indent: self.current_indent,
        });
        self
    }

    /// Appends text at the current indentation level followed by a newline.
    ///
    /// Equivalent to calling [`TextLayouter::push`] followed by [`TextLayouter::newline`].
    ///
    /// # Arguments
    ///
    /// - `text`: The text to append before the newline.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.line("First").line("Second");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "First\nSecond\n");
    /// ```
    pub fn line(&mut self, text: impl AsRef<str>) -> &mut Self {
        self.push(text).newline()
    }

    /// Appends text at the current indentation level followed by a blank line.
    ///
    /// Equivalent to calling [`TextLayouter::push`] followed by [`TextLayouter::blank_line`].
    ///
    /// # Arguments
    ///
    /// - `text`: The paragraph text to append.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.paragraph("Intro").line("Body");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Intro\n\nBody\n");
    /// ```
    pub fn paragraph(&mut self, text: impl AsRef<str>) -> &mut Self {
        self.push(text).blank_line()
    }

    /// Ends the current line by emitting a newline character.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.push("Line 1").newline().push("Line 2");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Line 1\nLine 2");
    /// ```
    pub fn newline(&mut self) -> &mut Self {
        self.nodes.push(LayoutNode::Newline);
        self
    }

    /// Guarantees an empty line after the current content.
    ///
    /// If the current line already has content, ends it and inserts an empty line
    /// (`"\n\n"`). If already at the start of a line, inserts a single newline (`"\n"`).
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.line("First").blank_line().line("Second");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "First\n\nSecond\n");
    /// ```
    pub fn blank_line(&mut self) -> &mut Self {
        self.nodes.push(LayoutNode::BlankLine);
        self
    }

    /// Emits a block-aligned horizontal separator using the configured separator character.
    ///
    /// Starts on a fresh line if called mid-line, indents to the current level,
    /// repeats the configured separator character (default: `'-'`) up to `max_width`
    /// (at least once), and ends with a newline.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(6);
    /// layout.line("Title").separator();
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Title\n------\n");
    /// ```
    pub fn separator(&mut self) -> &mut Self {
        let ch = self.separator;
        self.separator_with(ch)
    }

    /// Emits a block-aligned horizontal separator using `ch`.
    ///
    /// Starts on a fresh line if called mid-line, indents to the current level,
    /// repeats `ch` up to `max_width` (at least once), and ends with a newline.
    /// Does not modify the default separator character set by [`TextLayouter::set_separator`].
    ///
    /// # Arguments
    ///
    /// - `ch`: The character to repeat across the separator line.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(6);
    /// layout.line("Title").separator_with('=');
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Title\n======\n");
    /// ```
    pub fn separator_with(&mut self, ch: char) -> &mut Self {
        self.nodes.push(LayoutNode::Separator {
            ch,
            indent: self.current_indent,
        });
        self
    }

    /// Increases the active indentation level by one tab stop (saturating at `u8::MAX`).
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.line("Outer").indent().line("Inner");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Outer\n    Inner\n");
    /// ```
    pub fn indent(&mut self) -> &mut Self {
        self.current_indent = self.current_indent.saturating_add(1);
        self
    }

    /// Decreases the active indentation level by one tab stop (saturating at `0`).
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.indent().line("Inner").dedent().line("Outer");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "    Inner\nOuter\n");
    /// ```
    pub fn dedent(&mut self) -> &mut Self {
        self.current_indent = self.current_indent.saturating_sub(1);
        self
    }

    /// Explicitly sets the active indentation level.
    ///
    /// # Arguments
    ///
    /// - `level`: The indentation depth in tab stops (each stop emits `spaces_per_tab` spaces).
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.set_indent(2).line("Nested");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "        Nested\n");
    /// ```
    pub fn set_indent(&mut self, level: u8) -> &mut Self {
        self.current_indent = level;
        self
    }

    /// Runs `f` with the indentation level increased by one, then restores it.
    ///
    /// # Arguments
    ///
    /// - `f`: A closure receiving `&mut Self` to append content at the increased indentation level.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout
    ///     .line("Header")
    ///     .indented(|b| {
    ///         b.line("Body");
    ///     })
    ///     .line("Footer");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Header\n    Body\nFooter\n");
    /// ```
    pub fn indented(&mut self, f: impl FnOnce(&mut Self)) -> &mut Self {
        self.indent();
        f(self);
        self.dedent();
        self
    }

    /// Opens a scoped bulleted list builder at the current indentation level.
    ///
    /// Top-level lists default to `'-'` as their bullet symbol, which can be
    /// changed inside the closure via [`ListBuilder::set_symbol`].
    ///
    /// # Arguments
    ///
    /// - `f`: A closure receiving a [`ListBuilder`] for adding list items and nested sublists.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.list(|l| {
    ///     l.list_member("First").list_member("Second");
    /// });
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "- First\n- Second\n");
    /// ```
    pub fn list(&mut self, f: impl FnOnce(&mut ListBuilder<'_>)) -> &mut Self {
        let mut builder = ListBuilder {
            layout: self,
            symbol: MINUS,
        };
        f(&mut builder);
        self
    }

    /// Renders the layout at its configured default `max_width`.
    ///
    /// Does not consume or mutate the layouter, so the same document can be
    /// rendered repeatedly.
    ///
    /// # Arguments
    ///
    /// - `thoth`: A [`Thoth`] instance used for Unicode grapheme segmentation.
    ///
    /// # Errors
    ///
    /// Returns a [`NemesisError`] if [`Thoth`] fails to segment any text node.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(10);
    /// layout.push("Hello world");
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "Hello\nworld");
    /// ```
    pub fn render(&self, thoth: &Thoth) -> Result<String, NemesisError> {
        self.render_at(self.max_width, thoth)
    }

    /// Renders the layout wrapped to `max_width` columns without changing the stored default width.
    ///
    /// # Arguments
    ///
    /// - `max_width`: The maximum line width in Unicode graphemes for this render pass.
    /// - `thoth`: A [`Thoth`] instance used for Unicode grapheme segmentation.
    ///
    /// # Errors
    ///
    /// Returns a [`NemesisError`] if [`Thoth`] fails to segment any text node.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(40);
    /// layout.push("Hello world");
    ///
    /// assert_eq!(layout.render_at(10, &thoth).unwrap(), "Hello\nworld");
    /// assert_eq!(layout.render_at(20, &thoth).unwrap(), "Hello world");
    /// ```
    pub fn render_at(&self, max_width: u16, thoth: &Thoth) -> Result<String, NemesisError> {
        let max_width = usize::from(max_width);
        let mut out = String::new();
        let mut col = 0usize;

        for node in &self.nodes {
            match node {
                LayoutNode::Text { text, indent } => {
                    self.render_text(&mut out, &mut col, text, *indent, max_width, thoth)?;
                }
                LayoutNode::ListItem {
                    symbol,
                    text,
                    indent,
                } => {
                    self.render_list_item(
                        &mut out, &mut col, *symbol, text, *indent, max_width, thoth,
                    )?;
                }
                LayoutNode::Newline => {
                    out.push('\n');
                    col = 0;
                }
                LayoutNode::BlankLine => {
                    if col > 0 {
                        out.push_str("\n\n");
                    } else {
                        out.push('\n');
                    }
                    col = 0;
                }
                LayoutNode::Separator { ch, indent } => {
                    self.render_separator(&mut out, &mut col, *ch, *indent, max_width);
                }
            }
        }

        Ok(out)
    }

    fn indent_len(&self, indent: u8) -> usize {
        usize::from(indent) * usize::from(self.spaces_per_tab)
    }

    fn render_separator(
        &self,
        out: &mut String,
        col: &mut usize,
        ch: char,
        indent: u8,
        max_width: usize,
    ) {
        if *col > 0 {
            out.push('\n');
            *col = 0;
        }
        let indent_len = self.indent_len(indent);
        for _ in 0..indent_len {
            out.push(' ');
        }
        let repeat_count = max_width.saturating_sub(indent_len).max(1);
        let mut buf = [0u8; 4];
        let ch_str = ch.encode_utf8(&mut buf);
        for _ in 0..repeat_count {
            out.push_str(ch_str);
        }
        out.push('\n');
        *col = 0;
    }

    fn render_text(
        &self,
        out: &mut String,
        col: &mut usize,
        text: &str,
        indent: u8,
        max_width: usize,
        thoth: &Thoth,
    ) -> Result<(), NemesisError> {
        let indent_len = self.indent_len(indent);
        let indent_spaces = " ".repeat(indent_len);

        for (idx, raw_line) in text.split('\n').enumerate() {
            if idx > 0 {
                out.push('\n');
                *col = 0;
            }
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            if line.is_empty() {
                continue;
            }

            let first_prefix = if *col == 0 {
                LinePrefix {
                    text: &indent_spaces,
                    width: indent_len,
                }
            } else {
                LinePrefix { text: "", width: 0 }
            };
            let cont_prefix = LinePrefix {
                text: &indent_spaces,
                width: indent_len,
            };

            self.write_wrapped_line(
                out,
                col,
                line,
                &first_prefix,
                &cont_prefix,
                max_width,
                thoth,
            )?;
        }

        Ok(())
    }

    fn render_list_item(
        &self,
        out: &mut String,
        col: &mut usize,
        symbol: char,
        text: &str,
        indent: u8,
        max_width: usize,
        thoth: &Thoth,
    ) -> Result<(), NemesisError> {
        if *col > 0 {
            out.push('\n');
            *col = 0;
        }

        let indent_len = self.indent_len(indent);
        let indent_spaces = " ".repeat(indent_len);
        let first_prefix_str = format!("{indent_spaces}{symbol} ");
        let cont_prefix_str = " ".repeat(indent_len + 2);
        let prefix_width = indent_len + 2;

        if text.is_empty() {
            out.push_str(&indent_spaces);
            out.push(symbol);
            out.push('\n');
            *col = 0;
            return Ok(());
        }

        let cont_prefix = LinePrefix {
            text: &cont_prefix_str,
            width: prefix_width,
        };

        for (idx, raw_line) in text.split('\n').enumerate() {
            if idx > 0 {
                out.push('\n');
                *col = 0;
            }
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            if line.is_empty() {
                if idx == 0 {
                    out.push_str(&indent_spaces);
                    out.push(symbol);
                    *col = indent_len + 1;
                }
                continue;
            }

            let first_prefix = if idx == 0 {
                LinePrefix {
                    text: &first_prefix_str,
                    width: prefix_width,
                }
            } else {
                LinePrefix {
                    text: &cont_prefix_str,
                    width: prefix_width,
                }
            };

            self.write_wrapped_line(
                out,
                col,
                line,
                &first_prefix,
                &cont_prefix,
                max_width,
                thoth,
            )?;
        }

        out.push('\n');
        *col = 0;
        Ok(())
    }

    fn write_wrapped_line(
        &self,
        out: &mut String,
        col: &mut usize,
        line: &str,
        first_prefix: &LinePrefix<'_>,
        cont_prefix: &LinePrefix<'_>,
        max_width: usize,
        thoth: &Thoth,
    ) -> Result<(), NemesisError> {
        // Fast path: Assume ASCII
        if line.is_ascii() && *col + first_prefix.width + line.len() <= max_width {
            out.push_str(first_prefix.text);
            out.push_str(line);
            *col += first_prefix.width + line.len();
            return Ok(());
        }

        let graphemes = thoth.segment(line)?;
        if *col + first_prefix.width + graphemes.len() <= max_width {
            out.push_str(first_prefix.text);
            out.push_str(line);
            *col += first_prefix.width + graphemes.len();
            return Ok(());
        }

        let mut cursor = 0;
        let mut is_first_chunk = true;
        while cursor < graphemes.len() {
            let prefix = if is_first_chunk {
                first_prefix
            } else {
                cont_prefix
            };
            let remaining = graphemes.len() - cursor;
            let used = *col + prefix.width;

            if used >= max_width && *col > 0 {
                out.push('\n');
                *col = 0;
                is_first_chunk = false;
                if is_whitespace(&graphemes[cursor]) {
                    cursor += 1;
                }
                continue;
            }

            // Always allow at least 1 grapheme on a fresh line to prevent infinite loops
            // when indent_len >= max_width or max_width == 0
            let avail = max_width.saturating_sub(used).max(1);

            if remaining <= avail {
                out.push_str(prefix.text);
                for g in &graphemes[cursor..] {
                    out.push_str(g);
                }
                *col += prefix.width + remaining;
                break;
            }

            // Search up to and including `cursor + avail` so whitespace right at the boundary
            // lets all `avail` preceding graphemes stay on this line
            let break_offset = graphemes[cursor..=cursor + avail]
                .iter()
                .rposition(|g| is_whitespace(g));

            match break_offset {
                Some(ws) if ws > 0 => {
                    out.push_str(prefix.text);
                    for g in &graphemes[cursor..cursor + ws] {
                        out.push_str(g);
                    }
                    out.push('\n');
                    *col = 0;
                    is_first_chunk = false;
                    cursor += ws + 1;
                }
                Some(0) if *col > 0 => {
                    out.push('\n');
                    *col = 0;
                    is_first_chunk = false;
                    cursor += 1;
                }
                None if *col > 0 => {
                    out.push('\n');
                    *col = 0;
                    is_first_chunk = false;
                }
                _ => {
                    out.push_str(prefix.text);
                    for g in &graphemes[cursor..cursor + avail] {
                        out.push_str(g);
                    }
                    out.push('\n');
                    *col = 0;
                    is_first_chunk = false;
                    cursor += avail;
                }
            }
        }

        Ok(())
    }
}

/// Scoped builder for bulleted lists inside a [`TextLayouter`].
///
/// Created via [`TextLayouter::list`] or [`ListBuilder::sublist`]. Top-level
/// lists start with `'-'` as their bullet symbol, and nested sublists inherit
/// their parent's active symbol.
///
/// You can find a selection of ready to use symbols in `text_layouter::bullet_chars`.
///
/// # Examples
///
/// ```
/// use athena::text_layouter::TextLayouter;
/// use thoth::Thoth;
///
/// let thoth = Thoth::new().unwrap();
/// let mut layout = TextLayouter::new(24);
/// layout.list(|l| {
///     l.list_member("Parent").sublist(|sub| {
///         sub.set_symbol('*').list_member("Child");
///     });
/// });
///
/// assert_eq!(layout.render(&thoth).unwrap(), "- Parent\n    * Child\n");
/// ```
pub struct ListBuilder<'a> {
    layout: &'a mut TextLayouter,
    symbol: char,
}

impl ListBuilder<'_> {
    /// Overrides the bullet symbol for subsequent items in this list and its sublists.
    ///
    /// Does not alter items already emitted or the bullet symbol of any enclosing parent list.
    ///
    /// You can find a selection of ready to use symbols in `text_layouter::bullet_chars`.
    ///
    /// # Arguments
    ///
    /// - `symbol`: The character used as the bullet prefix before each item.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(20);
    /// layout.list(|l| {
    ///     l.set_symbol('*').list_member("Starred");
    /// });
    ///
    /// assert_eq!(layout.render(&thoth).unwrap(), "* Starred\n");
    /// ```
    pub fn set_symbol(&mut self, symbol: char) -> &mut Self {
        self.symbol = symbol;
        self
    }

    /// Appends a list item with hanging-indent alignment on wrapped and multi-line text.
    ///
    /// Starts on a fresh line if the layouter is currently mid-line, prefixes the
    /// first line with `<symbol> `, aligns continuation lines beneath the item text,
    /// and always ends with a newline.
    ///
    /// # Arguments
    ///
    /// - `text`: The text content of the list item.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(16);
    /// layout.list(|l| {
    ///     l.list_member("Wraps cleanly here");
    /// });
    ///
    /// assert_eq!(
    ///     layout.render(&thoth).unwrap(),
    ///     "- Wraps cleanly\n  here\n"
    /// );
    /// ```
    pub fn list_member(&mut self, text: impl AsRef<str>) -> &mut Self {
        self.layout.nodes.push(LayoutNode::ListItem {
            symbol: self.symbol,
            text: text.as_ref().to_string(),
            indent: self.layout.current_indent,
        });
        self
    }

    /// Opens an arbitrarily nested sublist indented one level deeper.
    ///
    /// Inherits the current list's bullet symbol by default; calling [`ListBuilder::set_symbol`]
    /// inside the sublist only affects that sublist and its descendants.
    ///
    /// # Arguments
    ///
    /// - `f`: A closure receiving a nested [`ListBuilder`] for adding child items or deeper sublists.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(24);
    /// layout.list(|l| {
    ///     l.list_member("Top")
    ///         .sublist(|sub| {
    ///             sub.set_symbol('*').list_member("Nested");
    ///         })
    ///         .list_member("Back");
    /// });
    ///
    /// assert_eq!(
    ///     layout.render(&thoth).unwrap(),
    ///     "- Top\n    * Nested\n- Back\n"
    /// );
    /// ```
    pub fn sublist(&mut self, f: impl FnOnce(&mut ListBuilder<'_>)) -> &mut Self {
        self.layout.indent();
        {
            let mut sub = ListBuilder {
                layout: self.layout,
                symbol: self.symbol,
            };
            f(&mut sub);
        }
        self.layout.dedent();
        self
    }
}

fn is_whitespace(s: &str) -> bool {
    s.chars().any(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_text_layout() {
        let thoth = Thoth::new().unwrap();
        let mut layout = TextLayouter::new(24);
        layout
            .push("First line!")
            .newline()
            .push("Second line!")
            .push("Still second line!");
        assert_eq!(
            layout.render(&thoth).unwrap(),
            "First line!\nSecond line!Still second\nline!"
        );

        layout
            .newline()
            .push("Short text.")
            .push(" Followed by a longer text that in itself is much longer than the defined maximum width for the TextFormatter struct.");
        assert_eq!(
            layout.render(&thoth).unwrap(),
            "First line!\n\
             Second line!Still second\n\
             line!\n\
             Short text. Followed by\n\
             a longer text that in\n\
             itself is much longer\n\
             than the defined maximum\n\
             width for the\n\
             TextFormatter struct."
        );
    }

    #[test]
    fn indented_text_layout() {
        let thoth = Thoth::new().unwrap();
        let mut layout = TextLayouter::new(24);
        layout.line("First line!").indented(|b| {
            b.push("Second line!").push("No longer fits second line!");
        });

        assert_eq!(
            layout.render(&thoth).unwrap(),
            concat!(
                "First line!\n",
                "    Second line!No\n",
                "    longer fits second\n",
                "    line!",
            )
        );
    }

    #[test]
    fn nested_indentation_and_dedent_safety() {
        let thoth = Thoth::new().unwrap();
        let mut layout = TextLayouter::new(30);
        layout
            .dedent() // saturates safely at 0
            .line("Root")
            .indented(|b| {
                b.line("Level 1").indented(|inner| {
                    inner.line("Level 2");
                });
                b.line("Back to 1");
            })
            .line("Back to root");

        assert_eq!(
            layout.render(&thoth).unwrap(),
            "Root\n    Level 1\n        Level 2\n    Back to 1\nBack to root\n"
        );
    }

    #[test]
    fn render_at_different_widths() {
        let thoth = Thoth::new().unwrap();
        let mut layout = TextLayouter::new(24);
        layout.line("Argos Report").separator().indented(|b| {
            b.separator().list(|l| {
                l.list_member("areia failed tests/base.rs");
            });
        });

        assert_eq!(
            layout.render(&thoth).unwrap(),
            concat!(
                "Argos Report\n",
                "------------------------\n",
                "    --------------------\n",
                "    - areia failed\n",
                "      tests/base.rs\n",
            )
        );

        assert_eq!(
            layout.render_at(40, &thoth).unwrap(),
            concat!(
                "Argos Report\n",
                "----------------------------------------\n",
                "    ------------------------------------\n",
                "    - areia failed tests/base.rs\n",
            )
        );
    }

    #[test]
    fn list_default_custom_and_nested_sublists() {
        let thoth = Thoth::new().unwrap();
        let mut layout = TextLayouter::new(24);
        layout.list(|l| {
            l.list_member("First item that wraps neatly")
                .sublist(|sub| {
                    sub.set_symbol('*')
                        .list_member("Nested item wrapping under text")
                        .sublist(|deep| {
                            deep.list_member("Deep item");
                        });
                })
                .list_member("Back to dash");
        });

        assert_eq!(
            layout.render(&thoth).unwrap(),
            concat!(
                "- First item that wraps\n",
                "  neatly\n",
                "    * Nested item\n",
                "      wrapping under\n",
                "      text\n",
                "        * Deep item\n",
                "- Back to dash\n",
            )
        );
    }

    #[test]
    fn separators_paragraphs_and_blank_lines() {
        let thoth = Thoth::new().unwrap();
        let mut layout = TextLayouter::new(12);
        layout
            .reserve(8)
            .set_spaces_per_tab(2)
            .set_separator('=')
            .push("Header")
            .separator()
            .indented(|b| {
                b.paragraph("Body text");
            })
            .line("After para")
            .blank_line()
            .separator_with('~')
            .line("End");

        assert_eq!(
            layout.render(&thoth).unwrap(),
            concat!(
                "Header\n",
                "============\n",
                "  Body text\n",
                "\n",
                "After para\n",
                "\n",
                "~~~~~~~~~~~~\n",
                "End\n",
            )
        );
    }

    #[test]
    fn edge_cases_crlf_long_words_zero_width_unicode_and_reuse() {
        let thoth = Thoth::new().unwrap();
        // Owned Thoth + CRLF + embedded newlines
        let mut layout = TextLayouter::new(20);
        layout.line("line1\r\nline2");
        assert_eq!(layout.render(&thoth).unwrap(), "line1\nline2\n");

        // Reuse with clear() + single word longer than max_width
        layout.clear().set_max_width(5).push("abcdefghij");
        assert_eq!(layout.render(&thoth).unwrap(), "abcde\nfghij");

        // indent_len >= max_width and max_width == 0 must terminate cleanly
        layout.clear().set_indent(3).push("ab");
        assert_eq!(
            layout.render_at(4, &thoth).unwrap(),
            "            a\n            b"
        );
        assert_eq!(
            layout.render_at(0, &thoth).unwrap(),
            "            a\n            b"
        );

        // Multi-byte UTF-8 / grapheme width (each accented char is 1 grapheme, 2 bytes)
        layout.clear().set_max_width(5).push("ééééé");
        assert_eq!(layout.render(&thoth).unwrap(), "ééééé");
    }
}
