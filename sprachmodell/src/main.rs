//! Modellprozess: führt ein lokales Sprachmodell (GGUF-Datei, llama.cpp) aus.
//!
//! Die App startet ihn mit `--modell <datei>` und spricht über stdin und stdout mit ihm, eine
//! JSON-Zeile je Nachricht ([`sentiment_kern::sprachmodell::Anfrage`] hinein,
//! [`sentiment_kern::sprachmodell::Meldung`] heraus). Ein eigener Prozess, damit ein Fehler im
//! Modell nie die App mitreißt und der Arbeitsspeicher nach der Analyse wieder frei ist.
//!
//! Bis zu [`PLAETZE`] Abschnitte laufen gleichzeitig, jeder in einer eigenen Folge des Kontexts.
//! Der gemeinsame Anfang (Anleitung) wird nur einmal gerechnet und von Folge 0 an jede Folge
//! weitergegeben. Gewählt wird stets das wahrscheinlichste Token, das die Grammatik zulässt.

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaChatTemplate, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::data::LlamaTokenData;
use llama_cpp_2::token::data_array::LlamaTokenDataArray;
use llama_cpp_2::token::LlamaToken;
use sentiment_kern::sprachmodell::{Anfrage, Meldung};
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::num::NonZeroU32;
use std::time::Instant;

/// Größe des Kontexts in Token, geteilt von allen gleichzeitigen Abschnitten (mit
/// `--kontext n` größer, etwa fürs Nachdenken).
const KONTEXT: u32 = 6144;
/// So viele Token rechnet ein Durchgang höchstens.
const STAPEL: usize = 2048;
/// So viele Abschnitte laufen höchstens gleichzeitig (mit `--plaetze n` weniger).
const PLAETZE: usize = 16;

fn melden(m: &Meldung) {
    let mut aus = std::io::stdout().lock();
    // Ist die App nicht mehr da (etwa nach einem Absturz), lohnt keine weitere Rechnung.
    if writeln!(aus, "{}", serde_json::to_string(m).expect("Meldung ist JSON")).and_then(|()| aus.flush()).is_err() {
        std::process::exit(0);
    }
}

fn beenden(text: impl Into<String>) -> ! {
    melden(&Meldung::Fehler { id: None, text: text.into() });
    std::process::exit(2)
}

/// Kann der Prozessor, wofür llama.cpp gebaut ist (siehe `.cargo/config.toml`)?
fn prozessor_fehlt() -> Option<&'static str> {
    #[cfg(target_arch = "x86_64")]
    {
        for (merkmal, da) in [
            ("AVX2", std::arch::is_x86_feature_detected!("avx2")),
            ("FMA", std::arch::is_x86_feature_detected!("fma")),
            ("F16C", std::arch::is_x86_feature_detected!("f16c")),
            ("BMI2", std::arch::is_x86_feature_detected!("bmi2")),
        ] {
            if !da {
                return Some(merkmal);
            }
        }
    }
    None
}

/// Rechenkerne: die echten Kerne (ohne Hyperthreading), höchstens 16; mit `--threads n` fest.
fn kerne(args: &[String]) -> i32 {
    if let Some(n) = args.iter().position(|a| a == "--threads").and_then(|i| args.get(i + 1)?.parse::<i32>().ok()) {
        return n.clamp(1, 64);
    }
    num_cpus::get_physical().clamp(1, 16) as i32
}

/// Das wahrscheinlichste Token, das die Grammatik zulässt.
///
/// Erst wird nur der Favorit gegen die Grammatik geprüft, nur wenn er nicht passt alle Token des
/// Vokabulars. Das Ergebnis ist dasselbe wie mit der vollen Prüfung, aber schneller.
fn waehlen(grammatik: &mut LlamaSampler, logits: &[f32]) -> Option<LlamaToken> {
    let (favorit, &wert) = logits.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(&a.0)))?;
    let mut eins = LlamaTokenDataArray::new(vec![LlamaTokenData::new(LlamaToken(favorit as i32), wert, 0.0)], false);
    grammatik.apply(&mut eins);
    if eins.data[0].logit().is_finite() {
        return Some(LlamaToken(favorit as i32));
    }
    let mut alle = LlamaTokenDataArray::from_iter(logits.iter().enumerate().map(|(i, &l)| LlamaTokenData::new(LlamaToken(i as i32), l, 0.0)), false);
    grammatik.apply(&mut alle);
    alle.data.iter().filter(|d| d.logit().is_finite()).max_by(|a, b| a.logit().total_cmp(&b.logit()).then(b.id().0.cmp(&a.id().0))).map(LlamaTokenData::id)
}

/// Wiederholt sich eine so lange Folge von Token, geht es danach nicht noch einmal gleich weiter.
const SCHLEIFE: usize = 16;

/// Die Token, die eine Endlosschleife fortsetzen würden: was in der Antwort schon einmal auf
/// dieselben letzten [`SCHLEIFE`] Token folgte.
fn schleife(ausgabe: &[LlamaToken]) -> Vec<LlamaToken> {
    let Some(ab) = ausgabe.len().checked_sub(SCHLEIFE) else { return Vec::new() };
    let letzte = &ausgabe[ab..];
    ausgabe[..ausgabe.len() - 1].windows(SCHLEIFE).zip(&ausgabe[SCHLEIFE..]).filter(|(w, _)| *w == letzte).map(|(_, t)| *t).collect()
}

/// Ist die Antwort ein vollständiges JSON-Objekt? Dann ist die Grammatik erfüllt und nur noch
/// das Ende möglich; das spart einen Rechenschritt.
fn vollstaendig(text: &[u8]) -> bool {
    text.last() == Some(&b'}') && serde_json::from_slice::<serde_json::Value>(text).is_ok()
}

/// Ein Abschnitt in Arbeit.
struct Platz {
    id: u64,
    grammatik: LlamaSampler,
    /// Solange das Modell nachdenkt: Abtaster und verbleibende Token.
    denken: Option<(LlamaSampler, u32)>,
    gedanken: Vec<u8>,
    gedacht: u32,
    abgebrochen: bool,
    /// Position des nächsten Tokens in seiner Folge.
    pos: i32,
    /// Gewählt oder angefügt, aber noch nicht gerechnet.
    offen: Vec<LlamaToken>,
    text: Vec<u8>,
    erzeugt: u32,
    /// Beim Schreiben ganzer Sätze: die Antwort bisher, gegen Endlosschleifen.
    ausgabe: Option<Vec<LlamaToken>>,
    /// Im Kontext vorgemerkte Token (eigener Teil der Eingabe, Nachdenken, längste Antwort).
    vorgemerkt: usize,
}

/// Wie ein Modell vor der Antwort nachdenkt: Form der Eingabe, Ende der Gedanken und was danach
/// bis zur Antwort folgt. Die Formen folgen den Chatvorlagen in den Modelldateien.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Denkform {
    /// Qwen3.5 und neuer: `<think>` … `</think>`.
    Qwen,
    /// Gemma 4: `<|think|>` in der Systemnachricht, Gedanken im Kanal `thought`.
    Gemma4,
    /// gpt-oss (Harmony): Gedanken im Kanal `analysis` mit mittlerem Denkaufwand (Standard des
    /// Herstellers), Antwort in `final`.
    GptOss,
    /// Mistral mit `[THINK]` … `[/THINK]` (etwa Ministral 3 Reasoning).
    Mistral,
}

/// Der Hinweis aus der Vorlage der Mistral-Modelle mit Nachdenken, wie sie nachdenken sollen.
const MISTRAL_DENKEN: &str = "# HOW YOU SHOULD THINK AND ANSWER\n\nFirst draft your thinking process (inner monologue) until you arrive at a response. Format your response using Markdown, and use LaTeX for any mathematical equations. Write both your thoughts and the response in the same language as the input.\n\nYour thinking process must follow the template below:[THINK]Your thoughts or/and draft, like working through an exercise on scratch paper. Be as casual and as long as you want until you are confident to generate the response to the user.[/THINK]Here, provide a self-contained response.";

/// Festes Datum in der Systemnachricht von gpt-oss, damit Antworten wiederholbar bleiben.
const GPT_OSS_DATUM: &str = "2026-12-01";

impl Denkform {
    fn erkennen(vorlage: &str) -> Option<Denkform> {
        if vorlage.contains("<|channel|>") && vorlage.contains("<|start|>") {
            Some(Denkform::GptOss)
        } else if vorlage.contains("<|turn>") && vorlage.contains("<|think|>") {
            Some(Denkform::Gemma4)
        } else if vorlage.contains("[THINK]") {
            Some(Denkform::Mistral)
        } else if vorlage.contains("<think>") && vorlage.contains("<|im_start|>") {
            Some(Denkform::Qwen)
        } else {
            None
        }
    }

    fn eingabe(self, anleitung: &str, text: &str) -> String {
        let (a, t) = (anleitung.trim(), text.trim());
        match self {
            Denkform::Qwen => format!("<|im_start|>system\n{a}<|im_end|>\n<|im_start|>user\n{t}<|im_end|>\n<|im_start|>assistant\n<think>\n"),
            Denkform::Gemma4 => format!("<|turn>system\n<|think|>\n{a}<turn|>\n<|turn>user\n{t}<turn|>\n<|turn>model\n<|channel>thought\n"),
            Denkform::GptOss => format!(
                "<|start|>system<|message|>You are ChatGPT, a large language model trained by OpenAI.\nKnowledge cutoff: 2024-06\nCurrent date: {GPT_OSS_DATUM}\n\nReasoning: medium\n\n# Valid channels: analysis, commentary, final. Channel must be included for every message.<|end|><|start|>developer<|message|># Instructions\n\n{a}\n\n<|end|><|start|>user<|message|>{t}<|end|><|start|>assistant<|channel|>analysis<|message|>"
            ),
            Denkform::Mistral => format!("[SYSTEM_PROMPT]{MISTRAL_DENKEN}\n\n{a}[/SYSTEM_PROMPT][INST]{t}[/INST][THINK]"),
        }
    }

    /// Womit die Gedanken enden.
    fn schluss(self) -> &'static str {
        match self {
            Denkform::Qwen => "</think>",
            Denkform::Gemma4 => "<channel|>",
            Denkform::GptOss => "<|end|>",
            Denkform::Mistral => "[/THINK]",
        }
    }

    /// Leere Gedanken, wie die Chatvorlagen der Hersteller sie vor eine Antwort ohne Nachdenken
    /// setzen. Ohne sie schreibt vor allem Gemma 4 längere Texte schlechter.
    fn leer(self) -> &'static str {
        match self {
            Denkform::Qwen => "<think>\n\n</think>\n\n",
            Denkform::Gemma4 => "<|channel>thought\n<channel|>",
            Denkform::GptOss | Denkform::Mistral => "",
        }
    }

    /// Was nach den Gedanken bis zur Antwort folgt.
    fn danach(self) -> &'static str {
        match self {
            Denkform::Qwen => "\n\n",
            Denkform::GptOss => "<|start|>assistant<|channel|>final<|message|>",
            Denkform::Gemma4 | Denkform::Mistral => "",
        }
    }
}

/// Startwert des Abtasters fürs Nachdenken, aus Anleitung und Abschnitt (FNV-1a): dieselbe
/// Anfrage denkt gleich.
fn startwert(anleitung: &str, text: &str) -> u32 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in anleitung.bytes().chain([0]).chain(text.bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    (h ^ (h >> 32)) as u32
}

/// Wie Anleitung und Abschnitt zur Eingabe des Modells werden.
enum Vorlage {
    /// Die Chatvorlage des Modells, wie llama.cpp sie kennt (etwa ChatML bei Qwen3).
    Llama(LlamaChatTemplate),
    /// Gemma 4 (`<|turn>`): llama.cpp kennt diese Vorlage nicht als eingebaute; die Form folgt
    /// der Vorlage in der Modelldatei ohne Werkzeuge und ohne Nachdenken.
    Gemma4,
    /// Mistral mit Tekken-Tokenizer (`[SYSTEM_PROMPT]`, etwa Ministral 3), ohne Leerzeichen um
    /// die Marken, wie die Vorlage in der Modelldatei es vorgibt.
    MistralTekken,
}

impl Vorlage {
    /// Wählt die Form nach der Chatvorlage in der Modelldatei; ohne Vorlage ChatML.
    fn waehlen(vorlage: Option<LlamaChatTemplate>) -> Result<Vorlage, String> {
        let Some(v) = vorlage else {
            return LlamaChatTemplate::new("chatml").map(Vorlage::Llama).map_err(|e| e.to_string());
        };
        let text = v.to_str().unwrap_or_default();
        Ok(if text.contains("<|turn>") {
            Vorlage::Gemma4
        } else if text.contains("[SYSTEM_PROMPT]") && text.contains("[/INST]") {
            Vorlage::MistralTekken
        } else {
            Vorlage::Llama(v)
        })
    }
}

struct Modell<'a> {
    modell: &'a LlamaModel,
    kontext: LlamaContext<'a>,
    /// Größe des Kontexts in Token.
    groesse: usize,
    vorlage: Vorlage,
    /// Wie das Modell nachdenkt; `None`: kann es nicht.
    denkform: Option<Denkform>,
    /// Token in Folge 0, dem gemeinsamen Anfang.
    anfang: Vec<LlamaToken>,
    plaetze: usize,
}

impl Modell<'_> {
    fn eingabe(&self, anleitung: &str, text: &str, denken: bool, schreiben: bool) -> Result<Vec<LlamaToken>, String> {
        if denken {
            let form = self.denkform.ok_or("Dieses Modell kann nicht nachdenken")?;
            return Ok(self.modell.vocab().tokenize(form.eingabe(anleitung, text).as_bytes(), true, true));
        }
        let mut eingabe = match &self.vorlage {
            Vorlage::Llama(v) => {
                let nachrichten = vec![
                    LlamaChatMessage::new("system".into(), anleitung.into()).map_err(|e| e.to_string())?,
                    LlamaChatMessage::new("user".into(), text.into()).map_err(|e| e.to_string())?,
                ];
                self.modell.apply_chat_template(v, &nachrichten, true).map_err(|e| format!("Chatvorlage: {e}"))?
            }
            Vorlage::Gemma4 => format!("<|turn>system\n{}<turn|>\n<|turn>user\n{}<turn|>\n<|turn>model\n", anleitung.trim(), text.trim()),
            Vorlage::MistralTekken => format!("[SYSTEM_PROMPT]{anleitung}[/SYSTEM_PROMPT][INST]{text}[/INST]"),
        };
        if schreiben {
            eingabe.push_str(self.denkform.map_or("", Denkform::leer));
        }
        // Der Anfangsmarker (BOS) kommt vom Tokenizer, wenn das Modell ihn verlangt.
        Ok(self.modell.vocab().tokenize(eingabe.as_bytes(), true, true))
    }

    /// Bringt Folge 0 auf `anfang`; Gleiches vom letzten Mal bleibt stehen.
    fn anfang_setzen(&mut self, anfang: &[LlamaToken]) -> Result<(), String> {
        let mut gleich = self.anfang.iter().zip(anfang).take_while(|(x, y)| x == y).count();
        // Modelle mit Zustand (etwa Qwen3.5) können ihn nicht teilweise löschen: dann von vorn.
        if !self.kontext.clear_kv_cache_seq(Some(0), Some(gleich as u32), None).map_err(|e| e.to_string())? {
            self.kontext.clear_kv_cache_seq(Some(0), None, None).map_err(|e| e.to_string())?;
            gleich = 0;
        }
        self.anfang.truncate(gleich);
        let mut stapel = LlamaBatch::new(STAPEL, 1);
        for teil in anfang[gleich..].chunks(STAPEL) {
            stapel.clear();
            for t in teil {
                stapel.add(*t, self.anfang.len() as i32, &[0], false).map_err(|e| e.to_string())?;
                self.anfang.push(*t);
            }
            self.kontext.decode(&mut stapel).map_err(|e| format!("Rechnen: {e}"))?;
        }
        Ok(())
    }

    fn vergessen(&mut self) {
        self.anfang.clear();
        let _ = self.kontext.clear_kv_cache_seq(None, None, None);
    }

    /// Bearbeitet eine Anfrage und meldet jede Antwort, sobald sie fertig ist.
    fn bearbeiten(&mut self, a: &Anfrage) {
        let start = Instant::now();
        let max = a.max_token as usize;
        let budget = a.denken.unwrap_or(0);
        let form = self.denkform.filter(|_| budget > 0);
        // Platz fürs Nachdenken: Gedanken, Schluss und Übergang zur Antwort.
        let reserve = form.map_or(0, |f| budget as usize + self.modell.vocab().tokenize(format!("{}{}", f.schluss(), f.danach()).as_bytes(), false, true).len() + 2);
        let mut warteschlange: VecDeque<(u64, Vec<LlamaToken>, u32)> = VecDeque::new();
        for e in &a.abschnitte {
            match self.eingabe(&a.anleitung, &e.text, budget > 0, a.schreiben) {
                Ok(t) if t.len() + max + reserve + 1 > self.groesse => melden(&Meldung::Fehler { id: Some(e.id), text: "Textstelle zu lang für das Modell".into() }),
                Ok(t) if t.len() < 2 => melden(&Meldung::Fehler { id: Some(e.id), text: "Leere Eingabe".into() }),
                Ok(t) => warteschlange.push_back((e.id, t, startwert(&a.anleitung, &e.text))),
                Err(text) => melden(&Meldung::Fehler { id: Some(e.id), text }),
            }
        }
        let Some((_, erste, _)) = warteschlange.front() else { return };
        // Gemeinsamer Anfang aller Eingaben; jede behält mindestens ein eigenes Token.
        let mut n = warteschlange.iter().map(|(_, t, _)| t.len() - 1).min().unwrap_or(0);
        for (_, t, _) in &warteschlange {
            n = n.min(erste.iter().zip(t).take_while(|(x, y)| x == y).count());
        }
        let anfang = erste[..n].to_vec();
        // Der eigene Teil muss in einen Stapel passen, sonst käme der Abschnitt nie an die Reihe.
        warteschlange.retain(|(id, t, _)| {
            let passt = t.len() - anfang.len() <= STAPEL;
            if !passt {
                melden(&Meldung::Fehler { id: Some(*id), text: "Textstelle zu lang für das Modell".into() });
            }
            passt
        });
        if let Err(text) = self.anfang_setzen(&anfang) {
            self.vergessen();
            for (id, _, _) in warteschlange {
                melden(&Meldung::Fehler { id: Some(id), text: text.clone() });
            }
            return;
        }

        let mut plaetze: Vec<Option<Platz>> = (0..self.plaetze).map(|_| None).collect();
        let mut stapel = LlamaBatch::new(STAPEL, self.plaetze as i32);
        loop {
            stapel.clear();
            let mut im_stapel: Vec<(usize, i32)> = Vec::new();
            let mut fehler: Option<String> = None;
            for (i, p) in plaetze.iter_mut().enumerate() {
                if let Some(p) = p.as_mut() {
                    let n = p.offen.len();
                    for (k, t) in p.offen.drain(..).enumerate() {
                        if let Err(e) = stapel.add(t, p.pos, &[i as i32 + 1], k + 1 == n) {
                            fehler = Some(e.to_string());
                        }
                        p.pos += 1;
                    }
                    if n > 0 {
                        im_stapel.push((i, stapel.n_tokens() - 1));
                    }
                }
            }
            // Freie Plätze füllen, solange Kontext und Stapel reichen.
            let mut belegt: usize = anfang.len() + plaetze.iter().flatten().map(|p| p.vorgemerkt).sum::<usize>();
            while let Some(frei) = plaetze.iter().position(Option::is_none) {
                let Some((_, t, _)) = warteschlange.front() else { break };
                let eigen = t.len() - anfang.len();
                if belegt + eigen + max + reserve + 1 > self.groesse || stapel.n_tokens() as usize + eigen > STAPEL {
                    break;
                }
                // Vor dem Herausnehmen: Scheitert die Grammatik, steht der Abschnitt noch in der
                // Schlange und wird mit den übrigen gemeldet. Sonst wartete die App vergeblich.
                let grammatik = match LlamaSampler::grammar(self.modell, &a.grammatik, "root") {
                    Ok(g) => g,
                    Err(e) => {
                        fehler = Some(format!("Grammatik: {e:?}"));
                        break;
                    }
                };
                let (id, t, start_wert) = warteschlange.pop_front().expect("geprüft");
                let folge = frei as i32 + 1;
                let _ = self.kontext.clear_kv_cache_seq(Some(folge as u32), None, None);
                if let Err(e) = self.kontext.copy_kv_cache_seq(0, folge, None, Some(anfang.len() as u32)) {
                    fehler = Some(e.to_string());
                }
                for (k, tok) in t[anfang.len()..].iter().enumerate() {
                    let pos = anfang.len() + k;
                    if let Err(e) = stapel.add(*tok, pos as i32, &[folge], pos == t.len() - 1) {
                        fehler = Some(e.to_string());
                    }
                }
                im_stapel.push((frei, stapel.n_tokens() - 1));
                // Nachdenken nach Messplan: Temperatur 0,6, top-p 0,95, top-k 20.
                let denken = form.map(|_| {
                    let abtaster = LlamaSampler::chain_simple([LlamaSampler::top_k(20), LlamaSampler::top_p(0.95, 1), LlamaSampler::temp(0.6), LlamaSampler::dist(start_wert)]);
                    (abtaster, budget)
                });
                let vorgemerkt = eigen + max + reserve + 1;
                plaetze[frei] = Some(Platz {
                    id,
                    grammatik,
                    denken,
                    gedanken: Vec::new(),
                    gedacht: 0,
                    abgebrochen: false,
                    pos: t.len() as i32,
                    offen: Vec::new(),
                    text: Vec::new(),
                    erzeugt: 0,
                    ausgabe: a.schreiben.then(Vec::new),
                    vorgemerkt,
                });
                belegt += vorgemerkt;
            }
            if fehler.is_none() && stapel.n_tokens() == 0 {
                // Nichts läuft mehr; was noch wartet, passt nicht in den Kontext und bekommt
                // eine Antwort statt still liegen zu bleiben.
                for (id, _, _) in warteschlange {
                    melden(&Meldung::Fehler { id: Some(id), text: "Textstelle zu lang für das Modell".into() });
                }
                return;
            }
            if fehler.is_none() {
                if let Err(e) = self.kontext.decode(&mut stapel) {
                    fehler = Some(format!("Rechnen: {e}"));
                }
            }
            if let Some(text) = fehler {
                // Der Kontext ist nicht mehr sicher bekannt: alles Offene scheitert.
                let offen = plaetze.iter().flatten().map(|p| p.id).chain(warteschlange.iter().map(|(id, _, _)| *id));
                for id in offen {
                    melden(&Meldung::Fehler { id: Some(id), text: text.clone() });
                }
                self.vergessen();
                return;
            }

            for (i, stelle) in im_stapel {
                let p = plaetze[i].as_mut().expect("im Stapel");
                if let Some((abtaster, rest)) = p.denken.as_mut() {
                    let f = form.expect("Nachdenken nur mit Denkform");
                    let vocab = self.modell.vocab();
                    let t = abtaster.sample(&self.kontext, stelle);
                    let vorher = p.gedanken.len();
                    p.gedanken.extend(vocab.token_to_piece(t, true, None));
                    p.gedacht += 1;
                    *rest -= 1;
                    let fertig = p.gedanken.ends_with(f.schluss().as_bytes());
                    let eog = !fertig && vocab.is_eog(t);
                    if fertig || eog || *rest == 0 {
                        // Gedanken zu Ende (oder die Grenze erreicht): Schluss und Übergang anfügen,
                        // dann antwortet das Modell nach der Grammatik.
                        let mut weiter = Vec::new();
                        let mut anfuegen = String::new();
                        if fertig {
                            weiter.push(t);
                            p.gedanken.truncate(p.gedanken.len() - f.schluss().len());
                        } else {
                            if eog {
                                p.gedanken.truncate(vorher);
                            } else {
                                weiter.push(t);
                            }
                            anfuegen.push_str(f.schluss());
                            p.abgebrochen = true;
                        }
                        anfuegen.push_str(f.danach());
                        weiter.extend(vocab.tokenize(anfuegen.as_bytes(), false, true));
                        p.denken = None;
                        p.offen = weiter;
                    } else {
                        p.offen = vec![t];
                    }
                    continue;
                }
                let logits = self.kontext.get_logits_ith(stelle);
                let gesperrt = p.ausgabe.as_deref().map(schleife).unwrap_or_default();
                let mut wahl = None;
                if !gesperrt.is_empty() {
                    let mut ohne = logits.to_vec();
                    for t in &gesperrt {
                        ohne[t.0 as usize] = f32::NEG_INFINITY;
                    }
                    wahl = waehlen(&mut p.grammatik, &ohne);
                }
                // Lässt die Grammatik nur Gesperrtes zu (feste Teile der Antwort), gilt das.
                let ende = match wahl.or_else(|| waehlen(&mut p.grammatik, logits)) {
                    None => Some(Err("Grammatik lässt kein Token zu".to_string())),
                    Some(t) if self.modell.vocab().is_eog(t) => Some(Ok(())),
                    Some(t) => {
                        if let Err(e) = p.grammatik.try_accept(t) {
                            Some(Err(format!("Grammatik: {e:?}")))
                        } else {
                            p.text.extend(self.modell.vocab().token_to_piece(t, false, None));
                            p.erzeugt += 1;
                            if let Some(x) = &mut p.ausgabe {
                                x.push(t);
                            }
                            if p.erzeugt as usize >= max || vollstaendig(&p.text) {
                                Some(Ok(()))
                            } else {
                                p.offen = vec![t];
                                None
                            }
                        }
                    }
                };
                if let Some(ergebnis) = ende {
                    let p = plaetze[i].take().expect("im Stapel");
                    let _ = self.kontext.clear_kv_cache_seq(Some(i as u32 + 1), None, None);
                    melden(&match ergebnis {
                        Ok(()) => Meldung::Antwort {
                            id: p.id,
                            text: String::from_utf8_lossy(&p.text).into_owned(),
                            token: p.erzeugt,
                            ms: start.elapsed().as_millis() as u64,
                            gedacht: p.gedacht,
                            gedanken: (p.gedacht > 0).then(|| String::from_utf8_lossy(&p.gedanken).trim().to_string()),
                            abgebrochen: p.abgebrochen,
                        },
                        Err(text) => Meldung::Fehler { id: Some(p.id), text },
                    });
                }
            }
        }
    }
}

fn main() {
    // Nur die Stelle, nicht die Meldung der Panik: Sie kann aus einer Quelle zitieren, und die App
    // hält die Fehlerausgabe im Protokoll fest.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("Interner Fehler bei {}", info.location().map_or_else(|| "unbekannter Stelle".into(), |l| format!("{}:{}", l.file(), l.line())));
    }));
    let args: Vec<String> = std::env::args().collect();
    let pfad = match args.iter().position(|a| a == "--modell").and_then(|i| args.get(i + 1)) {
        Some(p) => p.clone(),
        None => beenden("Aufruf: sentiment-sprachmodell --modell <datei.gguf> [--threads n] [--plaetze n] [--kontext n]"),
    };
    if let Some(m) = prozessor_fehlt() {
        beenden(format!("Dieser Prozessor kann kein {m}; das Sprachmodell braucht es. Analysen sind auf diesem Rechner nicht möglich."));
    }
    if !std::path::Path::new(&pfad).is_file() {
        beenden(format!("Modelldatei nicht gefunden: {pfad}"));
    }

    let mut backend = LlamaBackend::init().unwrap_or_else(|e| beenden(format!("llama.cpp startet nicht: {e}")));
    backend.void_logs();
    let modell = LlamaModel::load_from_file(&backend, &pfad, &LlamaModelParams::default())
        .unwrap_or_else(|e| beenden(format!("Modelldatei lässt sich nicht laden (keine gültige GGUF-Datei?): {e}")));
    let n = kerne(&args);
    let plaetze = args.iter().position(|a| a == "--plaetze").and_then(|i| args.get(i + 1)?.parse::<usize>().ok()).unwrap_or(8).clamp(1, PLAETZE);
    let groesse = args.iter().position(|a| a == "--kontext").and_then(|i| args.get(i + 1)?.parse::<u32>().ok()).unwrap_or(KONTEXT).clamp(2048, 131_072);
    let parameter = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(groesse))
        .with_n_batch(STAPEL as u32)
        .with_n_seq_max(plaetze as u32 + 1)
        .with_kv_unified(true)
        .with_n_threads(n)
        .with_n_threads_batch(n);
    let kontext = modell.new_context(&backend, parameter).unwrap_or_else(|e| beenden(format!("Zu wenig Arbeitsspeicher für das Modell? {e}")));
    let vorlage_text = modell.chat_template(None).ok().and_then(|v| v.to_str().ok().map(str::to_string)).unwrap_or_default();
    let denkform = Denkform::erkennen(&vorlage_text);
    let vorlage = Vorlage::waehlen(modell.chat_template(None).ok()).unwrap_or_else(|e| beenden(format!("Chatvorlage: {e}")));
    let name = modell.meta_val_str("general.name").unwrap_or_else(|_| "Sprachmodell".into());
    let mut m = Modell { modell: &modell, kontext, groesse: groesse as usize, vorlage, denkform, anfang: Vec::new(), plaetze };
    melden(&Meldung::Bereit { name, kontext: groesse, kerne: n as u32 });

    for zeile in std::io::stdin().lock().lines() {
        let Ok(zeile) = zeile else { break };
        if zeile.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Anfrage>(&zeile) {
            Ok(a) => m.bearbeiten(&a),
            Err(e) => melden(&Meldung::Fehler { id: None, text: format!("Anfrage nicht lesbar: {e}") }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schleifen_gehen_nicht_weiter() {
        let t = |v: &[i32]| v.iter().map(|&n| LlamaToken(n)).collect::<Vec<_>>();
        // Kurze Antworten und Text ohne lange Wiederholung bleiben frei.
        assert!(schleife(&t(&[1, 2, 3])).is_empty());
        assert!(schleife(&t(&(0..60).collect::<Vec<_>>())).is_empty());
        // „und Spielergebnisse- und Spielergebnisse- …“: Das nächste gleiche Token ist gesperrt.
        let mut v = vec![100, 101];
        v.extend([1, 2, 3, 4].repeat(5));
        assert!(schleife(&t(&v)).contains(&LlamaToken(1)));
        // Dieselbe Stelle zweimal zitiert: gesperrt erst nach 16 gleichen Token.
        let zitat: Vec<i32> = (0..SCHLEIFE as i32 + 4).collect();
        let bis = |n: usize| [zitat.clone(), vec![90, 91], zitat[..n].to_vec()].concat();
        assert!(schleife(&t(&bis(SCHLEIFE - 1))).is_empty());
        assert_eq!(schleife(&t(&bis(SCHLEIFE))), t(&[SCHLEIFE as i32]));
    }

    #[test]
    fn leere_gedanken_schliessen_wie_echte() {
        for f in [Denkform::Qwen, Denkform::Gemma4] {
            assert!(f.leer().ends_with(&format!("{}{}", f.schluss(), f.danach())));
        }
    }
}
