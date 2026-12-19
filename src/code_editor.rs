//! Leichter Code-Editor mit Syntax-Hervorhebung für die gängigsten Sprachen.
//!
//! Die Hervorhebung ist ein schneller, zeilenbasierter Scanner ohne externe
//! Abhängigkeiten. Beim Bearbeiten wird er über `TextEdit::layouter` live
//! ausgeführt, in der Vorschau erzeugt er ein farbiges `LayoutJob` mit
//! Zeilennummern.

use eframe::egui::{
    self, text::LayoutJob, text::TextFormat, Color32, CornerRadius, FontId, Margin, Stroke,
};

/// Eine im Code-Editor unterstützte Sprache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeLanguageDef {
    pub id: &'static str,
    pub label: &'static str,
}

/// Die gängigsten Sprachen (Reihenfolge = Reihenfolge in der Auswahl).
pub const CODE_LANGUAGES: &[CodeLanguageDef] = &[
    CodeLanguageDef {
        id: "rust",
        label: "Rust",
    },
    CodeLanguageDef {
        id: "python",
        label: "Python",
    },
    CodeLanguageDef {
        id: "javascript",
        label: "JavaScript",
    },
    CodeLanguageDef {
        id: "typescript",
        label: "TypeScript",
    },
    CodeLanguageDef {
        id: "java",
        label: "Java",
    },
    CodeLanguageDef {
        id: "c",
        label: "C",
    },
    CodeLanguageDef {
        id: "cpp",
        label: "C++",
    },
    CodeLanguageDef {
        id: "csharp",
        label: "C#",
    },
    CodeLanguageDef {
        id: "go",
        label: "Go",
    },
    CodeLanguageDef {
        id: "sql",
        label: "SQL",
    },
    CodeLanguageDef {
        id: "bash",
        label: "Bash / Shell",
    },
    CodeLanguageDef {
        id: "html",
        label: "HTML",
    },
    CodeLanguageDef {
        id: "xml",
        label: "XML",
    },
    CodeLanguageDef {
        id: "css",
        label: "CSS",
    },
    CodeLanguageDef {
        id: "json",
        label: "JSON",
    },
    CodeLanguageDef {
        id: "yaml",
        label: "YAML",
    },
];

pub fn language_label(id: &str) -> &'static str {
    CODE_LANGUAGES
        .iter()
        .find(|l| l.id == id)
        .map(|l| l.label)
        .unwrap_or("Code")
}

/// Farbschema der Hervorhebung, abgeleitet aus der Theme-Palette.
pub struct CodeColors {
    pub default: Color32,
    pub keyword: Color32,
    pub string: Color32,
    pub number: Color32,
    pub comment: Color32,
    pub type_: Color32,
}

impl CodeColors {
    pub fn from_palette(
        is_dark: bool,
        accent: Color32,
        success: Color32,
        muted: Color32,
        default: Color32,
    ) -> Self {
        let (number, type_) = if is_dark {
            (
                Color32::from_rgb(251, 191, 36),
                Color32::from_rgb(45, 212, 191),
            )
        } else {
            (
                Color32::from_rgb(180, 83, 9),
                Color32::from_rgb(13, 148, 136),
            )
        };
        Self {
            default,
            keyword: accent,
            string: success,
            number,
            comment: muted,
            type_,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// C-artige Sprachen, Python, Go, SQL, Bash, CSS: Kommentare, Strings,
    /// Zahlen, Schlüsselwörter.
    Generic,
    /// HTML/XML: Tags, Attribute, Strings, Kommentare.
    Markup,
    /// JSON/YAML: Schlüssel vor `:`, Strings, Zahlen, boolesche Werte.
    KeyValue,
}

#[derive(Debug, Clone, Copy)]
struct LangSpec {
    id: &'static str,
    mode: Mode,
    keywords: &'static [&'static str],
    types: &'static [&'static str],
    line_comments: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    string_quotes: &'static [char],
    case_insensitive: bool,
}

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];
const RUST_TYPES: &[&str] = &[
    "bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "str", "u8", "u16",
    "u32", "u64", "u128", "usize", "String", "Vec", "Option", "Result", "Box", "Rc", "Arc",
    "HashMap", "HashSet", "BTreeMap", "BTreeSet",
];
const JS_KEYWORDS: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "yield",
    "async",
    "await",
    "of",
    "in",
];
const TS_TYPES: &[&str] = &[
    "any", "boolean", "never", "number", "object", "string", "symbol", "unknown", "void",
    "Boolean", "Number", "String", "Object", "Array", "Promise", "Map", "Set", "Record", "Partial",
];
const C_KEYWORDS: &[&str] = &[
    "auto", "break", "case", "const", "continue", "default", "do", "else", "enum", "extern", "for",
    "goto", "if", "inline", "register", "restrict", "return", "sizeof", "static", "struct",
    "switch", "typedef", "union", "volatile", "while", "NULL",
];
const C_TYPES: &[&str] = &[
    "bool", "char", "double", "float", "int", "long", "short", "signed", "unsigned", "size_t",
    "void", "int8_t", "int16_t", "int32_t", "int64_t", "uint8_t", "uint16_t", "uint32_t",
    "uint64_t",
];
const CPP_KEYWORDS: &[&str] = &[
    "alignas",
    "alignof",
    "auto",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "constexpr",
    "continue",
    "decltype",
    "default",
    "delete",
    "do",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "extern",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "nullptr",
    "operator",
    "private",
    "protected",
    "public",
    "reinterpret_cast",
    "return",
    "sizeof",
    "static",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "throw",
    "true",
    "false",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "using",
    "virtual",
    "volatile",
    "while",
];
const CPP_TYPES: &[&str] = &[
    "bool",
    "char",
    "double",
    "float",
    "int",
    "long",
    "short",
    "signed",
    "unsigned",
    "void",
    "wchar_t",
    "size_t",
    "string",
    "vector",
    "map",
    "set",
    "unique_ptr",
    "shared_ptr",
];
const JAVA_KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "default",
    "do",
    "else",
    "enum",
    "extends",
    "final",
    "finally",
    "for",
    "if",
    "implements",
    "import",
    "instanceof",
    "interface",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "false",
    "try",
    "volatile",
    "while",
];
const JAVA_TYPES: &[&str] = &[
    "boolean", "byte", "char", "double", "float", "int", "long", "short", "void", "String",
    "Integer", "Long", "Double", "Boolean", "List", "Map", "Set", "Optional",
];
const CSHARP_KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "async",
    "await",
    "base",
    "break",
    "case",
    "catch",
    "checked",
    "class",
    "const",
    "continue",
    "default",
    "delegate",
    "do",
    "else",
    "enum",
    "event",
    "explicit",
    "extern",
    "false",
    "finally",
    "fixed",
    "for",
    "foreach",
    "get",
    "goto",
    "if",
    "implicit",
    "in",
    "interface",
    "internal",
    "is",
    "lock",
    "namespace",
    "new",
    "null",
    "operator",
    "out",
    "override",
    "params",
    "private",
    "protected",
    "public",
    "readonly",
    "ref",
    "return",
    "sealed",
    "set",
    "sizeof",
    "stackalloc",
    "static",
    "struct",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "unchecked",
    "unsafe",
    "using",
    "var",
    "virtual",
    "volatile",
    "while",
];
const GO_KEYWORDS: &[&str] = &[
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
    "nil",
    "true",
    "false",
];
const GO_TYPES: &[&str] = &[
    "bool",
    "byte",
    "complex64",
    "complex128",
    "error",
    "float32",
    "float64",
    "int",
    "int8",
    "int16",
    "int32",
    "int64",
    "rune",
    "string",
    "uint",
    "uint8",
    "uint16",
    "uint32",
    "uint64",
    "uintptr",
];
const PYTHON_KEYWORDS: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "False", "finally", "for", "from", "global", "if", "import", "in", "is",
    "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return", "True", "try", "while",
    "with", "yield",
];
const PYTHON_TYPES: &[&str] = &[
    "bool",
    "bytes",
    "dict",
    "float",
    "frozenset",
    "int",
    "list",
    "set",
    "str",
    "tuple",
    "self",
];
const SQL_KEYWORDS: &[&str] = &[
    "add",
    "all",
    "alter",
    "and",
    "as",
    "asc",
    "begin",
    "between",
    "by",
    "commit",
    "create",
    "cross",
    "default",
    "delete",
    "desc",
    "distinct",
    "drop",
    "else",
    "end",
    "exists",
    "explain",
    "foreign",
    "from",
    "full",
    "group",
    "having",
    "in",
    "index",
    "inner",
    "insert",
    "into",
    "is",
    "join",
    "key",
    "left",
    "like",
    "limit",
    "not",
    "null",
    "offset",
    "on",
    "or",
    "order",
    "outer",
    "pragma",
    "primary",
    "references",
    "right",
    "rollback",
    "select",
    "set",
    "table",
    "then",
    "top",
    "transaction",
    "union",
    "unique",
    "update",
    "values",
    "vacuum",
    "view",
    "when",
    "where",
    "with",
    "true",
    "false",
];
const SQL_TYPES: &[&str] = &[
    "integer",
    "int",
    "text",
    "real",
    "blob",
    "numeric",
    "varchar",
    "char",
    "date",
    "datetime",
    "timestamp",
    "boolean",
    "bigint",
    "smallint",
    "decimal",
    "float",
    "double",
];
const BASH_KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac",
    "in", "function", "return", "exit", "break", "continue", "local", "export", "readonly",
    "declare", "unset", "shift", "source", "alias", "echo", "cd", "set", "trap", "eval", "exec",
];
const CSS_KEYWORDS: &[&str] = &[
    "align-content",
    "align-items",
    "align-self",
    "animation",
    "background",
    "background-color",
    "background-image",
    "border",
    "border-radius",
    "bottom",
    "box-shadow",
    "box-sizing",
    "color",
    "cursor",
    "display",
    "flex",
    "flex-direction",
    "flex-wrap",
    "float",
    "font",
    "font-family",
    "font-size",
    "font-weight",
    "gap",
    "grid",
    "height",
    "hover",
    "focus",
    "active",
    "before",
    "after",
    "root",
    "important",
    "justify-content",
    "left",
    "letter-spacing",
    "line-height",
    "list-style",
    "margin",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "opacity",
    "order",
    "overflow",
    "padding",
    "position",
    "right",
    "text-align",
    "text-decoration",
    "text-transform",
    "top",
    "transform",
    "transition",
    "vertical-align",
    "visibility",
    "white-space",
    "width",
    "z-index",
];
const JSON_KEYWORDS: &[&str] = &["true", "false", "null"];
const YAML_KEYWORDS: &[&str] = &["true", "false", "null", "yes", "no", "on", "off"];

/// Statische Tabelle aller unterstützten Sprachen (Lookup über `id`).
const LANG_SPECS: &[LangSpec] = &[
    LangSpec {
        id: "rust",
        mode: Mode::Generic,
        keywords: RUST_KEYWORDS,
        types: RUST_TYPES,
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['"', '\''],
        case_insensitive: false,
    },
    LangSpec {
        id: "python",
        mode: Mode::Generic,
        keywords: PYTHON_KEYWORDS,
        types: PYTHON_TYPES,
        line_comments: &["#"],
        block_comment: None,
        string_quotes: &['"', '\''],
        case_insensitive: false,
    },
    LangSpec {
        id: "javascript",
        mode: Mode::Generic,
        keywords: JS_KEYWORDS,
        types: TS_TYPES,
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['"', '\'', '`'],
        case_insensitive: false,
    },
    LangSpec {
        id: "typescript",
        mode: Mode::Generic,
        keywords: JS_KEYWORDS,
        types: TS_TYPES,
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['"', '\'', '`'],
        case_insensitive: false,
    },
    LangSpec {
        id: "java",
        mode: Mode::Generic,
        keywords: JAVA_KEYWORDS,
        types: JAVA_TYPES,
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['"'],
        case_insensitive: false,
    },
    LangSpec {
        id: "c",
        mode: Mode::Generic,
        keywords: C_KEYWORDS,
        types: C_TYPES,
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['"', '\''],
        case_insensitive: false,
    },
    LangSpec {
        id: "cpp",
        mode: Mode::Generic,
        keywords: CPP_KEYWORDS,
        types: CPP_TYPES,
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['"', '\''],
        case_insensitive: false,
    },
    LangSpec {
        id: "csharp",
        mode: Mode::Generic,
        keywords: CSHARP_KEYWORDS,
        types: &[],
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['"', '\''],
        case_insensitive: false,
    },
    LangSpec {
        id: "go",
        mode: Mode::Generic,
        keywords: GO_KEYWORDS,
        types: GO_TYPES,
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['"', '\'', '`'],
        case_insensitive: false,
    },
    LangSpec {
        id: "sql",
        mode: Mode::Generic,
        keywords: SQL_KEYWORDS,
        types: SQL_TYPES,
        line_comments: &["--"],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['\''],
        case_insensitive: true,
    },
    LangSpec {
        id: "bash",
        mode: Mode::Generic,
        keywords: BASH_KEYWORDS,
        types: &[],
        line_comments: &["#"],
        block_comment: None,
        string_quotes: &['"', '\''],
        case_insensitive: false,
    },
    LangSpec {
        id: "css",
        mode: Mode::Generic,
        keywords: CSS_KEYWORDS,
        types: &[],
        line_comments: &[],
        block_comment: Some(("/*", "*/")),
        string_quotes: &['"', '\''],
        case_insensitive: false,
    },
    LangSpec {
        // "html" | "xml"
        id: "html",
        mode: Mode::Markup,
        keywords: &[],
        types: &[],
        line_comments: &[],
        block_comment: Some(("<!--", "-->")),
        string_quotes: &['"', '\''],
        case_insensitive: false,
    },
    LangSpec {
        id: "json",
        mode: Mode::KeyValue,
        keywords: JSON_KEYWORDS,
        types: &[],
        line_comments: &[],
        block_comment: None,
        string_quotes: &['"'],
        case_insensitive: false,
    },
    LangSpec {
        id: "yaml",
        mode: Mode::KeyValue,
        keywords: YAML_KEYWORDS,
        types: &[],
        line_comments: &["#"],
        block_comment: None,
        string_quotes: &['"', '\''],
        case_insensitive: false,
    },
];

fn lang_spec(id: &str) -> Option<LangSpec> {
    LANG_SPECS.iter().find(|spec| spec.id == id).copied()
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn starts_with_at(chars: &[char], at: usize, pattern: &str) -> bool {
    // Zeichweise vergleichen statt ein Vec<char> für das Pattern zu bauen.
    let mut pat = pattern.chars();
    let mut idx = at;
    for p in pat.by_ref() {
        match chars.get(idx) {
            Some(&c) if c == p => idx += 1,
            _ => return false,
        }
    }
    true
}

/// Highlight-Zustand, der über Zeilengrenzen fortgeführt wird (mehrzeilige
/// Blockkommentare und offene Tags).
#[derive(Default)]
struct HighlightState {
    /// Laufender Blockkommentar: Endmarker (`*/` bzw. `-->`).
    in_block_comment: Option<&'static str>,
    /// Markup-Modus: die Position liegt aktuell innerhalb eines Tags.
    in_tag: bool,
}

/// Highlightet eine einzelne Zeile in `job` und führt den Zustand über
/// Zeilengrenzen fort.
fn append_highlighted_line(
    job: &mut LayoutJob,
    spec: Option<&LangSpec>,
    line: &str,
    colors: &CodeColors,
    font_size: f32,
    state: &mut HighlightState,
) {
    let mono = FontId::monospace(font_size);
    let mk = |color: Color32, italics: bool| TextFormat {
        font_id: mono.clone(),
        color,
        italics,
        ..Default::default()
    };
    let Some(spec) = spec else {
        job.append(line, 0.0, mk(colors.default, false));
        return;
    };
    let chars: Vec<char> = line.chars().collect();
    match spec.mode {
        Mode::Markup => highlight_markup_line(
            job,
            &chars,
            spec,
            &mk,
            colors,
            &mut state.in_block_comment,
            &mut state.in_tag,
        ),
        Mode::KeyValue => highlight_key_value_line(job, &chars, spec, &mk, colors),
        Mode::Generic => {
            highlight_generic_line(job, &chars, spec, &mk, colors, &mut state.in_block_comment)
        }
    }
    // Generic: den Blockkommentar-Zustand abschließend synchronisieren — der
    // Highlighter kann bei einem offenen Kommentar vorzeitig zurückkehren,
    // ohne das Zustandsflag zu setzen.
    if spec.mode == Mode::Generic {
        let block_state =
            BlockCommentState::new(spec.block_comment, spec.string_quotes, spec.line_comments);
        block_state.feed(line, &mut state.in_block_comment);
    }
}

/// Erzeugt ein farbiges LayoutJob (ohne Zeilennummern) für den gegebenen Code.
pub fn highlight_code(lang_id: &str, code: &str, colors: &CodeColors, font_size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let spec = lang_spec(lang_id);
    let mut state = HighlightState::default();

    // Zeilenweise verarbeiten; Blockkommentar- und Tag-Zustand werden über
    // Zeilen hinweg geführt.
    let lines: Vec<&str> = code.split('\n').collect();
    let line_count = lines.len();

    for (idx, line) in lines.iter().enumerate() {
        append_highlighted_line(&mut job, spec.as_ref(), line, colors, font_size, &mut state);
        if idx + 1 < line_count {
            job.append(
                "\n",
                0.0,
                TextFormat {
                    font_id: FontId::monospace(font_size),
                    color: colors.default,
                    ..Default::default()
                },
            );
        }
    }
    job
}

fn highlight_generic_line(
    job: &mut LayoutJob,
    chars: &[char],
    spec: &LangSpec,
    mk: &dyn Fn(Color32, bool) -> TextFormat,
    colors: &CodeColors,
    in_block_comment: &mut Option<&'static str>,
) {
    let default_fmt = mk(colors.default, false);
    let comment_fmt = mk(colors.comment, true);
    let string_fmt = mk(colors.string, false);
    let number_fmt = mk(colors.number, false);
    let keyword_fmt = mk(colors.keyword, false);
    let type_fmt = mk(colors.type_, false);
    let emit = |job: &mut LayoutJob, text: &str, f: &TextFormat| {
        if !text.is_empty() {
            job.append(text, 0.0, f.clone());
        }
    };

    let mut i = 0;
    while i < chars.len() {
        // Fortlaufender Blockkommentar
        if let Some(end) = in_block_comment {
            let rest: String = chars[i..].iter().collect();
            match rest.find(*end) {
                Some(pos) => {
                    let upto = &rest[..pos + end.len()];
                    emit(job, upto, &comment_fmt);
                    i += upto.chars().count();
                    *in_block_comment = None;
                    continue;
                }
                None => {
                    emit(job, &rest, &comment_fmt);
                    return;
                }
            }
        }

        let c = chars[i];

        // Zeilenkommentar
        if spec
            .line_comments
            .iter()
            .any(|p| starts_with_at(chars, i, p))
        {
            let rest: String = chars[i..].iter().collect();
            emit(job, &rest, &comment_fmt);
            return;
        }

        // Blockkommentar-Start
        if let Some((start, _end)) = spec.block_comment {
            if starts_with_at(chars, i, start) {
                let rest: String = chars[i..].iter().collect();
                if let Some((_, end)) = spec.block_comment {
                    match rest.find(end) {
                        Some(pos) => {
                            let upto = &rest[..pos + end.len()];
                            emit(job, upto, &comment_fmt);
                            i += upto.chars().count();
                            continue;
                        }
                        None => {
                            emit(job, &rest, &comment_fmt);
                            return;
                        }
                    }
                }
            }
        }

        // String
        if spec.string_quotes.contains(&c) {
            let mut j = i + 1;
            while j < chars.len() {
                if chars[j] == '\\' && j + 1 < chars.len() {
                    j += 2;
                    continue;
                }
                if chars[j] == c {
                    j += 1;
                    break;
                }
                j += 1;
            }
            let text: String = chars[i..j.min(chars.len())].iter().collect();
            emit(job, &text, &string_fmt);
            i = j;
            continue;
        }

        // Zahl
        if c.is_ascii_digit() {
            let mut j = i + 1;
            while j < chars.len()
                && (chars[j].is_ascii_alphanumeric() || chars[j] == '.' || chars[j] == '_')
            {
                j += 1;
            }
            let text: String = chars[i..j].iter().collect();
            emit(job, &text, &number_fmt);
            i = j;
            continue;
        }

        // Bezeichner / Schlüsselwort / Typ
        if is_ident_start(c) {
            let mut j = i;
            while j < chars.len() && is_ident_char(chars[j]) {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            let matches = |w: &&str| {
                if spec.case_insensitive {
                    word.eq_ignore_ascii_case(w)
                } else {
                    word == *w
                }
            };
            let f = if spec.keywords.iter().any(matches) {
                keyword_fmt.clone()
            } else if spec.types.iter().any(matches) {
                type_fmt.clone()
            } else {
                default_fmt.clone()
            };
            emit(job, &word, &f);
            i = j;
            continue;
        }

        // Standardzeichen bis zum nächsten Sonderfall
        let mut j = i + 1;
        while j < chars.len()
            && !spec.string_quotes.contains(&chars[j])
            && !chars[j].is_ascii_digit()
            && !is_ident_start(chars[j])
            && !spec
                .line_comments
                .iter()
                .any(|p| starts_with_at(chars, j, p))
            && !spec
                .block_comment
                .map(|(s, _)| starts_with_at(chars, j, s))
                .unwrap_or(false)
        {
            j += 1;
        }
        let text: String = chars[i..j].iter().collect();
        emit(job, &text, &default_fmt);
        i = j;
    }
}

/// Verfolgt Blockkommentar-Zustände über Zeilen hinweg (einfacher Scan ohne
/// String-Kontext zwischen Zeilen — Strings innerhalb von Kommentaren sind
/// tolerierbar für eine Notiz-App).
struct BlockCommentState {
    block: Option<(&'static str, &'static str)>,
    quotes: &'static [char],
    line_comments: &'static [&'static str],
}

impl BlockCommentState {
    fn new(
        block: Option<(&'static str, &'static str)>,
        quotes: &'static [char],
        line_comments: &'static [&'static str],
    ) -> Self {
        Self {
            block,
            quotes,
            line_comments,
        }
    }

    fn feed(&self, line: &str, state: &mut Option<&'static str>) {
        let Some((start, end)) = self.block else {
            return;
        };
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut in_str: Option<char> = None;
        while i < chars.len() {
            if state.is_some() {
                // Innerhalb von Blockkommentaren sind Anführungszeichen
                // bedeutungslos — allein der Endmarker zählt.
                if starts_with_at(&chars, i, end) {
                    *state = None;
                    i += end.chars().count();
                } else {
                    i += 1;
                }
                continue;
            }
            let c = chars[i];
            if let Some(q) = in_str {
                if c == '\\' && i + 1 < chars.len() {
                    // Escape-Sequenz: das nächste Zeichen beendet den String
                    // nicht (z. B. \").
                    i += 2;
                    continue;
                }
                if c == q {
                    in_str = None;
                }
                i += 1;
                continue;
            }
            // Zeilenkommentar: der Rest der Zeile ist Kommentar — innerhalb
            // davon weder nach /* noch nach */ suchen (sonst oeffnet z. B.
            // "// TODO: /* ..." einen Blockkommentar-Zustand fuer alle
            // Folgezeilen).
            if self
                .line_comments
                .iter()
                .any(|p| starts_with_at(&chars, i, p))
            {
                break;
            }
            if self.quotes.contains(&c) {
                in_str = Some(c);
                i += 1;
                continue;
            }
            if starts_with_at(&chars, i, start) {
                *state = Some(end);
                i += start.chars().count();
                continue;
            }
            i += 1;
        }
    }
}

fn highlight_markup_line(
    job: &mut LayoutJob,
    chars: &[char],
    spec: &LangSpec,
    mk: &dyn Fn(Color32, bool) -> TextFormat,
    colors: &CodeColors,
    in_block_comment: &mut Option<&'static str>,
    in_tag: &mut bool,
) {
    let default_fmt = mk(colors.default, false);
    let comment_fmt = mk(colors.comment, true);
    let string_fmt = mk(colors.string, false);
    let tag_fmt = mk(colors.keyword, false);
    let attr_fmt = mk(colors.type_, false);
    let emit = |job: &mut LayoutJob, text: &str, f: &TextFormat| {
        if !text.is_empty() {
            job.append(text, 0.0, f.clone());
        }
    };

    let mut i = 0;
    let mut plain_start = 0;

    // Fortlaufender Kommentar aus der vorherigen Zeile
    if let Some(end) = *in_block_comment {
        let rest: String = chars[i..].iter().collect();
        match rest.find(end) {
            Some(pos) => {
                let upto = &rest[..pos + end.len()];
                emit(job, upto, &comment_fmt);
                i += upto.chars().count();
                *in_block_comment = None;
            }
            None => {
                emit(job, &rest, &comment_fmt);
                // Kommentar läuft weiter; Tag-Zustand bleibt unverändert.
                return;
            }
        }
        plain_start = i;
    }

    while i < chars.len() {
        let c = chars[i];

        // <!-- Kommentar -->
        if let Some((start, end)) = spec.block_comment {
            if starts_with_at(chars, i, start) {
                emit(
                    job,
                    &chars[plain_start..i].iter().collect::<String>(),
                    &default_fmt,
                );
                let rest: String = chars[i..].iter().collect();
                match rest.find(end) {
                    Some(pos) => {
                        let upto = &rest[..pos + end.len()];
                        emit(job, upto, &comment_fmt);
                        i += upto.chars().count();
                    }
                    None => {
                        emit(job, &rest, &comment_fmt);
                        *in_block_comment = Some(end);
                        return;
                    }
                }
                plain_start = i;
                continue;
            }
        }

        if c == '<' && !*in_tag {
            emit(
                job,
                &chars[plain_start..i].iter().collect::<String>(),
                &default_fmt,
            );
            *in_tag = true;
            plain_start = i;
            // '<' oder '</' + Tag-Name hervorheben
            let mut j = i + 1;
            if j < chars.len() && (chars[j] == '/' || chars[j] == '?' || chars[j] == '!') {
                j += 1;
            }
            let name_start = j;
            while j < chars.len()
                && (chars[j].is_alphanumeric()
                    || chars[j] == '_'
                    || chars[j] == ':'
                    || chars[j] == '-')
            {
                j += 1;
            }
            if j > name_start {
                emit(
                    job,
                    &chars[plain_start..name_start].iter().collect::<String>(),
                    &default_fmt,
                );
                emit(
                    job,
                    &chars[name_start..j].iter().collect::<String>(),
                    &tag_fmt,
                );
                plain_start = j;
            }
            i = j;
            continue;
        }

        if c == '>' && *in_tag {
            emit(
                job,
                &chars[plain_start..i].iter().collect::<String>(),
                &attr_fmt,
            );
            emit(job, ">", &default_fmt);
            *in_tag = false;
            i += 1;
            plain_start = i;
            continue;
        }

        if *in_tag && spec.string_quotes.contains(&c) {
            emit(
                job,
                &chars[plain_start..i].iter().collect::<String>(),
                &attr_fmt,
            );
            let mut j = i + 1;
            while j < chars.len() && chars[j] != c {
                j += 1;
            }
            j = (j + 1).min(chars.len());
            emit(job, &chars[i..j].iter().collect::<String>(), &string_fmt);
            i = j;
            plain_start = i;
            continue;
        }

        if *in_tag && c == '=' {
            emit(
                job,
                &chars[plain_start..i].iter().collect::<String>(),
                &attr_fmt,
            );
            emit(job, "=", &default_fmt);
            i += 1;
            plain_start = i;
            continue;
        }

        i += 1;
    }
    emit(
        job,
        &chars[plain_start.min(chars.len())..]
            .iter()
            .collect::<String>(),
        &default_fmt,
    );
}

fn highlight_key_value_line(
    job: &mut LayoutJob,
    chars: &[char],
    spec: &LangSpec,
    mk: &dyn Fn(Color32, bool) -> TextFormat,
    colors: &CodeColors,
) {
    let default_fmt = mk(colors.default, false);
    let comment_fmt = mk(colors.comment, true);
    let key_fmt = mk(colors.type_, false);
    let emit = |job: &mut LayoutJob, text: &str, f: &TextFormat| {
        if !text.is_empty() {
            job.append(text, 0.0, f.clone());
        }
    };

    // Kommentar ab Zeilenanfang (nach Whitespace)
    let first_non_ws = chars
        .iter()
        .position(|c| !c.is_whitespace())
        .unwrap_or(chars.len());
    if spec
        .line_comments
        .iter()
        .any(|p| starts_with_at(chars, first_non_ws, p))
    {
        emit(job, &chars.iter().collect::<String>(), &comment_fmt);
        return;
    }

    // Schlüssel: erstes ':' außerhalb eines Strings
    let mut key_end: Option<usize> = None;
    let mut in_str: Option<char> = None;
    let mut idx = 0;
    while idx < chars.len() {
        let c = chars[idx];
        if let Some(q) = in_str {
            if c == '\\' && idx + 1 < chars.len() {
                // Escape-Sequenz: das nächste Zeichen beendet den String
                // nicht (z. B. \" in JSON) — wie im Generic-Modus.
                idx += 2;
                continue;
            }
            if c == q {
                in_str = None;
            }
        } else if spec.string_quotes.contains(&c) {
            in_str = Some(c);
        } else if c == ':' {
            key_end = Some(idx);
            break;
        }
        idx += 1;
    }

    if let Some(colon) = key_end {
        let key_part: String = chars[..colon].iter().collect();
        if !key_part.trim().is_empty() {
            emit(job, &key_part, &key_fmt);
        } else {
            emit(job, &key_part, &default_fmt);
        }
        highlight_value(job, &chars[colon..], spec, mk, colors);
    } else {
        highlight_value(job, chars, spec, mk, colors);
    }
}

fn highlight_value(
    job: &mut LayoutJob,
    chars: &[char],
    spec: &LangSpec,
    mk: &dyn Fn(Color32, bool) -> TextFormat,
    colors: &CodeColors,
) {
    let default_fmt = mk(colors.default, false);
    let comment_fmt = mk(colors.comment, true);
    let string_fmt = mk(colors.string, false);
    let number_fmt = mk(colors.number, false);
    let keyword_fmt = mk(colors.keyword, false);
    let emit = |job: &mut LayoutJob, text: &str, f: &TextFormat| {
        if !text.is_empty() {
            job.append(text, 0.0, f.clone());
        }
    };

    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if spec
            .line_comments
            .iter()
            .any(|p| starts_with_at(chars, i, p))
        {
            emit(job, &chars[i..].iter().collect::<String>(), &comment_fmt);
            return;
        }
        if spec.string_quotes.contains(&c) {
            let mut j = i + 1;
            while j < chars.len() {
                if chars[j] == '\\' && j + 1 < chars.len() {
                    // Escape-Sequenz: das nächste Zeichen beendet den String
                    // nicht (z. B. \" in JSON) — wie im Generic-Modus.
                    j += 2;
                    continue;
                }
                if chars[j] == c {
                    j += 1;
                    break;
                }
                j += 1;
            }
            let text: String = chars[i..j.min(chars.len())].iter().collect();
            emit(job, &text, &string_fmt);
            i = j;
            continue;
        }
        if c.is_ascii_digit() {
            // Wie im Generic-Modus: '-' und '.' gehören nicht uneingeschränkt
            // zur Zahl, damit `1-2` als zwei Zahlen erkannt wird.
            let mut j = i + 1;
            while j < chars.len()
                && (chars[j].is_ascii_alphanumeric() || chars[j] == '.' || chars[j] == '_')
            {
                j += 1;
            }
            emit(job, &chars[i..j].iter().collect::<String>(), &number_fmt);
            i = j;
            continue;
        }
        if is_ident_start(c) {
            // Wie im Generic-Modus: '.' ist kein Ident-Bestandteil.
            let mut j = i;
            while j < chars.len() && is_ident_char(chars[j]) {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            let matches = |w: &&str| {
                if spec.case_insensitive {
                    word.eq_ignore_ascii_case(w)
                } else {
                    word == *w
                }
            };
            let f = if spec.keywords.iter().any(matches) {
                keyword_fmt.clone()
            } else {
                default_fmt.clone()
            };
            emit(job, &word, &f);
            i = j;
            continue;
        }
        emit(
            job,
            &chars[i..i + 1].iter().collect::<String>(),
            &default_fmt,
        );
        i += 1;
    }
}

/// Code-Vorschau (schreibgeschützt) mit Zeilennummern-Gutter.
pub fn render_code_preview(ui: &mut egui::Ui, lang_id: &str, code: &str, colors: &CodeColors) {
    let font_size = ui.style().text_styles[&egui::TextStyle::Monospace].size;
    let mono = FontId::monospace(font_size);
    let gutter_fmt = TextFormat {
        font_id: mono.clone(),
        color: colors.comment,
        italics: false,
        ..Default::default()
    };
    let newline_fmt = TextFormat {
        font_id: mono.clone(),
        color: colors.default,
        ..Default::default()
    };

    // Ein LayoutJob über den Gesamttext: Der Blockkommentar-/Tag-Zustand wird
    // über Zeilengrenzen fortgeführt, mehrzeilige Kommentare werden korrekt
    // gefärbt. Die Zeilennummern bleiben wie bisher vor jeder Zeile.
    let lines: Vec<&str> = code.split('\n').collect();
    let width = lines.len().to_string().len();
    let spec = lang_spec(lang_id);
    let mut state = HighlightState::default();
    let mut combined = LayoutJob::default();
    for (idx, line) in lines.iter().enumerate() {
        let num = format!("{:>width$}  ", idx + 1, width = width);
        combined.append(&num, 0.0, gutter_fmt.clone());
        append_highlighted_line(
            &mut combined,
            spec.as_ref(),
            line,
            colors,
            font_size,
            &mut state,
        );
        if idx + 1 < lines.len() {
            combined.append("\n", 0.0, newline_fmt.clone());
        }
    }
    ui.label(combined);
}

/// Code-Editor-Box mit Live-Hervorhebung (monospace, kein Zeilenumbruch —
/// lange Zeilen werden horizontal gescrollt, Strg+Enter wird nicht
/// verschluckt).
pub fn code_edit_box(
    ui: &mut egui::Ui,
    id_salt: &str,
    lang_id: &str,
    text: &mut String,
    colors: &CodeColors,
    rows: usize,
    hint: &str,
) -> egui::Response {
    let font_size = ui.style().text_styles[&egui::TextStyle::Monospace].size;
    let row_height = ui.fonts(|f| f.row_height(&FontId::monospace(font_size)));
    let max_edit_height = row_height * rows as f32 + 12.0;
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .stroke(Stroke::new(
            1.0_f32,
            ui.visuals().widgets.inactive.bg_stroke.color,
        ))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            let mut layouter = |ui: &egui::Ui, code: &str, _wrap_width: f32| {
                let mut job = highlight_code(lang_id, code, colors, font_size);
                // Kein Zeilenumbruch: lange Zeilen werden horizontal gescrollt.
                job.wrap.max_width = f32::INFINITY;
                ui.fonts(|f| f.layout_job(job))
            };
            egui::ScrollArea::both()
                .max_height(max_edit_height)
                .auto_shrink([false, true])
                .id_salt((id_salt, "scroll"))
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .id_salt(id_salt)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(rows)
                            .desired_width(f32::INFINITY)
                            .frame(false)
                            .hint_text(hint)
                            .layouter(&mut layouter),
                    )
                })
                .inner
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors() -> CodeColors {
        CodeColors::from_palette(
            true,
            Color32::from_rgb(129, 140, 248),
            Color32::from_rgb(52, 211, 153),
            Color32::from_rgb(148, 163, 184),
            Color32::from_rgb(226, 232, 240),
        )
    }

    fn section_text(job: &LayoutJob) -> String {
        let mut out = String::new();
        for s in &job.sections {
            out.push_str(&job.text[s.byte_range.clone()]);
        }
        out
    }

    #[test]
    fn test_unknown_language_falls_back_to_plain() {
        let job = highlight_code("does_not_exist", "abc", &colors(), 12.0);
        assert_eq!(section_text(&job), "abc");
    }

    #[test]
    fn test_text_is_preserved_exactly() {
        let code = "fn main() {\n    let x = 42; // Antwort\n}\n";
        let job = highlight_code("rust", code, &colors(), 12.0);
        let rendered = section_text(&job);
        // Zwischen den Zeilen wird "\n" eingefügt; der Inhalt muss erhalten bleiben
        assert!(rendered.contains("fn"));
        assert!(rendered.contains("main"));
        assert!(rendered.contains("42"));
        assert!(rendered.contains("// Antwort"));
        assert!(rendered
            .replace('\n', "")
            .contains(code.replace('\n', "").as_str()));
    }

    #[test]
    fn test_keywords_and_comments_are_separated() {
        let job = highlight_code("python", "def f(): # Kommentar\n", &colors(), 12.0);
        // "def" muss als eigene Sektion (Schlüsselwortfarbe) vorliegen
        let has_def_section = job
            .sections
            .iter()
            .any(|s| &job.text[s.byte_range.clone()] == "def");
        let comment_in_one = job
            .sections
            .iter()
            .any(|s| job.text[s.byte_range.clone()] == *"# Kommentar");
        assert!(has_def_section);
        assert!(comment_in_one);
    }

    #[test]
    fn test_multiline_block_comment_state() {
        let code = "a /* Start\nMitte */ b\n";
        let job = highlight_code("c", code, &colors(), 12.0);
        let start_is_comment = job.sections.iter().any(|s| {
            let t = &job.text[s.byte_range.clone()];
            t.contains("/* Start") || t == "/* Start"
        });
        let middle_is_comment = job.sections.iter().any(|s| {
            let t = &job.text[s.byte_range.clone()];
            t.contains("Mitte")
        });
        assert!(start_is_comment);
        assert!(middle_is_comment);
        // "b" nach dem Kommentar darf nicht mehr Kommentarfarbe haben
        assert!(job
            .sections
            .iter()
            .any(|s| job.text[s.byte_range.clone()] == *"b"));
    }

    #[test]
    fn test_markup_tags_and_strings() {
        let code = "<a href=\"x\">text</a>";
        let job = highlight_code("html", code, &colors(), 12.0);
        let texts: Vec<&str> = job
            .sections
            .iter()
            .map(|s| &job.text[s.byte_range.clone()] as &str)
            .collect();
        assert!(texts.contains(&"a"));
        assert!(texts.contains(&"\"x\""));
        assert!(texts.contains(&"text"));
    }

    #[test]
    fn test_json_keys_detected() {
        let job = highlight_code("json", "\"name\": \"wert\"", &colors(), 12.0);
        let texts: Vec<&str> = job
            .sections
            .iter()
            .map(|s| &job.text[s.byte_range.clone()] as &str)
            .collect();
        // "name" (Schlüssel) und der Wert müssen als getrennte Sektionen vorliegen
        assert!(texts.iter().any(|t| t.contains("name")));
        assert!(texts.iter().any(|t| t.contains("wert")));
    }

    #[test]
    fn test_keyvalue_escaped_quote_in_string() {
        // Escaptes Quote (\"): der String endet erst am echten Schlussquote,
        // die Key-Erkennung findet das ':' dahinter (wie im Generic-Modus).
        let job = highlight_code("json", "\"a\\\"b\": \"x\\\"y\"", &colors(), 12.0);
        let texts: Vec<&str> = job
            .sections
            .iter()
            .map(|s| &job.text[s.byte_range.clone()] as &str)
            .collect();
        // Schlüssel inklusive escaptem Quote als eine Sektion.
        assert!(texts.contains(&"\"a\\\"b\""), "{:?}", texts);
        // Wert-String läuft bis zum echten Schlussquote.
        assert!(texts.contains(&"\"x\\\"y\""), "{:?}", texts);
    }

    #[test]
    fn test_all_listed_languages_are_supported() {
        for lang in CODE_LANGUAGES {
            let job = highlight_code(lang.id, "x = 1\n", &colors(), 12.0);
            assert!(
                !job.sections.is_empty(),
                "{} erzeugt leeren Job",
                lang.label
            );
        }
    }

    fn section_colors_for(job: &LayoutJob, needle: &str) -> Vec<Color32> {
        job.sections
            .iter()
            .filter(|s| job.text[s.byte_range.clone()].contains(needle))
            .map(|s| s.format.color)
            .collect()
    }

    #[test]
    fn test_block_comment_closes_despite_quotes_inside() {
        // Anführungszeichen innerhalb eines Blockkommentars dürfen den
        // Kommentar nicht "aufsperren": Der Stern-Slash muss schließen.
        let job = highlight_code("rust", "/* er sagte \"hi */ x */", &colors(), 12.0);
        // Das erste "x" liegt außerhalb des Kommentars...
        let x_colors = section_colors_for(&job, "x");
        assert!(
            !x_colors.contains(&colors().comment),
            "x nach Kommentarende darf nicht kommentarfarben sein: {:?}",
            x_colors
        );
    }

    #[test]
    fn test_block_comment_state_ignores_quotes_across_lines() {
        let mut state: Option<&'static str> = None;
        let bs = BlockCommentState::new(Some(("/*", "*/")), &['"', '\''], &["//"]);
        bs.feed("/* er sagte \"hi", &mut state);
        assert!(state.is_some(), "Kommentar muss weiterlaufen");
        bs.feed("weiter \" */ x", &mut state);
        assert!(state.is_none(), "Kommentar muss trotz Quote schließen");
    }

    #[test]
    fn test_block_comment_state_escape_in_string() {
        let mut state: Option<&'static str> = None;
        let bs = BlockCommentState::new(Some(("/*", "*/")), &['"', '\''], &["//"]);
        // \" beendet den String nicht; der Kommentar danach wird korrekt
        // erkannt und geschlossen.
        bs.feed("let s = \"a \\\" b\"; /* c */", &mut state);
        assert!(state.is_none());
        // Unescaped: String läuft bis zum zweiten Quote, Kommentar offen.
        let mut state2: Option<&'static str> = None;
        bs.feed("let s = \"a /* b */\";", &mut state2);
        assert!(state2.is_none(), "Marker im String dürfen nicht zählen");
        let mut state3: Option<&'static str> = None;
        bs.feed("let s = \"a \" /* offen", &mut state3);
        assert!(state3.is_some());
    }

    #[test]
    fn test_block_comment_state_ignores_line_comments() {
        // "/*" innerhalb eines Zeilenkommentars oeffnet keinen
        // Blockkommentar-Zustand (sonst waeren alle Folgezeilen Kommentar).
        let mut state: Option<&'static str> = None;
        let bs = BlockCommentState::new(Some(("/*", "*/")), &['"', '\''], &["//"]);
        bs.feed("// TODO: /* das wird spaeter gefixt", &mut state);
        assert!(state.is_none(), "/* im Zeilenkommentar darf nicht zaehlen");
        // Ein echtes /* hinter Code wird weiterhin erkannt ...
        bs.feed("let x = 1; /* offen", &mut state);
        assert!(state.is_some());
        // ... und schliesst auf der Folgzeile wieder.
        bs.feed("ende */", &mut state);
        assert!(state.is_none());
    }

    #[test]
    fn test_multiline_comment_coloring_in_preview_state() {
        // Über zwei Zeilen laufender Kommentar: der Text auf der zweiten
        // Zeile muss Kommentarfarbe haben, "x" danach nicht mehr.
        let code = "/* Start\nMitte */ x\n";
        let job = highlight_code("c", code, &colors(), 12.0);
        let mitte = section_colors_for(&job, "Mitte ");
        assert!(!mitte.is_empty());
        assert!(
            mitte.iter().all(|c| *c == colors().comment),
            "Mitte muss kommentarfarben sein: {:?}",
            mitte
        );
        let x = section_colors_for(&job, "x");
        assert!(
            !x.contains(&colors().comment),
            "x nach Kommentarende darf nicht kommentarfarben sein"
        );
    }

    #[test]
    fn test_markup_tag_state_carried_across_lines() {
        // Über Zeilengrenzen offener Tag: Attribute und '>' auf Folgzeilen.
        let code = "<a\nhref=\"x\"\n>text</a>";
        let job = highlight_code("html", code, &colors(), 12.0);
        let texts: Vec<&str> = job
            .sections
            .iter()
            .map(|s| &job.text[s.byte_range.clone()] as &str)
            .collect();
        // "a" auf Zeile 1 UND das schließende "</a>" werden als Tag gefärbt.
        let a_tag_count = job
            .sections
            .iter()
            .filter(|s| job.text[s.byte_range.clone()] == *"a")
            .filter(|s| s.format.color == colors().keyword)
            .count();
        assert!(texts.contains(&"\"x\""), "{:?}", texts);
        assert_eq!(a_tag_count, 2, "öffnender und schließender Tag-Name");
        assert!(texts.contains(&"text"));
    }

    #[test]
    fn test_markup_comment_carried_across_lines() {
        let code = "<!-- Beginn\nEnde --> x";
        let job = highlight_code("html", code, &colors(), 12.0);
        let beginn = section_colors_for(&job, "Beginn");
        let ende = section_colors_for(&job, "Ende ");
        assert!(
            beginn.iter().all(|c| *c == colors().comment),
            "Kommentarbeginn kommentarfarben"
        );
        assert!(
            ende.iter().all(|c| *c == colors().comment),
            "Kommentarfortsetzung kommentarfarben: {:?}",
            ende
        );
        let x = section_colors_for(&job, "x");
        assert!(
            !x.contains(&colors().comment),
            "x nach Kommentarende darf nicht kommentarfarben sein"
        );
    }

    #[test]
    fn test_value_minus_is_not_part_of_number() {
        // "1-2" ergibt zwei getrennte Zahlen, nicht "1-2" als eine Sektion.
        let job = highlight_code("json", "\"k\": 1-2", &colors(), 12.0);
        let texts: Vec<&str> = job
            .sections
            .iter()
            .map(|s| &job.text[s.byte_range.clone()] as &str)
            .collect();
        assert!(!texts.contains(&"1-2"), "{:?}", texts);
        assert!(texts.contains(&"1"), "{:?}", texts);
        assert!(texts.contains(&"2"), "{:?}", texts);
        // Dezimalzahlen bleiben zusammen.
        let job_float = highlight_code("json", "\"k\": 1.5", &colors(), 12.0);
        let texts_float: Vec<&str> = job_float
            .sections
            .iter()
            .map(|s| &job_float.text[s.byte_range.clone()] as &str)
            .collect();
        assert!(texts_float.contains(&"1.5"), "{:?}", texts_float);
    }
}
