//! Minimaler HTML-Parser (Baum aus Elementen und Textknoten) samt
//! Entity-Dekodierung. Wird u. a. vom SiYuan-Import genutzt.

/// Ein Knoten im HTML-Baum: Element mit Attributen/Kindern oder Text.
#[derive(Debug, Clone)]
pub enum HtmlNode {
    Element {
        name: String,
        attrs: Vec<(String, String)>,
        children: Vec<HtmlNode>,
    },
    Text(String),
}

const VOID_ELEMENTS: &[&str] = &["br", "img", "hr", "wbr", "input", "meta", "link", "col"];

pub fn node_name(node: &HtmlNode) -> Option<&str> {
    match node {
        HtmlNode::Element { name, .. } => Some(name),
        HtmlNode::Text(_) => None,
    }
}

pub fn children_of(node: &HtmlNode) -> &[HtmlNode] {
    match node {
        HtmlNode::Element { children, .. } => children,
        HtmlNode::Text(_) => &[],
    }
}

pub fn attr_value<'a>(node: &'a HtmlNode, key: &str) -> Option<&'a str> {
    match node {
        HtmlNode::Element { attrs, .. } => attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str()),
        HtmlNode::Text(_) => None,
    }
}

pub fn class_contains(node: &HtmlNode, needle: &str) -> bool {
    attr_value(node, "class")
        .map(|c| c.split_whitespace().any(|w| w == needle))
        .unwrap_or(false)
}

/// Parst HTML in einen Wald von Knoten. Nicht geschlossene Tags werden am
/// Ende automatisch geschlossen, falsch verschachtelte End-Tags toleriert.
/// Attribute eines Tags als Name/Wert-Paare.
type HtmlAttrs = Vec<(String, String)>;

/// Offenes Element auf dem Parser-Stack: Tagname, Attribute, Kindknoten.
type OpenElement = (String, HtmlAttrs, Vec<HtmlNode>);

pub fn parse_html(input: &str) -> Vec<HtmlNode> {
    let chars: Vec<char> = input.chars().collect();
    let mut root: Vec<HtmlNode> = Vec::new();
    let mut stack: Vec<OpenElement> = Vec::new();
    let mut text = String::new();
    let mut pos = 0usize;

    let push_node = |stack: &mut Vec<OpenElement>, root: &mut Vec<HtmlNode>, node: HtmlNode| {
        if let Some((_, _, children)) = stack.last_mut() {
            children.push(node);
        } else {
            root.push(node);
        }
    };

    while pos < chars.len() {
        if chars[pos] == '<' {
            // Passendes '>' finden (Quotes in Attributen respektieren)
            let mut end = None;
            let mut j = pos + 1;
            let mut quote: Option<char> = None;
            while j < chars.len() {
                let c = chars[j];
                if let Some(q) = quote {
                    if c == q {
                        quote = None;
                    }
                } else if c == '"' || c == '\'' {
                    quote = Some(c);
                } else if c == '>' {
                    end = Some(j);
                    break;
                }
                j += 1;
            }
            let Some(end) = end else {
                text.push('<');
                pos += 1;
                continue;
            };
            let tag: String = chars[pos + 1..end].iter().collect();

            if tag.starts_with('!') || tag.starts_with('?') {
                // Kommentar / DOCTYPE überspringen
                pos = end + 1;
                continue;
            }

            if !text.is_empty() {
                let decoded = decode_entities(&text);
                push_node(&mut stack, &mut root, HtmlNode::Text(decoded));
                text.clear();
            }

            if let Some(rest) = tag.strip_prefix('/') {
                let name = rest.trim().to_ascii_lowercase();
                if let Some(idx) = stack.iter().rposition(|(n, _, _)| *n == name) {
                    // Falsch verschachtelte offene Elemente ebenfalls schließen
                    while stack.len() > idx + 1 {
                        let (n, a, ch) = stack.pop().unwrap();
                        let el = HtmlNode::Element {
                            name: n,
                            attrs: a,
                            children: ch,
                        };
                        push_node(&mut stack, &mut root, el);
                    }
                    let (n, a, ch) = stack.pop().unwrap();
                    let el = HtmlNode::Element {
                        name: n,
                        attrs: a,
                        children: ch,
                    };
                    push_node(&mut stack, &mut root, el);
                }
                pos = end + 1;
            } else {
                let self_closing = tag.trim_end().ends_with('/');
                let trimmed = tag.trim_end().trim_end_matches('/').trim();
                let (name, attrs) = parse_tag_attrs(trimmed);
                if VOID_ELEMENTS.contains(&name.as_str()) || self_closing {
                    let el = HtmlNode::Element {
                        name,
                        attrs,
                        children: Vec::new(),
                    };
                    push_node(&mut stack, &mut root, el);
                } else {
                    stack.push((name, attrs, Vec::new()));
                }
                pos = end + 1;
            }
        } else {
            text.push(chars[pos]);
            pos += 1;
        }
    }

    if !text.is_empty() {
        let decoded = decode_entities(&text);
        push_node(&mut stack, &mut root, HtmlNode::Text(decoded));
    }
    while let Some((n, a, ch)) = stack.pop() {
        let el = HtmlNode::Element {
            name: n,
            attrs: a,
            children: ch,
        };
        if let Some((_, _, children)) = stack.last_mut() {
            children.push(el);
        } else {
            root.push(el);
        }
    }
    root
}

/// Zerlegt `name key="value" ...` in Name und Attributliste.
pub fn parse_tag_attrs(tag: &str) -> (String, Vec<(String, String)>) {
    let name_end = tag.find(|c: char| c.is_whitespace()).unwrap_or(tag.len());
    let name = tag[..name_end].to_ascii_lowercase();
    let rest: Vec<char> = tag[name_end..].chars().collect();
    let mut attrs = Vec::new();
    let mut i = 0usize;

    while i < rest.len() {
        while i < rest.len() && rest[i].is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < rest.len() && !rest[i].is_whitespace() && rest[i] != '=' {
            i += 1;
        }
        if start == i {
            i += 1;
            continue;
        }
        let key: String = rest[start..i]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        while i < rest.len() && rest[i].is_whitespace() {
            i += 1;
        }
        if i < rest.len() && rest[i] == '=' {
            i += 1;
            while i < rest.len() && rest[i].is_whitespace() {
                i += 1;
            }
            let value = if i < rest.len() && (rest[i] == '"' || rest[i] == '\'') {
                let quote = rest[i];
                i += 1;
                let s = i;
                while i < rest.len() && rest[i] != quote {
                    i += 1;
                }
                let v: String = rest[s..i.min(rest.len())].iter().collect();
                if i < rest.len() {
                    i += 1;
                }
                v
            } else {
                let s = i;
                while i < rest.len() && !rest[i].is_whitespace() {
                    i += 1;
                }
                rest[s..i].iter().collect()
            };
            attrs.push((key, decode_entities(&value)));
        } else {
            attrs.push((key, String::new()));
        }
    }
    (name, attrs)
}

fn strip_invisible(s: &str) -> String {
    s.chars()
        .filter(|c| {
            // C0-Kontrollzeichen verwerfen (z. B. &#0;); \n und \t bleiben.
            !matches!(c, '\u{200b}' | '\u{feff}' | '\u{200e}' | '\u{200f}')
                && (!c.is_control() || matches!(c, '\n' | '\t'))
        })
        .collect()
}

/// Längeste unterstützte Entity (`&#x10FFFF;` und gängige Namen sind deutlich
/// kürzer); längere oder unbekannte Entities bleiben roh erhalten.
const MAX_ENTITY_LEN: usize = 32;

/// Zeichen, die innerhalb eines Entity-Namens vorkommen dürfen
/// (ASCII-Buchstaben/Ziffern sowie `#` für numerische Entities).
fn is_entity_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'#'
}

/// Bekannte benannte Entities. Umlaute werden case-sensitiv behandelt
/// (`&auml;` ≠ `&Auml;`).
fn named_entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "mdash" => '\u{2014}',
        "ndash" => '\u{2013}',
        "hellip" => '\u{2026}',
        "auml" => 'ä',
        "ouml" => 'ö',
        "uuml" => 'ü',
        "Auml" => 'Ä',
        "Ouml" => 'Ö',
        "Uuml" => 'Ü',
        "szlig" => 'ß',
        "copy" => '©',
        _ => return None,
    })
}

/// Dekodiert HTML-Entities (`&#65;`, `&#x41;` und gängige benannte Entities).
/// Längere oder unbekannte Entities bleiben roh stehen statt abgeschnitten zu
/// werden.
pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return strip_invisible(s);
    }
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            let mut j = i + 1;
            while j < bytes.len() && j - i <= MAX_ENTITY_LEN && is_entity_char(bytes[j]) {
                j += 1;
            }
            if j > i + 1 && j < bytes.len() && bytes[j] == b';' {
                let entity = &s[i + 1..j];
                if let Some(c) = named_entity(entity) {
                    out.push(c);
                    i = j + 1;
                    continue;
                }
                if let Some(hex) = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                {
                    if let Ok(v) = u32::from_str_radix(hex, 16) {
                        if let Some(c) = char::from_u32(v) {
                            out.push(c);
                            i = j + 1;
                            continue;
                        }
                    }
                } else if let Some(dec) = entity.strip_prefix('#') {
                    if let Ok(v) = dec.parse::<u32>() {
                        if let Some(c) = char::from_u32(v) {
                            out.push(c);
                            i = j + 1;
                            continue;
                        }
                    }
                }
            }
            // Kein (bekanntes) Entity: '&' roh ausgeben, danach normal
            // weiterkopieren, damit unbekannte/zu lange Entities erhalten
            // bleiben.
            out.push('&');
            i += 1;
        } else {
            // Ein vollständiges UTF-8-Zeichen kopieren (kein Vec<char>-Klon).
            let ch = s[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    strip_invisible(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_html_nesting_and_unclosed_tags() {
        let nodes = parse_html("<div><p>Hallo <b>Welt</b></p><br><span>Offen");
        assert_eq!(nodes.len(), 1);
        let div = &nodes[0];
        assert_eq!(node_name(div), Some("div"));
        let children = children_of(div);
        assert_eq!(
            children.len(),
            3,
            "br ist Void-Element, span wird geschlossen"
        );
        assert_eq!(node_name(&children[2]), Some("span"));
    }

    #[test]
    fn test_parse_html_tolerates_mismatched_end_tags() {
        let nodes = parse_html("<div><b>fett</div></b>Rest");
        // `</div>` schließt auch das offene <b>, `</b>` wird toleriert.
        let texts: Vec<&str> = nodes
            .iter()
            .filter_map(|n| match n {
                HtmlNode::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"Rest"));
    }

    #[test]
    fn test_parse_tag_attrs_quotes() {
        let (name, attrs) = parse_tag_attrs("img SRC=\"a.png\" alt='Bild' data-x=roh disabled");
        assert_eq!(name, "img");
        assert_eq!(
            attrs,
            vec![
                ("src".to_string(), "a.png".to_string()),
                ("alt".to_string(), "Bild".to_string()),
                ("data-x".to_string(), "roh".to_string()),
                ("disabled".to_string(), String::new()),
            ]
        );
    }

    #[test]
    fn test_decode_entities_named() {
        assert_eq!(decode_entities("a&amp;b"), "a&b");
        assert_eq!(decode_entities("&lt;x&gt;"), "<x>");
        assert_eq!(decode_entities("&quot;q&quot; &apos;a&apos;"), "\"q\" 'a'");
        assert_eq!(decode_entities("&nbsp;"), " ");
        // Neu ergänzte Entities
        assert_eq!(
            decode_entities("A &mdash; B &ndash; C&hellip;"),
            "A \u{2014} B \u{2013} C\u{2026}"
        );
        assert_eq!(
            decode_entities("&auml;&ouml;&uuml; &szlig; &copy;"),
            "äöü ß ©"
        );
    }

    #[test]
    fn test_decode_entities_umlauts_are_case_sensitive() {
        assert_eq!(decode_entities("&Auml;hslich"), "Ähslich");
        assert_eq!(decode_entities("&Ouml;de"), "Öde");
        assert_eq!(decode_entities("&Uuml;bel"), "Übel");
        assert_eq!(decode_entities("&auml;"), "ä");
        // Falsche Schreibweise bleibt roh.
        assert_eq!(decode_entities("&AUML;"), "&AUML;");
        assert_eq!(decode_entities("&Auml;".to_uppercase().as_str()), "&AUML;");
    }

    #[test]
    fn test_decode_entities_numeric() {
        assert_eq!(decode_entities("&#65;&#66;"), "AB");
        assert_eq!(decode_entities("&#x41;&#X42;"), "AB");
        assert_eq!(decode_entities("&#8212;"), "\u{2014}");
        assert_eq!(decode_entities("&#x2014;"), "\u{2014}");
    }

    #[test]
    fn test_decode_entities_unknown_or_long_stay_raw() {
        // Unbekanntes Entity bleibt roh.
        assert_eq!(decode_entities("&unbekannt;"), "&unbekannt;");
        // Längeres Entity bleibt komplett roh statt abgeschnitten zu werden.
        assert_eq!(
            decode_entities("&sehr_langes_unbekanntes_entity;"),
            "&sehr_langes_unbekanntes_entity;"
        );
        let long = format!("&{};", "a".repeat(64));
        assert_eq!(decode_entities(&long), long);
        // Ohne Semikolon nichts dekodieren.
        assert_eq!(decode_entities("&amp"), "&amp");
        // Kaufmännisches Und ohne Entity bleibt.
        assert_eq!(decode_entities("Fisch & Chips"), "Fisch & Chips");
    }

    #[test]
    fn test_decode_entities_strips_control_and_invisible_chars() {
        assert_eq!(decode_entities("A&#0;B\u{200b}C\u{feff}D"), "ABCD");
        assert_eq!(decode_entities("X\u{7}Y"), "XY");
        assert_eq!(decode_entities("a\tb\nc"), "a\tb\nc");
    }
}
