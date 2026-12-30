//! Berichte: eine HTML-Datei (alles eingebettet, auch die Schrift, direkt als Blogbeitrag
//! nutzbar), Markdown und „Ergebnis je Beitrag“ als CSV; PDF und Kurzfassung setzt
//! [`crate::typst`] aus denselben Bausteinen.
//!
//! Aufbau nach der goldenen Regel (docs/KONZEPT.md), für Menschen, die weder die Quellen kennen
//! noch je von Sentimentanalyse gehört haben ([`crate::erzaehlung`]): zuerst „Worum es geht“, der
//! Inhalt der Quellen; dann, wie darüber geschrieben wird, mit Antwort, Tacho und Kacheln,
//! Gelobtem und Kritisiertem, Stimmen und Wortwolke; dann die Quellen. Alles Weitere steht unter
//! „Einzelheiten“ in Boxen, die man bei Bedarf aufklappt: Vergleich der Quellen, Zeitraum,
//! Sicherheit, eine kurze Erklärung, genaue Zahlen, Methode mit Messungen und Namensnennung,
//! Fachbegriffe und Prüfsummen. Eine nicht belastbare Analyse sagt das neben der Überzeile und
//! unter der Antwort. Welche Modelle gerechnet haben, nennt kein Bericht.
//! Berichte gibt es nur für eine Analyse, die zu den Quellen passt (die App prüft das vorher).

use crate::datum::Genauigkeit;
use crate::modell::{Abschnitt, Analyse, Anteil, Beleg, Erkennungsart, Gruppen, Kennzahlen, Klasse, Projekt, Quelle, QuellenArt, Zeitreihe};
use crate::statistik::{intervall_prozent, mit_vorzeichen, prozent, prozent_oben, prozent_unten, saldo_mit_intervall, KLEINE_STICHPROBE, WERTEND_MIN};
use crate::wortwolke::Farbschema;
use std::fmt::Write;

/// Farben der Klassen (dieselben wie in der Oberfläche).
pub fn farbe(k: Klasse) -> &'static str {
    match k {
        Klasse::Positiv => "#1a9e77",
        Klasse::Neutral => "#9aa3ad",
        Klasse::Negativ => "#e4572e",
        Klasse::Gemischt => "#8e6cc4",
        Klasse::NichtBeurteilbar => "#d9dde2",
    }
}

fn esc(s: &str) -> String {
    let mut aus = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => aus.push_str("&amp;"),
            '<' => aus.push_str("&lt;"),
            '>' => aus.push_str("&gt;"),
            '"' => aus.push_str("&quot;"),
            '\'' => aus.push_str("&#39;"),
            _ => aus.push(c),
        }
    }
    aus
}

/// Eine Zahl mit deutschem Komma, Vorzeichen und echtem Minus („+0,12“, „−0,25“).
pub fn saldo_text(x: f64) -> String {
    mit_vorzeichen(x)
}

/// Der Saldo von Kennzahlen mit 95-%-Intervall („+0,25 (−0,05 bis +0,52)“).
pub fn saldo_von(k: &Kennzahlen) -> String {
    saldo_mit_intervall(anzahl(k, Klasse::Positiv), anzahl(k, Klasse::Negativ), k.bewertbar)
}

/// Der Saldo eines Gegenstands mit 95-%-Intervall.
pub fn saldo_gegenstand(g: &crate::modell::Gegenstand) -> String {
    saldo_mit_intervall(g.positiv, g.negativ, g.positiv + g.neutral + g.negativ + g.gemischt)
}

/// Text aus Projekt und Quellen für Markdown: Zeichen mit Bedeutung in Markdown bekommen einen
/// Rückstrich, `<`, `>` und `&` werden zu HTML-Entitäten (so zeigt auch ein Blogsystem, das HTML
/// in Markdown durchlässt, fremdes HTML nur als Text), Zeilenumbrüche werden Leerzeichen.
pub fn md(s: &str) -> String {
    let mut aus = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => aus.push_str("&lt;"),
            '>' => aus.push_str("&gt;"),
            '&' => aus.push_str("&amp;"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '#' | '|' | '!' | '~' => {
                aus.push('\\');
                aus.push(c);
            }
            '\n' | '\r' | '\t' => aus.push(' '),
            c if c.is_control() => {}
            _ => aus.push(c),
        }
    }
    aus
}

/// Datum und Uhrzeit einer Analyse in der Ortszeit dieses Rechners.
fn ortszeit(a: &Analyse, muster: &str) -> String {
    a.erstellt.with_timezone(&chrono::Local).format(muster).to_string()
}

pub fn anzahl(k: &Kennzahlen, klasse: Klasse) -> usize {
    k.anteile.iter().find(|a| a.klasse == klasse).map(|a| a.anzahl).unwrap_or(0)
}

fn anteil(k: &Kennzahlen, klasse: Klasse) -> f64 {
    k.anteile.iter().find(|a| a.klasse == klasse).map(|a| a.anteil).unwrap_or(0.0)
}

/// Der Anteil einer Klasse mit Intervall (leer, wenn es ihn nicht gibt).
pub fn anteil_von(k: &Kennzahlen, klasse: Klasse) -> Anteil {
    k.anteile.iter().find(|a| a.klasse == klasse).cloned().unwrap_or(Anteil { klasse, anzahl: 0, anteil: 0.0, unten: 0.0, oben: 1.0 })
}

/// „45 % (38–52 %)“: Anteil mit 95-%-Intervall, Grenzen nach außen gerundet.
pub fn mit_intervall(a: &Anteil) -> String {
    format!("{} ({}–{}\u{a0}%)", prozent(a.anteil), prozent_unten(a.unten), prozent_oben(a.oben))
}

/// Unter so vielen bewertbaren Abschnitten wird ein Zeitraum oder eine Gruppe blass gezeigt.
pub const WENIG: usize = 10;

/// So viele Gegenstände (die häufigsten) zeigen die Berichte.
pub const GEGENSTAENDE_MAX: usize = 10;

/// Die Abschnitte je Quelle, in Textreihenfolge.
pub fn nach_quelle(a: &Analyse) -> std::collections::HashMap<&str, Vec<&Abschnitt>> {
    let mut je: std::collections::HashMap<&str, Vec<&Abschnitt>> = std::collections::HashMap::new();
    for x in &a.abschnitte {
        je.entry(x.quelle_id.as_str()).or_default().push(x);
    }
    je
}

/// Das Ergebnis in einem Satz (ohne HTML).
pub fn ergebnissatz(k: &Kennzahlen) -> String {
    if k.bewertbar == 0 {
        return "Keine Textstelle ließ sich einordnen.".into();
    }
    let mut s = format!(
        "Von {} sind {} Lob, {} Kritik, {} neutral und {} gemischt.",
        if k.bewertbar == 1 { "1 eingeordneten Textstelle".into() } else { format!("{} eingeordneten Textstellen", k.bewertbar) },
        prozent(anteil(k, Klasse::Positiv)),
        prozent(anteil(k, Klasse::Negativ)),
        prozent(anteil(k, Klasse::Neutral)),
        prozent(anteil(k, Klasse::Gemischt))
    );
    if k.saldo.is_some() {
        let (u, o) = crate::statistik::saldo_intervall(anzahl(k, Klasse::Positiv), anzahl(k, Klasse::Negativ), k.bewertbar);
        let _ = write!(
            s,
            " Der Stimmungssaldo (Lob minus Kritik) liegt bei {} (95-%-Intervall {} bis {}).",
            saldo_text(k.saldo.unwrap_or(0.0)),
            mit_vorzeichen((u * 100.0 + 1e-9).floor() / 100.0),
            mit_vorzeichen((o * 100.0 - 1e-9).ceil() / 100.0)
        );
    }
    s
}

/// Ein eigenständiges SVG zum Einbetten in HTML (dort ist der Namensraum unnötig).
fn inline(svg: &str) -> String {
    svg.replacen(r#" xmlns="http://www.w3.org/2000/svg""#, "", 1)
}

/// Höchstens so viele Felder im Verlauf einer Quelle; längere Quellen werden gebündelt.
pub const VERLAUF_FELDER: usize = 240;

/// Verlauf einer Quelle in Felder geteilt: je Feld die Klassen seiner Abschnitte in Textreihenfolge
/// (bis [`VERLAUF_FELDER`] Abschnitte ein Feld je Abschnitt, sonst gleich große Bündel).
pub fn verlauf_felder(abschnitte: &[&Abschnitt]) -> Vec<Vec<Klasse>> {
    let n = abschnitte.len();
    let felder = n.min(VERLAUF_FELDER);
    (0..felder).map(|i| abschnitte[i * n / felder..(i + 1) * n / felder].iter().map(|a| a.klasse).collect()).collect()
}

/// Reihenfolge der Klassen in gestapelten Darstellungen.
pub const STAPEL: [Klasse; 5] = [Klasse::Positiv, Klasse::Neutral, Klasse::Gemischt, Klasse::Negativ, Klasse::NichtBeurteilbar];

/// Welche Zeiträume beschriftet werden (bis 6 alle, sonst erster, mittlerer, letzter) und wie
/// die Beschriftung ausgerichtet ist.
pub fn beschriftung(n: usize) -> Vec<(usize, &'static str)> {
    if n <= 6 {
        (0..n).map(|i| (i, "middle")).collect()
    } else {
        vec![(0, "start"), (n / 2, "middle"), (n - 1, "end")]
    }
}

/// Die bewertbaren Klassen einer Kennzahl als (Klasse, Anzahl) für gestapelte Balken.
pub fn teile(k: &Kennzahlen) -> Vec<(Klasse, usize)> {
    [Klasse::Positiv, Klasse::Neutral, Klasse::Gemischt, Klasse::Negativ].iter().map(|&kl| (kl, anzahl(k, kl))).collect()
}

/// Text eines Abschnitts mit markierten Belegen (UTF-16-Lage) als HTML.
fn markiert(text: &str, belege: &[Beleg]) -> String {
    let mut aus = String::new();
    let mut pos = 0usize;
    let mut offen: Option<&Beleg> = None;
    for c in text.chars() {
        if offen.is_none() {
            if let Some(b) = belege.iter().find(|b| b.von == pos) {
                let klasse = match b.richtung {
                    Klasse::Positiv => "pos",
                    Klasse::Gemischt => "gem",
                    _ => "neg",
                };
                let _ = write!(aus, r#"<mark class="{klasse}">"#);
                offen = Some(b);
            }
        }
        aus.push_str(&esc(&c.to_string()));
        pos += c.len_utf16();
        if let Some(b) = offen {
            if pos >= b.bis {
                aus.push_str("</mark>");
                offen = None;
            }
        }
    }
    if offen.is_some() {
        aus.push_str("</mark>");
    }
    aus
}

/// Bis zu dieser Länge (in Zeichen) eignet sich eine Textstelle als Stimme.
const STIMME_MAX: usize = 300;

/// Bis zu `max` Abschnitte einer Klasse mit den meisten Belegen (als Stimmen aus den Quellen).
pub fn stimmen(a: &Analyse, klasse: Klasse, max: usize) -> Vec<&Abschnitt> {
    let mut l: Vec<&Abschnitt> = a.abschnitte.iter().filter(|x| x.klasse == klasse && !x.belege.is_empty()).collect();
    // Lange Textstellen nur, wenn es keine kürzeren gibt; dann viele Belege vor wenigen.
    let zu_lang = |x: &Abschnitt| x.text.chars().count() > STIMME_MAX;
    l.sort_by(|x, y| zu_lang(x).cmp(&zu_lang(y)).then(y.belege.len().cmp(&x.belege.len())).then(x.text.len().cmp(&y.text.len())));
    // Gleiche Sätze (etwa wiederholte Antworten) nur einmal.
    let mut gesehen = std::collections::HashSet::new();
    l.retain(|x| gesehen.insert(x.text.trim()));
    l.truncate(max);
    l
}

/// Base64 (RFC 4648) für eingebettete Schriften.
fn base64(daten: &[u8]) -> String {
    const ZEICHEN: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = String::with_capacity(daten.len().div_ceil(3) * 4);
    for block in daten.chunks(3) {
        let b = [block[0], block.get(1).copied().unwrap_or(0), block.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            aus.push(if i <= block.len() { char::from(ZEICHEN[(n >> (18 - 6 * i) & 63) as usize]) } else { '=' });
        }
    }
    aus
}

/// Open Sans (400, 600, 700, 800) als `@font-face` mit eingebetteten Dateien: Der Bericht sieht
/// so offline und in jedem Blog gleich aus.
fn schriften_css() -> &'static str {
    static CSS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CSS.get_or_init(|| {
        let o = crate::schrift::OPEN_SANS;
        let mut s = String::new();
        for (daten, gewicht) in [(o[0], 400), (o[2], 600), (o[3], 700), (o[4], 800)] {
            let _ = write!(
                s,
                r#"@font-face{{font-family:"Open Sans";font-style:normal;font-weight:{gewicht};font-display:swap;src:url(data:font/ttf;base64,{}) format("truetype")}}"#,
                base64(daten)
            );
        }
        s
    })
}

/// Gestaltung des HTML-Berichts: Open Sans, eine ruhige Skala (Titel 36, Überschriften 22 und
/// 16, Text 17, klein 13,5, Beschriftungen 12,5 Pixel), Karten mit feinen Linien, hell und dunkel.
const STIL: &str = r#"
:root,:host{color-scheme:light dark;--text:#1d2430;--leise:#5b6573;--linie:#e3e7ec;--grund:#fff;--flaeche:#f5f7f9;--karte:#fff;--akzent:#2b5d8a;--pos:#1a9e77;--neu:#9aa3ad;--neg:#e4572e;--gem:#8e6cc4;--nb:#d9dde2;--pos-hauch:rgba(26,158,119,.15);--neg-hauch:rgba(228,87,46,.15);--gem-hauch:rgba(142,108,196,.15);--warn-grund:#fff6e0;--warn-text:#7a5300;--warn-linie:#e0a100}
@media (prefers-color-scheme:dark){:root,:host{--text:#e6e9ee;--leise:#a3acb9;--linie:#2a313b;--grund:#0f1318;--flaeche:#151a21;--karte:#161b22;--akzent:#8db7e6;--pos:#2bb58b;--neu:#8b95a1;--neg:#f06a43;--gem:#a184d6;--nb:#39414c;--pos-hauch:rgba(43,181,139,.22);--neg-hauch:rgba(240,106,67,.22);--gem-hauch:rgba(161,132,214,.22);--warn-grund:#2a2210;--warn-text:#f0c766;--warn-linie:#b88a1a}
.tacho .nadel{stroke:var(--text)}.tacho .beschriftung{fill:var(--leise)}.tacho .feld-1{fill:#9c5440}.tacho .feld-2{fill:#46505e}.tacho .feld-3{fill:#357a63}}
*{box-sizing:border-box}
html{-webkit-text-size-adjust:100%;text-size-adjust:100%}
body,:host{margin:0;background:var(--grund);color:var(--text);font:400 17px/1.6 "Open Sans",system-ui,-apple-system,"Segoe UI",sans-serif;-webkit-font-smoothing:antialiased;-moz-osx-font-smoothing:grayscale;overflow-wrap:break-word}
.bericht{max-width:780px;margin:0 auto;padding:64px 24px 80px}
a{color:var(--akzent);text-underline-offset:2px}
p{margin:0}
p,li,dd{text-wrap:pretty}
h1,h2,h3{margin:0;color:var(--text);text-wrap:balance}
h1{font-size:36px;line-height:1.15;font-weight:800;letter-spacing:-.02em;text-wrap:balance}
h2{font-size:22px;line-height:1.3;font-weight:700;letter-spacing:-.01em}
h3{font-size:16px;line-height:1.4;font-weight:600}
section{margin-top:72px}
svg{display:block;width:100%;height:auto}
.kopf .grundlage{margin-top:16px;font-size:15px;color:var(--leise)}
.pille{display:inline-block;margin-left:12px;padding:2px 10px;border-radius:999px;background:var(--warn-grund);color:var(--warn-text);letter-spacing:.04em;text-transform:none;vertical-align:1px}
.fakten{display:flex;flex-wrap:wrap;gap:18px 44px;margin:28px 0 0;padding:20px 0;border:solid var(--linie);border-width:1px 0}
.fakten div{display:flex;flex-direction:column-reverse}
.fakten dt{margin:2px 0 0;font-size:13.5px;font-weight:400;color:var(--leise)}
.fakten dd{margin:0;font-size:24px;line-height:1.2;font-weight:800;letter-spacing:-.01em;font-variant-numeric:tabular-nums}
.kopf+.worum{margin-top:48px}
.worum:first-child{margin-top:0}
.worum .ueberzeile{margin-bottom:10px}
.worum h2{font-size:30px;line-height:1.2;font-weight:800;letter-spacing:-.015em}
.worum .einstieg{margin-top:18px;font-size:20px;line-height:1.6}
.worum>h3{margin-top:30px;font-size:18px;font-weight:700}
.worum>h3+p,.worum>.einstieg~p:not(.hinweis){margin-top:6px;line-height:1.7}
.worum>.hinweis{margin-top:14px}
.qns{margin-left:5px;white-space:nowrap}
.qn{display:inline-block;min-width:17px;margin-right:3px;padding:0 4px;border-radius:9px;background:var(--flaeche);box-shadow:inset 0 0 0 1px var(--linie);color:var(--leise);font-size:11px;font-weight:600;line-height:17px;text-align:center;text-decoration:none;vertical-align:3px;font-variant-numeric:tabular-nums}
.qn:hover{color:var(--text);box-shadow:inset 0 0 0 1px var(--leise)}
.je-quelle dt:first-child{margin-top:0}
.stimmung.gleich{margin-top:28px}
.kurz{margin-top:36px}
.kurz p{margin-top:14px;font-size:18px;line-height:1.65;max-width:64ch}
.kurz p:last-child{font-size:15px;line-height:1.55;color:var(--leise)}
.erzaehlt{margin-top:10px;max-width:66ch}
.uneins{display:grid;gap:14px;margin-top:20px}
.streitpunkt{padding:20px 22px}
.gegenueber{display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:18px 28px;margin-top:14px}
.seite{padding-left:16px;border-left:3px solid var(--linie);font-size:13.5px}
.s-pos{border-color:var(--pos)}.s-neg{border-color:var(--neg)}
.punkte{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:22px 36px}
.punkte p{margin-top:4px;font-size:15px;line-height:1.55;color:var(--leise)}
.schluss{margin-top:26px;padding-top:20px;border-top:1px solid var(--linie);font-size:15px;font-weight:600}
.ueberzeile{margin-bottom:14px;font-size:12.5px;font-weight:700;letter-spacing:.12em;text-transform:uppercase;color:var(--akzent)}
.antwort{font-size:25px;line-height:1.4;font-weight:600;letter-spacing:-.005em;text-wrap:balance}
.einordnung{margin-top:10px;color:var(--leise);max-width:62ch}
.warnung{margin-top:26px;padding:12px 16px;border-radius:10px;background:var(--warn-grund);color:var(--warn-text);font-size:15px;line-height:1.5}
.warnung summary{color:inherit;font-size:15px}
.lesehilfe{margin-top:6px;color:var(--leise);font-size:15px;line-height:1.55;max-width:64ch}
.karte{background:var(--karte);border:1px solid var(--linie);border-radius:12px}
.punkt{display:inline-block;flex:none;width:10px;height:10px;border-radius:50%;margin-right:8px}
.f-pos{background:var(--pos);fill:var(--pos)}.f-neu{background:var(--neu);fill:var(--neu)}.f-neg{background:var(--neg);fill:var(--neg)}.f-gem{background:var(--gem);fill:var(--gem)}.f-nb{background:var(--nb);fill:var(--nb)}
.spur,.f-spur{fill:var(--linie)}.f-leise{fill:var(--leise)}.klammer{stroke:var(--leise)}.fein{stroke:var(--text)}.gitter{stroke:var(--linie)}.achse{fill:var(--leise)}.achse-linie{stroke:var(--leise)}.symbol-strich{stroke:var(--leise)}
.auftakt{display:grid;grid-template-columns:minmax(0,1.45fr) minmax(0,1fr);gap:20px 44px;align-items:center;margin-top:20px}
.tacho-figur{margin:0;text-align:center}
.tacho-figur svg{max-width:270px;margin:0 auto}
.tacho-figur figcaption{margin-top:12px}
.saldo{font-size:15px;line-height:1.4;font-weight:600;text-wrap:balance}
.saldo-spanne{margin-top:3px;font-size:13px;line-height:1.45;color:var(--leise);text-wrap:balance}
.kacheln{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:14px;margin-top:24px}
.kacheln>.lesehilfe{grid-column:1/-1}
.kachel{padding:16px 18px 14px}
.kachel-kopf{display:flex;align-items:center;font-size:12.5px;font-weight:700;letter-spacing:.08em;text-transform:uppercase;color:var(--leise)}
.kachel-satz{margin-top:4px;font-size:15px;color:var(--leise);line-height:1.35}
.kachel-satz strong{display:block;font-size:24px;line-height:1.25;font-weight:800;letter-spacing:-.01em;color:var(--text)}
.zehner{margin-top:10px;max-width:250px}
.kachel-spanne{margin-top:2px;font-size:12.5px;color:var(--leise)}
.verteilung{margin-top:22px}
.verteilung svg{height:12px}
.legende{display:flex;flex-wrap:wrap;gap:4px 20px;margin:10px 0 0;padding:0;list-style:none;font-size:13.5px;color:var(--leise);font-variant-numeric:tabular-nums}
.legende li{display:flex;align-items:center}
.legende .punkt{width:9px;height:9px;margin-right:6px}
.nebenbei{margin-top:10px;font-size:13.5px;color:var(--leise)}
.themen-raster{display:grid;grid-template-columns:repeat(auto-fit,minmax(290px,1fr));gap:14px}
.thema-karte{padding:24px 22px 22px}
.themen-liste{list-style:none;margin:18px 0 0;padding:0}
.themen-liste li+li{margin-top:16px;padding-top:16px;border-top:1px solid var(--linie)}
.thema-kopf{display:flex;justify-content:space-between;align-items:baseline;gap:12px}
.thema-name{font-weight:600}
.thema-zahl{font-size:13.5px;color:var(--leise);white-space:nowrap}
.thema-balken{height:6px;margin-top:6px;border-radius:3px;background:var(--linie);overflow:hidden}
.thema-balken span{display:block;height:100%;border-radius:3px}
.beleg{margin:8px 0 0;font-size:15px;line-height:1.5}
.fundstelle{display:block;margin-top:2px;font-size:12.5px;color:var(--leise);font-style:normal}
.stimmen{display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:14px;margin-top:20px}
.stimme{margin:0;padding:18px 22px 18px;display:flex;flex-direction:column}
.zeichen{display:block;height:30px;font-size:52px;font-weight:800;line-height:1}
.stimme blockquote{margin:0;font-size:17px;line-height:1.55}
.stimme figcaption{margin-top:auto;padding-top:14px;display:flex;align-items:center;flex-wrap:wrap;gap:4px 12px;font-size:12.5px;color:var(--leise)}
.marke{display:inline-flex;align-items:center;font-weight:700;color:var(--text)}
.marke .punkt{width:8px;height:8px;margin-right:6px}
cite{font-style:normal}
mark{padding:1px 2px;border-radius:3px;color:inherit}
mark.pos{background:var(--pos-hauch);box-shadow:inset 0 -2px var(--pos)}mark.neg{background:var(--neg-hauch);box-shadow:inset 0 -2px var(--neg)}mark.gem{background:var(--gem-hauch);box-shadow:inset 0 -2px var(--gem)}
.ww-wahl{position:absolute;opacity:0;pointer-events:none}
.ww-schalter{display:flex;justify-content:flex-end;gap:2px;margin-top:18px}
.ww-schalter label{font-size:12.5px;font-weight:600;color:var(--leise);padding:3px 10px;border-radius:999px;cursor:pointer;user-select:none}
.ww-schalter label:hover{color:var(--text)}
.ww-wahl:focus-visible+.ww-wahl+.ww-schalter,.ww-wahl+.ww-wahl:focus-visible+.ww-schalter{outline:2px solid var(--leise);outline-offset:2px;border-radius:999px}
.buehne{margin-top:8px;padding:28px 26px 20px;border-radius:14px;background:#fbfaf7}
.buehne .legende{justify-content:center;margin-top:16px}.buehne .legende li{color:#4a5566}
.wolke svg{max-height:440px}.legende svg{width:9px;height:9px;margin-right:6px}
.ww-schalter label[for=ww-hell],#ww-hell:checked~.ww-schalter label[for=ww-hell]{background:var(--linie);color:var(--text)}
#ww-dunkel:checked~.ww-schalter label[for=ww-hell]{background:none;color:var(--leise)}
#ww-dunkel:checked~.ww-schalter label[for=ww-dunkel]{background:var(--linie);color:var(--text)}
#ww-dunkel:checked~.buehne{background:#0f1a2b}#ww-dunkel:checked~.buehne .legende li{color:#a9b5c6}
#ww-hell:checked~.buehne{background:#fbfaf7}#ww-hell:checked~.buehne .legende li{color:#4a5566}
@media print{.ww-schalter{display:none}}
.bildunterschrift{margin-top:12px;font-size:12.5px;color:var(--leise)}
h4{margin:0;font-size:16px;line-height:1.4;font-weight:600}
details{margin-top:12px;font-size:15px}
summary{cursor:pointer;color:var(--akzent);font-size:13.5px}
details[open]>summary{margin-bottom:6px}
.box{margin-top:10px;border:1px solid var(--linie);border-radius:12px;background:var(--karte)}
.box>summary{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:0 18px;align-items:center;padding:15px 20px;color:var(--text);list-style:none;border-radius:12px}
.box>summary::-webkit-details-marker{display:none}
.box>summary::after{content:"";grid-area:1/2/3/3;width:8px;height:8px;margin:-4px 4px 0 0;border:solid var(--leise);border-width:0 2px 2px 0;transform:rotate(45deg)}
.box[open]>summary::after{margin-top:4px;transform:rotate(225deg)}
.box>summary:hover{background:var(--flaeche)}
.box>summary:focus-visible{outline:2px solid var(--akzent);outline-offset:2px}
.box>summary h3{font-size:16px}
.box[open]>summary{margin:0}
.box-kurz{font-size:13.5px;line-height:1.45;color:var(--leise)}
.box-inhalt{padding:8px 20px 24px}
.box-inhalt>:first-child{margin-top:0}
.box-inhalt>h4{margin:32px 0 8px}
.worum .box,.stimmung .box{margin-top:26px}
.einzelheiten .box:first-of-type{margin-top:20px}
.verlauf-zeile{margin-top:22px}
.verlauf-kopf{display:flex;justify-content:space-between;align-items:baseline;flex-wrap:wrap;gap:2px 12px;margin-bottom:8px;font-size:15px}
.verlauf-kopf strong{font-weight:600}
.verlauf-kopf span{font-size:13.5px;color:var(--leise)}
.streifen-rahmen{border-radius:6px;overflow:hidden}
.streifen{height:18px}
.achsen{display:flex;justify-content:space-between;margin-top:6px;font-size:12.5px;color:var(--leise)}
.zeitbild{margin-top:18px}.zeitbild .wort{fill:var(--text)}
.vergleich{grid-template-columns:minmax(0,max-content) minmax(100px,1fr) max-content}.vergleich svg{height:10px}
.gruppen{display:grid;grid-template-columns:minmax(0,max-content) minmax(120px,1fr) max-content;margin-top:14px;font-size:15px}
.gruppen-kopf{font-size:12.5px;font-weight:600;color:var(--leise);padding-bottom:6px;border-bottom:1px solid var(--linie)}
.gruppe{display:contents}
.gruppe>*{display:flex;align-items:center;padding:9px 0;border-bottom:1px solid var(--linie)}
.gruppe>.name{max-width:220px;overflow-wrap:anywhere}
.gruppe>.zahl,.gruppen-kopf.zahl{justify-content:flex-end;text-align:right;font-variant-numeric:tabular-nums}
.gruppe>.zahl{font-size:13.5px;color:var(--leise)}
.gruppe>.balken .mini{flex:1}
.gruppe>.name,.gruppe>.balken,.gruppen-kopf:not(.zahl){padding-right:16px}
.gruppe.blass>*{opacity:.45}
.mini{display:flex;gap:2px;height:10px}
.mini span{border-radius:3px}
.blass{opacity:.45}
.einleitung{margin-top:10px;font-size:18px;line-height:1.55;max-width:60ch}
.schritte{list-style:none;margin:28px 0 0;padding:0;display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:24px}
.schritt svg{width:96px;height:56px;margin-bottom:14px}
.schritt h4{display:flex;align-items:center;gap:10px}
.nr{display:inline-grid;place-items:center;width:24px;height:24px;border-radius:50%;background:var(--text);color:var(--grund);font-size:12.5px;font-weight:700}
.schritt p{margin-top:6px;font-size:15px;line-height:1.55;color:var(--leise)}
.quellen-raster{display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:14px;margin-top:20px}
.quelle-karte{padding:20px 22px;display:flex;flex-direction:column;gap:6px;min-width:0}
.quelle-kopf{display:flex;align-items:center;gap:10px;margin-bottom:6px}
.symbol-rahmen{display:grid;place-items:center;flex:none;width:36px;height:36px;border-radius:10px;background:var(--flaeche)}
.symbol-rahmen svg{width:22px;height:22px}
.quelle-art{font-size:12.5px;font-weight:700;letter-spacing:.08em;text-transform:uppercase;color:var(--leise)}
.quelle-karte h3{font-size:17px;overflow-wrap:anywhere}
.herkunft,.angaben{font-size:13.5px;color:var(--leise);overflow-wrap:anywhere}
.quelle-zeit{font-size:13.5px;font-weight:600}.quelle-zeit span{font-weight:400;color:var(--leise)}
.quelle-fuss{margin-top:auto;padding-top:12px;display:flex;flex-direction:column;gap:6px;font-size:13.5px;color:var(--leise)}
.quelle-fuss svg{height:8px}
.quelle-hinweis{margin-top:4px;padding:8px 10px;border-radius:8px;background:var(--warn-grund);color:var(--warn-text);font-size:13px;line-height:1.45}
.quelle-nr{margin-left:auto;display:grid;place-items:center;min-width:24px;height:24px;padding:0 7px;border-radius:12px;background:var(--flaeche);color:var(--leise);font-size:12.5px;font-weight:700;font-variant-numeric:tabular-nums}
.quelle-karte{scroll-margin:96px}
.quelle-karte:target,.quelle-karte.gemeint{border-color:var(--akzent);box-shadow:0 0 0 1px var(--akzent)}
.tabelle{overflow-x:auto}
table{width:100%;border-collapse:collapse;font-size:14px;font-variant-numeric:tabular-nums}
th,td{padding:8px 6px;border-bottom:1px solid var(--linie);text-align:left;vertical-align:top}
th{font-size:12.5px;font-weight:600;color:var(--leise)}
td.zahl,th.zahl{text-align:right;white-space:nowrap}
.hinweis{margin-top:10px;font-size:13.5px;color:var(--leise)}
dl{margin:0}dt{margin-top:14px;font-weight:600}dd{margin:2px 0 0}
.pruefsummen{margin:0;padding-left:22px}.pruefsummen li{margin-top:12px}
code{font-family:inherit;font-size:12.5px;color:var(--leise);word-break:break-all;font-variant-numeric:tabular-nums}
footer{margin-top:56px;padding-top:20px;border-top:1px solid var(--linie);font-size:13.5px;color:var(--leise)}
@media (max-width:640px){.bericht{font-size:16px;padding:36px 18px 56px}h1{font-size:29px}.antwort{font-size:20px}section{margin-top:56px}.auftakt,.kacheln,.schritte,.punkte{grid-template-columns:1fr}.kurz p{font-size:17px}.worum h2{font-size:25px}.worum .einstieg{font-size:18px}.fakten{gap:14px 32px}.fakten dd{font-size:20px}.box>summary{padding:14px 16px}.box-inhalt{padding:6px 16px 20px}.vergleich .zahl{font-size:12.5px}.gruppe>.name{max-width:120px}.gruppe>.name,.gruppe>.balken,.gruppen-kopf:not(.zahl){padding-right:10px}.stimmen,.themen-raster,.quellen-raster{grid-template-columns:1fr}}
@media print{details::details-content{display:block;height:auto;content-visibility:visible}.box>summary::after{display:none}body{background:#fff}.bericht{padding:0}.karte,.verlauf-zeile,.schritt,.punkte>div,svg{break-inside:avoid}h2,h3{break-after:avoid}}
"#;

/// Der Bericht als eine vollständige HTML-Datei (ohne externe Dateien, ohne Skripte): vorne die
/// Erzählung ([`crate::erzaehlung`]), hinten die Einzelheiten in Boxen zum Aufklappen.
pub fn html(p: &Projekt, a: &Analyse, programm: &str) -> String {
    let e = crate::erzaehlung::erzaehlen(p, a);
    let mut h = String::with_capacity(900_000);
    let _ = write!(
        h,
        r#"<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="generator" content="{prog}"><title>{titel} · Sentimentanalyse</title><style>{}{STIL}@media (prefers-color-scheme:dark){{{}{}}}{}{}</style></head><body><main class="bericht">"#,
        schriften_css(),
        crate::wortwolke::DUNKEL_CSS,
        DUNKEL_WAHL_CSS,
        crate::wortwolke::farben_css(Farbschema::Dunkel, "#ww-dunkel:checked~.buehne"),
        crate::wortwolke::farben_css(Farbschema::Hell, "#ww-hell:checked~.buehne"),
        prog = esc(programm),
        titel = esc(&e.kopf.titel)
    );
    rumpf_html(&mut h, p, a, &e);
    let _ = write!(h, r#"<footer>Erstellt am {} mit {}.</footer></main></body></html>"#, ortszeit(a, "%d.%m.%Y um %H:%M Uhr"), esc(programm));
    h
}

/// Derselbe Bericht zum Einbetten in die App: Stil und Inhalt ohne Seite drumherum und ohne
/// Schriften (die App hat sie schon). Gedacht für einen Shadow-Baum; statt an der Breite des
/// Fensters richtet sich der Umbruch an der Breite des Containers `bericht` aus.
pub fn html_fuer_app(p: &Projekt, a: &Analyse) -> String {
    let e = crate::erzaehlung::erzaehlen(p, a);
    let mut h = stil_fuer_app();
    rumpf_html(&mut h, p, a, &e);
    h.push_str("</main>");
    h
}

/// „Worum es geht“ zum Einbetten in die App, solange es noch keine Analyse gibt: Die
/// Zusammenfassung ist lange vor der Auswertung fertig. `None` ohne Zusammenfassung zu genau
/// diesen Quellen.
pub fn vorab_fuer_app(p: &Projekt) -> Option<String> {
    let mut w = crate::erzaehlung::worum(p, &p.pruefsummen())?;
    let mut h = stil_fuer_app();
    // Quellen, zu denen die Nummern führen könnten, zeigt erst der ganze Bericht.
    for a in std::iter::once(&mut w.einstieg).chain(&mut w.kapitel).chain(&mut w.je_quelle) {
        a.quellen.clear();
    }
    w.hinweis = w.hinweis.replace(" Die kleinen Zahlen nennen die Quellen.", "");
    worum_html(&mut h, &w);
    h.push_str("</main>");
    Some(h)
}

/// Der Stil für [`html_fuer_app`] und der Anfang des Berichts.
fn stil_fuer_app() -> String {
    let mut h = String::with_capacity(120_000);
    let _ = write!(
        h,
        r#"<style>{}@media (prefers-color-scheme:dark){{{}{}}}{}{}</style><main class="bericht">"#,
        // In der App steht der Bericht schon auf einer Karte: weniger Rand oben und unten.
        STIL.replace("@media (max-width:640px)", "@container bericht (max-width:640px)").replace("padding:64px 24px 80px", "padding:36px 24px 56px"),
        crate::wortwolke::DUNKEL_CSS,
        DUNKEL_WAHL_CSS,
        crate::wortwolke::farben_css(Farbschema::Dunkel, "#ww-dunkel:checked~.buehne"),
        crate::wortwolke::farben_css(Farbschema::Hell, "#ww-hell:checked~.buehne"),
    );
    h
}

/// Alle Teile des Berichts in ihrer Reihenfolge: zuerst, was in den Quellen steht, dann, wie
/// darüber geschrieben wird, die Quellen, und zuletzt die Einzelheiten zum Aufklappen.
fn rumpf_html(h: &mut String, p: &Projekt, a: &Analyse, e: &crate::erzaehlung::Erzaehlung) {
    kopf_html(h, &e.kopf);
    if let Some(w) = &e.worum {
        worum_html(h, w);
    }
    stimmung_html(h, e, &a.kennzahlen);
    themen_html(h, &e.lob, &e.kritik);
    if let Some(u) = &e.uneins {
        uneins_html(h, u);
    }
    stimmen_html(h, &e.stimmen);
    if let Some(w) = &e.wortwolke {
        wolke_html(h, a, w);
    }
    quellen_html(h, &e.quellen);
    einzelheiten_html(h, p, a, e);
}

/// Überzeile, Titel und was ausgewertet wurde.
fn kopf_html(h: &mut String, k: &crate::erzaehlung::Kopf) {
    let marke = k.kennzeichen.as_ref().map(|z| format!(r#"<span class="pille">{}</span>"#, esc(z))).unwrap_or_default();
    let _ = write!(
        h,
        r#"<header class="kopf"><p class="ueberzeile">{}{marke}</p><h1>{}</h1><p class="grundlage">{}</p></header>"#,
        esc(&k.ueberzeile),
        esc(&k.titel),
        esc(&k.grundlage)
    );
}

/// Kleine Nummern hinter einem Absatz: die Quellen, auf denen er beruht.
fn verweise_html(quellen: &[crate::erzaehlung::Verweis]) -> String {
    if quellen.is_empty() {
        return String::new();
    }
    let nummern: Vec<String> = quellen.iter().map(|v| format!(r##"<a class="qn" href="#quelle-{0}" title="Quelle {0}: {1}">{0}</a>"##, v.nummer, esc(&v.titel))).collect();
    format!(r#"<span class="qns">{}</span>"#, nummern.concat())
}

/// „Worum es geht“: Schlagzeile, Einstieg, Eckdaten und Kapitel.
fn worum_html(h: &mut String, w: &crate::erzaehlung::Worum) {
    h.push_str(r#"<section class="worum">"#);
    match &w.ueberschrift {
        Some(t) => {
            let _ = write!(h, r#"<p class="ueberzeile">{0}</p><h2 data-inhalt="{0}">{1}</h2>"#, esc(&w.ueberzeile), esc(t));
        }
        None => {
            let _ = write!(h, "<h2>{}</h2>", esc(&w.ueberzeile));
        }
    }
    let _ = write!(h, r#"<p class="einstieg">{}{}</p>"#, esc(&w.einstieg.text), verweise_html(&w.einstieg.quellen));
    if !w.eckdaten.is_empty() {
        h.push_str(r#"<dl class="fakten">"#);
        for f in &w.eckdaten {
            let _ = write!(h, "<div><dt>{}</dt><dd>{}</dd></div>", esc(&f.bezeichnung), esc(&f.wert));
        }
        h.push_str("</dl>");
    }
    for k in &w.kapitel {
        if let Some(t) = &k.titel {
            let _ = write!(h, "<h3>{}</h3>", esc(t));
        }
        let _ = write!(h, "<p>{}{}</p>", esc(&k.text), verweise_html(&k.quellen));
    }
    if !w.je_quelle.is_empty() {
        box_oeffnen(h, "Was jede Quelle sagt", "Jede Quelle in ein bis zwei Sätzen");
        h.push_str(r#"<dl class="je-quelle">"#);
        for q in &w.je_quelle {
            let _ = write!(h, "<dt>{}{}</dt><dd>{}</dd>", esc(q.titel.as_deref().unwrap_or_default()), verweise_html(&q.quellen), esc(&q.text));
        }
        h.push_str("</dl>");
        box_schliessen(h);
    }
    let _ = write!(h, r#"<p class="hinweis">{}</p></section>"#, esc(&w.hinweis));
}

/// Eine Info-Box, die sich ohne Skript auf- und zuklappen lässt; `kurz` sagt, was darin steht.
fn box_oeffnen(h: &mut String, titel: &str, kurz: &str) {
    let _ = write!(h, r#"<details class="box"><summary><h3>{}</h3><span class="box-kurz">{}</span></summary><div class="box-inhalt">"#, esc(titel), esc(kurz));
}

fn box_schliessen(h: &mut String) {
    h.push_str("</div></details>");
}

/// Die Antwort mit Tacho, das Bild in wenigen Sätzen und die Kacheln.
fn stimmung_html(h: &mut String, e: &crate::erzaehlung::Erzaehlung, zahlen: &Kennzahlen) {
    let k = &e.kopf;
    // Ohne Zusammenfassung folgt die Antwort gleich auf den Titel.
    let _ = write!(h, r#"<section class="stimmung{}">"#, if e.stimmung.is_none() { " gleich" } else { "" });
    if let Some(t) = &e.stimmung {
        let _ = write!(h, "<h2>{}</h2>", esc(t));
    }
    let _ = write!(
        h,
        r#"<div class="auftakt"><div><p class="antwort">{}</p><p class="einordnung">{}</p></div><figure class="tacho-figur">{}"#,
        esc(&k.antwort),
        esc(&k.einordnung),
        inline(&crate::tacho::svg(zahlen, "ta-"))
    );
    if let Some(z) = &e.blick.tacho {
        let _ = write!(h, r#"<figcaption><p class="saldo">{}</p><p class="saldo-spanne">{}</p></figcaption>"#, esc(&z.satz), esc(&z.spanne_satz));
    }
    h.push_str("</figure></div>");
    if let (Some(v), Some(kurz), Some(z)) = (&k.vorschau, &k.vorschau_kurz, &k.kennzeichen) {
        let _ = write!(h, r#"<details class="warnung"><summary><strong>{}.</strong> {}</summary><p>{}</p></details>"#, esc(z), esc(kurz), esc(v));
    }
    h.push_str(r#"<div class="kurz">"#);
    if e.stimmung.is_none() {
        let _ = write!(h, "<h2>{}</h2>", esc(&e.kurz.ueberschrift));
    }
    for x in &e.kurz.absaetze {
        let _ = write!(h, "<p>{}</p>", esc(x));
    }
    h.push_str("</div>");
    blick_html(h, &e.blick);
    h.push_str("</section>");
}

/// Der Absatz in Worten am Anfang eines Teils.
fn erzaehlt_html(h: &mut String, text: &str) {
    let _ = write!(h, r#"<p class="erzaehlt">{}</p>"#, esc(text));
}

fn blick_html(h: &mut String, b: &crate::erzaehlung::Blick) {
    h.push_str(r#"<div class="kacheln">"#);
    for x in &b.kacheln {
        let kz = crate::grafik::kuerzel(x.klasse);
        let beschreibung = format!("{}: {}, Spanne {} (95 %)", x.bezeichnung, x.haeufigkeit, x.spanne);
        let _ = write!(
            h,
            r#"<div class="karte kachel"><p class="kachel-kopf"><span class="punkt f-{kz}"></span>{}</p><p class="kachel-satz"><strong>{}</strong>{}</p>{}<p class="kachel-spanne">Spanne: {} (95&nbsp;%)<br>{}</p></div>"#,
            esc(&x.bezeichnung),
            esc(&x.haeufigkeit),
            esc(&x.verb),
            inline(&crate::grafik::zehner(x.klasse, x.anteil, x.unten, x.oben, &beschreibung)),
            esc(&x.spanne),
            esc(&x.gezaehlt)
        );
    }
    if b.kacheln.is_empty() {
        h.push_str(r#"<p class="lesehilfe">Keine Textstelle ließ sich als Lob, Kritik oder neutral einordnen.</p>"#);
    }
    h.push_str("</div>");
    box_oeffnen(h, "Was die Zahlen bedeuten", "Alle Textstellen gezählt und wie man Tacho und Spannen liest");
    erzaehlt_html(h, &b.erzaehlt);
    let teile: Vec<(Klasse, usize)> = b.verteilung.iter().map(|x| (x.klasse, x.anzahl)).collect();
    let _ = write!(h, r#"<div class="verteilung">{}<ul class="legende">"#, inline(&crate::grafik::balken(&teile, 640.0, 12.0, "Verteilung aller Textstellen")));
    for x in b.verteilung.iter().filter(|x| x.anzahl > 0 || x.klasse != Klasse::NichtBeurteilbar) {
        let _ = write!(h, r#"<li><span class="punkt f-{}"></span>{} {}</li>"#, crate::grafik::kuerzel(x.klasse), esc(&x.bezeichnung), x.anzahl);
    }
    h.push_str("</ul></div>");
    if !b.nebenbei.is_empty() {
        let _ = write!(h, r#"<p class="nebenbei">{}</p>"#, esc(&b.nebenbei.join(" ")));
    }
    if let Some(z) = &b.tacho {
        let _ = write!(h, r#"<p class="lesehilfe">{}</p>"#, esc(&z.lesehilfe));
    }
    box_schliessen(h);
}

fn themen_html(h: &mut String, lob: &crate::erzaehlung::Themen, kritik: &crate::erzaehlung::Themen) {
    if lob.liste.is_empty() && kritik.liste.is_empty() {
        return;
    }
    h.push_str(r#"<section class="themen"><div class="themen-raster">"#);
    for t in [lob, kritik].into_iter().filter(|t| !t.liste.is_empty()) {
        let hoechste = t.liste.iter().map(|x| x.anzahl).max().unwrap_or(1).max(1) as f64;
        let _ = write!(h, r#"<div class="karte thema-karte"><h2>{}</h2><p class="erzaehlt">{}</p><ol class="themen-liste">"#, esc(&t.ueberschrift), esc(&t.erzaehlt));
        for x in &t.liste {
            let _ = write!(
                h,
                r#"<li><div class="thema-kopf"><span class="thema-name">{}</span><span class="thema-zahl">{}</span></div><div class="thema-balken"><span class="f-{}" style="width:{:.1}%"></span></div>"#,
                esc(&x.name),
                esc(&x.anzahl_text),
                crate::grafik::kuerzel(t.klasse),
                x.anzahl as f64 / hoechste * 100.0
            );
            if let Some(b) = &x.beleg {
                let stelle = x.fundstelle.as_ref().map(|f| format!(r#"<cite class="fundstelle">{}</cite>"#, esc(f))).unwrap_or_default();
                let _ = write!(h, r#"<p class="beleg">„{}“{stelle}</p>"#, esc(b));
            }
            h.push_str("</li>");
        }
        h.push_str("</ol></div>");
    }
    h.push_str("</div></section>");
}

fn uneins_html(h: &mut String, u: &crate::erzaehlung::Uneins) {
    let _ = write!(h, r#"<section><h2>{}</h2>"#, esc(&u.ueberschrift));
    erzaehlt_html(h, &u.erzaehlt);
    let _ = write!(h, r#"<p class="lesehilfe">{}</p><div class="uneins">"#, esc(&u.lesehilfe));
    for s in &u.liste {
        let _ = write!(
            h,
            r#"<article class="karte streitpunkt"><div class="thema-kopf"><h3>{}</h3><span class="thema-zahl">{}</span></div><div class="gegenueber">"#,
            esc(&s.name),
            esc(&s.anzahl_text)
        );
        for (z, kz, name) in [(&s.beleg_lob, "pos", "Lob"), (&s.beleg_kritik, "neg", "Kritik")] {
            if let Some(z) = z {
                let stelle = z.fundstelle.as_ref().map(|f| format!(r#"<cite class="fundstelle">{}</cite>"#, esc(f))).unwrap_or_default();
                let _ = write!(
                    h,
                    r#"<div class="seite s-{kz}"><span class="marke"><span class="punkt f-{kz}"></span>{name}</span><p class="beleg">„{}“{stelle}</p></div>"#,
                    esc(&z.text)
                );
            }
        }
        h.push_str("</div></article>");
    }
    h.push_str("</div></section>");
}

fn stimmen_html(h: &mut String, s: &crate::erzaehlung::Stimmen) {
    if s.liste.is_empty() {
        return;
    }
    let _ = write!(h, r#"<section><h2>{}</h2><p class="lesehilfe">{}</p><div class="stimmen">"#, esc(&s.ueberschrift), esc(&s.lesehilfe));
    for x in &s.liste {
        let kz = crate::grafik::kuerzel(x.klasse);
        let stelle = x.fundstelle.as_ref().map(|f| format!("<cite>{}</cite>", esc(f))).unwrap_or_default();
        let _ = write!(
            h,
            r#"<figure class="karte stimme"><span class="zeichen" style="color:var(--{kz})" aria-hidden="true">“</span><blockquote>{}</blockquote><figcaption><span class="marke"><span class="punkt f-{kz}"></span>{}</span>{stelle}</figcaption></figure>"#,
            markiert(&x.text, &x.belege),
            esc(&x.bezeichnung)
        );
    }
    h.push_str("</div></section>");
}

/// Im dunklen Modus des Lesers steht die Wolke auf dunkler Fläche und „Dunkel“ ist gewählt.
const DUNKEL_WAHL_CSS: &str = ".buehne{background:#0f1a2b}.buehne .legende li{color:#a9b5c6}.ww-schalter label[for=ww-hell]{background:none;color:var(--leise)}.ww-schalter label[for=ww-dunkel]{background:var(--linie);color:var(--text)}#ww-hell:checked~.ww-schalter label[for=ww-hell]{background:var(--linie);color:var(--text)}#ww-hell:checked~.ww-schalter label[for=ww-dunkel]{background:none;color:var(--leise)}";

fn wolke_html(h: &mut String, a: &Analyse, w: &crate::erzaehlung::Teil) {
    let z = crate::wortwolke::zaehlen(a);
    let Some(bild) = crate::wortwolke::svg(&z, "ww-") else { return };
    // Hell oder dunkel ohne Skript: zwei Knöpfe zum Wählen; ohne Wahl folgt die Wolke dem Modus
    // des Lesers. Inhalt und Anordnung sind in beiden gleich, nur die Farben wechseln.
    let _ = write!(
        h,
        r#"<section><h2>{}</h2><p class="lesehilfe">{}</p><input type="radio" name="ww-farben" id="ww-hell" class="ww-wahl"><input type="radio" name="ww-farben" id="ww-dunkel" class="ww-wahl"><div class="ww-schalter" role="group" aria-label="Farben der Wortwolke"><label for="ww-hell">Hell</label><label for="ww-dunkel">Dunkel</label></div><div class="buehne"><div class="wolke">{}</div>"#,
        esc(&w.ueberschrift),
        esc(&w.lesehilfe),
        inline(&bild)
    );
    let legende = crate::wortwolke::legende(&z);
    if !legende.is_empty() {
        // Die Klassen lassen den dunklen Modus die Farben wie in der Wolke tauschen.
        h.push_str(r#"<ul class="legende wortwolke">"#);
        for (farbe, klasse, name) in legende {
            let _ = write!(h, r#"<li><svg viewBox="0 0 9 9" aria-hidden="true"><rect class="{klasse}" fill="{farbe}" width="9" height="9" rx="2.5"/></svg>{name}</li>"#);
        }
        h.push_str("</ul>");
    }
    h.push_str("</div>");
    let _ = write!(
        h,
        r#"<p class="bildunterschrift">{}</p><details><summary>Als Tabelle</summary><div class="tabelle"><table><thead><tr><th>Begriff</th><th>Art</th><th class="zahl">Textstellen</th><th class="zahl">Nennungen</th><th>Formen</th></tr></thead><tbody>"#,
        esc(&z.beschriftung())
    );
    for w in &z.woerter {
        let _ = write!(
            h,
            r#"<tr><td>{}</td><td>{}</td><td class="zahl">{}</td><td class="zahl">{}</td><td>{}</td></tr>"#,
            esc(&w.wort),
            w.art.name(),
            w.textstellen,
            w.nennungen,
            esc(&w.formen.join(", "))
        );
    }
    h.push_str("</tbody></table></div></details></section>");
}

fn entwicklung_html(h: &mut String, a: &Analyse, e: &crate::erzaehlung::Entwicklung) {
    if let Some(t) = &e.erzaehlt {
        erzaehlt_html(h, t);
    }
    let _ = write!(h, r#"<p class="lesehilfe">{}</p>"#, esc(&e.lesehilfe));
    let je_quelle = nach_quelle(a);
    for z in &e.quellen {
        let teile = je_quelle.get(z.quelle_id.as_str()).map(Vec::as_slice).unwrap_or_default();
        let _ = write!(
            h,
            r#"<div class="verlauf-zeile"><p class="verlauf-kopf"><strong>{}</strong><span>{}</span></p><div class="streifen-rahmen">{}</div></div>"#,
            esc(&z.titel),
            esc(&z.zusammenfassung),
            inline(&crate::grafik::streifen(&verlauf_felder(teile), &format!("Verlauf in {}", z.titel)))
        );
    }
    h.push_str(r#"<p class="achsen"><span>Anfang</span><span>Ende</span></p>"#);
    if let (Some(t), Some(g)) = (&e.gruppen, &a.gruppen) {
        let _ = write!(h, r#"<h4>{}</h4><p class="lesehilfe">{}</p>"#, esc(&t.ueberschrift), esc(&t.lesehilfe));
        h.push_str(r#"<div class="gruppen"><span class="gruppen-kopf">Gruppe</span><span class="gruppen-kopf"></span><span class="gruppen-kopf zahl">Beiträge</span>"#);
        for x in &g.je_gruppe {
            let blass = if x.kennzahlen.bewertbar < WENIG { " blass" } else { "" };
            let _ = write!(
                h,
                r#"<div class="gruppe{blass}"><span class="name">{}</span><span class="balken">{}</span><span class="zahl">{}</span></div>"#,
                esc(&x.gruppe),
                mini(&x.kennzahlen),
                x.beitraege
            );
        }
        h.push_str("</div>");
    }
}

fn zeit_html(h: &mut String, p: &Projekt, a: &Analyse, z: &crate::erzaehlung::Zeitteil) {
    erzaehlt_html(h, &z.erzaehlt);
    if let (Some(l), Some(bild)) = (&z.lesehilfe, crate::zeitbild::svg(p, a, &z.strahl, "zb-")) {
        let _ = write!(h, r#"<p class="lesehilfe">{}</p>{}"#, esc(l), inline(&bild));
    }
    for v in &z.vergleiche {
        let _ = write!(h, r#"<h4>{}</h4><div class="gruppen vergleich">"#, esc(&v.ueberschrift));
        for x in &v.zeilen {
            let teile: Vec<(Klasse, usize)> = x.verteilung.iter().map(|x| (x.klasse, x.anzahl)).collect();
            let _ = write!(
                h,
                r#"<div class="gruppe{}"><span class="name">{}</span><span class="balken">{}</span><span class="zahl">{}</span></div>"#,
                if x.blass { " blass" } else { "" },
                esc(&x.name),
                inline(&crate::grafik::balken(&teile, 300.0, 10.0, &x.zusammenfassung)),
                esc(&x.zusammenfassung)
            );
        }
        h.push_str("</div>");
    }
    let _ = write!(h, r#"<p class="bildunterschrift">{}</p>"#, esc(&z.anmerkung));
}

fn sicherheit_html(h: &mut String, s: &crate::erzaehlung::Sicherheit) {
    h.push_str(r#"<div class="punkte">"#);
    for x in &s.punkte {
        let _ = write!(h, "<div><h4>{}</h4><p>{}</p></div>", esc(&x.titel), esc(&x.text));
    }
    let _ = write!(h, r#"</div><p class="schluss">{}</p>"#, esc(&s.schluss));
}

/// Gestapelter Mini-Balken (positiv, neutral, gemischt, negativ) für eine Zeile.
fn mini(k: &Kennzahlen) -> String {
    let gesamt = k.bewertbar.max(1) as f64;
    let mut aus = String::from(r#"<span class="mini">"#);
    for (kl, a) in teile(k) {
        if a > 0 {
            let _ = write!(
                aus,
                r#"<span class="f-{}" style="width:{:.1}%" title="{}: {a}"></span>"#,
                crate::grafik::kuerzel(kl),
                a as f64 / gesamt * 100.0,
                crate::erzaehlung::bezeichnung(kl)
            );
        }
    }
    aus.push_str("</span>");
    aus
}

fn erklaerung_html(h: &mut String, e: &crate::erzaehlung::Erklaerung) {
    let _ = write!(h, r#"<p class="einleitung">{}</p><ol class="schritte">"#, esc(&e.einleitung));
    for (i, s) in e.schritte.iter().enumerate() {
        let _ =
            write!(h, r#"<li class="schritt">{}<h4><span class="nr">{}</span>{}</h4><p>{}</p></li>"#, inline(&crate::grafik::schritt(i + 1)), i + 1, esc(&s.titel), esc(&s.text));
    }
    h.push_str("</ol>");
}

fn quellen_html(h: &mut String, q: &crate::erzaehlung::Quellenteil) {
    let _ = write!(h, r#"<section><h2>{}</h2><p class="lesehilfe">{}</p><div class="quellen-raster">"#, esc(&q.ueberschrift), esc(&q.lesehilfe));
    for k in &q.karten {
        let _ = write!(
            h,
            r#"<article class="karte quelle-karte"{}><div class="quelle-kopf"><span class="symbol-rahmen">{}</span><span class="quelle-art">{}</span>{}</div><h3>{}</h3>"#,
            k.nummer.map(|n| format!(r#" id="quelle-{n}""#)).unwrap_or_default(),
            inline(&crate::grafik::symbol(k.symbol)),
            esc(&k.art),
            k.nummer.map(|n| format!(r#"<span class="quelle-nr">{n}</span>"#)).unwrap_or_default(),
            esc(&k.titel)
        );
        match (&k.adresse, &k.herkunft) {
            (Some(url), _) => {
                let _ = write!(h, r#"<p class="herkunft"><a href="{0}">{0}</a></p>"#, esc(url));
            }
            (None, Some(x)) => {
                let _ = write!(h, r#"<p class="herkunft">{}</p>"#, esc(x));
            }
            (None, None) => {}
        }
        if !k.angaben.is_empty() {
            let _ = write!(h, r#"<p class="angaben">{}</p>"#, esc(&k.angaben.join(" · ")));
        }
        if let Some(d) = &k.datum {
            let _ = write!(h, r#"<p class="quelle-zeit">{}{}</p>"#, esc(d), k.datum_art.as_ref().map(|x| format!("<span> · {}</span>", esc(x))).unwrap_or_default());
        }
        let teile: Vec<(Klasse, usize)> = k.verteilung.iter().map(|x| (x.klasse, x.anzahl)).collect();
        let _ = write!(h, r#"<div class="quelle-fuss">{}<span>{}</span></div>"#, inline(&crate::grafik::balken(&teile, 300.0, 8.0, &k.zusammenfassung)), esc(&k.zusammenfassung));
        for x in &k.hinweise {
            let _ = write!(h, r#"<p class="quelle-hinweis">{}</p>"#, esc(x));
        }
        h.push_str("</article>");
    }
    h.push_str("</div></section>");
}

/// Eine Zeile einer HTML-Tabelle; Zellen mit `#` am Anfang sind Zahlen (rechtsbündig).
fn tabellenzeile(zellen: &[String]) -> String {
    let mut z = String::from("<tr>");
    for c in zellen {
        match c.strip_prefix('#') {
            Some(zahl) => {
                let _ = write!(z, r#"<td class="zahl">{zahl}</td>"#);
            }
            None => {
                let _ = write!(z, "<td>{c}</td>");
            }
        }
    }
    z.push_str("</tr>");
    z
}

/// Text aus Quellen als Zelle: maskiert, und ein „#“ am Anfang macht daraus keine Zahl.
fn textzelle(s: &str) -> String {
    let e = esc(s);
    e.strip_prefix('#').map(|rest| format!("&#35;{rest}")).unwrap_or(e)
}

fn tabellenkopf(spalten: &[&str]) -> String {
    let mut z = String::from(r#"<div class="tabelle"><table><thead><tr>"#);
    for s in spalten {
        match s.strip_prefix('#') {
            Some(zahl) => {
                let _ = write!(z, r#"<th class="zahl">{zahl}</th>"#);
            }
            None => {
                let _ = write!(z, "<th>{s}</th>");
            }
        }
    }
    z.push_str("</tr></thead><tbody>");
    z
}

/// „Einzelheiten“: alles für den zweiten Blick, jedes Thema in einer Box zum Aufklappen.
fn einzelheiten_html(h: &mut String, p: &Projekt, a: &Analyse, e: &crate::erzaehlung::Erzaehlung) {
    let w = &e.weitere;
    let _ = write!(h, r#"<section class="einzelheiten"><h2>{}</h2><p class="lesehilfe">{} Antippen klappt auf.</p>"#, esc(&w.ueberschrift), esc(&w.lesehilfe));
    box_oeffnen(h, &e.entwicklung.ueberschrift, if a.gruppen.is_some() { "Lob und Kritik je Quelle und je Gruppe" } else { "Wo Lob und Kritik im Text stehen" });
    entwicklung_html(h, a, &e.entwicklung);
    box_schliessen(h);
    if let Some(z) = &e.zeit {
        box_oeffnen(h, &z.ueberschrift, &z.zeitraum.kurz);
        zeit_html(h, p, a, z);
        box_schliessen(h);
    }
    box_oeffnen(h, &e.sicherheit.ueberschrift, "Was der Bericht sagen kann und was nicht");
    sicherheit_html(h, &e.sicherheit);
    box_schliessen(h);
    box_oeffnen(h, &e.erklaerung.ueberschrift, "In drei Schritten");
    erklaerung_html(h, &e.erklaerung);
    box_schliessen(h);
    box_oeffnen(h, "Genaue Zahlen", "Anteile mit Spannen, je Quelle, Thema und Zeit");
    zahlen_html(h, a, e);
    box_schliessen(h);
    box_oeffnen(h, "Methode und gemessene Güte", "Wie gerechnet wird und wie oft das Verfahren richtig liegt");
    methode_html(h, p, a);
    box_schliessen(h);
    box_oeffnen(h, "Fachbegriffe", "Kurz erklärt");
    h.push_str("<dl>");
    for (titel, text) in begriffe(a) {
        let _ = write!(h, "<dt>{titel}</dt><dd>{}</dd>", esc(&text));
    }
    h.push_str("</dl>");
    box_schliessen(h);
    box_oeffnen(h, "Prüfsummen der Quellen", "Zum Nachprüfen, ob ein Text genau derselbe ist");
    pruefsummen_html(h, p);
    box_schliessen(h);
    h.push_str("</section>");
}

/// Alle Tabellen mit genauen Zahlen.
fn zahlen_html(h: &mut String, a: &Analyse, e: &crate::erzaehlung::Erzaehlung) {
    let k = &a.kennzahlen;
    h.push_str("<h4>Genaue Anteile</h4>");
    h.push_str(&tabellenkopf(&["Einordnung", "#Textstellen", "#Anteil", "#95-%-Intervall"]));
    for an in &k.anteile {
        h.push_str(&tabellenzeile(&[
            an.klasse.anzeige().into(),
            format!("#{}", an.anzahl),
            format!("#{}", prozent(an.anteil)),
            format!("#{}", intervall_prozent(an.unten, an.oben)),
        ]));
    }
    let _ = write!(h, r#"</tbody></table></div><p class="hinweis">{} {}</p>"#, esc(&ergebnissatz(k)), esc(&genau_hinweis(k, crate::entscheidung::zaehlen(a))));

    // Je Quelle.
    h.push_str("<h4>Je Quelle</h4>");
    h.push_str(&tabellenkopf(&["Quelle", "#Textstellen", "#Lob", "#neutral", "#gemischt", "#Kritik", "#nicht einordenbar", "#Saldo (95 %)"]));
    for q in &a.je_quelle {
        let kz = &q.kennzahlen;
        h.push_str(&tabellenzeile(&[
            textzelle(&q.titel),
            format!("#{}", kz.abschnitte),
            format!("#{}", anzahl(kz, Klasse::Positiv)),
            format!("#{}", anzahl(kz, Klasse::Neutral)),
            format!("#{}", anzahl(kz, Klasse::Gemischt)),
            format!("#{}", anzahl(kz, Klasse::Negativ)),
            format!("#{}", kz.nicht_beurteilbar),
            format!("#{}", saldo_von(kz)),
        ]));
    }
    h.push_str("</tbody></table></div>");

    // Gegenstände.
    if !a.gegenstaende.is_empty() {
        h.push_str("<h4>Themen</h4>");
        h.push_str(&tabellenkopf(&["Thema", "#Nennungen", "#Lob", "#neutral", "#gemischt", "#Kritik", "#Saldo (95 %)"]));
        for g in a.gegenstaende.iter().take(GEGENSTAENDE_MAX) {
            h.push_str(&tabellenzeile(&[
                textzelle(&g.name),
                format!("#{}", g.nennungen),
                format!("#{}", g.positiv),
                format!("#{}", g.neutral),
                format!("#{}", g.gemischt),
                format!("#{}", g.negativ),
                format!("#{}", saldo_gegenstand(g)),
            ]));
        }
        let _ = write!(h, r#"</tbody></table></div><p class="hinweis">Die {} häufigsten Themen. {}</p>"#, a.gegenstaende.len().min(GEGENSTAENDE_MAX), esc(&e.lob.lesehilfe));
    }

    // Zeitraum der Quellen.
    if let Some(z) = &e.zeit {
        let _ = write!(h, "<h4>Zeitraum der Quellen</h4><p>{}</p>", esc(&zeitraum_satz(&z.zeitraum)));
        let teile = zeit_teile(&z.zeitraum);
        if !teile.is_empty() {
            h.push_str(&tabellenkopf(&["Teil", "#Textstellen", "#Lob (95 %)", "#Kritik (95 %)", "#Saldo (95 %)"]));
            for (name, kz) in teile {
                h.push_str(&tabellenzeile(&[
                    textzelle(&name),
                    format!("#{}", kz.bewertbar),
                    format!("#{}", mit_intervall(&anteil_von(kz, Klasse::Positiv))),
                    format!("#{}", mit_intervall(&anteil_von(kz, Klasse::Negativ))),
                    format!("#{}", saldo_von(kz)),
                ]));
            }
            h.push_str("</tbody></table></div>");
        }
    }
    if let Some(z) = &a.zeitraum {
        let _ = write!(h, "<h4>Verlauf je {}</h4>", z.einheit.name());
        h.push_str(&tabellenkopf(&["Zeitraum", "#Textstellen", "#Lob (95 %)", "#Kritik (95 %)"]));
        for p in z.punkte.iter().filter(|p| p.kennzahlen.bewertbar > 0) {
            let kz = &p.kennzahlen;
            let zeile = tabellenzeile(&[
                esc(&p.bezeichnung),
                format!("#{}", kz.bewertbar),
                format!("#{}", mit_intervall(&anteil_von(kz, Klasse::Positiv))),
                format!("#{}", mit_intervall(&anteil_von(kz, Klasse::Negativ))),
            ]);
            h.push_str(&if kz.bewertbar < WENIG { zeile.replacen("<tr>", r#"<tr class="blass">"#, 1) } else { zeile });
        }
        let _ = write!(h, r#"</tbody></table></div><p class="hinweis">{}</p>"#, esc(&zeit_hinweis(z)));
    }

    // Nach Gruppen.
    if let Some(g) = &a.gruppen {
        let _ = write!(h, "<h4>{}</h4>", esc(&gruppen_titel(g)));
        h.push_str(&tabellenkopf(&["Gruppe", "#Beiträge", "#Textstellen", "#Lob (95 %)", "#Kritik (95 %)"]));
        for x in &g.je_gruppe {
            let kz = &x.kennzahlen;
            h.push_str(&tabellenzeile(&[
                textzelle(&x.gruppe),
                format!("#{}", x.beitraege),
                format!("#{}", kz.bewertbar),
                format!("#{}", mit_intervall(&anteil_von(kz, Klasse::Positiv))),
                format!("#{}", mit_intervall(&anteil_von(kz, Klasse::Negativ))),
            ]));
        }
        let _ = write!(h, r#"</tbody></table></div><p class="hinweis">{}</p>"#, esc(&gruppen_hinweis(g)));
    }
}

/// Wie gerechnet wird, und die Messungen des Verfahrens mit Namensnennung der Datensätze.
fn methode_html(h: &mut String, p: &Projekt, a: &Analyse) {
    h.push_str("<dl>");
    for (titel, text) in methode(p, a) {
        let _ = write!(h, "<dt>{titel}</dt><dd>{}</dd>", esc(&text));
    }
    h.push_str("</dl>");

    // Referenzmessungen mit Namensnennung.
    let messungen: Vec<&crate::referenz::Referenzmessung> = a.verfahren.referenz.iter().chain(a.verfahren.weitere_referenzen.iter()).collect();
    if !messungen.is_empty() {
        h.push_str("<h4>Referenzmessungen</h4>");
        h.push_str(&tabellenkopf(&["Datensatz", "Rolle", "#Texte", "#Makro-F1 (95 %)", "#Übereinstimmung (95 %)"]));
        for (i, m) in messungen.iter().enumerate() {
            h.push_str(&tabellenzeile(&[
                textzelle(&m.datensatz),
                if i == 0 { "Hauptmessung".into() } else { "Vergleich".into() },
                format!("#{}", m.guete.anzahl),
                format!("#{}", esc(&f1_kurz(&m.guete))),
                format!("#{}", esc(&uebereinstimmung_kurz(&m.guete))),
            ]));
        }
        h.push_str(r#"</tbody></table></div><p class="hinweis"><strong>Namensnennung der Datensätze:</strong> "#);
        for m in &messungen {
            let lizenz = match lizenz_adresse(&m.lizenz) {
                Some(url) => format!(r#"<a href="{url}">{}</a>"#, esc(&m.lizenz)),
                None => esc(&m.lizenz),
            };
            let _ = write!(h, r#"{} von {}, Lizenz {lizenz}, <a href="{adresse}">{adresse}</a>. "#, esc(&m.datensatz), esc(&m.urheber), adresse = esc(&m.adresse));
        }
        let _ = write!(h, "{}</p>", esc(DATENSATZ_SATZ));
    }
}

fn pruefsummen_html(h: &mut String, p: &Projekt) {
    h.push_str(r#"<ol class="pruefsummen">"#);
    for q in &p.quellen {
        let herkunft = match (q.herkunft.as_ref().filter(|h| **h != q.titel), q.art) {
            (Some(x), QuellenArt::Adresse) if x.starts_with("http://") || x.starts_with("https://") => format!(r#" · <a href="{0}">{0}</a>"#, esc(x)),
            (Some(x), _) => format!(" · {}", esc(x)),
            (None, _) => String::new(),
        };
        let angaben: String = quellenangaben(q).iter().map(|a| format!(" · {}", esc(a))).collect();
        let hinweise: String = q.hinweise.iter().map(|x| format!(r#"<br><span class="hinweis">{}</span>"#, esc(x))).collect();
        let _ = write!(h, "<li>{}{}{}<br><code>SHA-256 {}</code>{}</li>", esc(&q.titel), herkunft, angaben, esc(&q.sha256), hinweise);
    }
    h.push_str("</ol>");
}

/// „1 Textstelle“, „3 Textstellen“
pub(crate) fn abschnitte_text(n: usize) -> String {
    if n == 1 {
        "1 Textstelle".into()
    } else {
        format!("{n} Textstellen")
    }
}

/// Der Satz unter den genauen Anteilen: nicht beurteilbare (davon strittige) Abschnitte,
/// Entscheidungen von Hand oder mit Beispielen und kleine Stichprobe.
pub(crate) fn genau_hinweis(k: &Kennzahlen, z: crate::entscheidung::Zaehlung) -> String {
    let mut s = match k.nicht_beurteilbar {
        0 => "Alle Textstellen ließen sich einordnen.".to_string(),
        1 => "1 Textstelle ließ sich nicht einordnen und zählt in den Anteilen nicht mit.".into(),
        n => format!("{n} Textstellen ließen sich nicht einordnen und zählen in den Anteilen nicht mit."),
    };
    if z.strittig > 0 {
        let _ = write!(s, " Bei {} davon kamen die beiden Modelle zu keinem gemeinsamen Urteil (strittig).", z.strittig);
    }
    if let Some(e) = entscheidungen_satz(z) {
        let _ = write!(s, " {e}");
    }
    if k.kleine_stichprobe {
        let _ = write!(s, " Mit weniger als {KLEINE_STICHPROBE} eingeordneten Textstellen schwanken die Anteile stark; die Intervalle zeigen, wie stark.");
    }
    s
}

/// Makro-F1 mit Intervall, kurz: „0,61 (0,55–0,67)“, Grenzen nach außen gerundet.
pub fn f1_kurz(g: &crate::guete::Guete) -> String {
    use crate::guete::komma;
    format!("{} ({}–{})", komma(g.makro_f1), komma((g.makro_f1_unten * 100.0 + 1e-9).floor() / 100.0), komma((g.makro_f1_oben * 100.0 - 1e-9).ceil() / 100.0))
}

/// Übereinstimmung mit Intervall, kurz: „58 % (52–64 %)“.
pub fn uebereinstimmung_kurz(g: &crate::guete::Guete) -> String {
    format!("{} ({}–{}\u{a0}%)", prozent(g.genauigkeit), prozent_unten(g.genauigkeit_unten), prozent_oben(g.genauigkeit_oben))
}

/// Die Adresse des Lizenztexts, wenn die Lizenz eine Namensnennung mit Verweis verlangt.
pub fn lizenz_adresse(lizenz: &str) -> Option<&'static str> {
    match lizenz {
        "CC BY 4.0" => Some("https://creativecommons.org/licenses/by/4.0/deed.de"),
        _ => None,
    }
}

/// Was von den Datensätzen in der App steckt.
pub const DATENSATZ_SATZ: &str = "Die App enthält keine Texte dieser Datensätze, nur die Ergebnisse der Messungen.";

/// Fachbegriffe, kurz erklärt.
pub fn begriffe(a: &Analyse) -> Vec<(&'static str, String)> {
    let mut b = vec![
        ("Textstelle", "Ein Satz oder eine Zeile einer Quelle, die kleinste Einheit, die eingeordnet wird.".to_string()),
        ("Lob und Kritik", "In der Fachsprache positive und negative Polarität: Die Stelle bewertet etwas gut oder schlecht. „Neutral“ heißt ohne Wertung, „gemischt“ Lob und Kritik zugleich.".into()),
        ("Nicht einordenbar", "Die Stelle ergibt für sich kein klares Urteil, oder die Modelle blieben uneinig. Sie zählt in keinem Anteil mit; Anteile beziehen sich nur auf die eingeordneten Textstellen.".into()),
        (
            "95-%-Intervall (Spanne)",
            "Ein Bereich, berechnet mit einem Verfahren, das bei vielen Wiederholungen in 95 von 100 Fällen den wahren Wert einschließt: für Anteile nach Wilson, für den Saldo nach der MOVER-Methode (Newcombe). Die natürlichen Häufigkeiten vorne („etwa 4 von 10“) sind auf Zehntel gerundet, ihre Spannen nach außen.".into(),
        ),
        ("Stimmungssaldo", "Anteil Lob minus Anteil Kritik, von −1 (nur Kritik) bis +1 (nur Lob); 0 heißt: gleich viel. Im Tacho zeigt ihn der Zeiger, sein 95-%-Intervall der Bogen.".into()),
        (
            "Deutlicher Unterschied",
            format!("„Überwiegt“ steht nur, wenn das 95-%-Intervall des Saldos ganz auf einer Seite der Null liegt und mindestens {WERTEND_MIN} Textstellen loben oder kritisieren. Das Gesicht im Tacho folgt derselben Regel."),
        ),
    ];
    if a.abschnitte.iter().any(|x| x.datum.is_some()) {
        b.push((
            "Zeitraum der Quellen",
            "Aus welcher Zeit die Texte stammen, vom frühesten bis zum spätesten Datum. Nicht gemeint ist, wann analysiert wurde oder über welche Zeit die Texte sprechen.".into(),
        ));
    }
    if let Some(r) = &a.verfahren.referenz {
        b.push((
            "Übereinstimmung (Trefferquote)",
            "Anteil der Texte, bei denen Verfahren und Fachleute dieselbe Klasse nennen; bei einem Verfahren, das strittige Texte offen lässt, unter den entschiedenen.".into(),
        ));
        if r.ohne_strittige {
            b.push((
                "Abdeckung",
                "Anteil der Texte, zu denen das Verfahren ein Urteil hat. Strittige Textstellen zählen als „nicht einordenbar“ und gehen nicht in die Anteile ein.".into(),
            ));
        }
        b.push((
            "Makro-F1",
            "Das Mittel der F1-Werte aller Klassen eines Datensatzes. F1 verbindet, wie oft eine vom Verfahren genannte Klasse stimmt (Präzision), mit dem Anteil der Texte dieser Klasse, die es findet; 1 ist fehlerfrei, Raten bei drei gleich großen Klassen ergibt etwa 0,33.".into(),
        ));
    }
    b.push(("Belastbar, vorläufig, Vorschau", format!("{} Vorläufige Analysen und Vorschauen sind als solche gekennzeichnet.", crate::guete::regel())));
    b
}

/// Hinweis unter dem Verlauf: ausgelassene Zeiträume und Abschnitte ohne Datum.
pub(crate) fn zeit_hinweis(z: &Zeitreihe) -> String {
    let mut s = String::from("Bei vielen Zeiträumen trennen sich einzelne Intervalle auch zufällig; einzelne Ausreißer sind deshalb vorsichtig zu lesen.");
    let leer: usize = z.punkte.iter().map(|p| p.luecke_davor.unwrap_or(0) + usize::from(p.kennzahlen.bewertbar == 0)).sum();
    match leer {
        0 => {}
        1 => s.push_str(" 1 Zeitraum ohne eingeordnete Textstelle ist ausgelassen."),
        n => {
            let _ = write!(s, " {n} Zeiträume ohne eingeordnete Textstelle sind ausgelassen.");
        }
    }
    match z.ohne_datum {
        0 => {}
        1 => s.push_str(" 1 Textstelle ohne Datum fehlt im Verlauf."),
        n => {
            let _ = write!(s, " {n} Textstellen ohne Datum fehlen im Verlauf.");
        }
    }
    s
}

/// Der Zeitraum der Quellen in Fachsprache: Grenzen, Quellen mit und ohne Datum.
pub(crate) fn zeitraum_satz(z: &crate::zeit::Zeitraum) -> String {
    let quellen = |n: usize| if n == 1 { "1 Quelle".to_string() } else { format!("{n} Quellen") };
    let mut s = format!("{}{}. {} mit Datum", z.kurz.trim_end_matches('.'), z.dauer.as_ref().map(|d| format!(" ({d})")).unwrap_or_default(), quellen(z.quellen_mit));
    if z.von_hand > 0 {
        let _ = write!(s, ", davon {} von Hand datiert", z.von_hand);
    }
    if z.quellen_ohne > 0 {
        let _ = write!(s, ", {} ohne Datum", quellen(z.quellen_ohne));
    }
    s.push('.');
    if let Some(t) = z.stichtag.as_ref().filter(|t| t.unklar > 0) {
        let _ = write!(s, " Zum Stichtag „{}“: {} mit zu grobem Datum zählen zu keiner Seite.", t.name, abschnitte_text(t.unklar)).map(|_| ());
    }
    s
}

/// Stichtag und Zeitabschnitte als Zeilen für die Tabelle mit genauen Zahlen.
pub(crate) fn zeit_teile(z: &crate::zeit::Zeitraum) -> Vec<(String, &Kennzahlen)> {
    let mut aus = Vec::new();
    if let Some(t) = &z.stichtag {
        aus.push((format!("Vor „{}“ ({})", t.name, t.datum), &t.davor));
        aus.push((format!("Ab „{}“ ({})", t.name, t.datum), &t.ab));
    }
    aus.extend(z.abschnitte.iter().map(|x| (x.kurz.clone(), &x.kennzahlen)));
    aus
}

pub(crate) fn gruppen_titel(g: &Gruppen) -> String {
    g.spalte.as_deref().map(|s| format!("Nach „{s}“")).unwrap_or_else(|| "Nach Gruppen".into())
}

/// Hinweis unter dem Gruppenvergleich: Überschneidung der Intervalle und fehlende Angaben.
pub(crate) fn gruppen_hinweis(g: &Gruppen) -> String {
    let mut s = String::from("Unterschiede zwischen Gruppen sind nur dort deutlich, wo sich ihre Intervalle nicht überschneiden. Bei vielen Gruppen trennen sich einzelne Intervalle auch zufällig; ein einzelner Unterschied ist deshalb vorsichtig zu lesen.");
    match g.ohne_gruppe {
        0 => {}
        1 => s.push_str(" 1 Textstelle aus Zeilen ohne Gruppe fehlt im Vergleich."),
        n => {
            let _ = write!(s, " {n} Textstellen aus Zeilen ohne Gruppe fehlen im Vergleich.");
        }
    }
    s
}

/// Wie eine Analyse gekennzeichnet wird, deren Verfahren nicht belastbar ist: „Vorläufig“, wenn
/// es gemessen nahe am Ziel liegt ([`crate::guete::Stufe`]), sonst „Vorschau“.
pub fn kennzeichen(v: &crate::modell::VerfahrenInfo) -> Option<&'static str> {
    if v.belastbar {
        None
    } else if v.vorlaeufig {
        Some("Vorläufig")
    } else {
        Some("Vorschau")
    }
}

/// Wer über Abschnitte entschieden hat, bei denen die Modelle uneinig blieben; `None`, wenn
/// niemand außer dem Verfahren entschieden hat. Ohne Anrede: Den Bericht lesen auch andere.
pub(crate) fn entscheidungen_satz(z: crate::entscheidung::Zaehlung) -> Option<String> {
    let wie = match (z.du, z.beispiele) {
        (0, 0) => return None,
        (n, 0) => format!("{} von Hand", abschnitte_text(n)),
        (0, b) => format!("{} mit Beispielen aus dem Training", abschnitte_text(b)),
        (n, b) => format!("{} von Hand, {b} mit Beispielen aus dem Training", abschnitte_text(n)),
    };
    Some(format!("Wo die Modelle uneinig blieben, wurde nachträglich entschieden: {wie}. Diese Urteile zählen in den Anteilen mit, gehören aber nicht zur Messung des Verfahrens."))
}

/// Der Hinweis ganz oben, wenn das Verfahren nicht belastbar ist (gekennzeichnet nach
/// [`kennzeichen`]); mit dem Ergebnis der Prüfung von Hand, wenn es eines gibt.
pub fn vorschau(p: &Projekt, a: &Analyse) -> Option<String> {
    if a.verfahren.belastbar {
        return None;
    }
    let mut v = a.verfahren.hinweis.clone();
    if let Some(u) = crate::pruefung::uebereinstimmung(p, a) {
        let _ = write!(v, " Von Hand geprüft: {} von {} Textstellen stimmen überein ({}).", u.gleich, u.geprueft, crate::pruefung::intervall(&u));
    }
    Some(v)
}

/// Der Abschnitt „Methode“ als Folge von (Stichwort, Text), für alle Berichtsformate gleich.
pub fn methode(p: &Projekt, a: &Analyse) -> Vec<(&'static str, String)> {
    let v = &a.verfahren;
    let mut m = vec![
        ("Verfahren", verfahren_text(v)),
        ("Textstellen", "Die Quellen werden an Satzenden und Zeilenumbrüchen in Textstellen zerlegt, ohne den Text zu verändern; Abkürzungen und Ordnungszahlen beenden keinen Satz.".into()),
        ("Kennzahlen", format!("Anteile beziehen sich auf die eingeordneten Textstellen. Die 95-%-Intervalle sind Wilson-Intervalle unter der Annahme unabhängiger Textstellen; da Sätze eines Texts zusammenhängen, sind sie eher zu schmal. Der Stimmungssaldo ist der Anteil Lob minus der Anteil Kritik (von −1 bis +1); sein 95-%-Intervall folgt aus den Wilson-Intervallen beider Anteile (MOVER-Methode nach Newcombe). „Mehr Lob als Kritik“ (oder umgekehrt) steht nur dort, wo dieses Intervall ganz über (oder unter) null liegt und mindestens {WERTEND_MIN} Textstellen loben oder kritisieren; sonst heißt es „kein deutlicher Unterschied“. Für Vergleiche zwischen Quellen, Gruppen und Zeiten gilt eine strengere Regel: Zwei Teile unterscheiden sich nur dann deutlich, wenn sich die 95-%-Intervalle ihrer Salden nicht überschneiden. Alle Grenzen sind nach außen gerundet.")),
        (
            "Themen",
            if v.gegenstaende_genannt {
                "Vom Modell zu jeder Wertung genannt; ein Thema zählt je Textstelle einmal, als Lob, Kritik oder gemischt nach seinen Belegen dort. Die Anleitung bittet das Modell, Personen nicht beim Namen, sondern nur als „Person“ zu nennen; sicher ist das nicht, Namen in dieser Liste stammen dann aus dem Text.".into()
            } else {
                "Großgeschriebene Wörter außerhalb des Satzanfangs, ohne Füll- und Wertungswörter; sie übernehmen die Einordnung ihrer Textstelle. Das ist eine Näherung.".into()
            },
        ),
        ("Wortwolke", crate::wortwolke::METHODE.into()),
        ("Text des Berichts", "Alle übrigen Absätze entstehen nach festen Regeln aus den gezählten Ergebnissen, ohne Sprachmodell. Derselbe Stand ergibt denselben Text. Zitate stehen im Wortlaut, nur Anführungszeichen ohne Gegenstück fallen weg, und lange Stellen sind mit „…“ gekürzt.".into()),
        ("Grenzen des Einsatzes", "Bewertet wird die in Texten ausgedrückte Haltung, nicht Menschen, ihre Gefühle oder Absichten.".into()),
    ];
    if let Some(z) = p.zusammenfassung_zu(&a.pruefsummen) {
        let i = m.iter().position(|(t, _)| *t == "Text des Berichts").unwrap_or(m.len());
        m.insert(i, ("Worum es geht", zusammenfassung_text(z)));
    } else if let Some(x) = m.iter_mut().find(|(t, _)| *t == "Text des Berichts") {
        x.1 = x.1.replacen("Alle übrigen Absätze", "Alle Absätze", 1);
    }
    if let Some(u) = crate::pruefung::uebereinstimmung(p, a) {
        m.insert(1, ("Prüfung von Hand", format!("{} Übersprungene Textstellen zählen nicht.", crate::pruefung::satz(&u))));
    }
    let z = crate::entscheidung::zaehlen(a);
    if let Some(e) = entscheidungen_satz(z) {
        let mut text = format!(
            "{e} Von Hand heißt: im Training der App eingeordnet, ohne die Antwort der Modelle zu sehen. Mit Beispielen heißt: Beide Modelle lasen, wie ähnliche Stellen von Hand eingeordnet wurden, und kamen danach zum selben Urteil; die Belege stammen dann vom ersten Modell."
        );
        if let Some(u) = crate::pruefung::mit_beispielen(p, a) {
            let _ = write!(
                text,
                " Von den mit Beispielen entschiedenen Textstellen {} danach blind von Hand bewertet; {} davon {} überein ({}).",
                if u.geprueft == 1 { "wurde 1".into() } else { format!("wurden {}", u.geprueft) },
                u.gleich,
                if u.gleich == 1 { "stimmt" } else { "stimmen" },
                crate::pruefung::intervall(&u)
            );
        }
        let i = m.iter().position(|(t, _)| *t == "Kennzahlen").unwrap_or(m.len());
        m.insert(i, ("Entscheidungen", text));
    }
    if let Some(r) = &v.referenz {
        m.insert(1, ("Gemessene Güte", crate::referenz::satz(r, &v.weitere_referenzen)));
        if let Some(f) = crate::referenz::fehlerbild(r) {
            let i = m.iter().position(|(t, _)| *t == "Kennzahlen").map_or(m.len(), |i| i + 1);
            m.insert(i, ("Typische Fehler", f));
        }
    }
    if aus_dem_netz(p) {
        m.push(("Quellen aus dem Netz", NETZ_SATZ.into()));
    }
    if hat_tabellen(p) {
        m.push(("Tabellen", TABELLEN_SATZ.into()));
    }
    if a.abschnitte.iter().any(|x| x.datum.is_some()) {
        m.push(("Zeitraum der Quellen", ZEIT_SATZ.into()));
    }
    if erkannt(p, Erkennungsart::Texterkennung) {
        m.push(("Texterkennung", "Text aus Bildern und gescannten PDF-Seiten wurde per Texterkennung gelesen. Sie kann einzelne Zeichen oder Wörter falsch lesen; wie viele Wörter sie selbst als unsicher einstuft, steht bei der Quelle. Handschrift wird nicht gelesen.".into()));
    }
    if erkannt(p, Erkennungsart::Abschrift) {
        m.push(("Abschrift", "Aufnahmen wurden auf dem eigenen Rechner abgeschrieben. Eine Spracherkennung lässt Stille, Musik und Geräusche aus, damit keine Sätze erfunden werden. Wer spricht, wird nicht unterschieden. Eine Abschrift kann Wörter falsch hören; Zitate aus Aufnahmen nennen deshalb die Stelle zum Nachhören.".into()));
    }
    m
}

/// Wurde eine Quelle auf diese Art erkannt (Texterkennung oder Abschrift)?
fn erkannt(p: &Projekt, art: Erkennungsart) -> bool {
    p.quellen.iter().filter_map(|q| q.erkennung.as_ref()).any(|e| e.art == art)
}

/// Wie die Textstellen eingeordnet werden. Welche Modelle rechnen, steht in keinem Bericht: Das
/// sind Angaben zum System; die App hält sie zur Analyse fest (`VerfahrenInfo`).
fn verfahren_text(v: &crate::modell::VerfahrenInfo) -> String {
    let stand = if v.belastbar {
        "belastbar"
    } else if v.vorlaeufig {
        "vorläufig"
    } else {
        "nicht belastbar"
    };
    const BELEG: &str = "Jede Wertung wird mit Thema, Richtung und wörtlichem Beleg genannt; sie zählt nur, wenn ihr Beleg in der Textstelle steht, und die Einordnung folgt aus den geprüften Belegen. Gleiche Textstellen werden einmal eingeordnet, und wer dieselben Quellen erneut analysiert, erhält dasselbe Ergebnis, weil unveränderte Textstellen übernommen werden. Die genauen Angaben zu den Sprachmodellen hält die App zur Analyse fest; sie werden auf Nachfrage genannt.";
    if v.kennung.starts_with("sorgfalt:") {
        format!("Sorgfaltsmodus ({stand}). Zwei Sprachmodelle verschiedener Hersteller auf dem eigenen Rechner prüfen sich gegenseitig. Das erste liest jede Textstelle zweimal, mit unterschiedlich angeordneter Anleitung, das zweite einmal. Sind sich alle drei Durchgänge einig, gilt das Urteil. Sonst denken beide Modelle vor der Antwort länger nach; kommen sie dann zum selben Urteil, gilt es, sonst bleibt die Textstelle strittig und zählt als nicht einordenbar. Eine Mehrheit gibt es nicht. {BELEG}")
    } else if v.kennung.starts_with("sprachmodell:") {
        format!("Einordnung durch ein Sprachmodell ({stand}). Ein Sprachmodell auf dem eigenen Rechner liest jede Textstelle für sich; gewählt wird stets die wahrscheinlichste Antwort, ohne Zufall. {BELEG}")
    } else {
        format!("{} ({stand}). {}", v.name, v.beschreibung)
    }
}

/// Wie „Worum es geht“ entsteht und was daran geprüft ist.
fn zusammenfassung_text(z: &crate::zusammenfassung::Zusammenfassung) -> String {
    format!(
        "Diesen Teil schreibt ein Sprachmodell auf dem eigenen Rechner, in drei Schritten. Erst liest es jede Quelle und hält Aussagen fest, jede mit einer wörtlichen Belegstelle; Aussagen, deren Stelle nicht im Text steht oder die eine fremde Zahl nennen, fallen weg. Daraus schreibt es den Text, und jeder Satz nennt die Aussagen, auf denen er beruht. Dann wird jeder Satz mit den Textstellen verglichen: Zahlen und Zitate nach festen Regeln, der Inhalt durch {}. Was nicht belegt ist, wird einmal neu gefasst und sonst weggelassen.{} Wie oft trotzdem ein Fehler bleibt, ist nicht gemessen; im Zweifel zählt die Quelle.",
        if z.gegengelesen { "ein zweites Sprachmodell" } else { "das Sprachmodell selbst" },
        if z.auszug { " Weil die Quellen sehr lang sind, wurden gleichmäßig verteilte Teile gelesen." } else { "" }
    )
}

/// Sekunden als „1:05“ oder „1:02:03“.
pub fn zeitangabe(sekunden: f64) -> String {
    let s = sekunden.max(0.0).round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Woher ein zitierter Abschnitt stammt: die Quelle, wenn das Projekt mehrere hat, und die
/// Stelle darin – die Zeit in einer Aufnahme („interview.mp3, bei 1:05“) oder die Zeile einer
/// Tabelle. `None`, wenn es nichts zu nennen gibt (eine Quelle ohne Zeit und Zeile).
pub fn fundstelle(p: &Projekt, x: &Abschnitt) -> Option<String> {
    let quelle = p.quellen.iter().find(|q| q.id == x.quelle_id);
    let stelle = match (x.zeit, x.zeile) {
        (Some(z), _) => Some(format!("bei {}", zeitangabe(z))),
        (None, Some(n)) => Some(format!("Zeile {n}")),
        (None, None) => None,
    };
    let titel = quelle.filter(|_| p.quellen.len() > 1 || stelle.is_some()).map(|q| q.titel.as_str());
    match (titel, stelle) {
        (Some(t), Some(s)) => Some(format!("{t}, {s}")),
        (Some(t), None) => Some(t.to_string()),
        (None, s) => s,
    }
}

/// Satz zur Prüfung des Nutzungsvorbehalts, wenn Quellen aus dem Netz stammen.
pub const NETZ_SATZ: &str = "Webseiten und Dateien aus dem Netz wurden nur übernommen, wenn weder ihre robots.txt noch TDMRep noch Angaben der Seite selbst einen Nutzungsvorbehalt für Textanalyse erklärten (§ 44b UrhG). Übernommen wurde der Hauptinhalt ohne Navigation, Werbung und versteckten Text; welche Absätze im Lesemodus ausgeblendet wurden, steht bei der Quelle.";

/// Satz zu Tabellen und zum Ergebnis je Beitrag.
pub const TABELLEN_SATZ: &str = "Jede Zeile mit Text ist ein Beitrag; seine Sätze werden wie alle Textstellen einzeln eingeordnet. Im Export als Tabelle (CSV) gilt ein Beitrag als gemischt, wenn er Lob und Kritik oder gemischte Textstellen enthält, als Lob oder Kritik, wenn nur diese Richtung vorkommt, als neutral, wenn alle eingeordneten Textstellen neutral sind, und sonst als nicht einordenbar.";

/// Satz zum Zeitraum der Quellen und zur Wahl der Zeiteinheit ([`crate::zeit`]).
pub const ZEIT_SATZ: &str = "Der Zeitraum der Quellen reicht vom frühesten bis zum spätesten Datum der Texte: dem Veröffentlichungsdatum einer Quelle, dem Datum einer Tabellenzeile oder einer Angabe von Hand. Er sagt, wann die Texte entstanden oder erschienen sind, nicht, über welche Zeit sie sprechen. Eine Angabe kann einen Tag, einen Monat oder nur ein Jahr nennen; der Zeitraum ist so grob wie die gröbste von ihnen. Die Zeiteinheit im Verlauf (Tag, Woche, Monat, Jahr, Jahrzehnt, Jahrhundert) ist die feinste, die zu allen Angaben passt, höchstens 40 Plätze braucht und in einem belegten Zeitraum im Mittel mindestens 10 eingeordnete Textstellen hat; sonst die gröbste mit zwei belegten Zeiträumen. Ab 3 leeren Zeiträumen in Folge ist die Achse unterbrochen; was zwischen zwei Unterbrechungen liegt, ist ein Zeitabschnitt. Ein Stichtag teilt die datierten Textstellen in „davor“ und „ab dann“; Angaben, die dafür zu grob sind, zählen zu keiner Seite. Wochen zählen nach ISO 8601.";

pub(crate) fn hat_tabellen(p: &Projekt) -> bool {
    p.quellen.iter().any(|q| !q.zeilen.is_empty())
}

pub(crate) fn aus_dem_netz(p: &Projekt) -> bool {
    p.quellen.iter().any(|q| q.art == QuellenArt::Adresse)
}

/// Lesbare Angaben zu einer Quelle: Format, Datum, Abruf und Umfang.
pub(crate) fn quellenangaben(q: &Quelle) -> Vec<String> {
    let mut aus = Vec::new();
    if let Some(f) = q.format.as_deref() {
        aus.push(format_name(f, q.art).to_string());
    }
    aus.extend(datum_angabe(q));
    if q.art == QuellenArt::Adresse {
        aus.push(abgerufen(q));
    }
    if let Some(t) = &q.tabelle {
        if let Some(b) = &t.blatt {
            aus.push(format!("Blatt „{b}“"));
        }
        aus.push(format!("{} Zeilen", q.zeilen.len()));
        let mut spalten = format!("Text aus „{}“", t.textspalte);
        if let Some(d) = &t.datumsspalte {
            let _ = write!(spalten, ", Datum aus „{d}“");
        }
        if let Some(g) = &t.gruppenspalte {
            let _ = write!(spalten, ", Gruppe aus „{g}“");
        }
        aus.push(spalten);
    }
    aus.push(format!("{} Zeichen", q.zeichen));
    aus
}

/// Anzeigename eines Formats.
pub fn format_name(kennung: &str, art: QuellenArt) -> &str {
    match kennung {
        "pdf" => "PDF",
        "docx" => "Word (DOCX)",
        "odt" => "OpenDocument (ODT)",
        "html" if art == QuellenArt::Adresse => "Webseite",
        "html" => "HTML-Datei",
        "md" => "Markdown",
        "txt" => "Text",
        "csv" => "CSV-Tabelle",
        "xlsx" | "xls" => "Excel-Tabelle",
        "ods" => "OpenDocument-Tabelle (ODS)",
        "png" => "Bild (PNG)",
        "jpg" => "Bild (JPEG)",
        "webp" => "Bild (WebP)",
        "tif" => "Bild (TIFF)",
        "gif" => "Bild (GIF)",
        "bmp" => "Bild (BMP)",
        "mp3" => "Audio (MP3)",
        "wav" => "Audio (WAV)",
        "m4a" => "Audio (M4A)",
        "aac" => "Audio (AAC)",
        "ogg" => "Audio (Ogg)",
        "flac" => "Audio (FLAC)",
        "aif" => "Audio (AIFF)",
        "mp4" => "Video (MP4)",
        "mov" => "Video (MOV)",
        "mkv" => "Video (MKV)",
        "webm" => "Video (WebM)",
        andere => andere,
    }
}

/// Aus welcher Zeit eine Quelle stammt: „veröffentlicht am 14.05.2026“, „veröffentlicht im Mai
/// 2026“, „veröffentlicht 1863“; von Hand angegeben: „datiert auf 1863 (von Hand angegeben)“.
pub(crate) fn datum_angabe(q: &Quelle) -> Option<String> {
    let d = q.datum.as_deref().and_then(crate::datum::Datum::aus_iso)?;
    Some(match (q.datum_von_hand, d.genauigkeit()) {
        (true, Genauigkeit::Tag) => format!("datiert auf den {} (von Hand angegeben)", d.lang()),
        (true, _) => format!("datiert auf {} (von Hand angegeben)", d.lang()),
        (false, Genauigkeit::Tag) => format!("veröffentlicht am {}", d.kurz()),
        (false, Genauigkeit::Monat) => format!("veröffentlicht im {}", d.lang()),
        (false, Genauigkeit::Jahr) => format!("veröffentlicht {}", d.lang()),
    })
}

/// „abgerufen am 19.12.2026“ (Ortszeit)
pub(crate) fn abgerufen(q: &Quelle) -> String {
    format!("abgerufen am {}", q.hinzugefuegt.with_timezone(&chrono::Local).format("%d.%m.%Y"))
}

/// Der Bericht als Markdown (für Blogsysteme, die Markdown annehmen, und als reiner Text): vorne
/// die Erzählung, hinten die Einzelheiten, wie im HTML-Bericht.
pub fn markdown(p: &Projekt, a: &Analyse, programm: &str) -> String {
    let e = crate::erzaehlung::erzaehlen(p, a);
    let k = &a.kennzahlen;
    let mut m = String::new();
    let _ = writeln!(m, "# {}\n\n*{}*\n\n{}\n", md(&e.kopf.titel), md(&e.kopf.ueberzeile), md(&e.kopf.grundlage));

    let nummern =
        |q: &[crate::erzaehlung::Verweis]| if q.is_empty() { String::new() } else { format!(" \\[{}\\]", q.iter().map(|v| v.nummer.to_string()).collect::<Vec<_>>().join(", ")) };
    if let Some(w) = &e.worum {
        let titel = w.ueberschrift.as_ref().map_or_else(|| w.ueberzeile.clone(), |t| format!("{}: {t}", w.ueberzeile));
        let _ = writeln!(m, "## {}\n\n**{}**{}\n", md(&titel), md(&w.einstieg.text), nummern(&w.einstieg.quellen));
        for f in &w.eckdaten {
            let _ = writeln!(m, "- {}: **{}**", md(&f.bezeichnung), md(&f.wert));
        }
        for k in &w.kapitel {
            if let Some(t) = &k.titel {
                let _ = writeln!(m, "\n### {}", md(t));
            }
            let _ = writeln!(m, "\n{}{}", md(&k.text), nummern(&k.quellen));
        }
        let _ = writeln!(m, "\n*{}*\n", md(&w.hinweis));
    }

    let b = &e.blick;
    if let Some(t) = &e.stimmung {
        let _ = writeln!(m, "## {}\n", md(t));
    }
    let _ = writeln!(m, "**{}** {}\n", md(&e.kopf.antwort), md(&e.kopf.einordnung));
    if let (Some(v), Some(z)) = (&e.kopf.vorschau_kurz, &e.kopf.kennzeichen) {
        let _ = writeln!(m, "> **{z}.** {}\n", md(v));
    }
    if e.stimmung.is_none() {
        let _ = writeln!(m, "## {}\n", md(&e.kurz.ueberschrift));
    }
    for x in &e.kurz.absaetze {
        let _ = writeln!(m, "{}\n", md(x));
    }
    for x in &b.kacheln {
        let _ = writeln!(m, "- **{}:** {} (Spanne {}, 95\u{a0}%; {})", md(&x.bezeichnung), md(&x.satz), md(&x.spanne), md(&x.gezaehlt));
    }

    for t in [&e.lob, &e.kritik].into_iter().filter(|t| !t.liste.is_empty()) {
        let _ = writeln!(m, "\n## {}\n\n{}\n", md(&t.ueberschrift), md(&t.erzaehlt));
        for x in &t.liste {
            let beleg = x.beleg.as_ref().map(|b| format!(": „{}“", md(b))).unwrap_or_default();
            let stelle = x.fundstelle.as_ref().map(|f| format!(" ({})", md(f))).unwrap_or_default();
            let _ = writeln!(m, "- **{}** ({}){beleg}{stelle}", md(&x.name), md(&x.anzahl_text));
        }
    }

    if let Some(u) = &e.uneins {
        let _ = writeln!(m, "\n## {}\n\n{}\n", md(&u.ueberschrift), md(&u.erzaehlt));
        for x in &u.liste {
            let _ = writeln!(m, "- **{}** ({})", md(&x.name), md(&x.anzahl_text));
            for (name, z) in [("Lob", &x.beleg_lob), ("Kritik", &x.beleg_kritik)] {
                if let Some(z) = z {
                    let _ = writeln!(m, "  - {name}: „{}“{}", md(&z.text), z.fundstelle.as_ref().map(|f| format!(" ({})", md(f))).unwrap_or_default());
                }
            }
        }
    }

    if !e.stimmen.liste.is_empty() {
        let _ = writeln!(m, "\n## {}\n\nWörtlich zitiert. Fett ist, worauf die Einordnung beruht.\n", md(&e.stimmen.ueberschrift));
        for x in &e.stimmen.liste {
            let stelle = x.fundstelle.as_ref().map(|f| format!(" · {}", md(f))).unwrap_or_default();
            let _ = writeln!(m, "> {}  \n> — *{}*{stelle}\n", md_markiert(&x.text, &x.belege), md(&x.bezeichnung));
        }
    }

    if let Some(w) = &e.wortwolke {
        let z = crate::wortwolke::zaehlen(a);
        let _ = writeln!(m, "\n## {}\n\nDie häufigsten Begriffe, in Klammern die Zahl der Textstellen.\n", md(&w.ueberschrift));
        use crate::wortwolke::Art;
        for (art, name) in [(Art::Thema, "Themen und Namen"), (Art::Lob, "Lobend"), (Art::Kritik, "Kritisch"), (Art::Gemischt, "Lobend und kritisch")] {
            let liste: Vec<String> = z.woerter.iter().filter(|w| w.art == art).map(|w| format!("{} ({})", md(&w.wort), w.textstellen)).collect();
            if !liste.is_empty() {
                let _ = writeln!(m, "- **{name}:** {}", liste.join(", "));
            }
        }
        let _ = writeln!(m, "\n*Gezählt: {}*", md(&z.grundlage()));
    }

    let _ = writeln!(m, "\n## {}\n\n{}\n", md(&e.quellen.ueberschrift), md(&e.quellen.lesehilfe));
    for q in &e.quellen.karten {
        let mut teile = vec![md(&q.art)];
        teile.extend(q.herkunft.iter().map(|h| md(h)));
        teile.extend(q.angaben.iter().map(|x| md(x)));
        teile.push(md(&q.zusammenfassung));
        let nummer = q.nummer.map(|n| format!("\\[{n}\\] ")).unwrap_or_default();
        let _ = writeln!(m, "- {nummer}**{}**: {}", md(&q.titel), teile.join(" · "));
        for x in &q.hinweise {
            let _ = writeln!(m, "  *{}*", md(x));
        }
    }

    // Einzelheiten.
    let _ = writeln!(m, "\n## {}\n\n{}", md(&e.weitere.ueberschrift), md(&e.weitere.lesehilfe));
    if let Some(w) = e.worum.as_ref().filter(|w| !w.je_quelle.is_empty()) {
        let _ = writeln!(m, "\n### Was jede Quelle sagt\n");
        for q in &w.je_quelle {
            let _ = writeln!(m, "- **{}**{}: {}", md(q.titel.as_deref().unwrap_or_default()), nummern(&q.quellen), md(&q.text));
        }
    }
    let en = &e.entwicklung;
    let _ = writeln!(m, "\n### {}\n", md(&en.ueberschrift));
    if let Some(t) = &en.erzaehlt {
        let _ = writeln!(m, "{}\n", md(t));
    }
    for z in &en.quellen {
        let _ = writeln!(m, "- **{}**: {}", md(&z.titel), md(&z.zusammenfassung));
    }
    if let (Some(t), Some(g)) = (&en.gruppen, &a.gruppen) {
        let _ = writeln!(m, "\n#### {}\n", md(&t.ueberschrift));
        for x in &g.je_gruppe {
            let k = &x.kennzahlen;
            let _ = writeln!(
                m,
                "- **{}**: {} Lob · {} Kritik in {}",
                md(&x.gruppe),
                anzahl(k, Klasse::Positiv),
                anzahl(k, Klasse::Negativ),
                crate::erzaehlung::textstellen(k.abschnitte)
            );
        }
    }
    if let Some(z) = &e.zeit {
        let _ = writeln!(m, "\n### {}\n\n{}\n\n*{}*", md(&z.ueberschrift), md(&z.erzaehlt), md(&z.anmerkung));
        for v in &z.vergleiche {
            let _ = writeln!(m, "\n#### {}\n", md(&v.ueberschrift));
            for x in &v.zeilen {
                let _ = writeln!(m, "- **{}**: {}", md(&x.name), md(&x.zusammenfassung));
            }
        }
    }

    let _ = writeln!(m, "\n### {}\n", md(&e.sicherheit.ueberschrift));
    for x in &e.sicherheit.punkte {
        let _ = writeln!(m, "- **{}.** {}", md(&x.titel), md(&x.text));
    }
    let _ = writeln!(m, "\n**{}**", md(&e.sicherheit.schluss));

    let er = &e.erklaerung;
    let _ = writeln!(m, "\n### {}\n\n{}\n", md(&er.ueberschrift), md(&er.einleitung));
    for (i, s) in er.schritte.iter().enumerate() {
        let _ = writeln!(m, "{}. **{}.** {}", i + 1, md(&s.titel), md(&s.text));
    }

    let _ = writeln!(m, "\n### Was die Zahlen bedeuten\n\n{}", md(&b.erzaehlt));
    if let Some(z) = &b.tacho {
        let _ = writeln!(m, "\n{} {} (Saldo {}, 95-%-Intervall {}.)", md(&z.satz), md(&z.spanne_satz), md(&z.wert), md(&z.spanne));
    }
    if !b.nebenbei.is_empty() {
        let _ = writeln!(m, "\n{}", md(&b.nebenbei.join(" ")));
    }
    let _ = writeln!(m, "\n### Genaue Anteile\n\n| Einordnung | Textstellen | Anteil | 95-%-Intervall |\n|---|---:|---:|---:|");
    for an in &k.anteile {
        let _ = writeln!(m, "| {} | {} | {} | {} |", an.klasse.anzeige(), an.anzahl, prozent(an.anteil), intervall_prozent(an.unten, an.oben));
    }
    let _ = writeln!(m, "\n{} {}", md(&ergebnissatz(k)), md(&genau_hinweis(k, crate::entscheidung::zaehlen(a))));

    let _ = writeln!(m, "\n### Methode\n");
    if let (Some(v), Some(z)) = (&e.kopf.vorschau, &e.kopf.kennzeichen) {
        let _ = writeln!(m, "> **{z}.** {}\n", md(v));
    }
    for (titel, text) in methode(p, a) {
        let _ = writeln!(m, "**{titel}:** {}\n", md(&text));
    }

    let messungen: Vec<&crate::referenz::Referenzmessung> = a.verfahren.referenz.iter().chain(a.verfahren.weitere_referenzen.iter()).collect();
    if !messungen.is_empty() {
        let _ = writeln!(m, "### Referenzmessungen\n\n| Datensatz | Rolle | Texte | Makro-F1 (95 %) | Übereinstimmung (95 %) |\n|---|---|---:|---:|---:|");
        for (i, x) in messungen.iter().enumerate() {
            let _ = writeln!(
                m,
                "| {} | {} | {} | {} | {} |",
                md(&x.datensatz),
                if i == 0 { "Hauptmessung" } else { "Vergleich" },
                x.guete.anzahl,
                f1_kurz(&x.guete),
                uebereinstimmung_kurz(&x.guete)
            );
        }
        let _ = writeln!(m, "\n**Namensnennung der Datensätze:**\n");
        for x in &messungen {
            let lizenz = lizenz_adresse(&x.lizenz).map(|u| format!(" ({u})")).unwrap_or_default();
            let _ = writeln!(m, "- {} von {}, Lizenz {}{lizenz}, {}", md(&x.datensatz), md(&x.urheber), md(&x.lizenz), x.adresse);
        }
        let _ = writeln!(m, "\n{DATENSATZ_SATZ}");
    }

    let _ =
        writeln!(m, "\n### Je Quelle\n\n| Quelle | Textstellen | Lob | neutral | gemischt | Kritik | nicht einordenbar | Saldo (95 %) |\n|---|---:|---:|---:|---:|---:|---:|---:|");
    for q in &a.je_quelle {
        let kz = &q.kennzahlen;
        let _ = writeln!(
            m,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            md(&q.titel),
            kz.abschnitte,
            anzahl(kz, Klasse::Positiv),
            anzahl(kz, Klasse::Neutral),
            anzahl(kz, Klasse::Gemischt),
            anzahl(kz, Klasse::Negativ),
            kz.nicht_beurteilbar,
            saldo_von(kz)
        );
    }
    if !a.gegenstaende.is_empty() {
        let _ = writeln!(m, "\n### Themen\n\n| Thema | Nennungen | Lob | neutral | gemischt | Kritik | Saldo (95 %) |\n|---|---:|---:|---:|---:|---:|---:|");
        for g in a.gegenstaende.iter().take(GEGENSTAENDE_MAX) {
            let _ = writeln!(m, "| {} | {} | {} | {} | {} | {} | {} |", md(&g.name), g.nennungen, g.positiv, g.neutral, g.gemischt, g.negativ, saldo_gegenstand(g));
        }
    }
    if let Some(z) = &e.zeit {
        let _ = writeln!(m, "\n### Zeitraum der Quellen\n\n{}", md(&zeitraum_satz(&z.zeitraum)));
        let teile = zeit_teile(&z.zeitraum);
        if !teile.is_empty() {
            let _ = writeln!(m, "\n| Teil | Textstellen | Lob (95 %) | Kritik (95 %) | Saldo (95 %) |\n|---|---:|---:|---:|---:|");
            for (name, k) in teile {
                let (pos, neg) = (anteil_von(k, Klasse::Positiv), anteil_von(k, Klasse::Negativ));
                let _ = writeln!(m, "| {} | {} | {} | {} | {} |", md(&name), k.bewertbar, mit_intervall(&pos), mit_intervall(&neg), saldo_von(k));
            }
        }
    }
    if let Some(z) = &a.zeitraum {
        let _ = writeln!(m, "\n### Verlauf je {}\n\n| Zeitraum | Textstellen | Lob (95 %) | Kritik (95 %) |\n|---|---:|---:|---:|", z.einheit.name());
        for p in z.punkte.iter().filter(|p| p.kennzahlen.bewertbar > 0) {
            let k = &p.kennzahlen;
            let _ =
                writeln!(m, "| {} | {} | {} | {} |", p.bezeichnung, k.bewertbar, mit_intervall(&anteil_von(k, Klasse::Positiv)), mit_intervall(&anteil_von(k, Klasse::Negativ)));
        }
        let _ = writeln!(m, "\n{}", zeit_hinweis(z));
    }
    if let Some(g) = &a.gruppen {
        let _ = writeln!(m, "\n### {}\n\n| Gruppe | Beiträge | Textstellen | Lob (95 %) | Kritik (95 %) |\n|---|---:|---:|---:|---:|", md(&gruppen_titel(g)));
        for x in &g.je_gruppe {
            let k = &x.kennzahlen;
            let _ = writeln!(
                m,
                "| {} | {} | {} | {} | {} |",
                md(&x.gruppe),
                x.beitraege,
                k.bewertbar,
                mit_intervall(&anteil_von(k, Klasse::Positiv)),
                mit_intervall(&anteil_von(k, Klasse::Negativ))
            );
        }
        let _ = writeln!(m, "\n{}", gruppen_hinweis(g));
    }

    let _ = writeln!(m, "\n### Fachbegriffe\n");
    for (titel, text) in begriffe(a) {
        let _ = writeln!(m, "**{titel}:** {}\n", md(&text));
    }

    let _ = writeln!(m, "### Prüfsummen der Quellen\n");
    for (i, q) in p.quellen.iter().enumerate() {
        let herkunft = q.herkunft.as_deref().filter(|h| *h != q.titel).map(|x| format!(" ({})", md(x))).unwrap_or_default();
        let angaben: String = quellenangaben(q).iter().map(|a| format!(", {}", md(a))).collect();
        let _ = writeln!(m, "{}. {}{}{}, SHA-256 `{}`", i + 1, md(&q.titel), herkunft, angaben, md(&q.sha256));
        for x in &q.hinweise {
            let _ = writeln!(m, "   *{}*", md(x));
        }
    }
    let _ = writeln!(m, "\n*Erstellt am {} mit {}.*", ortszeit(a, "%d.%m.%Y um %H:%M Uhr"), md(programm));
    m
}

/// Text eines Abschnitts für Markdown mit fett gesetzten Belegen (UTF-16-Lage).
fn md_markiert(text: &str, belege: &[Beleg]) -> String {
    let mut aus = String::new();
    let (mut pos, mut offen) = (0usize, None::<usize>);
    let mut stueck = String::new();
    let fertig = |stueck: &mut String, fett: bool, aus: &mut String| {
        let t = md(stueck);
        // Leerraum am Rand gehört nicht in die Auszeichnung, sonst liest Markdown sie nicht.
        if fett && !t.trim().is_empty() {
            let (vorne, rest) = t.split_at(t.len() - t.trim_start().len());
            let kern = rest.trim_end();
            let hinten = &rest[kern.len()..];
            let _ = write!(aus, "{vorne}**{kern}**{hinten}");
        } else {
            aus.push_str(&t);
        }
        stueck.clear();
    };
    for c in text.chars() {
        if offen.is_none() {
            if let Some(b) = belege.iter().find(|b| b.von == pos) {
                fertig(&mut stueck, false, &mut aus);
                offen = Some(b.bis);
            }
        }
        stueck.push(c);
        pos += c.len_utf16();
        if offen.is_some_and(|bis| pos >= bis) {
            fertig(&mut stueck, true, &mut aus);
            offen = None;
        }
    }
    fertig(&mut stueck, offen.is_some(), &mut aus);
    aus
}

/// Ergebnis eines Beitrags (einer Tabellenzeile oder einer ganzen Quelle) aus den Klassen seiner
/// Abschnitte, nach der Regel in [`TABELLEN_SATZ`].
pub fn beitrag_klasse(klassen: &[Klasse]) -> Klasse {
    let hat = |k: Klasse| klassen.contains(&k);
    if !klassen.iter().any(|k| *k != Klasse::NichtBeurteilbar) {
        Klasse::NichtBeurteilbar
    } else if hat(Klasse::Gemischt) || (hat(Klasse::Positiv) && hat(Klasse::Negativ)) {
        Klasse::Gemischt
    } else if hat(Klasse::Positiv) {
        Klasse::Positiv
    } else if hat(Klasse::Negativ) {
        Klasse::Negativ
    } else {
        Klasse::Neutral
    }
}

/// Ein Feld für CSV: in Anführungszeichen, wenn nötig, und gegen Formeln geschützt (ein Feld, das
/// mit `=`, `+`, `-`, `@` oder einem Tabulator beginnt, bekommt ein vorangestelltes `'`).
fn csv_feld(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
    if s.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// Längster Text einer ganzen Quelle im CSV-Export (Zeichen).
const CSV_TEXT_MAX: usize = 1000;

/// „Ergebnis je Beitrag“ als CSV (UTF-8 mit BOM, Semikolon, für Tabellenprogramme): eine Zeile je
/// Tabellenzeile, bei anderen Quellen eine je Quelle.
pub fn ergebnis_csv(p: &Projekt, a: &Analyse) -> String {
    let mut c = String::from("\u{feff}Quelle;Zeile;Datum;Gruppe;Ergebnis;Textstellen;Lob;neutral;Kritik;gemischt;nicht einordenbar;Text;Kennzeichnung\r\n");
    let stand = kennzeichen(&a.verfahren).unwrap_or_default();
    let mut zeile_schreiben = |quelle: &str, nr: Option<usize>, datum: Option<&str>, gruppe: Option<&str>, klassen: &[Klasse], text: &str| {
        let z = |k: Klasse| klassen.iter().filter(|x| **x == k).count().to_string();
        let felder = [
            csv_feld(quelle),
            nr.map(|n| n.to_string()).unwrap_or_default(),
            datum.unwrap_or("").to_string(),
            csv_feld(gruppe.unwrap_or("")),
            beitrag_klasse(klassen).anzeige().to_string(),
            klassen.len().to_string(),
            z(Klasse::Positiv),
            z(Klasse::Neutral),
            z(Klasse::Negativ),
            z(Klasse::Gemischt),
            z(Klasse::NichtBeurteilbar),
            csv_feld(text),
            stand.to_string(),
        ];
        c.push_str(&felder.join(";"));
        c.push_str("\r\n");
    };
    let mut je_quelle: std::collections::HashMap<&str, Vec<&Abschnitt>> = std::collections::HashMap::new();
    for x in &a.abschnitte {
        je_quelle.entry(x.quelle_id.as_str()).or_default().push(x);
    }
    for q in &p.quellen {
        let teile = je_quelle.remove(q.id.as_str()).unwrap_or_default();
        if q.zeilen.is_empty() {
            let klassen: Vec<Klasse> = teile.iter().map(|x| x.klasse).collect();
            let mut text: String = q.text.chars().take(CSV_TEXT_MAX).collect();
            if q.zeichen > CSV_TEXT_MAX {
                text.push_str(" …");
            }
            zeile_schreiben(&q.titel, None, q.datum.as_deref(), None, &klassen, &text);
            continue;
        }
        let mut je_zeile: std::collections::HashMap<usize, Vec<Klasse>> = std::collections::HashMap::new();
        for x in &teile {
            if let Some(nr) = x.zeile {
                je_zeile.entry(nr).or_default().push(x.klasse);
            }
        }
        for (i, z) in q.zeilen.iter().enumerate() {
            let bis = q.zeilen.get(i + 1).map_or(q.text.len(), |n| n.von);
            let text = q.text.get(z.von..bis).unwrap_or("").trim();
            let klassen = je_zeile.remove(&z.nr).unwrap_or_default();
            zeile_schreiben(&q.titel, Some(z.nr), z.datum.as_deref(), z.gruppe.as_deref(), &klassen, text);
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verfahren::DemoWortliste;

    /// Die App zeigt den Bericht wörtlich wie den Export, nur ohne eigene Schriften und Seitenrahmen.
    #[test]
    fn fassung_fuer_die_app() {
        let (p, a) = tabellenprojekt();
        let app = html_fuer_app(&p, &a);
        assert!(app.starts_with("<style>") && app.trim_end().ends_with("</main>"));
        assert!(!app.contains("<script") && !app.contains("@font-face") && app.contains("@container bericht"));
        let rumpf = &app[app.find("<main").unwrap()..];
        assert!(html(&p, &a, "Sentimental").contains(rumpf.trim_end().trim_end_matches("</main>")), "Export und App zeigen denselben Inhalt");
    }

    fn tabellenprojekt() -> (Projekt, Analyse) {
        use crate::modell::{NeueZeile, TabellenInfo};
        let mut p = Projekt::neu("Umfrage Mensa").unwrap();
        let info = TabellenInfo { blatt: Some("Antworten".into()), textspalte: "Antwort".into(), datumsspalte: Some("Datum".into()), gruppenspalte: Some("Standort".into()) };
        let mut zeilen = Vec::new();
        for i in 0..40 {
            let text = match i % 4 {
                0 => "Das Essen war hervorragend.",
                1 => "Leider kalt und teuer.",
                2 => "=Formel; mit \"Zitat\"",
                _ => "Gut, aber zu laut. Schlecht organisiert.",
            };
            zeilen.push(NeueZeile { nr: i + 2, text: text.into(), datum: Some(format!("2026-11-{:02}", 1 + i / 2)), gruppe: Some(["Nord", "Süd"][i % 2].into()) });
        }
        let q = p.tabelle_hinzufuegen(QuellenArt::Datei, "mensa.xlsx", Some("mensa.xlsx".into()), info, zeilen).unwrap();
        q.format = Some("xlsx".into());
        let a = crate::analysieren(&p, &DemoWortliste);
        (p, a)
    }

    #[test]
    fn beitraege_nach_regel() {
        use Klasse::*;
        assert_eq!(beitrag_klasse(&[]), NichtBeurteilbar);
        assert_eq!(beitrag_klasse(&[NichtBeurteilbar]), NichtBeurteilbar);
        assert_eq!(beitrag_klasse(&[Positiv, Neutral, NichtBeurteilbar]), Positiv);
        assert_eq!(beitrag_klasse(&[Negativ, Neutral]), Negativ);
        assert_eq!(beitrag_klasse(&[Positiv, Negativ]), Gemischt);
        assert_eq!(beitrag_klasse(&[Neutral, Gemischt]), Gemischt);
        assert_eq!(beitrag_klasse(&[Neutral, NichtBeurteilbar]), Neutral);
    }

    #[test]
    fn csv_je_tabellenzeile() {
        let (mut p, _) = tabellenprojekt();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Notiz", "Sehr gut.", None).unwrap();
        let a = crate::analysieren(&p, &DemoWortliste);
        let c = ergebnis_csv(&p, &a);
        assert!(c.starts_with("\u{feff}Quelle;Zeile;Datum;Gruppe;Ergebnis;"));
        let zeilen: Vec<&str> = c.trim_end().split("\r\n").collect();
        assert_eq!(zeilen.len(), 1 + 40 + 1);
        assert!(zeilen[1].starts_with("mensa.xlsx;2;2026-11-01;Nord;Lob;1;1;0;0;0;0;Das Essen war hervorragend.;"), "{}", zeilen[1]);
        assert!(zeilen[2].starts_with("mensa.xlsx;3;2026-11-01;Süd;Kritik;"), "{}", zeilen[2]);
        assert!(zeilen[3].contains(r#";"'=Formel; mit ""Zitat""";"#), "{}", zeilen[3]);
        assert!(zeilen[4].contains(";gemischt;2;0;0;1;1;0;"), "{}", zeilen[4]);
        assert!(zeilen[41].starts_with("Notiz;;;;Lob;1;"), "{}", zeilen[41]);
        assert!(zeilen[41].ends_with(";Vorschau"), "{}", zeilen[41]);
    }

    #[test]
    fn bericht_mit_zeit_und_gruppen() {
        let (p, a) = tabellenprojekt();
        let z = a.zeitraum.as_ref().unwrap();
        assert!(z.punkte.len() >= 2);
        let h = html(&p, &a, "Sentimental 0.3.0");
        // Verlauf, Gruppen und Tabellen stehen in Boxen unter „Einzelheiten“.
        assert!(h.contains("<summary><h3>Aus welcher Zeit die Quellen stammen</h3>") && h.contains(r#"class="zeitbild""#));
        assert!(h.contains("<h4>Zeitraum der Quellen</h4>") && h.contains("<h4>Verlauf je ") && h.matches("<h4>Nach „Standort“</h4>").count() == 2);
        assert!(h.find("<h2>Einzelheiten</h2>") < h.find(r#"class="zeitbild""#));
        assert!(h.contains("Blatt „Antworten“ · 40 Zeilen · Text aus „Antwort“, Datum aus „Datum“, Gruppe aus „Standort“"), "{h}");
        assert!(h.contains("Excel-Tabelle"));
        assert!(h.contains(TABELLEN_SATZ) && h.contains("ISO 8601"));
        assert!(!h.contains("<script"));
        let m = markdown(&p, &a, "Sentimental 0.3.0");
        assert!(m.contains("### Verlauf je ") && m.contains("### Nach „Standort“"));
        assert!(m.contains("| Nord | 20 |"), "{m}");
    }

    #[test]
    fn lange_quellen_werden_gebuendelt() {
        let mut p = Projekt::neu("Lang").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Lang", &"Gut.\n".repeat(1000), None).unwrap();
        let a = crate::analysieren(&p, &DemoWortliste);
        let teile: Vec<&Abschnitt> = a.abschnitte.iter().collect();
        let f = verlauf_felder(&teile);
        assert_eq!(f.len(), VERLAUF_FELDER);
        assert_eq!(f.iter().map(Vec::len).sum::<usize>(), 1000);
        assert!(html(&p, &a, "x").contains("fasst ein Feld mehrere"));
        assert_eq!(beschriftung(3), vec![(0, "middle"), (1, "middle"), (2, "middle")]);
        assert_eq!(beschriftung(10), vec![(0, "start"), (5, "middle"), (9, "end")]);
    }

    #[test]
    fn abschriften_und_scans_im_bericht() {
        use crate::modell::{Erkennung, Zeitmarke};
        let mut p = Projekt::neu("Hotel").unwrap();
        let q = p.quelle_hinzufuegen(QuellenArt::Datei, "interview.mp3", "Guten Tag.\nDas Frühstück war hervorragend und lecker.", None).unwrap();
        q.format = Some("mp3".into());
        q.zeitmarken = vec![Zeitmarke { von: 0, sekunde: 0.0 }, Zeitmarke { von: 11, sekunde: 65.4 }];
        q.erkennung = Some(Erkennung { art: Erkennungsart::Abschrift, verfahren: "whisper.cpp, Modell „Whisper Small“".into() });
        let a = crate::analysieren(&p, &DemoWortliste);
        assert_eq!(fundstelle(&p, &a.abschnitte[1]).as_deref(), Some("interview.mp3, bei 1:05"));
        // Mehrere Quellen: jedes Zitat nennt seine Quelle, Tabellen auch die Zeile.
        let mut p2 = p.clone();
        p2.quelle_hinzufuegen(QuellenArt::Eingabe, "Notiz", "Der Service war freundlich.", None).unwrap();
        let a2 = crate::analysieren(&p2, &DemoWortliste);
        let notiz = a2.abschnitte.iter().find(|x| x.text.contains("Service")).unwrap();
        assert_eq!(fundstelle(&p2, notiz).as_deref(), Some("Notiz"));
        assert_eq!(fundstelle(&p, &Abschnitt { zeit: None, zeile: Some(7), ..a.abschnitte[1].clone() }).as_deref(), Some("interview.mp3, Zeile 7"));
        let m = methode(&p, &a);
        assert!(m.iter().any(|(t, x)| *t == "Abschrift" && x.contains("auf dem eigenen Rechner abgeschrieben") && x.contains("nicht unterschieden")));
        assert!(!m.iter().any(|(t, _)| *t == "Texterkennung"));
        assert!(html(&p, &a, "x").contains("<cite>interview.mp3, bei 1:05</cite>"));
        assert!(crate::typst::bericht(&p, &a, "x").contains(r"interview\.mp3\, bei 1\:05"));
        assert!(markdown(&p, &a, "x").contains("Audio (MP3)"));
        let q = p.quelle_hinzufuegen(QuellenArt::Datei, "a.png", "Ein Schild.", None).unwrap();
        q.erkennung = Some(Erkennung { art: Erkennungsart::Texterkennung, verfahren: "Tesseract 5.5.5".into() });
        assert!(methode(&p, &a).iter().any(|(t, _)| *t == "Texterkennung"));
        for text in alle_formate(&p, &a) {
            assert!(!text.contains("Whisper") && !text.contains("whisper") && !text.contains("Tesseract"), "kein Bericht nennt die Programme");
        }
        assert_eq!((zeitangabe(3723.4), zeitangabe(59.6), zeitangabe(-1.0)), ("1:02:03".into(), "1:00".into(), "0:00".into()));
    }

    fn beispiel() -> (Projekt, Analyse) {
        let mut p = Projekt::neu("Café <Rundschau>").unwrap();
        p.quelle_hinzufuegen(
            QuellenArt::Eingabe,
            "Gast & Co",
            "Der Kuchen war hervorragend und lecker. Der Kaffee war leider kalt.\nWir kamen um zehn an.",
            Some("notiz.txt".into()),
        )
        .unwrap();
        let a = crate::analysieren(&p, &DemoWortliste);
        (p, a)
    }

    #[test]
    fn html_ist_vollstaendig_und_maskiert() {
        let (p, a) = beispiel();
        let h = html(&p, &a, "Sentimental 0.1.0");
        assert!(h.starts_with("<!doctype html>") && h.ends_with("</html>"));
        assert!(h.contains("Café &lt;Rundschau&gt;") && !h.contains("<Rundschau>"));
        assert!(h.contains("Gast &amp; Co"));
        assert!(h.contains("Vorschau."), "Demo wird als nicht belastbar gekennzeichnet");
        assert!(h.contains("95-%-Intervall"));
        assert!(h.contains(&p.quellen[0].sha256));
        assert!(h.contains(r#"<mark class="pos">hervorragend</mark>"#), "{h}");
        assert!(!h.contains("<script"), "keine Skripte im Bericht");
        assert!(!h.contains("http://") && !h.contains("https://"), "keine externen Dateien");
        assert!(h.contains(r#"<svg class="tacho""#) && h.contains(r#"<p class="saldo">Lob und Kritik kommen etwa gleich oft vor.</p>"#));
        assert!(!h.contains(r#"<svg class="wortwolke""#), "kein Begriff in zwei Textstellen: keine Wolke");
        // Schrift eingebettet, dunkler Modus, Reihenfolge der goldenen Regel.
        assert!(h.contains("@font-face{font-family:\"Open Sans\";font-style:normal;font-weight:800") && h.contains("prefers-color-scheme:dark"));
        let stelle = |x: &str| h.find(x).unwrap_or_else(|| panic!("{x} fehlt"));
        assert!(stelle("<h2>Kurz gesagt</h2>") < stelle(r#"<div class="kacheln">"#));
        assert!(stelle(r#"<div class="kacheln">"#) < stelle("<h2>Stimmen aus den Texten</h2>"));
        assert!(stelle("<h2>Stimmen aus den Texten</h2>") < stelle("<h2>Quellen</h2>"));
        assert!(stelle("<h2>Quellen</h2>") < stelle("<h2>Einzelheiten</h2>"));
        // Alles Weitere steht in Boxen, die beim Öffnen des Berichts zu sind.
        let hinten = &h[stelle("<h2>Einzelheiten</h2>")..];
        for titel in
            ["Wie sicher ist das?", "Kurz erklärt: Was ist eine Sentimentanalyse?", "Genaue Zahlen", "Methode und gemessene Güte", "Fachbegriffe", "Prüfsummen der Quellen"]
        {
            assert!(hinten.contains(&format!("<summary><h3>{titel}</h3>")), "{titel}");
        }
        assert!(!h.contains("<details open") && h.matches("<details").count() == h.matches("</details>").count());
        assert!(!h.contains("Worum es geht"), "ohne Zusammenfassung beginnt der Bericht mit der Antwort");
        // Wortwolke mit Legende, dunklen Farben und Tabelle.
        let mut p2 = Projekt::neu("Kuchen").unwrap();
        p2.quelle_hinzufuegen(QuellenArt::Eingabe, "Notiz", "Der Kuchen war lecker.\nDer Kuchen war wieder lecker.\nDer Kuchen war lecker.", None).unwrap();
        let a2 = crate::analysieren(&p2, &DemoWortliste);
        let h = html(&p2, &a2, "x");
        assert!(h.contains(r#"<svg class="wortwolke""#) && h.contains("<h2>Worüber und wie geschrieben wird</h2>"));
        assert!(h.contains(r##"<rect class="ww-lob" fill="#13805e""##) && h.contains(">lobend</li>"));
        assert!(h.contains(&format!("@media (prefers-color-scheme:dark){{{}", crate::wortwolke::DUNKEL_CSS)));
        // Hell und Dunkel zum Wählen, mit derselben Wolke.
        assert!(h.contains(r#"<label for="ww-hell">Hell</label><label for="ww-dunkel">Dunkel</label>"#));
        assert!(h.contains("#ww-dunkel:checked~.buehne .wortwolke .ww-lob{fill:#2bb58b}"));
        assert!(h.contains("#ww-hell:checked~.buehne .wortwolke .ww-lob{fill:#13805e}"));
        assert!(h.contains(r#"<td>Kuchen</td><td>Thema</td><td class="zahl">3</td><td class="zahl">3</td>"#), "Wortwolke auch als Tabelle");
        assert!(h.contains(r#"<td>lecker</td><td>lobend</td>"#));
        let m = markdown(&p2, &a2, "x");
        assert!(m.contains("- **Themen und Namen:** Kuchen (3)") && m.contains("- **Lobend:** lecker (3)"), "{m}");
    }

    #[test]
    fn pruefung_von_hand_steht_im_bericht() {
        let (mut p, a) = beispiel();
        assert!(!markdown(&p, &a, "x").contains("Prüfung von Hand"));
        p.pruefen("Der Kuchen war hervorragend und lecker.", Klasse::Positiv);
        p.pruefen("Wir kamen um zehn an.", Klasse::Neutral);
        let v = vorschau(&p, &a).unwrap();
        assert!(v.contains("Von Hand geprüft: 2 von 2 Textstellen stimmen überein (") && v.contains("95-%-Intervall 34–"), "{v}");
        for text in [markdown(&p, &a, "x"), html(&p, &a, "x"), crate::typst::bericht(&p, &a, "x")] {
            assert!(text.contains("Prüfung von Hand"), "{text}");
            assert!(text.contains("Weniger als 30 Prüfungen"));
        }
        // Verfahren mit genannten Gegenständen beschreiben das in der Methode.
        let mut b = a.clone();
        b.verfahren.gegenstaende_genannt = true;
        assert!(methode(&p, &b).iter().any(|(t, x)| *t == "Themen" && x.contains("als „Person“")));
    }

    #[test]
    fn strittige_abschnitte_stehen_im_hinweis() {
        let k = crate::statistik::kennzahlen([Klasse::Positiv, Klasse::NichtBeurteilbar, Klasse::NichtBeurteilbar]);
        assert_eq!(genau_hinweis(&k, Default::default()), "2 Textstellen ließen sich nicht einordnen und zählen in den Anteilen nicht mit. Mit weniger als 30 eingeordneten Textstellen schwanken die Anteile stark; die Intervalle zeigen, wie stark.");
        let z = crate::entscheidung::Zaehlung { strittig: 1, du: 2, beispiele: 1 };
        let h = genau_hinweis(&k, z);
        assert!(h.contains("nicht mit. Bei 1 davon kamen die beiden Modelle zu keinem gemeinsamen Urteil (strittig). Wo die Modelle uneinig blieben, wurde nachträglich entschieden: 2 Textstellen von Hand, 1 mit Beispielen aus dem Training."), "{h}");
    }

    #[test]
    fn gemessene_guete_steht_in_der_methode() {
        let (p, a) = beispiel();
        assert!(!methode(&p, &a).iter().any(|(t, _)| *t == "Gemessene Güte"));
        let mut b = a.clone();
        let k = &crate::sprachmodell::KATALOG;
        b.verfahren = crate::sorgfalt::verfahren_info((k[0].name, k[0].sha256), (k[1].name, k[1].sha256));
        // Der Sorgfaltsmodus ist gemessen, verfehlt das Ziel aber knapp: „Vorläufig“ ganz oben.
        assert!(b.verfahren.vorlaeufig && !b.verfahren.belastbar);
        assert_eq!(kennzeichen(&b.verfahren), Some("Vorläufig"));
        assert!(vorschau(&p, &b).is_some());
        let (_, satz) = methode(&p, &b).into_iter().find(|(t, _)| *t == "Gemessene Güte").unwrap();
        assert!(satz.contains("PotTS (Konsens)") && satz.contains("Lizenz MIT") && satz.contains("Abdeckung"), "{satz}");
        for text in [markdown(&p, &b, "x"), html(&p, &b, "x"), crate::typst::bericht(&p, &b, "x")] {
            assert!(text.contains("Gemessene Güte") && text.contains("Konsens"), "{text}");
            assert!(text.contains("Vorläufig.") && !text.contains("**Vorschau.**") && !text.contains("<strong>Vorschau.</strong>") && !text.contains("*Vorschau.*"), "{text}");
        }
        assert!(ergebnis_csv(&p, &b).contains(";Vorläufig\r\n"));
    }

    /// Derselbe Bericht in jedem Format, das die App speichert.
    fn alle_formate(p: &Projekt, a: &Analyse) -> Vec<String> {
        let mut alle = vec![html(p, a, "x"), html_fuer_app(p, a), markdown(p, a, "x"), ergebnis_csv(p, a), crate::typst::bericht(p, a, "x"), crate::typst::kurzfassung(p, a, "x")];
        alle.extend(crate::typst::bilder(p, a, "x").into_iter().map(|b| b.quelltext));
        alle
    }

    /// Welche Modelle gerechnet haben, sind Angaben zum System: Sie stehen in keinem Bericht,
    /// auch nicht bei Analysen aus früheren Fassungen.
    #[test]
    fn kein_bericht_nennt_ein_modell() {
        let (p, a) = beispiel();
        let k = &crate::sprachmodell::KATALOG;
        let mut verfahren = vec![crate::sorgfalt::verfahren_info((k[0].name, k[0].sha256), (k[1].name, k[1].sha256))];
        verfahren.extend(k.iter().map(|m| crate::sprachmodell::verfahren_info(m.name, m.sha256)));
        for v in verfahren {
            let b = Analyse { verfahren: v, ..a.clone() };
            for text in alle_formate(&p, &b) {
                for name in ["Gemma", "Qwen", "Ministral", "Mistral", "llama.cpp", "Q4_K", k[0].sha256, k[1].sha256] {
                    assert!(!text.contains(name), "{}: „{name}“ steht im Bericht", b.verfahren.kennung);
                }
            }
        }
    }

    #[test]
    fn worum_es_geht_steht_am_anfang() {
        use crate::zusammenfassung::{Eckdatum, Kapitel, Quellenkern, Satz, Zusammenfassung};
        let mut p = Projekt::neu("Derby").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Spielbericht", "Rheinau gewann 3:2. Das Spiel war hervorragend.", None).unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Stimmen <Kurve>", "Der Torwart war leider schlecht.", None).unwrap();
        let a = crate::analysieren(&p, &DemoWortliste);
        let ohne = html(&p, &a, "x");
        assert!(!ohne.contains("Worum es geht") && ohne.contains("<h2>Kurz gesagt</h2>"));
        let (eins, zwei) = (p.quellen[0].id.clone(), p.quellen[1].id.clone());
        let satz = |text: &str, q: &[&String]| Satz { text: text.into(), quellen: q.iter().map(|x| x.to_string()).collect() };
        p.zusammenfassung = Some(Zusammenfassung {
            fassung: crate::zusammenfassung::FASSUNG.into(),
            ueberschrift: "Rheinau dreht das Derby".into(),
            einstieg: vec![satz("Rheinau gewann 3:2.", &[&eins])],
            eckdaten: vec![Eckdatum { was: "Endstand".into(), wert: "3:2".into(), quellen: vec![eins.clone()] }],
            kapitel: vec![Kapitel { titel: "Ärger um den Torwart".into(), saetze: vec![satz("Die Kurve ist <unzufrieden>.", &[&zwei, &eins])] }],
            quellen: vec![Quellenkern { quelle_id: zwei.clone(), text: "Kritik am Torwart.".into() }],
            auszug: false,
            gegengelesen: true,
            pruefsummen: a.pruefsummen.clone(),
        });
        let h = html(&p, &a, "x");
        let stelle = |x: &str| h.find(x).unwrap_or_else(|| panic!("{x} fehlt"));
        assert!(stelle("<h1>Derby</h1>") < stelle(r#"<h2 data-inhalt="Worum es geht">Rheinau dreht das Derby</h2>"#));
        assert!(stelle("Rheinau dreht das Derby") < stelle("<h2>Und wie wird darüber geschrieben?</h2>"));
        assert!(stelle("<h2>Und wie wird darüber geschrieben?</h2>") < stelle(r#"class="antwort""#));
        assert!(h.contains("&lt;unzufrieden&gt;") && !h.contains("<unzufrieden>"));
        // Die Nummern verweisen auf die Karten der Quellen und stehen in ihrer Reihenfolge.
        assert!(
            h.contains(r##"<a class="qn" href="#quelle-1" title="Quelle 1: Spielbericht">1</a><a class="qn" href="#quelle-2" title="Quelle 2: Stimmen &lt;Kurve&gt;">2</a>"##),
            "{h}"
        );
        assert!(h.contains(r#"id="quelle-1""#) && h.contains(r#"id="quelle-2""#));
        assert!(h.contains("<summary><h3>Was jede Quelle sagt</h3>") && !h.contains("Kurz gesagt"));
        for text in [markdown(&p, &a, "x"), crate::typst::bericht(&p, &a, "x"), crate::typst::kurzfassung(&p, &a, "x")] {
            assert!(text.contains("Rheinau dreht das Derby") && text.contains("Ärger um den Torwart") && text.contains("Endstand"), "{text}");
        }
        assert!(methode(&p, &a).iter().any(|(t, x)| *t == "Worum es geht" && x.contains("ein zweites Sprachmodell")));
        // Vor der Analyse zeigt die App schon die Zusammenfassung, ohne Verweise auf spätere Teile.
        let vorab = vorab_fuer_app(&p).unwrap();
        assert!(vorab.contains("Rheinau dreht das Derby") && vorab.contains("Kritik am Torwart.") && !vorab.contains("#quelle-") && !vorab.contains("kleinen Zahlen"));
        assert!(!p.zusammenfassung_noetig());
        // Geänderte Quellen: Die alte Zusammenfassung passt nicht mehr und fehlt im Bericht.
        let mut b = a.clone();
        b.pruefsummen[0].1 = "anders".into();
        assert!(!html(&p, &b, "x").contains("Rheinau dreht das Derby"));
    }

    #[test]
    fn markdown_und_ergebnissatz() {
        let (p, a) = beispiel();
        let m = markdown(&p, &a, "Sentimental 0.1.0");
        assert!(m.starts_with("# Café &lt;Rundschau&gt;"));
        assert!(m.contains("| Lob | 1 | 33\u{a0}% |"), "{m}");
        assert!(m.contains("(notiz.txt)"));
        assert_eq!(
            ergebnissatz(&a.kennzahlen),
            "Von 3 eingeordneten Textstellen sind 33 % Lob, 33 % Kritik, 33 % neutral und 0 % gemischt. Der Stimmungssaldo (Lob minus Kritik) liegt bei 0,00 (95-%-Intervall \u{2212}0,64 bis +0,64).".replace(" %", "\u{a0}%")
        );
    }

    #[test]
    fn quellen_aus_dem_netz_mit_angaben() {
        let mut p = Projekt::neu("Presse").unwrap();
        let q = p.quelle_hinzufuegen(QuellenArt::Adresse, "Neue Bibliothek", "Der Lesesaal ist gut.", Some("https://example.org/a?x=1&y=\"2\"".into())).unwrap();
        q.format = Some("html".into());
        q.datum = Some("2026-11-28".into());
        q.hinweise = vec!["2 versteckte Textstellen der Seite wurden nicht übernommen.".into()];
        let d = p.quelle_hinzufuegen(QuellenArt::Datei, "Bericht", "Die Automaten sind schlecht.", Some("bericht.pdf".into())).unwrap();
        d.format = Some("pdf".into());
        let a = crate::analysieren(&p, &DemoWortliste);
        let h = html(&p, &a, "Sentimental 0.2.0");
        assert!(h.contains(r#"<a href="https://example.org/a?x=1&amp;y=&quot;2&quot;">"#), "{h}");
        assert!(h.contains("Webseite · veröffentlicht am 28.11.2026 · abgerufen am "));
        assert!(h.contains("bericht.pdf · PDF · 28 Zeichen"));
        assert!(h.contains("2 versteckte Textstellen") && h.contains("§ 44b UrhG"));
        let m = markdown(&p, &a, "Sentimental 0.2.0");
        assert!(m.contains("(bericht.pdf), PDF, 28 Zeichen"));
        assert!(m.contains("   *2 versteckte Textstellen") && m.contains("§ 44b UrhG"));
        // Ohne Quellen aus dem Netz kein Satz dazu.
        let (p2, a2) = beispiel();
        assert!(!html(&p2, &a2, "x").contains("§ 44b"));
    }

    #[test]
    fn markierung_nach_utf16_lage() {
        let b = vec![Beleg { von: 3, bis: 7, wort: "gut".into(), richtung: Klasse::Positiv, verneint: false, gegenstand: None }];
        assert_eq!(markiert("😀 gut <ok>", &b), r#"😀 <mark class="pos">gut </mark>&lt;ok&gt;"#);
        assert_eq!(saldo_text(-0.0001), "0,00");
        assert_eq!(saldo_text(-0.25), "\u{2212}0,25");
        assert_eq!(md("<img src=x onerror=a()> | *fett* \n#1"), "&lt;img src=x onerror=a()&gt; \\| \\*fett\\*  \\#1");
    }
}
