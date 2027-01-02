# ExoImageBrowser

[English](README.md) · [Magyar](README.hu.md) · Deutsch

![Das Hauptfenster: Ordnerbaum, Bilder, Seitenleiste](docs/guide/pictures/main-de.webp)

Sehen Sie Ihre Fotos durch, sortieren Sie sie in Ordner, finden Sie sie wieder, werfen Sie weg, was Sie nicht brauchen. Für Linux, Windows und macOS, ohne
Installation. Arbeitet allein oder zusammen mit dem Bildbetrachter [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer).

### [📖 Anleitung](docs/guide/de.md) · [🛠 Für Entwickler](docs/developer/de.md) · [🔨 Bauen](docs/developer/building.de.md) · [⬇ Download](#download)

- **Schnell.** In Rust geschrieben, ohne einen Webbrowser darin. Die kleinen Bilder entstehen im Hintergrund, und was Sie sehen, kommt zuerst.
- **Vorsichtig.** Ohne den Papierkorb wird nichts gelöscht, außer Sie verlangen es; **Strg+Z** nimmt die letzten 50 Schritte zurück, und eine Kopie wird geprüft, bevor das Original verschwindet.
- **Findet etwas.** Nach Wörtern, Schlagwörtern, Datum, Ort, Kamera und Sternen, auch mit ein, zwei falschen Buchstaben. Und ähnliche Bilder, auch gedrehte Kopien.
- **Ihre Bilder bleiben bei Ihnen.** Die KI läuft auf Ihrem eigenen Rechner. Nichts geht ins Internet, solange Sie es nicht einschalten.
- **Frei und quelloffen.** GPL-3.0, keine Werbung, kein Konto, keine Datensammlung. Deutsch, Englisch und Ungarisch.

**Das ist eine frühe Version.** Von wichtigen Fotos sollten Sie eine Sicherung haben.

## So sieht es aus

| Eine Taste schickt das Bild in seinen Ordner | Ähnliche Bilder, das beste zuerst |
|---|---|
| ![Schnelles Sortieren](docs/guide/pictures/sort-de.webp) | ![Ähnliche Bilder in Gruppen](docs/guide/pictures/alike-de.webp) |
| **Suchen, mit Filtern und Zahlen** | **Vergleichen mit gemeinsamem Zoom** |
| ![Suchen mit den Filtern](docs/guide/pictures/search-de.webp) | ![Zwei Bilder nebeneinander](docs/guide/pictures/compare-de.webp) |
| **Beschreibungen von einem Modell auf Ihrem Rechner** | **Siebzehn Skins** |
| ![Das Fenster für KI-Beschreibungen](docs/guide/pictures/ai-de.webp) | ![Die Seite der Skins](docs/guide/pictures/appearance-de.webp) |

## Was es kann

Die Überschriften führen zur ausführlichen Beschreibung in der [Anleitung](docs/guide/de.md).

| | |
|---|---|
| **[Durchsehen](docs/guide/de.md#das-fenster)** | Ordnerbaum mit Laufwerken; Raster, Spalten, gefüllte Reihen oder Liste; große Vorschau; JPEG, PNG, WebP, GIF, TIFF, HEIC, AVIF, JPEG XL, SVG, Photoshop, Krita, OpenRaster, GIMP, RAW (mit seinem JPEG als ein Bild), Videos mit ihrer Länge |
| **[Verschieben](docs/guide/de.md#bilder-durch-ziehen-verschieben)** | Bilder und ganze Ordner ziehen, auch aus anderen Programmen und in andere; [zwei Ordner nebeneinander](docs/guide/de.md#zwei-ordner-nebeneinander); ein Protokoll, das alles zurücknimmt |
| **[Schnelles Sortieren](docs/guide/de.md#schnell-sortieren)** | Ein Bild groß, je eine Taste für zehn Lieblingsordner, und schon kommt das nächste |
| **[Suche und Filter](docs/guide/de.md#suche-und-filter)** | `jahr:2024 ort:"Lake Balaton" -tag:Katze`, oder dasselbe mit einem Klick; der Index entsteht im Hintergrund |
| **[Ähnliche Bilder](docs/guide/de.md#ähnliche-bilder-und-vergleichen)** | Dieselbe Datei doppelt, kleinere und gedrehte Kopien, Serienaufnahmen; zwei bis vier Bilder nebeneinander |
| **[Kalender](docs/guide/de.md#kalender)** und **[Karte](docs/guide/de.md#karte)** | Wann und wo die Bilder aufgenommen wurden; die Karte geht ohne Internet, OpenStreetMap lässt sich einschalten |
| **[Titel, Schlagwörter, Zeit, Ort](docs/guide/de.md#titel-schlagwörter-zeit-ort)** | In die Datei geschrieben, für ein Bild oder viele auf einmal; jedes Feld von EXIF, IPTC und XMP; Namen nach einem Muster, Ordner nach Datum |
| **[Kleinere Dateien, ohne Zusatzdaten](docs/guide/de.md#kleinere-dateien-ohne-zusatzdaten)** | JPEG verlustfrei, JPEG und HEIC mit gewählter Qualität; den Ort oder alles entfernen, auch in saubere Kopien |
| **[KI-Beschreibungen](docs/guide/de.md#ki-beschreibungen)** | Titel, Beschreibung, Schlagwörter und lesbarer Text für ganze Ordner, ins Deutsche oder Ungarische übersetzt; mit Ollama, LM Studio oder Lemonade |
| **[Verschlüsselte Bilder](docs/guide/de.md#verschlüsselte-bilder)** | `foto.jpg.age` hinter einem Schloss; mit dem Passwort geöffnet ein Bild wie alle anderen, nur im Arbeitsspeicher entschlüsselt |
| **[Erweiterungen](docs/guide/de.md#erweiterungen)** | Was nicht jeder braucht, lässt sich einzeln ausschalten |
| **[Aussehen](docs/guide/de.md#darstellung)** und **[Einstellungen](docs/guide/de.md#die-einstellungen-seite-für-seite)** | Hell, dunkel, Skins; alles andere Seite für Seite |
| **[Befehlszeile](docs/guide/de.md#kommandozeile)** | Suchen ohne Fenster, für Skripte und Zeitpläne |

## Download

Auf der [Seite der Veröffentlichungen](https://github.com/JoeSz/ExoImageBrowser/releases/latest):

| System | Datei |
|---|---|
| Windows 10 / 11 | `exoimagebrowser-VERSION-windows-x86_64.zip` |
| Linux, mit dem Qt 6 des Systems | `exoimagebrowser-VERSION-linux-x86_64.tar.gz` |
| Linux, alles in einer Datei | `exoimagebrowser-VERSION-linux-x86_64.AppImage` |
| macOS (Apple / Intel) | `exoimagebrowser-VERSION-macos-arm64.zip` / `…-x86_64.zip` |

Entpacken und starten. Wenn Sie das Programm an einen anderen Ort legen, nehmen Sie den Ordner `plugins` mit, unter Linux auch die Datei `exoimagebrowser.app`: Das kleine `exoimagebrowser` daneben startet sie nur und sagt in einem Fenster, was fehlt, wenn es nicht geht.

- **Linux:** braucht glibc 2.41 oder neuer (Debian 13, Fedora 42, Ubuntu 25.04, Arch …); das `.tar.gz` braucht außerdem Qt 6 mit seinem SVG-Teil und libjpeg-turbo, das AppImage hat sie dabei.
- **Startmenü:** Einstellungen → Allgemein → „In das System integrieren“ trägt das Programm dort ein und nimmt es auch wieder heraus. Wird ein AppImage im selben Ordner durch ein neueres ersetzt, bleibt der Eintrag.
- **Windows, macOS:** Die Dateien sind nicht signiert. Das System fragt beim ersten Start vielleicht nach; Windows mit Smart App Control lässt den Start unter Umständen nicht zu. Die Version für macOS entsteht automatisch, probiert hat sie noch niemand.

## Lizenz

GPL-3.0-or-later ([LICENSE](LICENSE)). Das fertige Programm enthält [zenjpeg](https://github.com/imazen/zenjpeg), das unter der AGPL-3.0 steht; die beiden
Lizenzen erlauben das (jeweils Abschnitt 13), und für diesen Teil gelten die Bedingungen der AGPL. Ortsnamen kommen von [GeoNames](https://www.geonames.org)
(CC BY 4.0), die einfache Karte von [Natural Earth](https://www.naturalearthdata.com) (gemeinfrei) und die aus dem Internet, wenn sie eingeschaltet ist, von
[OpenStreetMap](https://www.openstreetmap.org/copyright) (© OpenStreetMap-Mitwirkende, ODbL). Die Lizenzen der Symbole liegen bei den Skins.
