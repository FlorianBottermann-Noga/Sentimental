//! Abruf von Webseiten und Dateien aus dem Netz, mit Prüfung des Nutzungsvorbehalts.
//!
//! Vor jedem Abruf (auch nach jeder Weiterleitung) wird geprüft, ob sich der Anbieter die
//! automatische Textanalyse vorbehalten hat (§ 44b Abs. 3 UrhG):
//!
//! 1. `robots.txt` der Seite (für unsere Kennung oder für alle Programme),
//! 2. `/.well-known/tdmrep.json` (TDMRep),
//! 3. Angaben im Kopf der Antwort (`tdm-reservation`, `X-Robots-Tag: noai`),
//! 4. Meta-Angaben in der Seite selbst (`tdm-reservation`, `robots: noai`).
//!
//! Gibt es einen Vorbehalt, wird nichts übernommen. Die Anfragen tragen keine persönlichen Daten.
//!
//! Wer eine Adresse aus dem eigenen Netz eingibt, bekommt sie. Eine Seite aus dem offenen Netz
//! darf dagegen nicht dorthin führen, weder mit einer Weiterleitung noch über einen Servernamen,
//! der auf eine private Adresse zeigt ([`Aufloeser`]).
//!
//! Einzige Ausnahme von dieser Prüfung: Modelldateien aus dem Katalog der App
//! ([`modell_laden`]) und die Frage nach ihrer neuesten Fassung ([`modell_fassung`]). Sie sind
//! kein Text zur Analyse, sondern Programmteile unter freier Lizenz; dafür kommen sie nur von
//! [`MODELL_HERKUNFT`], nur aus dem Repository des Herstellers oder der Entwickler von llama.cpp
//! und whisper.cpp (siehe `AGENTS.md`), nur in der erwarteten Größe und nur mit der erwarteten
//! Prüfsumme.

use crate::erkennung::{Erkenner, OhneErkennung};
use crate::robots::{self, Robots, Tdm};
use crate::{fehler, format_bestimmen, protokoll, Eingelesen, Fehler, Format};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use ureq::http::{Response, Uri};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use ureq::Body;
use url::Url;

/// Größte Antwort, die übernommen wird.
pub const ABRUF_MAX_BYTES: u64 = 20 * 1024 * 1024;
/// Größte Audio- oder Videodatei, die übernommen wird.
pub const MEDIEN_ABRUF_MAX_BYTES: u64 = 256 * 1024 * 1024;
/// Höchstens so viele Weiterleitungen nacheinander.
const WEITERLEITUNGEN_MAX: usize = 5;
/// Benutzerkennung der Anfragen: Programm und Fassung, sonst nichts.
pub const BENUTZERKENNUNG: &str = concat!("Sentimental/", env!("CARGO_PKG_VERSION"), " (lokale Textanalyse; beachtet robots.txt und TDMRep)");

/// Ergebnis eines Abrufs. Es gibt ihn nur, wenn kein Nutzungsvorbehalt gefunden wurde.
#[derive(Clone, Debug)]
pub struct Abruf {
    /// Endgültige Adresse nach Weiterleitungen.
    pub adresse: String,
    pub format: Format,
    pub eingelesen: Eingelesen,
    /// Die abgerufenen Originaldaten zum Aufbewahren.
    pub daten: Vec<u8>,
    /// Zeichensatz laut Antwort des Servers, zum erneuten Lesen mit [`crate::html_mit_auswahl`].
    pub zeichensatz: Option<String>,
}

/// Meldung, wenn der Nutzer das Holen abbricht.
pub const ABGEBROCHEN: &str = "Abgebrochen.";
const EIGENES_NETZ: &str = "Die Seite leitet auf ein Gerät im eigenen Netz um. Aus Sicherheitsgründen wird sie nicht abgerufen.";

/// Löst Servernamen auf und hält private Adressen heraus, sobald ein Abruf im offenen Netz war.
/// Ein Name, der auf den Router oder dieses Gerät zeigt, sieht sonst aus wie jeder andere.
///
/// Mit Proxy löst dieser die Namen auf; dann greifen nur die Prüfungen der Adresse selbst.
struct Aufloeser {
    system: Box<dyn Resolver>,
    ist_privat: Box<dyn Fn(&SocketAddr) -> bool + Send + Sync>,
    /// Server und Port des Proxys (er darf im eigenen Netz stehen).
    proxy: Option<(String, u16)>,
    /// War in diesem Abruf schon ein Ziel im offenen Netz?
    oeffentlich: Arc<AtomicBool>,
}

impl std::fmt::Debug for Aufloeser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Aufloeser")
    }
}

impl Resolver for Aufloeser {
    fn resolve(&self, uri: &Uri, config: &ureq::config::Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let adressen = self.system.resolve(uri, config, timeout)?;
        if self.proxy.as_ref().is_some_and(|(server, port)| uri.host() == Some(server) && uri.port_u16().unwrap_or(*port) == *port) {
            return Ok(adressen);
        }
        let mut offen = self.empty();
        for a in adressen.iter().filter(|a| !(self.ist_privat)(a)) {
            offen.push(*a);
        }
        if !offen.is_empty() {
            self.oeffentlich.store(true, Ordering::SeqCst);
            Ok(offen)
        } else if self.oeffentlich.load(Ordering::SeqCst) {
            Err(ureq::Error::Other(Box::new(fehler(EIGENES_NETZ))))
        } else {
            Ok(adressen)
        }
    }
}

/// Was der Abruf von `robots.txt` oder `tdmrep.json` ergab.
enum Beidatei {
    Inhalt(Vec<u8>),
    /// Der Server sagt klar, dass es sie nicht gibt (4xx außer 429).
    Fehlt,
    /// Mehr als fünf Weiterleitungen.
    Verlaufen,
    /// Alles andere: Ein Vorbehalt lässt sich nicht ausschließen.
    Unklar,
}

/// Abrufer mit Zwischenspeicher für `robots.txt` und `tdmrep.json` je Herkunft.
pub struct Netz {
    agent: ureq::Agent,
    /// Siehe [`Aufloeser::oeffentlich`].
    oeffentlich: Arc<AtomicBool>,
    abbrechen: Arc<AtomicBool>,
    robots: HashMap<String, Robots>,
    tdm: HashMap<String, Option<String>>,
}

impl Default for Netz {
    fn default() -> Self {
        Netz::neu()
    }
}

impl Netz {
    /// Abrufer mit den Proxy-Einstellungen der Umgebung und den Zertifikaten des Systems.
    pub fn neu() -> Netz {
        Netz::mit_proxy(ureq::Proxy::try_from_env())
    }

    /// Bricht das Holen ab, sobald die Flagge gesetzt ist, auch mitten im Download.
    pub fn mit_abbruch(mut self, abbrechen: Arc<AtomicBool>) -> Netz {
        self.abbrechen = abbrechen;
        self
    }

    fn mit_proxy(proxy: Option<ureq::Proxy>) -> Netz {
        Netz::mit_aufloeser(proxy, Box::<DefaultResolver>::default(), Box::new(|a| ip_privat(a.ip())))
    }

    fn mit_aufloeser(proxy: Option<ureq::Proxy>, system: Box<dyn Resolver>, ist_privat: Box<dyn Fn(&SocketAddr) -> bool + Send + Sync>) -> Netz {
        let oeffentlich = Arc::<AtomicBool>::default();
        let aufloeser = Aufloeser { system, ist_privat, proxy: proxy.as_ref().map(|p| (p.host().to_string(), p.port())), oeffentlich: oeffentlich.clone() };
        let config = ureq::Agent::config_builder()
            .proxy(proxy)
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(BENUTZERKENNUNG)
            // Kein Gesamtlimit: Aufnahmen bis 256 MB brauchen bei langsamer Leitung Minuten. Dafür
            // gilt ein Server als hängend, wenn er 30 Sekunden lang nichts schickt.
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_secs(15 * 60)))
            .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
            .build();
        let agent = ureq::Agent::with_parts(config, DefaultConnector::default(), aufloeser);
        Netz { agent, oeffentlich, abbrechen: Arc::default(), robots: HashMap::new(), tdm: HashMap::new() }
    }

    /// Ruft eine Adresse ab und liest den Inhalt (Webseite, PDF, Word, ODT oder Text), ohne
    /// Texterkennung und Abschrift.
    pub fn abrufen(&mut self, adresse: &str) -> Result<Abruf, Fehler> {
        self.abrufen_mit(adresse, &OhneErkennung)
    }

    /// Ruft eine Adresse ab und liest den Inhalt; Bilder, gescannte PDF-Seiten, Audio und Video
    /// gehen an den `erkenner`.
    pub fn abrufen_mit(&mut self, adresse: &str, erkenner: &dyn Erkenner) -> Result<Abruf, Fehler> {
        let mut url = adresse_pruefen(adresse)?;
        self.oeffentlich.store(false, Ordering::SeqCst);
        for _ in 0..=WEITERLEITUNGEN_MAX {
            self.vorbehalt_vorab(&url)?;
            let mut antwort = self.holen(&url).map_err(netzfehler)?;
            let status = antwort.status().as_u16();
            if (300..400).contains(&status) {
                url = weiterleitungsziel(&url, &antwort)?;
                continue;
            }
            if status >= 400 {
                return Err(statusfehler(status));
            }
            if let Some(grund) = vorbehalt_im_kopf(&antwort) {
                return Err(vorbehalt(&grund));
            }
            let medientyp = antwort.body().mime_type().map(str::to_ascii_lowercase);
            let zeichensatz = antwort.body().charset().map(str::to_string);
            let medien = medientyp.as_deref().is_some_and(|t| t.starts_with("audio/") || t.starts_with("video/"));
            let grenze = if medien { MEDIEN_ABRUF_MAX_BYTES } else { ABRUF_MAX_BYTES };
            let daten = self.rumpf(&mut antwort, grenze).map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => fehler(format!("Der Inhalt ist zu groß (höchstens {} MB).", grenze / 1024 / 1024)),
                e => netzfehler(e),
            })?;
            let format = format_erkennen(&daten, medientyp.as_deref(), &url)?;
            let eingelesen = if format == Format::Html {
                let (e, vorbehalt_seite) = crate::html_lesen(&daten, zeichensatz.as_deref(), None)?;
                if let Some(grund) = vorbehalt_seite {
                    return Err(vorbehalt(&grund));
                }
                // Im Lesemodus lassen sich auch ausgeblendete Absätze wieder einblenden.
                if e.absaetze.is_empty() {
                    crate::leer_pruefen(format, e)?
                } else {
                    e
                }
            } else if format.ist_tabelle() {
                // Tabellen liest die App erst, wenn die Spalten gewählt sind.
                Eingelesen::default()
            } else {
                crate::lesen(format, &daten, zeichensatz.as_deref(), erkenner)?
            };
            return Ok(Abruf { adresse: url.to_string(), format, eingelesen, daten, zeichensatz });
        }
        Err(fehler(format!("Die Seite leitet mehr als {WEITERLEITUNGEN_MAX}-mal weiter. Bitte die endgültige Adresse direkt eingeben.")))
    }

    /// Prüft `robots.txt` und `tdmrep.json`, bevor die Adresse selbst abgerufen wird.
    fn vorbehalt_vorab(&mut self, url: &Url) -> Result<(), Fehler> {
        let herkunft = url.origin().ascii_serialization();
        let pfad = match url.query() {
            Some(q) => format!("{}?{q}", url.path()),
            None => url.path().to_string(),
        };
        if !self.robots.contains_key(&herkunft) {
            let r = self.robots_laden(url)?;
            self.robots.insert(herkunft.clone(), r);
        }
        let r = &self.robots[&herkunft];
        if r.unerreichbar() {
            return Err(fehler(
                "Die robots.txt der Seite ist gerade nicht abrufbar (Fehler beim Server). Ohne sie lässt sich ein Nutzungsvorbehalt nicht ausschließen; bitte später erneut versuchen.",
            ));
        }
        if !r.erlaubt(&pfad) {
            return Err(vorbehalt("Die robots.txt der Seite untersagt Programmen den Abruf dieser Adresse."));
        }
        if !self.tdm.contains_key(&herkunft) {
            let t = self.tdm_laden(url)?;
            self.tdm.insert(herkunft.clone(), t);
        }
        if let Some(inhalt) = &self.tdm[&herkunft] {
            if let Tdm::Vorbehalten { richtlinie } = robots::tdmrep(inhalt, &pfad) {
                let zusatz = richtlinie.map(|r| format!(" Lizenzbedingungen des Anbieters: {r}")).unwrap_or_default();
                return Err(vorbehalt(&format!("Die Seite erklärt in ihrer tdmrep.json einen Nutzungsvorbehalt für Text- und Data-Mining.{zusatz}")));
            }
        }
        Ok(())
    }

    /// Lädt `robots.txt` nach RFC 9309: 2xx auswerten, 4xx erlaubt alles, 429 und 5xx sperren.
    fn robots_laden(&self, url: &Url) -> Result<Robots, Fehler> {
        Ok(match self.beidatei(url, "/robots.txt", 4 * 1024 * 1024)?.map_err(netzfehler)? {
            Beidatei::Inhalt(d) => Robots::lesen(&String::from_utf8_lossy(&d)),
            // Mehr als fünf Weiterleitungen: wie „nicht vorhanden“ (RFC 9309, 2.3.1.2).
            Beidatei::Fehlt | Beidatei::Verlaufen => Robots::alles_erlaubt(),
            Beidatei::Unklar => Robots::nicht_erreichbar(),
        })
    }

    /// Lädt `/.well-known/tdmrep.json`: Weiterleitungen folgen, 4xx heißt „keine Angabe“. Kommt
    /// etwas anderes zurück oder ist die Datei gerade nicht erreichbar (429, 5xx,
    /// Zeitüberschreitung), wird nichts abgerufen: Ein Vorbehalt ließe sich dann nicht ausschließen.
    fn tdm_laden(&self, url: &Url) -> Result<Option<String>, Fehler> {
        let nicht_erreichbar =
            || fehler("Die tdmrep.json der Seite ist gerade nicht abrufbar. Ohne sie lässt sich ein Nutzungsvorbehalt nicht ausschließen; bitte später erneut versuchen.");
        match self.beidatei(url, "/.well-known/tdmrep.json", 1024 * 1024)? {
            Ok(Beidatei::Inhalt(d)) => Ok(Some(String::from_utf8_lossy(&d).trim_start_matches('\u{feff}').to_string())),
            Ok(Beidatei::Fehlt) => Ok(None),
            Ok(Beidatei::Verlaufen | Beidatei::Unklar) => Err(nicht_erreichbar()),
            Err(e @ ureq::Error::Other(_)) => Err(netzfehler(e)),
            Err(_) => Err(nicht_erreichbar()),
        }
    }

    /// Ruft eine Datei mit festem Namen auf dem Server der Seite ab und folgt Weiterleitungen
    /// unter denselben Bedingungen wie bei der Seite selbst.
    fn beidatei(&self, url: &Url, pfad: &str, grenze: u64) -> Result<Result<Beidatei, ureq::Error>, Fehler> {
        let mut ziel = url.join(pfad).map_err(|_| fehler("Ungültige Adresse."))?;
        // Leitet nur diese Datei ins offene Netz, bleibt die Seite im eigenen Netz erlaubt.
        let mut seite_oeffentlich = None;
        let mut r = Ok(Beidatei::Verlaufen);
        for _ in 0..=WEITERLEITUNGEN_MAX {
            let antwort = self.holen(&ziel);
            let oeffentlich = *seite_oeffentlich.get_or_insert_with(|| self.oeffentlich.load(Ordering::SeqCst));
            let mut antwort = match antwort {
                Ok(a) => a,
                Err(e) => {
                    r = Err(e);
                    break;
                }
            };
            match antwort.status().as_u16() {
                200..=299 => {
                    r = match self.rumpf(&mut antwort, grenze) {
                        Err(e @ ureq::Error::Other(_)) => Err(e),
                        Err(_) => Ok(Beidatei::Unklar),
                        Ok(d) => Ok(Beidatei::Inhalt(d)),
                    };
                    break;
                }
                300..=399 if kopf(&antwort, "location").is_some() => {
                    let neu = weiterleitungsziel(&ziel, &antwort);
                    if neu.is_err() {
                        self.oeffentlich.store(oeffentlich, Ordering::SeqCst);
                    }
                    ziel = neu?;
                }
                status => {
                    r = Ok(if (400..500).contains(&status) && status != 429 { Beidatei::Fehlt } else { Beidatei::Unklar });
                    break;
                }
            }
        }
        if let Some(o) = seite_oeffentlich {
            self.oeffentlich.store(o, Ordering::SeqCst);
        }
        Ok(r)
    }

    fn abbruch_pruefen(&self) -> Result<(), ureq::Error> {
        if self.abbrechen.load(Ordering::SeqCst) {
            return Err(ureq::Error::Other(Box::new(fehler(ABGEBROCHEN))));
        }
        Ok(())
    }

    fn holen(&self, url: &Url) -> Result<Response<Body>, ureq::Error> {
        self.abbruch_pruefen()?;
        let a = self.agent.get(url.as_str()).call()?;
        self.abbruch_pruefen()?;
        Ok(a)
    }

    /// Liest den Inhalt einer Antwort bis `grenze` Bytes und achtet dabei auf den Abbruch.
    fn rumpf(&self, antwort: &mut Response<Body>, grenze: u64) -> Result<Vec<u8>, ureq::Error> {
        let mut leser = antwort.body_mut().with_config().limit(grenze).reader();
        let mut daten = Vec::new();
        let mut puffer = vec![0u8; 64 * 1024];
        loop {
            self.abbruch_pruefen()?;
            match leser.read(&mut puffer).map_err(ureq::Error::from)? {
                0 => return Ok(daten),
                n => daten.extend_from_slice(&puffer[..n]),
            }
        }
    }
}

/// Das Ziel einer Weiterleitung: nur `http(s)`, nicht von `https` auf `http` und nicht aus dem
/// offenen Netz ins eigene.
fn weiterleitungsziel(von: &Url, antwort: &Response<Body>) -> Result<Url, Fehler> {
    let status = antwort.status().as_u16();
    let ziel = kopf(antwort, "location").ok_or_else(|| fehler(format!("Die Seite leitet weiter, nennt aber kein Ziel (Status {status}).")))?;
    let neu = von.join(&ziel).map_err(|_| fehler("Die Seite leitet auf eine ungültige Adresse weiter."))?;
    let neu = adresse_pruefen(neu.as_str())?;
    if von.scheme() == "https" && neu.scheme() == "http" {
        return Err(fehler("Die Seite leitet auf eine unverschlüsselte Adresse (http://) um. Aus Sicherheitsgründen wird sie nicht abgerufen."));
    }
    if im_eigenen_netz(&neu) && !im_eigenen_netz(von) {
        return Err(fehler(EIGENES_NETZ));
    }
    Ok(neu)
}

/// Prüft und vervollständigt eine eingegebene Adresse.
pub fn adresse_pruefen(adresse: &str) -> Result<Url, Fehler> {
    let a = adresse.trim();
    if a.is_empty() {
        return Err(fehler("Bitte eine Adresse eingeben."));
    }
    let mit_schema = if a.contains("://") { a.to_string() } else { format!("https://{a}") };
    let mut url = Url::parse(&mit_schema).map_err(|_| fehler("Das ist keine gültige Internetadresse."))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(fehler("Nur Adressen mit http:// oder https:// können abgerufen werden."));
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(fehler("Die Adresse nennt keinen Server."));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(fehler("Adressen mit Zugangsdaten werden aus Sicherheitsgründen nicht abgerufen."));
    }
    url.set_fragment(None);
    Ok(url)
}

fn kopf(antwort: &Response<Body>, name: &str) -> Option<String> {
    let werte: Vec<&str> = antwort.headers().get_all(name).iter().filter_map(|v| v.to_str().ok()).collect();
    (!werte.is_empty()).then(|| werte.join(", "))
}

/// Vorbehalt in den Kopfzeilen der Antwort.
fn vorbehalt_im_kopf(antwort: &Response<Body>) -> Option<String> {
    if kopf(antwort, "tdm-reservation").is_some_and(|v| v.split(',').any(|t| t.trim() == "1")) {
        return Some("Der Server meldet einen Nutzungsvorbehalt für Text- und Data-Mining (TDMRep-Angabe in der Antwort).".into());
    }
    let robots = kopf(antwort, "x-robots-tag").unwrap_or_default().to_ascii_lowercase();
    if robots.split([',', ' ', ':', ';']).any(|w| matches!(w.trim(), "noai" | "notdm" | "noml")) {
        return Some("Der Server untersagt die automatische Auswertung (X-Robots-Tag „noai“).".into());
    }
    None
}

fn vorbehalt(grund: &str) -> Fehler {
    fehler(format!(
        "Nicht übernommen: {grund} Damit hat sich der Anbieter die automatische Textanalyse vorbehalten (§ 44b UrhG). Mit seiner Erlaubnis lässt sich der Text von Hand einfügen."
    ))
}

/// Format aus Inhalt, Medientyp und Endung der Adresse.
fn format_erkennen(daten: &[u8], medientyp: Option<&str>, url: &Url) -> Result<Format, Fehler> {
    let endung = url.path_segments().and_then(|mut s| s.next_back()).and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_string()).unwrap_or_default();
    let hinweis = medientyp.and_then(Format::aus_medientyp).or_else(|| Format::aus_endung(&endung));
    // HTML, das als Text ausgeliefert wird, trotzdem als HTML lesen: sonst fehlten die Prüfung der
    // Meta-Angaben auf einen Nutzungsvorbehalt und das Entfernen versteckten Texts.
    let hinweis = match hinweis {
        None | Some(Format::Text) if sieht_aus_wie_html(daten) => Some(Format::Html),
        h => h,
    };
    format_bestimmen(daten, hinweis).ok_or_else(|| {
        let typ = medientyp.unwrap_or("unbekannt");
        let name = format!("Inhalt der Adresse ({typ})");
        crate::nicht_unterstuetzt(&name, &endung)
    })
}

/// Lesbarer Name für eine Adresse: der letzte Teil des Pfads ohne Abfrage und Anker, dekodiert
/// (`Umfrage%202026.csv?dl=1` → `Umfrage 2026.csv`), sonst der Server.
pub fn name_aus_adresse(adresse: &str) -> Option<String> {
    let url = Url::parse(adresse.trim()).ok()?;
    let teil = url.path_segments().and_then(|mut s| s.rfind(|t| !t.is_empty())).map(prozent_dekodieren).filter(|t| !t.trim().is_empty());
    teil.or_else(|| url.host_str().map(str::to_string))
}

fn prozent_dekodieren(s: &str) -> String {
    let b = s.as_bytes();
    let mut aus = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                aus.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, _, _) => {
                aus.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&aus).into_owned()
}

/// Zeigt die Adresse, so wie sie dasteht, auf diesen Rechner oder ins eigene Netz? Namen, die
/// erst beim Auflösen dorthin führen, erkennt der [`Aufloeser`].
fn im_eigenen_netz(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Ipv4(ip)) => ip_privat(ip.into()),
        Some(url::Host::Ipv6(ip)) => ip_privat(ip.into()),
        Some(url::Host::Domain(d)) => {
            let d = d.to_ascii_lowercase();
            let d = d.trim_end_matches('.');
            d == "localhost" || [".localhost", ".local", ".internal", ".home.arpa"].iter().any(|e| d.ends_with(e))
        }
        None => false,
    }
}

/// Gehört die IP-Adresse zu diesem Rechner, zum eigenen Netz oder zu einem nicht öffentlichen
/// Bereich?
fn ip_privat(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_broadcast() || ip.is_multicast()
                || a == 0
                // Vom Netzanbieter geteilt (RFC 6598), auch von VPN-Diensten genutzt.
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(ip) => {
            let s = ip.segments();
            ip.is_loopback() || ip.is_unspecified() || ip.is_multicast()
                // Eindeutig lokal, verbindungslokal, standortlokal (veraltet), lokales NAT64.
                || (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfe80 || (s[0] & 0xffc0) == 0xfec0
                || s[..3] == [0x64, 0xff9b, 1]
                || eingebettete_v4(ip).is_some_and(|v4| ip_privat(v4.into()))
        }
    }
}

/// Die IPv4-Adresse, zu der eine IPv6-Adresse führt: `::ffff:a.b.c.d`, `::a.b.c.d`, NAT64
/// (`64:ff9b::/96`) und 6to4 (`2002::/16`).
fn eingebettete_v4(ip: Ipv6Addr) -> Option<Ipv4Addr> {
    let s = ip.segments();
    let v4 = |h: u16, l: u16| Ipv4Addr::from((u32::from(h) << 16) | u32::from(l));
    match s {
        [0, 0, 0, 0, 0, 0 | 0xffff, h, l] | [0x64, 0xff9b, 0, 0, 0, 0, h, l] | [0x2002, h, l, ..] => Some(v4(h, l)),
        _ => None,
    }
}

fn sieht_aus_wie_html(daten: &[u8]) -> bool {
    let anfang = String::from_utf8_lossy(&daten[..daten.len().min(512)]).trim_start_matches('\u{feff}').trim_start().to_ascii_lowercase();
    anfang.starts_with("<!doctype html") || anfang.starts_with("<html")
}

/// Anfang aus `Content-Range: bytes 100-199/1000`.
fn range_start(kopf: &str) -> Option<u64> {
    let rest = kopf.trim().strip_prefix("bytes")?.trim_start();
    rest.split('-').next()?.trim().parse().ok()
}

fn statusfehler(status: u16) -> Fehler {
    fehler(match status {
        401 | 403 => format!("Der Server verweigert den Zugriff (Status {status}). Seiten hinter einer Anmeldung oder Bezahlschranke lassen sich nicht abrufen; den Text bitte kopieren und einfügen."),
        404 | 410 => format!("Unter dieser Adresse gibt es nichts (Status {status}). Bitte die Adresse prüfen."),
        429 => "Der Server meldet zu viele Anfragen (Status 429). Bitte später erneut versuchen.".into(),
        500..=599 => format!("Der Server hat einen Fehler gemeldet (Status {status}). Bitte später erneut versuchen."),
        _ => format!("Der Server hat die Anfrage nicht beantwortet (Status {status})."),
    })
}

/// Meldung für den Nutzer; die Einzelheiten stehen im Protokoll.
fn netzfehler(e: ureq::Error) -> Fehler {
    let e = match e {
        // Eigene Meldungen (Abbruch, eigenes Netz).
        ureq::Error::Other(x) => match x.downcast::<Fehler>() {
            Ok(f) => return *f,
            Err(x) => ureq::Error::Other(x),
        },
        e => e,
    };
    fehlerart_festhalten("Abruf", &e);
    fehler(match e {
        ureq::Error::HostNotFound => "Der Server wurde nicht gefunden. Bitte Adresse und Internetverbindung prüfen.".to_string(),
        ureq::Error::ConnectionFailed => "Keine Verbindung zum Server. Bitte Internetverbindung prüfen.".to_string(),
        ureq::Error::Timeout(_) => "Der Server antwortet nicht rechtzeitig. Bitte später erneut versuchen.".to_string(),
        ureq::Error::BodyExceedsLimit(_) => format!("Der Inhalt ist zu groß (höchstens {} MB).", ABRUF_MAX_BYTES / 1024 / 1024),
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) | ureq::Error::Pem(_) => {
            "Die sichere Verbindung ist fehlgeschlagen (Zertifikat ungültig oder nicht vertrauenswürdig).".to_string()
        }
        ureq::Error::InvalidProxyUrl | ureq::Error::ConnectProxyFailed(_) => {
            "Der Proxy-Server dieses Rechners lehnt die Verbindung ab. Bitte die Netzwerkeinstellungen prüfen.".to_string()
        }
        ureq::Error::Io(_) => "Die Verbindung zum Server ist abgebrochen. Bitte später erneut versuchen.".to_string(),
        _ => "Der Server antwortet anders als erwartet; der Abruf ist fehlgeschlagen.".to_string(),
    })
}

/// Trägt einen Netzfehler ohne Adresse ins Protokoll ein.
fn fehlerart_festhalten(wobei: &str, e: &ureq::Error) {
    let art = match e {
        ureq::Error::BadUri(_) => "ungültige Adresse".to_string(),
        ureq::Error::RequireHttpsOnly(_) => "nur https erlaubt".to_string(),
        e => e.to_string(),
    };
    protokoll::eintragen(&format!("{wobei}: {art}"));
}

/// Eine Modelldatei aus dem Katalog der App: feste Adresse, Größe und Prüfsumme (SHA-256).
#[derive(Clone, Copy, Debug)]
pub struct Modelldatei<'a> {
    pub adresse: &'a str,
    pub bytes: u64,
    pub sha256: &'a str,
}

/// Modelldateien kommen nur von hier (Weiterleitungen zum Download-Server des Anbieters folgen).
pub const MODELL_HERKUNFT: &str = "https://huggingface.co/";

/// Lädt eine Modelldatei nach `ziel`. Geschrieben wird erst in `<ziel>.teil`; ein früher
/// abgebrochener Teil wird fortgesetzt. Umbenannt wird nur bei passender Größe und Prüfsumme.
/// `fortschritt(geladen)` nennt die Bytes bisher; `false` bricht ab (der Teil bleibt liegen).
pub fn modell_laden(m: Modelldatei<'_>, ziel: &Path, fortschritt: &mut dyn FnMut(u64) -> bool) -> Result<(), Fehler> {
    if !m.adresse.starts_with(MODELL_HERKUNFT) {
        return Err(fehler("Modelle werden nur aus dem Katalog der App geladen."));
    }
    laden(&ladeagent(ureq::Proxy::try_from_env()), m, ziel, fortschritt)
}

/// Die neueste Fassung einer Modelldatei in dem Repository, aus dem die App sie lädt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modellfassung {
    /// Commit, aus dem die Datei stammt.
    pub fassung: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Fragt bei Hugging Face nach der neuesten Fassung der Datei `datei` im Repository `repo`
/// (`Anbieter/Name`). `None`, wenn es die Datei dort nicht mehr gibt. Die Prüfsumme kommt aus
/// demselben Repository; geladen wird danach mit [`modell_laden`] aus genau diesem Commit.
pub fn modell_fassung(repo: &str, datei: &str) -> Result<Option<Modellfassung>, Fehler> {
    fassung_abfragen(&ladeagent(ureq::Proxy::try_from_env()), MODELL_HERKUNFT, repo, datei)
}

fn name_gueltig(name: &str) -> bool {
    !name.is_empty() && name.len() <= 96 && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

fn fassung_abfragen(agent: &ureq::Agent, basis: &str, repo: &str, datei: &str) -> Result<Option<Modellfassung>, Fehler> {
    let teile: Vec<&str> = repo.split('/').collect();
    if teile.len() != 2 || !teile.iter().all(|t| name_gueltig(t)) || !name_gueltig(datei) {
        return Err(fehler("Ungültiger Modellname im Katalog."));
    }
    let adresse = format!("{basis}api/models/{repo}/revision/main?blobs=true");
    let mut a = agent.get(&adresse).call().map_err(netzfehler)?;
    let status = a.status().as_u16();
    if status != 200 {
        return Err(statusfehler(status));
    }
    let text = a.body_mut().with_config().limit(4 * 1024 * 1024).read_to_string().map_err(|e| {
        fehlerart_festhalten("Frage nach der neuesten Fassung", &e);
        fehler("Die Antwort von Hugging Face kam unvollständig an; bitte später erneut prüfen.")
    })?;
    let wert: serde_json::Value = serde_json::from_str(&text).map_err(|_| fehler("Hugging Face antwortet unerwartet; bitte später erneut prüfen."))?;
    let commit = wert["sha"].as_str().filter(|c| c.len() == 40 && c.chars().all(|z| z.is_ascii_hexdigit())).ok_or_else(|| fehler("Hugging Face nennt keine gültige Fassung."))?;
    let Some(eintrag) = wert["siblings"].as_array().into_iter().flatten().find(|e| e["rfilename"] == datei) else {
        return Ok(None);
    };
    let sha = eintrag["lfs"]["sha256"]
        .as_str()
        .filter(|h| h.len() == 64 && h.chars().all(|z| z.is_ascii_hexdigit()))
        .ok_or_else(|| fehler("Für die Datei ist keine Prüfsumme veröffentlicht; sie wird nicht geladen."))?;
    let bytes = eintrag["lfs"]["size"].as_u64().or_else(|| eintrag["size"].as_u64()).ok_or_else(|| fehler("Hugging Face nennt keine Dateigröße."))?;
    Ok(Some(Modellfassung { fassung: commit.to_ascii_lowercase(), sha256: sha.to_ascii_lowercase(), bytes }))
}

/// Abrufer für große Dateien: keine Gesamtfrist, aber höchstens eine Minute ohne Daten.
fn ladeagent(proxy: Option<ureq::Proxy>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(proxy)
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent(BENUTZERKENNUNG)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .build()
        .into()
}

/// Wo ein angefangener Download von [`modell_laden`] liegt.
pub fn teil_pfad(ziel: &Path) -> PathBuf {
    let mut t = ziel.as_os_str().to_owned();
    t.push(".teil");
    PathBuf::from(t)
}

fn laden(agent: &ureq::Agent, m: Modelldatei<'_>, ziel: &Path, fortschritt: &mut dyn FnMut(u64) -> bool) -> Result<(), Fehler> {
    let ein_aus = |e: std::io::Error| fehler(format!("Die Modelldatei lässt sich nicht speichern ({e})."));
    let teil = teil_pfad(ziel);
    // Vorhandenen Teil einlesen, um daran anzuknüpfen.
    let mut summe = Sha256::new();
    let mut geladen: u64 = 0;
    if let Ok(mut f) = std::fs::File::open(&teil) {
        geladen = std::io::copy(&mut f, &mut summe).map_err(ein_aus)?;
        if geladen > m.bytes {
            summe = Sha256::new();
            geladen = 0;
        }
    }
    if geladen < m.bytes {
        let mut url = Url::parse(m.adresse).map_err(|_| fehler("Ungültige Adresse im Katalog."))?;
        let mut weiterleitungen = 0;
        let mut antwort = loop {
            let mut anfrage = agent.get(url.as_str());
            if geladen > 0 {
                anfrage = anfrage.header("Range", format!("bytes={geladen}-"));
            }
            let a = anfrage.call().map_err(netzfehler)?;
            let status = a.status().as_u16();
            if (300..400).contains(&status) && weiterleitungen < WEITERLEITUNGEN_MAX {
                weiterleitungen += 1;
                let ziel = kopf(&a, "location").ok_or_else(|| fehler("Der Server leitet weiter, nennt aber kein Ziel."))?;
                let neu = url.join(&ziel).map_err(|_| fehler("Der Server leitet auf eine ungültige Adresse weiter."))?;
                if url.scheme() == "https" && neu.scheme() != "https" {
                    return Err(fehler("Der Server leitet auf eine unsichere Adresse weiter; der Download wurde nicht begonnen."));
                }
                url = neu;
                continue;
            }
            match status {
                206 => {
                    // Setzt der Server an einer anderen Stelle fort als erbeten, würde die Datei
                    // still verfälscht: dann einmal ohne Range von vorn.
                    let start = kopf(&a, "content-range").and_then(|k| range_start(&k));
                    if start == Some(geladen) {
                        break a;
                    }
                    if geladen == 0 {
                        return Err(fehler("Der Server liefert die Datei nicht vollständig aus. Bitte später erneut laden."));
                    }
                    summe = Sha256::new();
                    geladen = 0;
                    continue;
                }
                200 => {
                    // Der Server setzt nicht fort: von vorn.
                    summe = Sha256::new();
                    geladen = 0;
                    break a;
                }
                _ => return Err(statusfehler(status)),
            }
        };
        let mut datei = std::fs::OpenOptions::new().create(true).write(true).append(geladen > 0).truncate(geladen == 0).open(&teil).map_err(ein_aus)?;
        let mut leser = antwort.body_mut().with_config().limit(m.bytes - geladen + 1).reader();
        let mut puffer = vec![0u8; 1 << 20];
        loop {
            let n = leser.read(&mut puffer).map_err(|e| {
                fehlerart_festhalten("Download", &ureq::Error::from(e));
                fehler("Der Download ist unterbrochen. Erneut laden setzt fort.")
            })?;
            if n == 0 {
                break;
            }
            datei.write_all(&puffer[..n]).map_err(ein_aus)?;
            summe.update(&puffer[..n]);
            geladen += n as u64;
            if geladen > m.bytes {
                drop(datei);
                let _ = std::fs::remove_file(&teil);
                return Err(fehler("Die Datei ist größer als im Katalog angegeben; sie wurde verworfen."));
            }
            if !fortschritt(geladen) {
                datei.flush().map_err(ein_aus)?;
                return Err(fehler("Download abgebrochen."));
            }
        }
        datei.flush().map_err(ein_aus)?;
    }
    if geladen != m.bytes {
        return Err(fehler("Der Download ist unvollständig. Erneut laden setzt fort."));
    }
    if hex::encode(summe.finalize()) != m.sha256 {
        let _ = std::fs::remove_file(&teil);
        return Err(fehler("Die Prüfsumme der Modelldatei stimmt nicht; die Datei wurde verworfen. Bitte erneut laden."));
    }
    // Erst auf die Platte, dann umbenennen: Nach einem Stromausfall läge sonst eine Datei mit dem
    // richtigen Namen und der richtigen Größe da, deren Ende fehlt.
    std::fs::OpenOptions::new().write(true).open(&teil).and_then(|f| f.sync_all()).map_err(ein_aus)?;
    std::fs::rename(&teil, ziel).map_err(ein_aus)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};

    /// Kleiner HTTP-Server für Tests: feste Antworten je Pfad, sonst 404.
    fn server(antworten: Vec<(&'static str, Vec<u8>)>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let basis = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for strom in l.incoming() {
                let Ok(mut s) = strom else { continue };
                let mut leser = BufReader::new(s.try_clone().unwrap());
                let mut zeile = String::new();
                if leser.read_line(&mut zeile).is_err() {
                    continue;
                }
                let pfad = zeile.split_whitespace().nth(1).unwrap_or("/").to_string();
                loop {
                    let mut k = String::new();
                    if leser.read_line(&mut k).unwrap_or(0) == 0 || k == "\r\n" {
                        break;
                    }
                }
                let a = antworten.iter().find(|(p, _)| *p == pfad).map(|(_, a)| a.clone()).unwrap_or_else(|| antwort(404, "text/plain", "", b"nicht da"));
                let _ = s.write_all(&a);
            }
        });
        basis
    }

    #[test]
    fn modelldatei_mit_pruefsumme_und_fortsetzen() {
        let inhalt: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let sha = hex::encode(Sha256::digest(&inhalt));
        let basis =
            server(vec![("/modell.gguf", antwort(200, "application/octet-stream", "", &inhalt)), ("/weiter", antwort(302, "text/plain", "Location: /modell.gguf\r\n", b""))]);
        let d = tempfile::tempdir().unwrap();
        let ziel = d.path().join("modell.gguf");
        let agent = ladeagent(None);
        let adresse = format!("{basis}/weiter");
        let m = Modelldatei { adresse: &adresse, bytes: inhalt.len() as u64, sha256: &sha };
        // Abbruch nach dem ersten Stück: Der Teil bleibt, das Ziel fehlt.
        let e = laden(&agent, m, &ziel, &mut |_| false).unwrap_err();
        assert!(e.0.contains("abgebrochen"), "{e:?}");
        assert!(teil_pfad(&ziel).exists() && !ziel.exists());
        // Erneut: Der Server setzt nicht fort (200), also von vorn; am Ende stimmt alles.
        let mut zuletzt = 0;
        laden(&agent, m, &ziel, &mut |n| {
            zuletzt = n;
            true
        })
        .unwrap();
        assert_eq!(std::fs::read(&ziel).unwrap(), inhalt);
        assert_eq!(zuletzt, inhalt.len() as u64);
        assert!(!teil_pfad(&ziel).exists());
        // Falsche Prüfsumme: verworfen.
        let ziel2 = d.path().join("falsch.gguf");
        let e = laden(&agent, Modelldatei { sha256: &"0".repeat(64), ..m }, &ziel2, &mut |_| true).unwrap_err();
        assert!(e.0.contains("Prüfsumme"), "{e:?}");
        assert!(!ziel2.exists() && !teil_pfad(&ziel2).exists());
        // Falsche Größe: verworfen.
        let e = laden(&agent, Modelldatei { bytes: 1000, ..m }, &d.path().join("klein.gguf"), &mut |_| true).unwrap_err();
        assert!(e.0.contains("größer"), "{e:?}");
        // Nur aus dem Katalog.
        assert!(modell_laden(m, &ziel, &mut |_| true).is_err());
    }

    #[test]
    fn neueste_fassung_aus_dem_hersteller_repository() {
        let c = "a".repeat(40);
        let s = "b".repeat(64);
        let json = format!(
            r#"{{"sha":"{c}","siblings":[{{"rfilename":"README.md","size":10}},{{"rfilename":"m.gguf","size":123,"lfs":{{"sha256":"{s}","size":123}}}},{{"rfilename":"ohne.gguf","size":5}}]}}"#
        );
        let basis = server(vec![("/api/models/hersteller/modell/revision/main?blobs=true", antwort(200, "application/json", "", json.as_bytes()))]);
        let basis = format!("{basis}/");
        let agent = ladeagent(None);
        let f = fassung_abfragen(&agent, &basis, "hersteller/modell", "m.gguf").unwrap().unwrap();
        assert_eq!(f, Modellfassung { fassung: c.clone(), sha256: s, bytes: 123 });
        // Datei gibt es nicht mehr: keine Fassung, kein Fehler.
        assert_eq!(fassung_abfragen(&agent, &basis, "hersteller/modell", "weg.gguf").unwrap(), None);
        // Ohne veröffentlichte Prüfsumme wird nichts geladen.
        assert!(fassung_abfragen(&agent, &basis, "hersteller/modell", "ohne.gguf").unwrap_err().0.contains("Prüfsumme"));
        // Ungültige Namen gehen gar nicht erst ins Netz.
        for (repo, datei) in [("a/../b", "m.gguf"), ("nur-einer", "m.gguf"), ("a/b", "../m.gguf"), ("a/b?x=1", "m.gguf"), ("a/b", "")] {
            assert!(fassung_abfragen(&agent, &basis, repo, datei).unwrap_err().0.contains("Ungültiger"), "{repo} {datei}");
        }
        // Unbekanntes Repository: Fehler mit Status.
        assert!(fassung_abfragen(&agent, &basis, "anderer/modell", "m.gguf").is_err());
    }

    fn antwort(status: u16, typ: &str, kopfzeilen: &str, rumpf: &[u8]) -> Vec<u8> {
        let mut a = format!("HTTP/1.1 {status} X\r\nContent-Type: {typ}\r\nContent-Length: {}\r\nConnection: close\r\n{kopfzeilen}\r\n", rumpf.len()).into_bytes();
        a.extend_from_slice(rumpf);
        a
    }

    fn html(rumpf: &str) -> Vec<u8> {
        antwort(200, "text/html; charset=utf-8", "", rumpf.as_bytes())
    }

    const ARTIKEL: &str = "<html><head><title>Lesesaal</title></head><body><nav>Menü</nav><article><h1>Lesesaal</h1><p>Der neue Lesesaal ist hell, ruhig und sehr gelungen. Die Stühle sind bequem, die Lampen blenden nicht, und das WLAN ist schnell genug für alle.</p><p>Nur die Garderobe ist zu klein.</p></article></body></html>";

    fn netz() -> Netz {
        Netz::mit_proxy(None)
    }

    #[test]
    fn artikel_abrufen() {
        let b = server(vec![("/robots.txt", antwort(200, "text/plain", "", b"User-agent: *\nDisallow: /intern\n")), ("/artikel", html(ARTIKEL))]);
        let a = netz().abrufen(&format!("{b}/artikel#oben")).unwrap();
        assert_eq!(a.format, Format::Html);
        assert_eq!(a.adresse, format!("{b}/artikel"));
        assert_eq!(a.eingelesen.titel.as_deref(), Some("Lesesaal"));
        assert!(a.eingelesen.text.starts_with("Lesesaal\nDer neue Lesesaal ist hell"));
        assert!(a.eingelesen.text.ends_with("Nur die Garderobe ist zu klein."));
        assert!(a.eingelesen.hinweise.is_empty(), "{:?}", a.eingelesen.hinweise);
        assert_eq!(a.daten, ARTIKEL.as_bytes());
    }

    #[test]
    fn robots_verbietet() {
        let b = server(vec![("/robots.txt", antwort(200, "text/plain", "", b"User-agent: *\nDisallow: /intern\n")), ("/intern/a", html(ARTIKEL))]);
        let f = netz().abrufen(&format!("{b}/intern/a")).unwrap_err();
        assert!(f.0.contains("robots.txt") && f.0.contains("§ 44b"), "{f}");
        let eigene = server(vec![("/robots.txt", antwort(200, "text/plain", "", b"User-agent: Sentimental\nDisallow: /\n")), ("/a", html(ARTIKEL))]);
        assert!(netz().abrufen(&format!("{eigene}/a")).is_err());
    }

    #[test]
    fn robots_fehlt_oder_serverfehler() {
        let ohne = server(vec![("/a", html(ARTIKEL))]);
        assert!(netz().abrufen(&format!("{ohne}/a")).is_ok());
        let kaputt = server(vec![("/robots.txt", antwort(503, "text/plain", "", b"")), ("/a", html(ARTIKEL))]);
        let f = netz().abrufen(&format!("{kaputt}/a")).unwrap_err();
        assert!(f.0.contains("nicht abrufbar"), "{f}");
    }

    #[test]
    fn tdmrep_vorbehalt() {
        let j = br#"[{"location":"/presse/*","tdm-reservation":1,"tdm-policy":"https://example.org/lizenz"}]"#;
        let b = server(vec![("/.well-known/tdmrep.json", antwort(200, "application/json", "", j)), ("/presse/a", html(ARTIKEL)), ("/blog/a", html(ARTIKEL))]);
        let mut n = netz();
        let f = n.abrufen(&format!("{b}/presse/a")).unwrap_err();
        assert!(f.0.contains("tdmrep.json") && f.0.contains("https://example.org/lizenz"), "{f}");
        assert!(n.abrufen(&format!("{b}/blog/a")).is_ok());
        // Nicht erreichbar heißt: Vorbehalt nicht ausgeschlossen, also nichts abrufen.
        let kaputt = server(vec![("/.well-known/tdmrep.json", antwort(503, "text/plain", "", b"")), ("/a", html(ARTIKEL))]);
        assert!(netz().abrufen(&format!("{kaputt}/a")).unwrap_err().0.contains("tdmrep.json"));
        // Weitergeleitet und mit BOM: Der Vorbehalt gilt trotzdem.
        let mut bom = b"\xef\xbb\xbf".to_vec();
        bom.extend_from_slice(br#"[{"location":"/*","tdm-reservation":1}]"#);
        let um = server(vec![
            ("/.well-known/tdmrep.json", antwort(301, "text/plain", "Location: /tdm.json\r\n", b"")),
            ("/tdm.json", antwort(200, "application/json", "", &bom)),
            ("/a", html(ARTIKEL)),
        ]);
        assert!(netz().abrufen(&format!("{um}/a")).unwrap_err().0.contains("tdmrep.json"));
    }

    #[test]
    fn vorbehalt_in_kopf_und_seite() {
        let b = server(vec![
            ("/kopf", antwort(200, "text/html", "tdm-reservation: 1\r\n", ARTIKEL.as_bytes())),
            ("/robotskopf", antwort(200, "text/html", "X-Robots-Tag: noindex, noai\r\n", ARTIKEL.as_bytes())),
            ("/meta", html(&ARTIKEL.replace("<head>", r#"<head><meta name="tdm-reservation" content="1">"#))),
        ]);
        let mut n = netz();
        assert!(n.abrufen(&format!("{b}/kopf")).unwrap_err().0.contains("TDMRep"));
        assert!(n.abrufen(&format!("{b}/robotskopf")).unwrap_err().0.contains("noai"));
        assert!(n.abrufen(&format!("{b}/meta")).unwrap_err().0.contains("TDMRep"));
    }

    #[test]
    fn weiterleitung_wird_geprueft() {
        let b = server(vec![
            ("/robots.txt", antwort(200, "text/plain", "", b"User-agent: *\nDisallow: /gesperrt\n")),
            ("/alt", antwort(301, "text/plain", "Location: /neu\r\n", b"")),
            ("/neu", html(ARTIKEL)),
            ("/umweg", antwort(302, "text/plain", "Location: /gesperrt\r\n", b"")),
            ("/schleife", antwort(302, "text/plain", "Location: /schleife\r\n", b"")),
        ]);
        let mut n = netz();
        assert_eq!(n.abrufen(&format!("{b}/alt")).unwrap().adresse, format!("{b}/neu"));
        assert!(n.abrufen(&format!("{b}/umweg")).unwrap_err().0.contains("robots.txt"));
        assert!(n.abrufen(&format!("{b}/schleife")).unwrap_err().0.contains("weiter"));
    }

    #[test]
    fn dateien_aus_dem_netz() {
        let pdf = crate::pdf::tests::pdf("BT /F1 12 Tf 72 760 Td (Das Konzert war gro\\337artig.) Tj ET", "Konzert");
        let docx = crate::docx::tests::docx(r#"<w:p><w:r><w:t>Der Kaffee ist gut.</w:t></w:r></w:p>"#, "Kaffee");
        let b = server(vec![
            ("/k.pdf", antwort(200, "application/pdf", "", &pdf)),
            ("/download", antwort(200, "application/octet-stream", "", &docx)),
            ("/notiz.txt", antwort(200, "text/plain; charset=iso-8859-1", "", b"Sch\xf6n und gr\xfcn.")),
            ("/bild.png", antwort(200, "image/png", "", b"\x89PNG\r\n\x1a\n")),
            ("/seite.txt", antwort(200, "text/plain", "", ARTIKEL.as_bytes())),
        ]);
        let mut n = netz();
        let p = n.abrufen(&format!("{b}/k.pdf")).unwrap();
        assert_eq!(p.format, Format::Pdf);
        assert!(p.eingelesen.text.contains("großartig"), "{}", p.eingelesen.text);
        let d = n.abrufen(&format!("{b}/download")).unwrap();
        assert_eq!((d.format, d.eingelesen.text.as_str()), (Format::Docx, "Der Kaffee ist gut."));
        assert_eq!(n.abrufen(&format!("{b}/notiz.txt")).unwrap().eingelesen.text, "Schön und grün.");
        // HTML, das als Text kommt, wird trotzdem als HTML gelesen (Vorbehalt in der Seite, versteckter Text).
        assert_eq!(n.abrufen(&format!("{b}/seite.txt")).unwrap().format, Format::Html);
        assert!(n.abrufen(&format!("{b}/bild.png")).unwrap_err().0.contains("Texterkennung"));
        // Mit Erkennung: Das Bild geht als vorübergehende Datei an den Erkenner.
        struct Bildleser;
        impl Erkenner for Bildleser {
            fn erkennen(&self, a: &crate::erkennung::Auftrag) -> Result<crate::erkennung::Erkannt, Fehler> {
                let crate::erkennung::Auftrag::Bild { datei } = a else { unreachable!() };
                assert_eq!(std::fs::read(datei).unwrap(), b"\x89PNG\r\n\x1a\n");
                let teil = crate::erkennung::Teil { text: "Ein schönes Bild.".into(), woerter: 3, ..Default::default() };
                Ok(crate::erkennung::Erkannt { verfahren: "Probe".into(), teile: vec![teil], ..Default::default() })
            }
        }
        let bild = n.abrufen_mit(&format!("{b}/bild.png"), &Bildleser).unwrap();
        assert_eq!((bild.format, bild.eingelesen.text.as_str()), (Format::Bild(crate::Bild::Png), "Ein schönes Bild."));
    }

    #[test]
    fn fortsetzen_nur_an_der_richtigen_stelle() {
        assert_eq!(range_start("bytes 100-199/1000"), Some(100));
        assert_eq!(range_start("bytes  0-9/*"), Some(0));
        assert_eq!(range_start("items 1-2/3"), None);
        assert_eq!(range_start("bytes */1000"), None);
    }

    #[test]
    fn namen_aus_adressen() {
        assert_eq!(name_aus_adresse("https://example.org/daten/Umfrage%202026.csv?dl=1#a").as_deref(), Some("Umfrage 2026.csv"));
        assert_eq!(name_aus_adresse("https://example.org/ordner/").as_deref(), Some("ordner"));
        assert_eq!(name_aus_adresse("https://example.org/?id=3").as_deref(), Some("example.org"));
        assert_eq!(name_aus_adresse("keine adresse"), None);
    }

    #[test]
    fn eigenes_netz_erkannt() {
        for a in [
            "http://127.0.0.1/",
            "http://192.168.1.10/",
            "http://10.0.0.1/",
            "http://169.254.1.1/",
            "http://[::1]/",
            "http://[fd00::1]/",
            "http://localhost/",
            "http://drucker.local/",
        ] {
            assert!(im_eigenen_netz(&Url::parse(a).unwrap()), "{a}");
        }
        for a in ["https://example.org/", "http://8.8.8.8/", "http://[2001:db8::1]/"] {
            assert!(!im_eigenen_netz(&Url::parse(a).unwrap()), "{a}");
        }
    }

    #[test]
    fn nicht_oeffentliche_bereiche() {
        for a in [
            "0.1.2.3",
            "100.64.0.1",
            "100.127.255.1",
            "255.255.255.255",
            "172.16.0.1",
            "::",
            "::ffff:169.254.169.254",
            "::ffff:10.0.0.1",
            "::127.0.0.1",
            "64:ff9b::c0a8:101",
            "64:ff9b:1::1",
            "2002:7f00:1::",
            "fec0::1",
            "fe80::1",
            "ff02::1",
        ] {
            assert!(ip_privat(a.parse().unwrap()), "{a}");
        }
        for a in ["100.63.0.1", "100.128.0.1", "172.32.0.1", "::ffff:8.8.8.8", "64:ff9b::808:808", "2002:808:808::", "2600::1"] {
            assert!(!ip_privat(a.parse().unwrap()), "{a}");
        }
        assert!(im_eigenen_netz(&Url::parse("http://localhost./").unwrap()));
    }

    /// Namen für Tests: zeigen auf örtliche Server, von denen einige als öffentlich gelten.
    #[derive(Debug)]
    struct Namen(HashMap<&'static str, std::sync::Mutex<Vec<SocketAddr>>>);

    impl Resolver for Namen {
        fn resolve(&self, uri: &Uri, _: &ureq::config::Config, _: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
            let mut adressen = self.0.get(uri.host().unwrap()).ok_or(ureq::Error::HostNotFound)?.lock().unwrap();
            let mut aus = self.empty();
            // Mehrere Angaben gelten nacheinander, die letzte bleibt.
            aus.push(if adressen.len() > 1 { adressen.remove(0) } else { adressen[0] });
            Ok(aus)
        }
    }

    fn netz_mit_namen(namen: &[(&'static str, &[&str])], privat: &str) -> Netz {
        let adresse = |b: &str| b.trim_start_matches("http://").parse::<SocketAddr>().unwrap();
        let namen = Namen(namen.iter().map(|(n, b)| (*n, std::sync::Mutex::new(b.iter().map(|b| adresse(b)).collect()))).collect());
        let privat = adresse(privat);
        Netz::mit_aufloeser(None, Box::new(namen), Box::new(move |a| *a == privat))
    }

    #[test]
    fn namen_fuehren_nicht_ins_eigene_netz() {
        let router = server(vec![("/", html(ARTIKEL)), ("/a", html(ARTIKEL))]);
        let offen = server(vec![("/um", antwort(302, "text/plain", "Location: http://router.example/\r\n", b"")), ("/a", html(ARTIKEL))]);
        let namen: &[(&'static str, &[&str])] = &[("seite.example", &[&offen]), ("router.example", &[&router])];
        // Von einer öffentlichen Seite auf einen Namen im eigenen Netz: nein.
        let f = netz_mit_namen(namen, &router).abrufen("http://seite.example/um").unwrap_err();
        assert_eq!(f.0, EIGENES_NETZ);
        // Selbst eingegeben: ja, auch nach einem Abruf aus dem offenen Netz.
        let mut n = netz_mit_namen(namen, &router);
        assert!(n.abrufen("http://seite.example/a").is_ok());
        assert!(n.abrufen("http://router.example/a").is_ok());
        // Derselbe Name zeigt nach robots.txt und tdmrep.json plötzlich ins eigene Netz.
        let mut n = netz_mit_namen(&[("wechsel.example", &[&offen, &offen, &router])], &router);
        assert_eq!(n.abrufen("http://wechsel.example/a").unwrap_err().0, EIGENES_NETZ);
        // Der Nutzer fragt sein eigenes Gerät; dessen robots.txt liegt im offenen Netz.
        let regeln = server(vec![("/robots.txt", antwort(200, "text/plain", "", b"User-agent: *\nAllow: /\n"))]);
        let geraet = server(vec![("/robots.txt", antwort(302, "text/plain", "Location: http://regeln.example/robots.txt\r\n", b"")), ("/a", html(ARTIKEL))]);
        assert!(netz_mit_namen(&[("geraet.example", &[&geraet]), ("regeln.example", &[&regeln])], &geraet).abrufen("http://geraet.example/a").is_ok());
    }

    #[test]
    fn beidateien_fuehren_nicht_ins_eigene_netz() {
        let router = server(vec![("/robots.txt", antwort(200, "text/plain", "", b"")), ("/t", antwort(200, "application/json", "", b"[]"))]);
        for (datei, um) in [("/robots.txt", "http://router.example/robots.txt"), ("/.well-known/tdmrep.json", "http://router.example/t"), ("/robots.txt", "http://192.168.1.1/")] {
            let offen = server(vec![(datei, antwort(302, "text/plain", &format!("Location: {um}\r\n"), b"")), ("/a", html(ARTIKEL))]);
            let mut n = netz_mit_namen(&[("seite.example", &[&offen]), ("router.example", &[&router])], &router);
            assert_eq!(n.abrufen("http://seite.example/a").unwrap_err().0, EIGENES_NETZ, "{datei} → {um}");
        }
    }

    #[test]
    fn unklare_beidateien_sperren() {
        // Eine Weiterleitung ohne Ziel oder im Kreis sagt nicht, dass es keinen Vorbehalt gibt.
        for (datei, a) in [
            ("/.well-known/tdmrep.json", antwort(302, "text/plain", "", b"")),
            ("/.well-known/tdmrep.json", antwort(302, "text/plain", "Location: /.well-known/tdmrep.json\r\n", b"")),
            ("/.well-known/tdmrep.json", b"kein HTTP\r\n\r\n".to_vec()),
            ("/.well-known/tdmrep.json", antwort(429, "text/plain", "", b"")),
            ("/robots.txt", antwort(302, "text/plain", "", b"")),
        ] {
            let b = server(vec![(datei, a), ("/a", html(ARTIKEL))]);
            let f = netz().abrufen(&format!("{b}/a")).unwrap_err();
            assert!(f.0.contains("nicht abrufbar"), "{datei}: {f}");
        }
    }

    #[test]
    fn abbrechen_wirkt_waehrend_des_downloads() {
        // Der Server schickt immer weiter, bis die Verbindung endet.
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let basis = format!("http://{}", l.local_addr().unwrap());
        let abbrechen = Arc::<AtomicBool>::default();
        let flagge = abbrechen.clone();
        std::thread::spawn(move || {
            for strom in l.incoming() {
                let mut s = strom.unwrap();
                let mut zeile = String::new();
                let mut leser = BufReader::new(s.try_clone().unwrap());
                leser.read_line(&mut zeile).unwrap();
                while leser.read_line(&mut String::new()).unwrap_or(0) > 2 {}
                if !zeile.contains("/film") {
                    let _ = s.write_all(&antwort(404, "text/plain", "", b""));
                    continue;
                }
                let _ = s.write_all(b"HTTP/1.1 200 X\r\nContent-Type: video/mp4\r\nContent-Length: 200000000\r\n\r\n");
                let mut geschickt = 0;
                while s.write_all(&[0; 65536]).is_ok() {
                    geschickt += 1;
                    if geschickt == 20 {
                        flagge.store(true, Ordering::SeqCst);
                    }
                    if geschickt > 20 {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            }
        });
        let beginn = std::time::Instant::now();
        let f = netz().mit_abbruch(abbrechen.clone()).abrufen(&format!("{basis}/film")).unwrap_err();
        assert_eq!(f.0, ABGEBROCHEN);
        assert!(beginn.elapsed() < Duration::from_secs(5));
        // Mit gesetzter Flagge beginnt nichts Neues.
        assert_eq!(netz().mit_abbruch(abbrechen).abrufen(&basis).unwrap_err().0, ABGEBROCHEN);
    }

    #[test]
    fn fehler_verstaendlich() {
        let b = server(vec![("/geheim", antwort(403, "text/plain", "", b""))]);
        let mut n = netz();
        assert!(n.abrufen(&format!("{b}/fehlt")).unwrap_err().0.contains("404"));
        assert!(n.abrufen(&format!("{b}/geheim")).unwrap_err().0.contains("Anmeldung"));
        // Technische Einzelheiten stehen im Protokoll, nicht in der Meldung.
        let kaputt = server(vec![("/a", b"kein HTTP\r\n\r\n".to_vec())]);
        let f = netz().abrufen(&format!("{kaputt}/a")).unwrap_err();
        assert!(f.0.ends_with("fehlgeschlagen.") && !f.0.contains('('), "{f}");
    }

    #[test]
    fn adressen() {
        assert_eq!(adresse_pruefen(" example.org/a ").unwrap().as_str(), "https://example.org/a");
        assert!(adresse_pruefen("ftp://example.org/a").is_err());
        assert!(adresse_pruefen("https://alex:geheim@example.org/").unwrap_err().0.contains("Zugangsdaten"));
        assert!(adresse_pruefen("").is_err());
        assert!(adresse_pruefen("https://").is_err());
        assert!(BENUTZERKENNUNG.is_ascii());
    }
}
