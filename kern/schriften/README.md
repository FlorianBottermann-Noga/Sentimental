# Schrift: Open Sans

Open Sans ist die einzige Schrift der App: Oberfläche, HTML- und PDF-Bericht, Kurzfassung als
JPEG, Teaserbild, Tacho und Wortwolke. Die Dateien sind unverändert übernommen aus dem offiziellen Repository
<https://github.com/googlefonts/opensans> (`fonts/ttf/`, Open Sans 3.003 mit ttfautohint,
© 2020 The Open Sans Project Authors). Sie stehen unter der SIL Open Font License 1.1, siehe
`LIZENZ-OpenSans.txt`; die erlaubt jede Nutzung, auch eine kommerzielle, und das Einbetten in
Programme und Dokumente.

| Datei | Schnitt | SHA-256 |
|---|---|---|
| `OpenSans-Regular.ttf` | 400 | `c53aceea2dcf5b4098099c0c4d0a061d17e178a049317b42a422b1a9f7f8eb59` |
| `OpenSans-Italic.ttf` | 400 kursiv | `93bc1bb6abf4e6b7c75d7131714061d5b57cc478abcabe4cb3519bb38fb917aa` |
| `OpenSans-SemiBold.ttf` | 600 | `4a413711684a9dd564ef0f1c10cb62b5d9f7eb6df2cff962f5341a6ecd5f64ae` |
| `OpenSans-SemiBoldItalic.ttf` | 600 kursiv | `c646a9aefc0e964f66487260639e375685328a6280856faea3e012c43fe9c56d` |
| `OpenSans-Bold.ttf` | 700 | `27da758f4dcac9a65abe914c13b463b42982b9909bc65713424099f4810bd1e6` |
| `OpenSans-BoldItalic.ttf` | 700 kursiv | `d672a770037104b6af45e1336b3d3c1729c8aea940f81e010f5a8a7319c29a21` |
| `OpenSans-ExtraBold.ttf` | 800 | `22c3e66c8a0ae60bf10ee636bb8a54d61ff77c956f5c4ebe3058b793e56ee727` |
| `OpenSans-ExtraBoldItalic.ttf` | 800 kursiv | `63f46cd436c572334203c297062acc012c117bf1413f0e40f6b5215637c05236` |

Wie sie eingebaut sind:

- **Oberfläche:** `src/app.css` lädt die Dateien über `@font-face`; Vite legt sie in das Programm.
  Es wird nichts aus dem Netz geladen.
- **PDF, Kurzfassung, Teaserbild:** Typst bekommt alle fünf Schnitte (`schrift::OPEN_SANS`).
- **Tacho und Wortwolke:** Die Buchstaben stehen als Pfade im SVG (halbfett bis extrafett, für
  die wertenden Wörter der Wortwolke kursiv; `schrift::Schnitt`). Die drei kursiven fetten
  Schnitte braucht nur die Wortwolke. So sehen die Bilder in App, HTML, PDF und JPEG gleich
  aus, ohne dass auf dem Rechner eine Schrift installiert sein muss.

Open Sans 3.003 bringt keine Unterschneidung (Kerning) mit; die Abstände kommen allein aus den
Buchstabenbreiten.

Weitere Schriften nur mit einer Lizenz, die jede Nutzung erlaubt, auch eine kommerzielle, und mit
dem Lizenztext daneben.
