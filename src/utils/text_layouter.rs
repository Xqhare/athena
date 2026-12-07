//! Width-aware, Unicode grapheme-safe text layout builder.
//!
//! This module provides [`TextLayouter`] and [`ListBuilder`] for assembling
//! structured text (lines, paragraphs, Markdown headers, indented blocks,
//! horizontal separators, and nested bulleted lists) and wrapping it at render
//! time to arbitrary column widths.

use nemesis::NemesisError;
use thoth::Thoth;

use crate::utils::text_layouter::bullet_chars::ascii::MINUS;

const DEFAULT_SPACES_PER_TAB: u8 = 4;
const DEFAULT_HEADER_DEPTH: u8 = 1;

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
    Header {
        text: String,
        depth: u8,
        indent: u8,
    },
}

struct LinePrefix<'a> {
    text: &'a str,
    width: usize,
}

struct RenderCtx<'a> {
    out: String,
    col: usize,
    max_width: usize,
    thoth: &'a Thoth,
}

/// A width-aware, Unicode grapheme-safe text layout builder.
///
/// `TextLayouter` stores semantic layout nodes (text, line breaks, headers,
/// separators, and list items) and performs word wrapping at render time via
/// [`TextLayouter::render`] or [`TextLayouter::render_at`]. Because wrapping is
/// deferred until rendering, a single layout can be rendered cleanly at
/// multiple target widths.
///
/// # Defaults
///
/// - **Spaces per tab stop**: `4` (configurable via [`TextLayouter::set_spaces_per_tab`])
/// - **Separator character**: `'-'` (configurable via [`TextLayouter::set_separator`])
/// - **Indentation level**: `0`
/// - **Header depth**: `1` (configurable via [`TextLayouter::set_header_depth`])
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
    current_header_depth: u8,
}

impl TextLayouter {
    /// Creates a new [`TextLayouter`] with the given default maximum line width.
    ///
    /// Uses default settings of `4` spaces per indentation level, `'-'` as the
    /// default separator character, an initial indentation level of `0`, and an
    /// initial header depth of `1`.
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
    #[must_use]
    pub fn new(max_width: u16) -> Self {
        Self {
            nodes: Vec::with_capacity(32),
            max_width,
            spaces_per_tab: DEFAULT_SPACES_PER_TAB,
            separator: MINUS,
            current_indent: 0,
            current_header_depth: DEFAULT_HEADER_DEPTH,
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

    /// Clears all layout nodes and resets indentation back to `0` and header depth
    /// back to `1`.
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
        self.current_header_depth = DEFAULT_HEADER_DEPTH;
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

    /// Sets the active Markdown header depth for subsequent [`TextLayouter::header`]
    /// and [`TextLayouter::headed`] calls (default: `1`).
    ///
    /// Depths are 1-based (`1` emits `#`, `2` emits `##`, and so on). Passing `0`
    /// clamps silently to `1`. Depths are allowed up to `u8::MAX`, though depths
    /// above `6` exceed standard Markdown heading levels (`h1`–`h6`) and will break
    /// standard Markdown heading rendering.
    ///
    /// # Arguments
    ///
    /// - `depth`: The new active header depth (clamped to at least `1`).
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(30);
    /// layout
    ///     .set_header_depth(2)
    ///     .headed("Section", |b| {
    ///         b.header("Subsection");
    ///     });
    ///
    /// assert_eq!(
    ///     layout.render(&thoth).unwrap(),
    ///     "## Section\n### Subsection\n"
    /// );
    /// ```
    pub fn set_header_depth(&mut self, depth: u8) -> &mut Self {
        self.current_header_depth = depth.max(1);
        self
    }

    /// Emits a block-aligned Markdown header at the active header depth.
    ///
    /// Starts on a fresh line if called mid-line, indents to the current level,
    /// prefixes the text with `#` repeated for the active header depth followed by
    /// a space, wraps long lines with a hanging indent, and ends with a single newline.
    ///
    /// Note that depths above `6` are permitted up to `u8::MAX`, but exceed standard
    /// Markdown heading levels (`h1`–`h6`) and will break standard Markdown heading
    /// rendering.
    ///
    /// # Arguments
    ///
    /// - `text`: The header text.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(24);
    /// layout.header("Overview").line("Body text");
    ///
    /// assert_eq!(
    ///     layout.render(&thoth).unwrap(),
    ///     "# Overview\nBody text\n"
    /// );
    /// ```
    pub fn header(&mut self, text: impl AsRef<str>) -> &mut Self {
        let depth = self.current_header_depth;
        self.header_with_depth(text, depth)
    }

    /// Emits a block-aligned Markdown header at an explicit depth without modifying
    /// the active header depth.
    ///
    /// Depths are 1-based (`1` emits `#`, `2` emits `##`, and so on). Passing `0`
    /// clamps silently to `1`. Depths above `6` are permitted up to `u8::MAX`, but
    /// exceed standard Markdown heading levels (`h1`–`h6`) and will break standard
    /// Markdown heading rendering.
    ///
    /// # Arguments
    ///
    /// - `text`: The header text.
    /// - `depth`: The header depth (clamped to at least `1`).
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
    ///     .header_with_depth("Details", 2)
    ///     .header("Top Level");
    ///
    /// assert_eq!(
    ///     layout.render(&thoth).unwrap(),
    ///     "## Details\n# Top Level\n"
    /// );
    /// ```
    pub fn header_with_depth(&mut self, text: impl AsRef<str>, depth: u8) -> &mut Self {
        self.nodes.push(LayoutNode::Header {
            text: text.as_ref().to_string(),
            depth: depth.max(1),
            indent: self.current_indent,
        });
        self
    }

    /// Emits a header at the active depth and runs `f` with the header depth increased
    /// by one (saturating at `u8::MAX`), then restores the previous depth.
    ///
    /// Does not modify the active indentation level; compose with
    /// [`TextLayouter::indented`] inside `f` if indented body content is desired.
    ///
    /// Note that nesting past depth `6` is permitted up to `u8::MAX`, but exceeds
    /// standard Markdown heading levels (`h1`–`h6`) and will break standard Markdown
    /// heading rendering.
    ///
    /// # Arguments
    ///
    /// - `title`: The header text emitted for this section.
    /// - `f`: A closure receiving `&mut Self` to append section content at the deeper header depth.
    ///
    /// # Examples
    ///
    /// ```
    /// use athena::text_layouter::TextLayouter;
    /// use thoth::Thoth;
    ///
    /// let thoth = Thoth::new().unwrap();
    /// let mut layout = TextLayouter::new(30);
    /// layout.headed("Report", |sec| {
    ///     sec.line("Summary").headed("Details", |sub| {
    ///         sub.line("All checks passed");
    ///     });
    /// });
    ///
    /// assert_eq!(
    ///     layout.render(&thoth).unwrap(),
    ///     "# Report\nSummary\n## Details\nAll checks passed\n"
    /// );
    /// ```
    pub fn headed(&mut self, title: impl AsRef<str>, f: impl FnOnce(&mut Self)) -> &mut Self {
        let prev_depth = self.current_header_depth;
        self.header_with_depth(title, prev_depth);
        self.current_header_depth = prev_depth.saturating_add(1);
        f(self);
        self.current_header_depth = prev_depth;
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
    /// Renders the layout at its configured default `max_width`.
    ///
    /// Expects all text nodes to be valid UTF. Panics otherwise.
    ///
    /// Does not consume or mutate the layouter, so the same document can be
    /// rendered repeatedly.
    ///
    /// # Note
    ///
    /// This is a convenience function if all content is known to be valid UTF.
    /// It replaces `layouter.render(&thoth).expect("Valid UTF")` in your code, while behaving the
    /// exact same.
    ///
    /// # Arguments
    ///
    /// - `thoth`: A [`Thoth`] instance used for Unicode grapheme segmentation.
    ///
    /// # Panics
    ///
    /// Panics if [`Thoth`] fails to segment any text node.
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
    /// assert_eq!(layout.render_with_valid_utf(&thoth), "Hello\nworld");
    /// ```
    #[must_use]
    pub fn render_with_valid_utf(&self, thoth: &Thoth) -> String {
        self.render_at(self.max_width, thoth)
            .expect("Expecting valid UTF!")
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
        let mut ctx = RenderCtx {
            out: String::new(),
            col: 0,
            max_width: usize::from(max_width),
            thoth,
        };

        for node in &self.nodes {
            match node {
                LayoutNode::Text { text, indent } => {
                    self.render_text(&mut ctx, text, *indent)?;
                }
                LayoutNode::ListItem {
                    symbol,
                    text,
                    indent,
                } => {
                    self.render_list_item(&mut ctx, *symbol, text, *indent)?;
                }
                LayoutNode::Newline => {
                    ctx.out.push('\n');
                    ctx.col = 0;
                }
                LayoutNode::BlankLine => {
                    if ctx.col > 0 {
                        ctx.out.push_str("\n\n");
                    } else {
                        ctx.out.push('\n');
                    }
                    ctx.col = 0;
                }
                LayoutNode::Separator { ch, indent } => {
                    self.render_separator(&mut ctx, *ch, *indent);
                }
                LayoutNode::Header {
                    text,
                    depth,
                    indent,
                } => {
                    self.render_header(&mut ctx, *depth, text, *indent)?;
                }
            }
        }

        Ok(ctx.out)
    }

    fn indent_len(&self, indent: u8) -> usize {
        usize::from(indent) * usize::from(self.spaces_per_tab)
    }

    fn render_separator(&self, ctx: &mut RenderCtx<'_>, ch: char, indent: u8) {
        if ctx.col > 0 {
            ctx.out.push('\n');
            ctx.col = 0;
        }
        let indent_len = self.indent_len(indent);
        for _ in 0..indent_len {
            ctx.out.push(' ');
        }
        let repeat_count = ctx.max_width.saturating_sub(indent_len).max(1);
        let mut buf = [0u8; 4];
        let ch_str = ch.encode_utf8(&mut buf);
        for _ in 0..repeat_count {
            ctx.out.push_str(ch_str);
        }
        ctx.out.push('\n');
        ctx.col = 0;
    }

    fn render_text(
        &self,
        ctx: &mut RenderCtx<'_>,
        text: &str,
        indent: u8,
    ) -> Result<(), NemesisError> {
        let indent_len = self.indent_len(indent);
        let indent_spaces = " ".repeat(indent_len);

        for (idx, raw_line) in text.split('\n').enumerate() {
            if idx > 0 {
                ctx.out.push('\n');
                ctx.col = 0;
            }
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            if line.is_empty() {
                continue;
            }

            let first_prefix = if ctx.col == 0 {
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

            ctx.write_wrapped_line(line, &first_prefix, &cont_prefix)?;
        }

        Ok(())
    }

    fn render_list_item(
        &self,
        ctx: &mut RenderCtx<'_>,
        symbol: char,
        text: &str,
        indent: u8,
    ) -> Result<(), NemesisError> {
        let mut buf = [0u8; 4];
        let marker = LinePrefix {
            text: symbol.encode_utf8(&mut buf),
            width: 1,
        };
        self.render_prefixed_block(ctx, &marker, text, indent)
    }

    fn render_header(
        &self,
        ctx: &mut RenderCtx<'_>,
        depth: u8,
        text: &str,
        indent: u8,
    ) -> Result<(), NemesisError> {
        let hashes = "#".repeat(usize::from(depth.max(1)));
        let marker = LinePrefix {
            text: &hashes,
            width: hashes.len(),
        };
        self.render_prefixed_block(ctx, &marker, text, indent)
    }

    fn render_prefixed_block(
        &self,
        ctx: &mut RenderCtx<'_>,
        marker: &LinePrefix<'_>,
        text: &str,
        indent: u8,
    ) -> Result<(), NemesisError> {
        if ctx.col > 0 {
            ctx.out.push('\n');
            ctx.col = 0;
        }

        let indent_len = self.indent_len(indent);
        let indent_spaces = " ".repeat(indent_len);
        let first_prefix_str = format!("{indent_spaces}{} ", marker.text);
        let prefix_width = indent_len + marker.width + 1;
        let cont_prefix_str = " ".repeat(prefix_width);

        if text.is_empty() {
            ctx.out.push_str(&indent_spaces);
            ctx.out.push_str(marker.text);
            ctx.out.push('\n');
            ctx.col = 0;
            return Ok(());
        }

        let cont_prefix = LinePrefix {
            text: &cont_prefix_str,
            width: prefix_width,
        };

        for (idx, raw_line) in text.split('\n').enumerate() {
            if idx > 0 {
                ctx.out.push('\n');
                ctx.col = 0;
            }
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            if line.is_empty() {
                if idx == 0 {
                    ctx.out.push_str(&indent_spaces);
                    ctx.out.push_str(marker.text);
                    ctx.col = indent_len + marker.width;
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

            ctx.write_wrapped_line(line, &first_prefix, &cont_prefix)?;
        }

        ctx.out.push('\n');
        ctx.col = 0;
        Ok(())
    }
}

impl RenderCtx<'_> {
    fn write_wrapped_line(
        &mut self,
        line: &str,
        first_prefix: &LinePrefix<'_>,
        cont_prefix: &LinePrefix<'_>,
    ) -> Result<(), NemesisError> {
        // Fast path: Assume ASCII
        if line.is_ascii() && self.col + first_prefix.width + line.len() <= self.max_width {
            self.out.push_str(first_prefix.text);
            self.out.push_str(line);
            self.col += first_prefix.width + line.len();
            return Ok(());
        }

        let graphemes = self.thoth.segment(line)?;
        if self.col + first_prefix.width + graphemes.len() <= self.max_width {
            self.out.push_str(first_prefix.text);
            self.out.push_str(line);
            self.col += first_prefix.width + graphemes.len();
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
            let used = self.col + prefix.width;

            if used >= self.max_width && self.col > 0 {
                self.out.push('\n');
                self.col = 0;
                is_first_chunk = false;
                if is_whitespace(&graphemes[cursor]) {
                    cursor += 1;
                }
                continue;
            }

            // Always allow at least 1 grapheme on a fresh line to prevent infinite loops
            // when indent_len >= max_width or max_width == 0
            let avail = self.max_width.saturating_sub(used).max(1);

            if remaining <= avail {
                self.out.push_str(prefix.text);
                for g in &graphemes[cursor..] {
                    self.out.push_str(g);
                }
                self.col += prefix.width + remaining;
                break;
            }

            // Search up to and including `cursor + avail` so whitespace right at the boundary
            // lets all `avail` preceding graphemes stay on this line
            let break_offset = graphemes[cursor..=cursor + avail]
                .iter()
                .rposition(|g| is_whitespace(g));

            match break_offset {
                Some(ws) if ws > 0 => {
                    self.out.push_str(prefix.text);
                    for g in &graphemes[cursor..cursor + ws] {
                        self.out.push_str(g);
                    }
                    self.out.push('\n');
                    self.col = 0;
                    is_first_chunk = false;
                    cursor += ws + 1;
                }
                Some(0) if self.col > 0 => {
                    self.out.push('\n');
                    self.col = 0;
                    is_first_chunk = false;
                    cursor += 1;
                }
                None if self.col > 0 => {
                    self.out.push('\n');
                    self.col = 0;
                    is_first_chunk = false;
                }
                _ => {
                    self.out.push_str(prefix.text);
                    for g in &graphemes[cursor..cursor + avail] {
                        self.out.push_str(g);
                    }
                    self.out.push('\n');
                    self.col = 0;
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

    #[test]
    fn header_and_nested_headed_sections() {
        let thoth = Thoth::new().unwrap();
        let mut layout = TextLayouter::new(40);
        layout
            .header("Document")
            .push("Mid-line")
            .headed("Section A", |sec| {
                sec.line("Intro")
                    .header("Inline Sub")
                    .headed("Subsection A.1", |sub| {
                        sub.line("Detail").header("Deep Note");
                    })
                    .line("Back in Section A");
            })
            .header("Footer");

        assert_eq!(
            layout.render(&thoth).unwrap(),
            concat!(
                "# Document\n",
                "Mid-line\n",
                "# Section A\n",
                "Intro\n",
                "## Inline Sub\n",
                "## Subsection A.1\n",
                "Detail\n",
                "### Deep Note\n",
                "Back in Section A\n",
                "# Footer\n",
            )
        );
    }

    #[test]
    fn header_with_depth_baseline_clamping_saturation_and_clear() {
        let thoth = Thoth::new().unwrap();
        let mut layout = TextLayouter::new(40);
        layout
            .header_with_depth("Zero clamps", 0)
            .header_with_depth("Manual two", 2)
            .header("Still one")
            .header_with_depth("Seven hashes", 7)
            .set_header_depth(0)
            .header("Clamped baseline")
            .set_header_depth(2)
            .headed("Starts at two", |sec| {
                sec.header("Nested three")
                    .set_header_depth(5)
                    .header("Scoped five");
            })
            .header("Restored to two");

        assert_eq!(
            layout.render(&thoth).unwrap(),
            concat!(
                "# Zero clamps\n",
                "## Manual two\n",
                "# Still one\n",
                "####### Seven hashes\n",
                "# Clamped baseline\n",
                "## Starts at two\n",
                "### Nested three\n",
                "##### Scoped five\n",
                "## Restored to two\n",
            )
        );

        // clear() resets header depth back to 1
        layout.clear().header("Fresh");
        assert_eq!(layout.render(&thoth).unwrap(), "# Fresh\n");

        // u8::MAX saturates inside headed() and restores u8::MAX on exit
        layout
            .clear()
            .set_header_depth(u8::MAX)
            .headed("Max", |sec| {
                sec.header("Still max");
            });
        layout.header("Restored max");
        let max_hashes = "#".repeat(usize::from(u8::MAX));
        assert_eq!(
            layout.render_at(u16::MAX, &thoth).unwrap(),
            format!("{max_hashes} Max\n{max_hashes} Still max\n{max_hashes} Restored max\n")
        );
    }

    #[test]
    fn header_indentation_wrapping_and_edge_cases() {
        let thoth = Thoth::new().unwrap();
        let mut layout = TextLayouter::new(18);
        layout
            .set_spaces_per_tab(2)
            .header_with_depth("A very long header title", 2)
            .indented(|b| {
                b.header("Indented header text");
            });

        assert_eq!(
            layout.render(&thoth).unwrap(),
            concat!(
                "## A very long\n",
                "   header title\n",
                "  # Indented\n",
                "    header text\n",
            )
        );

        assert_eq!(
            layout.render_at(40, &thoth).unwrap(),
            concat!(
                "## A very long header title\n",
                "  # Indented header text\n",
            )
        );

        // Empty text, embedded CRLF/LF, and empty leading line
        layout
            .clear()
            .header_with_depth("", 2)
            .header("Line 1\r\nLine 2")
            .header_with_depth("\nSub", 2);
        assert_eq!(
            layout.render_at(30, &thoth).unwrap(),
            "##\n# Line 1\n  Line 2\n##\n   Sub\n"
        );

        // Multi-byte UTF-8 graphemes and narrow/zero width termination
        layout.clear().header_with_depth("ééé", 2);
        assert_eq!(layout.render_at(6, &thoth).unwrap(), "## ééé\n");

        layout.clear().header_with_depth("ab", 2);
        assert_eq!(layout.render_at(3, &thoth).unwrap(), "## a\n   b\n");
        assert_eq!(layout.render_at(0, &thoth).unwrap(), "## a\n   b\n");
    }
}
