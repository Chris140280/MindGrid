//! Import von SiYuan-Notiz-Exports im `.sy.zip`-Format.
//!
//! Ein SiYuan-Export („Exportieren → .sy.zip") enthält pro Dokument eine
//! `.sy`-Datei: JSON mit den Metadaten (`Created`, `Updated`, `Title`) und
//! dem Dokumentinhalt als Block-DOM-HTML (`Content`), plus Bilder unter
//! `assets/`. Dieses Modul liest alle `.sy`-Dateien aus dem Archiv, wandelt
//! das DOM in Markdown um und sammelt referenzierte Bilder als Anhänge.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use std::path::Path;

use chrono::{NaiveDate, NaiveTime};
use zip::ZipArchive;

/// Ein aus einem SiYuan-Export übernommenes Dokument.
pub struct SiyuanImportedDoc {
    pub date: NaiveDate,
    pub time: NaiveTime,
    /// Dokumentinhalt als Markdown (Titel ggf. als erste Überschrift).
    pub content: String,
    /// Bilder aus `assets/`, die im Inhalt referenziert werden.
    pub attachments: Vec<SiyuanAttachment>,
}

pub struct SiyuanAttachment {
    pub file_name: String,
    pub data: Vec<u8>,
}

// ---------------------------------------------------------------------------
// Minimaler HTML-Parser (Baum aus Elementen und Textknoten)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum HtmlNode {
    Element {
        name: String,
        attrs: Vec<(String, String)>,
        children: Vec<HtmlNode>,
    },
    Text(String),
}

const VOID_ELEMENTS: &[&str] = &["br", "img", "hr", "wbr", "input", "meta", "link", "col"];

fn node_name(node: &HtmlNode) -> Option<&str> {
    match node {
        HtmlNode::Element { name, .. } => Some(name),
        HtmlNode::Text(_) => None,
    }
}

fn children_of(node: &HtmlNode) -> &[HtmlNode] {
    match node {
        HtmlNode::Element { children, .. } => children,
        HtmlNode::Text(_) => &[],
    }
}

fn attr_value<'a>(node: &'a HtmlNode, key: &str) -> Option<&'a str> {
    match node {
        HtmlNode::Element { attrs, .. } => attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str()),
        HtmlNode::Text(_) => None,
    }
}

fn class_contains(node: &HtmlNode, needle: &str) -> bool {
    attr_value(node, "class")
        .map(|c| c.split_whitespace().any(|w| w == needle))
        .unwrap_or(false)
}

/// Parst HTML in einen Wald von Knoten. Nicht geschlossene Tags werden am
/// Ende automatisch geschlossen, falsch verschachtelte End-Tags toleriert.
fn parse_html(input: &str) -> Vec<HtmlNode> {
    let chars: Vec<char> = input.chars().collect();
    let mut root: Vec<HtmlNode> = Vec::new();
    let mut stack: Vec<(String, Vec<(String, String)>, Vec<HtmlNode>)> = Vec::new();
    let mut text = String::new();
    let mut pos = 0usize;

    let push_node = |stack: &mut Vec<(String, Vec<(String, String)>, Vec<HtmlNode>)>,
                     root: &mut Vec<HtmlNode>,
                     node: HtmlNode| {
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
fn parse_tag_attrs(tag: &str) -> (String, Vec<(String, String)>) {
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
        let key: String = rest[start..i].iter().collect::<String>().to_ascii_lowercase();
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

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return strip_invisible(s);
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '&' {
            let mut j = i + 1;
            while j < chars.len() && j - i < 12 && chars[j] != ';' && chars[j] != '&' {
                j += 1;
            }
            if j < chars.len() && chars[j] == ';' {
                let entity: String = chars[i + 1..j].iter().collect::<String>().to_ascii_lowercase();
                let replacement = match entity.as_str() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some(' '),
                    _ => None,
                };
                if let Some(c) = replacement {
                    out.push(c);
                    i = j + 1;
                    continue;
                }
                if let Some(hex) = entity.strip_prefix("#x") {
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
            out.push('&');
            i += 1;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    strip_invisible(&out)
}

// ---------------------------------------------------------------------------
// DOM → Markdown
// ---------------------------------------------------------------------------

struct ConvertCtx {
    /// Referenzierte Asset-Pfade (z. B. "assets/foo.png"), in Reihenfolge.
    assets: Vec<String>,
}

fn record_asset(path: &str, ctx: &mut ConvertCtx) {
    if path.starts_with("assets/") {
        ctx.assets.push(path.to_string());
    }
}

fn image_src(node: &HtmlNode) -> Option<String> {
    attr_value(node, "data-src")
        .or_else(|| attr_value(node, "src"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Markdown-Image-Referenz für ein `<img>`: merkt die Asset-Quelle als Anhang
/// und gibt `![alt](assets/…)` an der Originalstelle zurück, damit die
/// Bildposition im Dokumentinhalt erhalten bleibt.
fn image_markdown(node: &HtmlNode, ctx: &mut ConvertCtx) -> Option<String> {
    let src = image_src(node)?;
    record_asset(&src, ctx);
    let alt = attr_value(node, "alt").unwrap_or("").trim();
    let label = if alt.is_empty() {
        asset_basename(&src)
    } else {
        alt
    };
    Some(format!("![{label}]({})", src.replace('\\', "/")))
}

fn find_first<'a>(
    nodes: &'a [HtmlNode],
    pred: &dyn Fn(&HtmlNode) -> bool,
) -> Option<&'a HtmlNode> {
    for n in nodes {
        if pred(n) {
            return Some(n);
        }
        if let Some(found) = find_first(children_of(n), pred) {
            return Some(found);
        }
    }
    None
}

fn is_chrome(node: &HtmlNode) -> bool {
    class_contains(node, "protyle-attr") || class_contains(node, "protyle-action")
}

/// Reiner Text (ohne Markdown-Marker), z. B. für Code und Titel.
fn plain_text(nodes: &[HtmlNode]) -> String {
    let mut out = String::new();
    for n in nodes {
        match n {
            HtmlNode::Text(t) => out.push_str(t),
            HtmlNode::Element { name, .. } => {
                if name == "br" {
                    out.push('\n');
                } else if name != "svg" {
                    out.push_str(&plain_text(children_of(n)));
                }
            }
        }
    }
    out
}

/// Inline-Inhalt als Markdown (fett, kursiv, Code, Links, Bilder, …).
fn inline_md(nodes: &[HtmlNode], ctx: &mut ConvertCtx) -> String {
    let mut out = String::new();
    for n in nodes {
        match n {
            HtmlNode::Text(t) => out.push_str(&t.replace(['\n', '\r'], " ")),
            HtmlNode::Element { name, attrs: _, children } => {
                match name.as_str() {
                    "br" => out.push('\n'),
                    "img" => {
                        if let Some(md) = image_markdown(n, ctx) {
                            out.push_str(&md);
                        }
                    }
                    "svg" | "use" | "style" | "script" => {}
                    "a" => {
                        let href = attr_value(n, "href").unwrap_or("");
                        let inner = inline_md(children, ctx);
                        out.push_str(&link_md(href, inner, ctx));
                    }
                    _ => {
                        let data_type = attr_value(n, "data-type").unwrap_or("");
                        let inner = inline_md(children, ctx);
                        out.push_str(&wrap_inline(data_type, n, inner, ctx));
                    }
                }
            }
        }
    }
    out
}

fn link_md(href: &str, inner: String, ctx: &mut ConvertCtx) -> String {
    if href.starts_with("assets/") {
        record_asset(href, ctx);
        // Asset-Link: Ziel als Markdown-Link erhalten, statt es zu verwerfen.
        // Ohne Linktext dient der Dateiname als Beschriftung.
        let label = if inner.trim().is_empty() {
            asset_basename(href).to_string()
        } else {
            inner
        };
        return format!("[{label}]({})", href.replace('\\', "/"));
    }
    if href.starts_with("siyuan://") || href.is_empty() {
        return inner;
    }
    if inner.trim().is_empty() {
        return String::new();
    }
    format!("[{inner}]({href})")
}

fn wrap_inline(data_type: &str, node: &HtmlNode, inner: String, ctx: &mut ConvertCtx) -> String {
    if inner.trim().is_empty() && data_type != "inline-math" {
        return inner;
    }
    match data_type {
        "strong" => format!("**{inner}**"),
        "em" => format!("*{inner}*"),
        "s" => format!("~~{inner}~~"),
        "mark" => format!("=={inner}=="),
        "code" => {
            if inner.contains('`') {
                inner
            } else {
                format!("`{inner}`")
            }
        }
        "tag" => {
            if inner.trim_start().starts_with('#') {
                inner
            } else {
                format!("#{inner}")
            }
        }
        "inline-math" => {
            let raw = attr_value(node, "data-content").unwrap_or("");
            if raw.trim().is_empty() {
                inner
            } else {
                format!("${}$", raw.trim())
            }
        }
        "a" => {
            let href = attr_value(node, "data-href").unwrap_or("");
            link_md(href, inner, ctx)
        }
        _ => inner,
    }
}

fn heading_level(node: &HtmlNode) -> usize {
    if let Some(sub) = attr_value(node, "data-subtype") {
        if let Some(n) = sub.strip_prefix('h') {
            if let Ok(level) = n.parse::<usize>() {
                if (1..=6).contains(&level) {
                    return level;
                }
            }
        }
    }
    if let Some(class) = attr_value(node, "class") {
        for token in class.split_whitespace() {
            if token.len() == 2 && token.starts_with('h') {
                if let Ok(level) = token[1..].parse::<usize>() {
                    if (1..=6).contains(&level) {
                        return level;
                    }
                }
            }
        }
    }
    1
}

fn blocks_md(nodes: &[HtmlNode], ctx: &mut ConvertCtx, out: &mut String) {
    for n in nodes {
        block_md(n, ctx, out);
    }
}

fn block_md(node: &HtmlNode, ctx: &mut ConvertCtx, out: &mut String) {
    let HtmlNode::Element { name, children, .. } = node else {
        let t = match node {
            HtmlNode::Text(t) => t.trim().to_string(),
            _ => String::new(),
        };
        if !t.is_empty() {
            out.push_str(&t);
            out.push_str("\n\n");
        }
        return;
    };

    if is_chrome(node) || name == "svg" || name == "style" || name == "script" {
        return;
    }

    let data_type = attr_value(node, "data-type").unwrap_or("");
    match data_type {
        "NodeDocument" | "NodeSuperBlock" | "NodeBlockQueryEmbed" => {
            blocks_md(children, ctx, out);
        }
        "NodeParagraph" => {
            let txt = inline_md(children, ctx).trim().to_string();
            if !txt.is_empty() {
                out.push_str(&txt);
                out.push_str("\n\n");
            }
        }
        "NodeHeading" => {
            let txt = inline_md(children, ctx).trim().to_string();
            if !txt.is_empty() {
                out.push_str(&"#".repeat(heading_level(node)));
                out.push(' ');
                out.push_str(&txt);
                out.push_str("\n\n");
            }
        }
        "NodeThematicBreak" => out.push_str("---\n\n"),
        "NodeBlockquote" | "NodeCallout" => {
            let mut inner = String::new();
            blocks_md(children, ctx, &mut inner);
            out.push_str(&quote_block(&inner));
        }
        "NodeList" | "NodeDownList" => {
            let default_subtype = attr_value(node, "data-subtype").unwrap_or("");
            let mut counter = 1usize;
            for item in children {
                if attr_value(item, "data-type").unwrap_or("") != "NodeListItem" {
                    continue;
                }
                let subtype = attr_value(item, "data-subtype").unwrap_or(default_subtype);
                let marker = match subtype {
                    "o" => {
                        let m = format!("{counter}. ");
                        counter += 1;
                        m
                    }
                    "t" => "- [ ] ".to_string(),
                    _ => "- ".to_string(),
                };
                let mut item_out = String::new();
                blocks_md(children_of(item), ctx, &mut item_out);
                push_list_item(out, &marker, &item_out);
            }
            if !out.ends_with("\n\n") {
                out.push('\n');
            }
        }
        "NodeCodeBlock" => {
            let lang = code_language(node);
            let code = code_content(node).trim_end_matches('\n').to_string();
            out.push_str("```");
            out.push_str(&lang);
            out.push('\n');
            out.push_str(&code);
            out.push_str("\n```\n\n");
        }
        "NodeMathBlock" => {
            let raw = attr_value(node, "data-content")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| plain_text(children).trim().to_string());
            if !raw.is_empty() {
                out.push_str("$$\n");
                out.push_str(&raw);
                out.push_str("\n$$\n\n");
            }
        }
        "NodeTable" => out.push_str(&table_md(node, ctx)),
        "NodeHTMLBlock" => {
            let t = plain_text(children).trim().to_string();
            if !t.is_empty() {
                out.push_str(&t);
                out.push_str("\n\n");
            }
        }
        "NodeIFrame" | "NodeWidget" | "NodeVideo" | "NodeAudio" => {
            // Eingebettete Fremdinhalte werden nicht übernommen.
        }
        _ => {
            match name.as_str() {
                "table" => out.push_str(&table_md(node, ctx)),
                "img" => {
                    if let Some(md) = image_markdown(node, ctx) {
                        out.push_str(&md);
                        out.push_str("\n\n");
                    }
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    let level: usize = name[1..].parse().unwrap_or(1);
                    let txt = inline_md(children, ctx).trim().to_string();
                    if !txt.is_empty() {
                        out.push_str(&"#".repeat(level));
                        out.push(' ');
                        out.push_str(&txt);
                        out.push_str("\n\n");
                    }
                }
                "hr" => out.push_str("---\n\n"),
                "p" => {
                    let txt = inline_md(children, ctx).trim().to_string();
                    if !txt.is_empty() {
                        out.push_str(&txt);
                        out.push_str("\n\n");
                    }
                }
                _ => blocks_md(children, ctx, out),
            }
        }
    }
}

fn quote_block(inner: &str) -> String {
    let mut res = String::new();
    for line in inner.trim_end_matches('\n').split('\n') {
        if line.trim().is_empty() {
            res.push_str(">\n");
        } else {
            res.push_str("> ");
            res.push_str(line.trim_start());
            res.push('\n');
        }
    }
    res.push('\n');
    res
}

fn push_list_item(out: &mut String, marker: &str, item_out: &str) {
    let trimmed = item_out.trim_end_matches('\n');
    if trimmed.is_empty() {
        return;
    }
    let mut lines = trimmed.split('\n');
    if let Some(first) = lines.next() {
        out.push_str(marker);
        out.push_str(first.trim_start());
        out.push('\n');
        for line in lines {
            let l = line.trim_start();
            if l.is_empty() {
                out.push('\n');
            } else {
                out.push_str("    ");
                out.push_str(l);
                out.push('\n');
            }
        }
    }
}

fn code_language(node: &HtmlNode) -> String {
    if let Some(lang) = attr_value(node, "data-language") {
        if !lang.trim().is_empty() {
            return lang.trim().to_ascii_lowercase();
        }
    }
    let lang_span = find_first(children_of(node), &|n| {
        attr_value(n, "class")
            .map(|c| {
                c.split_whitespace()
                    .any(|w| w.starts_with("language-") && w.len() > 9)
            })
            .unwrap_or(false)
    });
    if let Some(span) = lang_span {
        if let Some(class) = attr_value(span, "class") {
            for token in class.split_whitespace() {
                if let Some(lang) = token.strip_prefix("language-") {
                    if !lang.is_empty() {
                        return lang.to_ascii_lowercase();
                    }
                }
            }
        }
    }
    let action_lang = find_first(children_of(node), &|n| {
        class_contains(n, "protyle-action__language")
    });
    if let Some(el) = action_lang {
        let lang = plain_text(children_of(el)).trim().to_ascii_lowercase();
        if !lang.is_empty() {
            return lang;
        }
    }
    String::new()
}

fn code_content(node: &HtmlNode) -> String {
    if let Some(code_el) = find_first(children_of(node), &|n| node_name(n) == Some("code")) {
        return plain_text(children_of(code_el));
    }
    fn collect(node: &HtmlNode, out: &mut String, top_level: bool) {
        match node {
            HtmlNode::Text(t) => out.push_str(t),
            HtmlNode::Element { name, children, .. } => {
                if is_chrome(node) {
                    return;
                }
                if name == "br" {
                    out.push('\n');
                    return;
                }
                for (idx, child) in children.iter().enumerate() {
                    collect(child, out, false);
                    if top_level
                        && idx + 1 < children.len()
                        && node_name(child) == Some("div")
                    {
                        out.push('\n');
                    }
                }
            }
        }
    }
    let mut out = String::new();
    collect(node, &mut out, true);
    out
}

fn table_md(node: &HtmlNode, ctx: &mut ConvertCtx) -> String {
    let Some(table) = find_first(children_of(node), &|n| node_name(n) == Some("table")) else {
        let t = inline_md(children_of(node), ctx).trim().to_string();
        return if t.is_empty() {
            String::new()
        } else {
            format!("{t}\n\n")
        };
    };
    let mut rows: Vec<Vec<String>> = Vec::new();
    collect_rows(children_of(table), &mut rows, ctx);
    if rows.is_empty() {
        return String::new();
    }
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    for row in &mut rows {
        row.resize(width, String::new());
    }
    let mut out = String::new();
    for (idx, row) in rows.iter().enumerate() {
        out.push('|');
        for cell in row {
            out.push(' ');
            out.push_str(&cell.replace('|', "\\|").replace('\n', " "));
            out.push_str(" |");
        }
        out.push('\n');
        if idx == 0 {
            out.push('|');
            for _ in row {
                out.push_str(" --- |");
            }
            out.push('\n');
        }
    }
    out.push('\n');
    out
}

fn collect_rows(nodes: &[HtmlNode], rows: &mut Vec<Vec<String>>, ctx: &mut ConvertCtx) {
    for n in nodes {
        if node_name(n) == Some("tr") {
            let mut cells = Vec::new();
            for cell in children_of(n) {
                if matches!(node_name(cell), Some("td") | Some("th")) {
                    cells.push(inline_md(children_of(cell), ctx).trim().to_string());
                }
            }
            rows.push(cells);
        } else {
            collect_rows(children_of(n), rows, ctx);
        }
    }
}

// ---------------------------------------------------------------------------
// Dokumentverarbeitung
// ---------------------------------------------------------------------------

/// SiYuan-Zeitstempel (`Created`/`Updated`) im Format `yyyyMMddHHmmss`.
/// Gibt `None` zurück, wenn sich kein gültiges Datum/Uhrzeit ableiten lässt.
fn parse_siyuan_timestamp(raw: &str) -> Option<(NaiveDate, NaiveTime)> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 14 {
        let y: i32 = digits[0..4].parse().unwrap_or(0);
        let mo: u32 = digits[4..6].parse().unwrap_or(0);
        let d: u32 = digits[6..8].parse().unwrap_or(0);
        let h: u32 = digits[8..10].parse().unwrap_or(0);
        let mi: u32 = digits[10..12].parse().unwrap_or(0);
        let s: u32 = digits[12..14].parse().unwrap_or(0);
        if let (Some(date), Some(time)) = (
            NaiveDate::from_ymd_opt(y, mo, d),
            NaiveTime::from_hms_opt(h, mi, s),
        ) {
            return Some((date, time));
        }
    }
    None
}

/// SiYuan-Dokument-IDs beginnen mit `yyyyMMddHHmmss` (z. B.
/// `20240315103000-abc`). Liest Datum und Uhrzeit aus dem Präfix eines
/// Pfadsegments.
fn timestamp_from_id_segment(seg: &str) -> Option<(NaiveDate, NaiveTime)> {
    let n = seg.chars().take_while(|c| c.is_ascii_digit()).count();
    if n < 14 {
        return None;
    }
    parse_siyuan_timestamp(&seg[..14])
}

/// Gewinnt Datum (und ggf. Uhrzeit) aus der Ordnerstruktur des ZIP-Eintrags:
/// zuerst aus Dokument-ID-Präfixen (`Notizbuch/20240315103000-abc/…`), dann
/// aus Datumsordnern für Tagesnotizen (`Journal/2024-03-15/…`).
fn date_time_from_zip_path(entry_name: &str) -> Option<(NaiveDate, Option<NaiveTime>)> {
    let segments: Vec<&str> = entry_name
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .collect();

    for seg in segments.iter().rev() {
        if let Some((d, t)) = timestamp_from_id_segment(seg) {
            return Some((d, Some(t)));
        }
    }
    for seg in segments.iter().rev() {
        if let Some(d) = crate::markdown::full_date_prefix(seg.trim()) {
            return Some((d, None));
        }
    }
    None
}

fn first_heading_text(parsed: &[HtmlNode]) -> Option<String> {
    let heading = find_first(parsed, &|n| {
        attr_value(n, "data-type").unwrap_or("").starts_with("NodeHeading")
            || matches!(node_name(n), Some("h1") | Some("h2") | Some("h3"))
    })?;
    let text = plain_text(children_of(heading)).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn content_starts_with_title(content: &str, title: &str) -> bool {
    let title_lc = title.trim().to_lowercase();
    if title_lc.is_empty() {
        return false;
    }
    let first_line = content.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let without_hashes = first_line.trim().trim_start_matches('#').trim();
    // Nur exakter Match: Ein Inhalt, der nur *beginnt* wie der Titel
    // (z. B. „Einkaufszettel …“ bei Titel „Einkauf“), zählt nicht.
    without_hashes.to_lowercase() == title_lc
}

fn asset_basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Löst eine Asset-Referenz (z. B. `assets/foo.png`) auf Bilddaten im Archiv
/// auf: zuerst exakter Pfad, dann `<Wurzelordner des Dokuments>/<Pfad>`, dann
/// ein Suffix-Match (`…/assets/foo.png`), zuletzt Fallback auf den Basename.
fn resolve_asset_data<'a>(
    asset: &str,
    doc_root: &str,
    by_path: &'a BTreeMap<String, Vec<u8>>,
    by_base: &'a BTreeMap<String, Vec<u8>>,
) -> Option<&'a [u8]> {
    let path = asset.replace('\\', "/");
    let path = path.trim_start_matches("./");
    if let Some(data) = by_path.get(path) {
        return Some(data);
    }
    if !doc_root.is_empty() {
        if let Some(data) = by_path.get(&format!("{doc_root}/{path}")) {
            return Some(data);
        }
    }
    let suffix = format!("/{path}");
    if let Some((_, data)) = by_path.iter().find(|(k, _)| k.ends_with(&suffix)) {
        return Some(data.as_slice());
    }
    by_base.get(asset_basename(path)).map(|v| v.as_slice())
}

/// Liest alle `.sy`-Dokumente aus einem SiYuan-Export (.sy.zip).
///
/// Datum und Uhrzeit stammen in dieser Reihenfolge aus: dem `Created`-bzw.
/// `Updated`-Feld des Dokuments, der Ordnerstruktur des Archivs
/// (Dokument-ID-Präfix oder Datumsordner wie `2024-03-15`) und erst dann aus
/// `fallback_date`/`fallback_time`. Das Ergebnis ist chronologisch sortiert
/// (älteste zuerst). Zusätzlich wird die Anzahl übersprungener Einträge
/// (defektes JSON oder leerer Inhalt) zurückgegeben, damit der Aufrufer
/// den Nutzer darauf hinweisen kann.
pub fn import_siyuan_zip<R: Read + Seek>(
    reader: R,
    fallback_date: NaiveDate,
    fallback_time: NaiveTime,
) -> Result<(Vec<SiyuanImportedDoc>, usize), String> {
    let mut archive = ZipArchive::new(reader)
        .map_err(|e| format!("ZIP-Archiv konnte nicht geöffnet werden: {e}"))?;

    struct RawDoc {
        date: NaiveDate,
        time: NaiveTime,
        title: Option<String>,
        content_md: String,
        assets: Vec<String>,
        entry_name: String,
    }

    let mut docs: Vec<RawDoc> = Vec::new();
    let mut needed_assets: BTreeSet<String> = BTreeSet::new();
    let mut skipped: usize = 0;

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("ZIP-Eintrag konnte nicht gelesen werden: {e}"))?;
        if file.is_dir() {
            continue;
        }
        let entry_name = file
            .name()
            .map_err(|e| format!("Ungültiger Dateiname im ZIP: {e}"))?
            .into_owned();
        let file_name = Path::new(&entry_name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if !file_name.to_ascii_lowercase().ends_with(".sy") {
            continue;
        }

        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|e| format!("Datei '{entry_name}' konnte nicht gelesen werden: {e}"))?;
        let raw = String::from_utf8_lossy(&bytes);
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
            skipped += 1;
            continue;
        };

        let content_html = json.get("Content").and_then(|v| v.as_str()).unwrap_or("");
        if content_html.trim().is_empty() {
            skipped += 1;
            continue;
        }

        let created = json
            .get("Created")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| json.get("Updated").and_then(|v| v.as_str()))
            .unwrap_or("");
        let (date, time) = parse_siyuan_timestamp(created)
            .or_else(|| {
                date_time_from_zip_path(&entry_name)
                    .map(|(d, t)| (d, t.unwrap_or(fallback_time)))
            })
            .unwrap_or((fallback_date, fallback_time));

        let parsed = parse_html(content_html);
        let json_title = json
            .get("Title")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let dom_title = parsed
            .iter()
            .find_map(|n| attr_value(n, "data-title"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let mut ctx = ConvertCtx { assets: Vec::new() };
        let mut md = String::new();
        blocks_md(&parsed, &mut ctx, &mut md);

        let title = json_title
            .or(dom_title)
            .or_else(|| first_heading_text(&parsed));
        for asset in &ctx.assets {
            needed_assets.insert(asset_basename(asset).to_string());
        }
        docs.push(RawDoc {
            date,
            time,
            title,
            content_md: md,
            assets: ctx.assets,
            entry_name,
        });
    }

    if skipped > 0 {
        eprintln!(
            "SiYuan-Import: {skipped} Eintrag/Einträge übersprungen (defektes JSON oder leerer Inhalt)."
        );
    }

    if docs.is_empty() {
        return Ok((Vec::new(), skipped));
    }

    // Bilder aus assets/ aus dem Archiv ziehen. Zuordnung bevorzugt über den
    // vollen relativen Pfad (exakt bzw. mit dem Wurzelordner des Dokuments,
    // dann Suffix-Match), sonst Fallback auf den Basename — so bekommen
    // Namenskollisionen in verschiedenen Ordnern nicht still das falsche Bild.
    let mut asset_by_path: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut asset_by_base: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("ZIP-Eintrag konnte nicht gelesen werden: {e}"))?;
        if file.is_dir() {
            continue;
        }
        let entry_name = file
            .name()
            .map_err(|e| format!("Ungültiger Dateiname im ZIP: {e}"))?
            .into_owned();
        let normalized = entry_name.replace('\\', "/");
        let base = asset_basename(&normalized).to_string();
        if !needed_assets.contains(&base) || asset_by_path.contains_key(&normalized) {
            continue;
        }
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)
            .map_err(|e| format!("Anhang '{entry_name}' konnte nicht gelesen werden: {e}"))?;
        asset_by_path.insert(normalized.clone(), buf.clone());
        asset_by_base.entry(base).or_insert(buf);
    }

    let mut result = Vec::new();
    for doc in docs {
        let mut content = doc.content_md;
        if let Some(title) = &doc.title {
            if !content_starts_with_title(&content, title) {
                content = format!("# {title}\n\n{content}");
            }
        }
        let segments: Vec<&str> = doc.entry_name.split(['/', '\\']).collect();
        let doc_root = if segments.len() > 1 {
            segments[0]
        } else {
            ""
        };
        let mut attachments = Vec::new();
        let mut seen = BTreeSet::new();
        for asset in &doc.assets {
            let base = asset_basename(asset).to_string();
            if seen.insert(base.clone()) {
                if let Some(data) =
                    resolve_asset_data(asset, doc_root, &asset_by_path, &asset_by_base)
                {
                    attachments.push(SiyuanAttachment {
                        file_name: base,
                        data: data.to_vec(),
                    });
                }
            }
        }
        result.push(SiyuanImportedDoc {
            date: doc.date,
            time: doc.time,
            content,
            attachments,
        });
    }

    result.sort_by(|a, b| (a.date, a.time).cmp(&(b.date, b.time)));
    Ok((result, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    fn convert(html: &str) -> (String, Vec<String>) {
        let parsed = parse_html(html);
        let mut ctx = ConvertCtx { assets: Vec::new() };
        let mut md = String::new();
        blocks_md(&parsed, &mut ctx, &mut md);
        (md, ctx.assets)
    }

    #[test]
    fn test_paragraph_heading_inline() {
        let html = r#"<div data-node-id="1" data-type="NodeParagraph" class="p"><div contenteditable="true" spellcheck="false">Hallo <span data-type="strong">Welt</span> und <span data-type="code">Code</span> und <span data-type="em">kursive</span> Sache</div><div class="protyle-attr" contenteditable="false">​</div></div><div data-node-id="2" data-type="NodeHeading" data-subtype="h2" class="h2"><div contenteditable="true" spellcheck="false">Überschrift</div><div class="protyle-attr">​</div></div>"#;
        let (md, assets) = convert(html);
        assert!(md.contains("Hallo **Welt** und `Code` und *kursive* Sache"));
        assert!(md.contains("## Überschrift"));
        assert!(assets.is_empty());
    }

    #[test]
    fn test_lists() {
        let html = r#"<div data-type="NodeList" data-subtype="u" class="list"><div data-type="NodeListItem" data-subtype="u" class="li"><div class="protyle-action"><svg></svg></div><div data-type="NodeParagraph" class="p"><div contenteditable="true">Punkt eins</div></div></div><div data-type="NodeListItem" data-subtype="u" class="li"><div data-type="NodeParagraph" class="p"><div contenteditable="true">Punkt zwei</div></div></div></div><div data-type="NodeList" data-subtype="o" class="list"><div data-type="NodeListItem" data-subtype="o" class="li"><div data-type="NodeParagraph" class="p"><div contenteditable="true">Erster</div></div></div><div data-type="NodeListItem" data-subtype="o" class="li"><div data-type="NodeParagraph" class="p"><div contenteditable="true">Zweiter</div></div></div></div><div data-type="NodeList" data-subtype="t" class="list"><div data-type="NodeListItem" data-subtype="t" class="li"><div data-type="NodeParagraph" class="p"><div contenteditable="true">Aufgabe offen</div></div></div></div>"#;
        let (md, _) = convert(html);
        assert!(md.contains("- Punkt eins"));
        assert!(md.contains("- Punkt zwei"));
        assert!(md.contains("1. Erster"));
        assert!(md.contains("2. Zweiter"));
        assert!(md.contains("- [ ] Aufgabe offen"));
    }

    #[test]
    fn test_code_block_with_language() {
        let html = r#"<div data-node-id="3" data-type="NodeCodeBlock" class="code-block"><div class="protyle-action code-block__action"><span class="protyle-action__language">rust</span><span class="fn__flex-1"></span></div><div class="hljs"><div><span class="language-rust">fn main() {
    println!("Hi");
}</span></div></div><div class="protyle-attr">​</div></div>"#;
        let (md, _) = convert(html);
        assert!(md.contains("```rust"));
        assert!(md.contains("fn main() {"));
        assert!(md.contains("println!(\"Hi\");"));
        assert!(md.ends_with("```\n\n"));
    }

    #[test]
    fn test_blockquote_and_thematic_break() {
        let html = r#"<div data-type="NodeBlockquote" class="bq"><div data-type="NodeParagraph" class="p"><div contenteditable="true">Zitatzeile</div></div></div><div data-type="NodeThematicBreak" class="hb"></div>"#;
        let (md, _) = convert(html);
        assert!(md.contains("> Zitatzeile"));
        assert!(md.contains("---"));
    }

    #[test]
    fn test_table() {
        let html = r#"<div data-type="NodeTable" class="table"><table><thead><tr><th>A</th><th>B</th></tr></thead><tbody><tr><td>1 | eins</td><td>2</td></tr></tbody></table></div>"#;
        let (md, _) = convert(html);
        assert!(md.contains("| A | B |"));
        assert!(md.contains("| 1 \\| eins | 2 |"));
    }

    #[test]
    fn test_image_and_link() {
        let html = r#"<div data-type="NodeParagraph" class="p"><div contenteditable="true">Siehe <span data-type="a" data-href="https://example.org">Beispiel</span> und <img src="assets/foo-20220101-bar.png" data-src="assets/foo-20220101-bar.png" alt="Bild"> und <img src="assets/bar-baz.jpg" data-src="assets/bar-baz.jpg"></div></div>"#;
        let (md, assets) = convert(html);
        assert!(md.contains("[Beispiel](https://example.org)"));
        // Bildreferenz bleibt im Text erhalten (alt-Text bzw. Dateiname)
        assert!(md.contains("![Bild](assets/foo-20220101-bar.png)"));
        assert!(md.contains("![bar-baz.jpg](assets/bar-baz.jpg)"));
        assert_eq!(
            assets,
            vec!["assets/foo-20220101-bar.png", "assets/bar-baz.jpg"]
        );
    }

    #[test]
    fn test_image_markdown_inline_position() {
        let html = r#"<div data-type="NodeParagraph" class="p"><div contenteditable="true">Vorher <img src="assets/foo.png" data-src="assets/foo.png" alt="Diagramm"> Nachher</div></div>"#;
        let (md, assets) = convert(html);
        assert!(md.contains("Vorher ![Diagramm](assets/foo.png) Nachher"));
        assert_eq!(assets, vec!["assets/foo.png"]);
    }

    #[test]
    fn test_asset_link_keeps_target() {
        let html = r#"<div data-type="NodeParagraph" class="p"><div contenteditable="true"><a href="assets/anhang.pdf">Anhang</a></div></div>"#;
        let (md, assets) = convert(html);
        assert!(md.contains("[Anhang](assets/anhang.pdf)"));
        assert_eq!(assets, vec!["assets/anhang.pdf"]);
    }

    #[test]
    fn test_control_chars_dropped_in_entities() {
        let html = r#"<div data-type="NodeParagraph" class="p"><div contenteditable="true">A&#0;B&#1;C&#9;D&#10;E</div></div>"#;
        let (md, _) = convert(html);
        // NUL und SOH verworfen; Tab und Newline bleiben (\n → Leerzeichen)
        assert!(md.contains("ABC\tD"));
        assert!(md.contains("D E"));
        assert!(!md.contains('\u{0}'));
        assert!(!md.contains('\u{1}'));
    }

    #[test]
    fn test_timestamp_parsing_and_fallback() {
        let (date, time) = parse_siyuan_timestamp("20240102103045").unwrap();
        assert_eq!(date.to_string(), "2024-01-02");
        assert_eq!(time.to_string(), "10:30:45");
        assert!(parse_siyuan_timestamp("").is_none());
        assert!(parse_siyuan_timestamp("2024-01-02").is_none());
    }

    #[test]
    fn test_date_time_from_zip_path() {
        use crate::markdown::full_date_prefix;

        // Dokument-ID-Präfix liefert Datum und Uhrzeit
        let (d, t) = date_time_from_zip_path("Notizbuch/20240315103000-abc/20240315103000-abc.sy")
            .expect("id prefix");
        assert_eq!(d.to_string(), "2024-03-15");
        assert_eq!(t.map(|x| x.to_string()).as_deref(), Some("10:30:00"));

        // Datumsordner für Tagesnotizen liefert nur das Datum
        let (d2, t2) = date_time_from_zip_path("Journal/2024-06-01/xyz.sy").expect("date folder");
        assert_eq!(d2.to_string(), "2024-06-01");
        assert!(t2.is_none());

        // Ohne erkennbare Struktur: None
        assert!(date_time_from_zip_path("Notizbuch/abc/abc.sy").is_none());

        // Der Helfer für Datumssegmente steht auch dem SiYuan-Modul zur Verfügung
        assert_eq!(
            full_date_prefix("2024-03-15").map(|d| d.to_string()),
            Some("2024-03-15".to_string())
        );
    }

    #[test]
    fn test_zip_import_uses_path_structure_when_metadata_missing() {
        let bytes_doc = r#"{"ID":"1","Type":"NodeDocument","Content":"<div data-type=\"NodeParagraph\" class=\"p\"><div contenteditable=\"true\">Ohne Zeitstempel</div></div>"}"#;
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            // Dokument-ID im Ordnerpfad bestimmt das Datum
            zip.start_file("nb/20240315103000-abc/20240315103000-abc.sy", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, bytes_doc.as_bytes()).unwrap();
            // Datumsordner (Tagesnotiz) bestimmt das Datum, Uhrzeit bleibt Fallback
            zip.start_file("Journal/2024-06-01/xyz/xyz.sy", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, bytes_doc.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        let fallback = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let fallback_time = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
        let (docs, _) = import_siyuan_zip(Cursor::new(buf.into_inner()), fallback, fallback_time)
            .expect("import");
        assert_eq!(docs.len(), 2);
        // chronologisch: ID-Datum vor Ordner-Datum
        assert_eq!(docs[0].date.to_string(), "2024-03-15");
        assert_eq!(docs[0].time.to_string(), "10:30:00");
        assert_eq!(docs[1].date.to_string(), "2024-06-01");
        assert_eq!(docs[1].time.to_string(), "08:00:00");
    }

    #[test]
    fn test_entities_and_zero_width() {
        let html = r#"<div data-type="NodeParagraph" class="p"><div contenteditable="true">&lt;a&gt; &amp; &quot;b&quot; &#65;&nbsp;X​</div></div>"#;
        let (md, _) = convert(html);
        assert!(md.contains("<a> & \"b\" A X"));
    }

    fn make_siyuan_zip() -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated);

            let doc1 = r#"{"ID":"20240102103000-abc","Created":"20240102103000","Updated":"20240102103000","Type":"NodeDocument","Content":"<div data-type=\"NodeParagraph\" class=\"p\"><div contenteditable=\"true\">Erstes Dokument mit <span data-type=\"strong\">Bet</span>onung</div></div>"}"#;
            zip.start_file("Notizbuch/20240102103000-abc/20240102103000-abc.sy", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, doc1.as_bytes()).unwrap();

            let doc2 = r#"{"ID":"20240105091500-def","Created":"20240105091500","Updated":"20240105091500","Type":"NodeDocument","Content":"<div data-type=\"NodeParagraph\" class=\"p\"><div contenteditable=\"true\">Zweites Dokument mit Bild <img src=\"assets/img-20240105-x.png\" data-src=\"assets/img-20240105-x.png\"></div></div>"}"#;
            zip.start_file("Notizbuch/20240105091500-def/20240105091500-def.sy", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, doc2.as_bytes()).unwrap();

            zip.start_file("Notizbuch/assets/img-20240105-x.png", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, &[1u8, 2, 3, 4, 5]).unwrap();

            zip.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn test_zip_import_end_to_end() {
        let bytes = make_siyuan_zip();
        let fallback = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let fallback_time = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
        let (docs, _) = import_siyuan_zip(Cursor::new(&bytes), fallback, fallback_time)
            .expect("import");

        assert_eq!(docs.len(), 2);
        // chronologisch sortiert
        assert_eq!(docs[0].date.to_string(), "2024-01-02");
        assert_eq!(docs[0].time.to_string(), "10:30:00");
        assert_eq!(docs[1].date.to_string(), "2024-01-05");
        assert!(docs[0].content.contains("Erstes Dokument mit **Bet**onung"));
        assert!(docs[1].content.contains("Zweites Dokument mit Bild"));
        // Bildreferenz bleibt im Notiztext erhalten
        assert!(docs[1]
            .content
            .contains("![img-20240105-x.png](assets/img-20240105-x.png)"));
        assert_eq!(docs[1].attachments.len(), 1);
        assert_eq!(docs[1].attachments[0].file_name, "img-20240105-x.png");
        assert_eq!(docs[1].attachments[0].data, vec![1u8, 2, 3, 4, 5]);
        assert!(docs[0].attachments.is_empty());
    }

    #[test]
    fn test_zip_without_sy_files_returns_empty() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            zip.start_file("notizen.md", opts).unwrap();
            std::io::Write::write_all(&mut zip, b"# Hallo").unwrap();
            zip.finish().unwrap();
        }
        let fallback = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let (docs, _) = import_siyuan_zip(
            Cursor::new(buf.into_inner()),
            fallback,
            NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        )
        .expect("import");
        assert!(docs.is_empty());
    }

    #[test]
    fn test_zip_asset_resolution_prefers_full_path() {
        // Gleicher Dateiname in verschiedenen Notebook-Ordnern: Jedes Dokument
        // bekommt das Bild aus seinem eigenen Wurzelordner, nicht den ersten
        // Basename-Treffer im Archiv.
        let doc = |created: &str, text: &str| {
            format!(
                r#"{{"ID":"{created}","Created":"{created}","Type":"NodeDocument","Content":"<div data-type=\"NodeParagraph\" class=\"p\"><div contenteditable=\"true\">{text} <img src=\"assets/collide.png\" data-src=\"assets/collide.png\"></div></div>"}}"#
            )
        };
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            zip.start_file("nb1/20240301120000-a/20240301120000-a.sy", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, doc("20240301120000", "Eins").as_bytes()).unwrap();
            zip.start_file("nb1/assets/collide.png", opts).unwrap();
            std::io::Write::write_all(&mut zip, &[1u8, 1, 1, 1]).unwrap();
            zip.start_file("nb2/20240302120000-b/20240302120000-b.sy", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, doc("20240302120000", "Zwei").as_bytes()).unwrap();
            zip.start_file("nb2/assets/collide.png", opts).unwrap();
            std::io::Write::write_all(&mut zip, &[2u8, 2, 2, 2]).unwrap();
            zip.finish().unwrap();
        }
        let fallback = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let (docs, _) = import_siyuan_zip(
            Cursor::new(buf.into_inner()),
            fallback,
            NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        )
        .expect("import");
        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].attachments[0].data, vec![1u8, 1, 1, 1]);
        assert_eq!(docs[1].attachments[0].data, vec![2u8, 2, 2, 2]);
    }

    #[test]
    fn test_zip_asset_suffix_match_beats_unrelated_basename() {
        // Die Referenz `assets/collide.png` trifft `nb/assets/collide.png`,
        // nicht die unrelatierte Datei `other/collide.png` mit gleichem
        // Basename, die chronologisch zuerst im Archiv steht.
        let bytes_doc = r#"{"ID":"20240301120000","Created":"20240301120000","Type":"NodeDocument","Content":"<div data-type=\"NodeParagraph\" class=\"p\"><div contenteditable=\"true\"><img src=\"assets/collide.png\" data-src=\"assets/collide.png\"></div></div>"}"#;
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            zip.start_file("other/collide.png", opts).unwrap();
            std::io::Write::write_all(&mut zip, &[9u8, 9, 9]).unwrap();
            zip.start_file("nb/20240301120000-a/20240301120000-a.sy", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, bytes_doc.as_bytes()).unwrap();
            zip.start_file("nb/assets/collide.png", opts).unwrap();
            std::io::Write::write_all(&mut zip, &[7u8, 7, 7]).unwrap();
            zip.finish().unwrap();
        }
        let fallback = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let (docs, _) = import_siyuan_zip(
            Cursor::new(buf.into_inner()),
            fallback,
            NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        )
        .expect("import");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].attachments.len(), 1);
        assert_eq!(docs[0].attachments[0].data, vec![7u8, 7, 7]);
    }

    #[test]
    fn test_title_prepended_without_duplicate() {
        let bytes_doc = r#"{"ID":"1","Created":"20240201120000","Type":"NodeDocument","Title":"Mein Titel","Content":"<div data-type=\"NodeParagraph\" class=\"p\"><div contenteditable=\"true\">Inhalt</div></div>"}"#;
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            zip.start_file("nb/20240201120000-1/20240201120000-1.sy", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, bytes_doc.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        let fallback = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let (docs, _) = import_siyuan_zip(
            Cursor::new(buf.into_inner()),
            fallback,
            NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        )
        .expect("import");
        assert_eq!(docs.len(), 1);
        assert!(docs[0].content.starts_with("# Mein Titel"));
        assert!(docs[0].content.contains("Inhalt"));

        // Dokument, dessen Inhalt bereits mit der Titel-Überschrift beginnt
        let bytes_doc2 = r#"{"ID":"2","Created":"20240202120000","Type":"NodeDocument","Title":"Schon drin","Content":"<div data-type=\"NodeHeading\" data-subtype=\"h1\" class=\"h1\"><div contenteditable=\"true\">Schon drin</div></div><div data-type=\"NodeParagraph\" class=\"p\"><div contenteditable=\"true\">Text</div></div>"}"#;
        let mut buf2 = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf2);
            let opts = SimpleFileOptions::default();
            zip.start_file("nb/20240202120000-2/20240202120000-2.sy", opts)
                .unwrap();
            std::io::Write::write_all(&mut zip, bytes_doc2.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        let (docs2, _) = import_siyuan_zip(
            Cursor::new(buf2.into_inner()),
            fallback,
            NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        )
        .expect("import");
        assert_eq!(docs2.len(), 1);
        assert_eq!(docs2[0]
            .content
            .matches("# Schon drin")
            .count(), 1);
    }
}
