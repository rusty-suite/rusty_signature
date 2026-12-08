//! Code HTML brut : voir, mettre en forme, coller.
//!
//! - [`pretty`] : HTML lisible (une balise de structure par ligne, imbrication indentée) ;
//! - [`compact`] : HTML sans espaces inutiles entre les balises (taille limitée par Gmail) ;
//! - [`sanitize`] : tout code collé passe par une **liste blanche** (crate `ammonia`) avant
//!   d'entrer dans la signature, et encore à la génération du message. Restent seulement
//!   les balises et attributs utiles à une signature ; scripts, styles globaux, cadres,
//!   formulaires, SVG, attributs `on…` et adresses autres que http(s), mailto et tel
//!   disparaissent. Les styles en ligne sont filtrés propriété par propriété.

use std::borrow::Cow;
use std::collections::HashSet;

/// Balises gardées (mise en page d'e-mail : tableaux, texte, liens, images).
const TAGS: &[&str] = &[
    "a", "b", "br", "center", "div", "em", "font", "h1", "h2", "h3", "h4", "hr", "i", "img", "li", "ol", "p", "small", "span", "strong", "sub", "sup", "table", "tbody", "td", "tfoot", "th", "thead", "tr", "u", "ul",
];
/// Attributs gardés sur toutes les balises gardées.
const ATTRS: &[&str] = &[
    "align", "alt", "bgcolor", "border", "cellpadding", "cellspacing", "color", "colspan", "face", "height", "href", "role", "rowspan", "size", "src", "style", "title", "valign", "width",
];
/// Balises supprimées avec tout leur contenu.
const DROP_CONTENT: &[&str] = &["script", "style", "iframe", "object", "embed", "noscript", "template", "svg", "math", "form", "textarea", "select", "button", "head", "title"];
/// Morceaux interdits dans un style en ligne (exécution, chargement, positionnement).
const STYLE_BANNED: &[&str] = &["expression", "javascript:", "vbscript:", "behavior", "-moz-binding", "@import", "url(", "position", "\\"];

/// Balises de structure : une ligne chacune dans [`pretty`].
const BLOCK: &[&str] = &["table", "thead", "tbody", "tfoot", "tr", "td", "th", "div", "p", "ul", "ol", "li", "h1", "h2", "h3", "h4", "center", "hr", "br"];

/// Code HTML collé rendu inoffensif (liste blanche).
pub fn sanitize(html: &str) -> String {
    let tags: HashSet<&str> = TAGS.iter().copied().collect();
    let attrs: HashSet<&str> = ATTRS.iter().copied().collect();
    let drop: HashSet<&str> = DROP_CONTENT.iter().copied().collect();
    let schemes: HashSet<&str> = ["http", "https", "mailto", "tel", "data"].into_iter().collect();
    ammonia::Builder::default()
        .tags(tags)
        .generic_attributes(attrs)
        .clean_content_tags(drop)
        .url_schemes(schemes)
        .link_rel(None)
        .strip_comments(true)
        .attribute_filter(filter_attribute)
        .clean(html)
        .to_string()
}

/// Filtre fin d'un attribut déjà autorisé : `data:` seulement pour une image PNG / JPEG /
/// GIF dans `src` ; styles débarrassés des propriétés dangereuses.
fn filter_attribute<'a>(element: &str, attribute: &str, value: &'a str) -> Option<Cow<'a, str>> {
    let lower = value.trim().to_ascii_lowercase();
    match attribute {
        "href" if lower.starts_with("data:") => None,
        "src" if lower.starts_with("data:") => {
            let ok = element == "img" && ["data:image/png;base64,", "data:image/jpeg;base64,", "data:image/gif;base64,"].iter().any(|p| lower.starts_with(p));
            ok.then_some(Cow::Borrowed(value))
        }
        "style" => {
            let kept: Vec<&str> = value
                .split(';')
                .map(str::trim)
                .filter(|decl| !decl.is_empty() && decl.contains(':'))
                .filter(|decl| {
                    let d = decl.to_ascii_lowercase();
                    !STYLE_BANNED.iter().any(|b| d.contains(b))
                })
                .collect();
            (!kept.is_empty()).then(|| Cow::Owned(kept.join(";")))
        }
        _ => Some(Cow::Borrowed(value)),
    }
}

/// Morceau de HTML : balise (nom en minuscules, fermante, texte brut) ou texte.
enum Token<'a> {
    Tag { name: String, closing: bool, raw: &'a str },
    Text(&'a str),
}

fn tokens(html: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        match rest.find('<') {
            Some(0) => {
                let end = rest.find('>').map(|i| i + 1).unwrap_or(rest.len());
                let raw = &rest[..end];
                let inner = raw.trim_start_matches('<').trim_end_matches('>').trim();
                let closing = inner.starts_with('/');
                let name: String = inner.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
                out.push(Token::Tag { name, closing, raw });
                rest = &rest[end..];
            }
            Some(i) => {
                out.push(Token::Text(&rest[..i]));
                rest = &rest[i..];
            }
            None => {
                out.push(Token::Text(rest));
                rest = "";
            }
        }
    }
    out
}

fn is_void(name: &str) -> bool {
    matches!(name, "br" | "hr" | "img" | "meta" | "link" | "input")
}

/// HTML lisible : chaque balise de structure sur sa ligne, indentée de deux espaces par
/// niveau ; liens, gras, images et texte restent dans la ligne de leur cellule.
pub fn pretty(html: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    let mut line_open = false;
    let newline = |out: &mut String, depth: usize| {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&"  ".repeat(depth));
    };
    for t in tokens(&compact(html)) {
        match t {
            Token::Tag { name, closing, raw } if BLOCK.contains(&name.as_str()) => {
                if closing {
                    depth = depth.saturating_sub(1);
                    newline(&mut out, depth);
                    out.push_str(raw);
                } else {
                    newline(&mut out, depth);
                    out.push_str(raw);
                    if !is_void(&name) && !raw.ends_with("/>") {
                        depth += 1;
                    }
                }
                line_open = false;
            }
            Token::Tag { raw, .. } => {
                if !line_open {
                    newline(&mut out, depth);
                    line_open = true;
                }
                out.push_str(raw);
            }
            Token::Text(raw_text) => {
                let text = raw_text.split_whitespace().collect::<Vec<_>>().join(" ");
                if text.is_empty() {
                    continue;
                }
                if !line_open {
                    newline(&mut out, depth);
                    line_open = true;
                } else if raw_text.starts_with(char::is_whitespace) {
                    // Espace entre une balise de texte et la suite (« <b>Nom</b> Prénom »).
                    out.push(' ');
                }
                out.push_str(&text);
                if raw_text.ends_with(char::is_whitespace) {
                    out.push(' ');
                }
            }
        }
    }
    out
}

/// HTML compact : espaces entre balises retirés, espaces du texte regroupés.
pub fn compact(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let toks = tokens(html);
    // Balise de structure (ou bord du code) : l'espace qui la touche n'a pas de sens.
    let structural = |t: Option<&Token>| match t {
        None => true,
        Some(Token::Tag { name, .. }) => BLOCK.contains(&name.as_str()),
        Some(Token::Text(_)) => false,
    };
    for (i, t) in toks.iter().enumerate() {
        match t {
            Token::Tag { raw, .. } => out.push_str(raw),
            Token::Text(text) => {
                if text.trim().is_empty() {
                    continue;
                }
                // Un espace de bord est gardé à côté d'une balise de texte (« <b>Nom</b>
                // Prénom »), regroupé ; il disparaît à côté d'une balise de structure.
                let starts = text.starts_with(char::is_whitespace) && !structural(i.checked_sub(1).and_then(|j| toks.get(j)));
                let ends = text.ends_with(char::is_whitespace) && !structural(toks.get(i + 1));
                let inner = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if starts {
                    out.push(' ');
                }
                out.push_str(&inner);
                if ends {
                    out.push(' ');
                }
            }
        }
    }
    out
}

/// Le code collé contient des éléments que le nettoyage retire (scripts, événements,
/// cadres…) : à signaler à l'utilisateur.
pub fn has_removed_parts(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    let tags = DROP_CONTENT.iter().any(|t| lower.contains(&format!("<{t}")));
    let events = lower.split(|c: char| c.is_whitespace() || c == '/').any(|w| w.starts_with("on") && w.contains('=') && w[2..w.find('=').unwrap_or(2)].chars().all(|c| c.is_ascii_alphabetic()) && w.len() > 3);
    tags || events || lower.contains("javascript:") || lower.contains("vbscript:") || lower.contains("<!--") || lower.contains("<input") || lower.contains("<link") || lower.contains("<meta")
}

/// Pour l'affichage seulement : images intégrées (`data:…;base64,…`) raccourcies en
/// « data:image/png;base64,… (12 Ko) » ; le code copié reste complet.
pub fn shorten_data_uris(html: &str) -> String {
    let mut out = String::with_capacity(html.len().min(64 * 1024));
    let mut rest = html;
    while let Some(i) = rest.find("data:") {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail.find(['"', '\'', ')']).unwrap_or(tail.len());
        let uri = &tail[..end];
        match uri.find(";base64,") {
            Some(k) if uri.len() > k + 60 => {
                out.push_str(&uri[..k + 8]);
                out.push_str(&format!("… ({} Ko)", (uri.len() - k - 8) * 3 / 4 / 1024 + 1));
            }
            _ => out.push_str(uri),
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Texte visible d'un code HTML (aperçu approximatif dans l'éditeur), lignes conservées
/// aux fins de blocs.
pub fn visible_text(html: &str) -> String {
    let mut out = String::new();
    for t in tokens(html) {
        match t {
            Token::Tag { name, .. } if matches!(name.as_str(), "br" | "tr" | "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4") => {
                if !out.ends_with('\n') && !out.is_empty() {
                    out.push('\n');
                }
            }
            Token::Tag { name, .. } if name == "td" => {
                if !out.is_empty() && !out.ends_with(['\n', ' ']) {
                    out.push(' ');
                }
            }
            Token::Tag { .. } => {}
            Token::Text(text) => {
                let text = text.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
                let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if text.starts_with(char::is_whitespace) && !out.is_empty() && !out.ends_with(['\n', ' ']) {
                    out.push(' ');
                }
                out.push_str(&words);
                if text.ends_with(char::is_whitespace) && !words.is_empty() {
                    out.push(' ');
                }
            }
        }
    }
    out.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_code_cannot_run_or_leak() {
        let dirty = r#"<table onclick="steal()"><tr><td style="color:red;background:url(https://evil.example/x.png);position:absolute;width:expression(alert(1))">
            <a href="javascript:alert(1)">a</a><a href="https://ok.example">b</a><a href="data:text/html,x">c</a>
            <img src="x" onerror="alert(1)"><img src="data:image/svg+xml;base64,AAAA"><img src="data:image/png;base64,iVBOR">
            <script>alert(1)</script><style>body{}</style><iframe src="https://evil.example"></iframe><form><input></form>
            <svg onload="alert(1)"></svg><!-- secret --></td></tr></table>"#;
        let clean = sanitize(dirty);
        for banned in ["onclick", "onerror", "onload", "javascript:", "<script", "<style", "<iframe", "<form", "<input", "<svg", "url(", "position", "expression", "secret", "data:text", "data:image/svg"] {
            assert!(!clean.contains(banned), "{banned} : {clean}");
        }
        assert!(clean.contains("color:red"), "style sûr gardé : {clean}");
        assert!(clean.contains("href=\"https://ok.example\""));
        assert!(clean.contains("data:image/png;base64,iVBOR"));
        assert!(clean.contains("<table>") && clean.contains("<td"));
    }

    #[test]
    fn pretty_indents_the_structure_and_compact_undoes_it() {
        let html = "<table><tr><td><b>Nom</b> Prénom<br><a href=\"x\">lien</a></td><td>2</td></tr></table>";
        let p = pretty(html);
        assert_eq!(p, "<table>\n  <tr>\n    <td>\n      <b>Nom</b> Prénom\n      <br>\n      <a href=\"x\">lien</a>\n    </td>\n    <td>\n      2\n    </td>\n  </tr>\n</table>");
        assert_eq!(compact(&p), "<table><tr><td><b>Nom</b> Prénom<br><a href=\"x\">lien</a></td><td>2</td></tr></table>");
        assert_eq!(pretty(&p), p, "remettre en forme ne change plus rien");
    }

    #[test]
    fn removed_parts_are_detected_and_data_uris_shortened() {
        assert!(has_removed_parts("<p onclick=\"x\">a</p>"));
        assert!(has_removed_parts("<SCRIPT>x</SCRIPT>"));
        assert!(!has_removed_parts("<table><tr><td>Bonjour, on se voit</td></tr></table>"));
        let long = format!("<img src=\"data:image/png;base64,{}\">", "A".repeat(4000));
        let short = shorten_data_uris(&long);
        assert!(short.starts_with("<img src=\"data:image/png;base64,… (") && short.len() < 80, "{short}");
    }

    #[test]
    fn visible_text_keeps_lines() {
        assert_eq!(visible_text("<p>Bonjour&nbsp;<b>Anne</b></p><p>Équipe</p>"), "Bonjour Anne\nÉquipe");
    }
}
