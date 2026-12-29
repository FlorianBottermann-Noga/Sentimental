# Eingebaute Modelle für Texterkennung und Abschrift

Beide Dateien werden unverändert in das Programm `sentiment-erkennung` eingebaut
(`include_bytes!`). Sie müssen jedem Installationspaket mit ihrem Lizenztext beiliegen.

| Datei | Zweck | Herkunft | Lizenz |
|---|---|---|---|
| `deu.traineddata` | Texterkennung Deutsch (Tesseract, LSTM) | [tesseract-ocr/tessdata_best](https://github.com/tesseract-ocr/tessdata_best), Commit `e12c65a915945e4c28e237a9b52bc4a8f39a0cec` | Apache-2.0, siehe `LIZENZ-tessdata.txt` |
| `ggml-silero-v5.1.2.bin` | Spracherkennung (Silero VAD 5.1.2): findet die Stellen mit Sprache | [ggml-org/whisper-vad](https://huggingface.co/ggml-org/whisper-vad), Commit `9ffd54a1e1ee413ddf265af9913beaf518d1639b` | MIT, siehe `LIZENZ-silero-vad.txt` |

## Prüfsummen (SHA-256)

| Datei | Bytes | SHA-256 |
|---|---|---|
| `deu.traineddata` | 8 628 461 | `8407331d6aa0229dc927685c01a7938fc5a641d1a9524f74838cdac599f0d06e` |
| `ggml-silero-v5.1.2.bin` | 885 098 | `29940d98d42b91fbd05ce489f3ecf7c72f0a42f027e4875919a28fb4c04ea2cf` |

Die Abschriftmodelle (Whisper) sind nicht eingebaut. Die App lädt sie bei Bedarf von festen
Adressen mit Prüfsumme (`sentiment_einlesen::erkennung::ABSCHRIFTMODELLE`, MIT-Lizenz).

Neue Modelldateien nur mit einer Lizenz, die jede Nutzung erlaubt, auch eine kommerzielle; Lizenztext
daneben legen und hier eintragen.
