# ExoImageBrowser: für Entwickler

Sprachen: [English](en.md) · [Magyar](hu.md) · Deutsch

Wie das Programm aufgebaut ist, wie Sie es bauen und testen, und wie Sie etwas hinzufügen: eine Sprache, einen Skin, eine Erweiterung oder eine Änderung am Programm selbst.
Was das Programm für seine Benutzer kann, steht in der [Anleitung](../guide/de.md).

| Ich möchte … | Hier steht es |
|---|---|
| … Farben und Symbole ändern | [Skins](#skins) (ohne Programmieren) |
| … es in meine Sprache übersetzen | [Texte und Sprachen](#texte-und-sprachen) |
| … eine Erweiterung schreiben | [Die erste Erweiterung](#die-erste-erweiterung) |
| … wissen, wie die Erweiterungen des Programms arbeiten | [Erweiterungen](#erweiterungen) |
| … das Programm bauen | [Bauen](#bauen), oder Schritt für Schritt je System: [Bauen auf einem frischen System](building.de.md) |
| … mich im Code zurechtfinden | [Der Quellcode](code.de.md) |
| … das Programm selbst ändern | [Am Programm etwas ändern](#am-programm-etwas-ändern) |
| … einen Fehler melden | [Fehler und Vorschläge](#fehler-und-vorschläge) |

## Die Teile

Das Programm ist in Rust geschrieben, seine Fenster in [Slint](https://slint.dev). Unter Linux zeichnet sie Qt, unter Windows und macOS Slint selbst. Bilddateien lesen, kleine Bilder und das Ausführen von Erweiterungen sind derselbe Code wie im [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer): das Paket `exoimage-core`, das im Projekt des Betrachters liegt.

```mermaid
flowchart LR
    ui["ui/*.slint<br>die Fenster"] <--> app["src/app/<br>verbindet Fenster und Arbeit"]
    app --> work["src/<br>die Arbeit, ohne Fenster"]
    work --> core["exoimage-core (vom Betrachter)<br>Bilddateien, Daten, Erweiterungen"]
    work <-->|JSON-Zeilen und<br>gemeinsamer Speicher| plugins["plugins/<br>eigene Programme"]
    work <--> index[("index.db")]
```

| Ordner | Was darin liegt |
|---|---|
| `ui/` | die Fenster; `main.slint` ist das Hauptfenster, `theme.slint` hat Farben und Symbole, `tr.slint` die Texte, die aus Rust kommen. Schriftgrößen sind `Look.size`, `.small` oder `.large`, nie eine Zahl, und was Text enthält, wird mit `Look.by` multipliziert: Die Größe ist einstellbar. Menüs und kurze Meldungen kommen aus exocommon |
| `src/app/` | was bei einem Klick geschieht: eine Datei für jedes Fenster oder jede Leiste |
| `src/index/` | der Index: Bilder im Hintergrund sammeln, die Sprache des Suchfelds (`query.rs`), ähnliche Bilder (`alike.rs`) |
| `src/ops/` | kopieren, verschieben, umbenennen, der Papierkorb und das Protokoll, das alles zurücknimmt |
| `src/thumbs/` | die Speicher der kleinen Bilder |
| `src/describing/` | KI-Beschreibungen für ganze Ordner: der Lauf selbst, Übersetzung, Ortsnamen, digiKam |
| `src/ai/` | der Weg zu den Erweiterungen für KI |
| `src/` | alles andere, eine Datei je Thema: `dirs.rs` Ordner, `layout.rs` wo die Bilder liegen, `pick.rs` die Auswahl, `command.rs` die Befehlszeile … Die ersten Zeilen jeder Datei sagen, wozu sie da ist. |
| `src/starter.rs`, `src/entry.rs` | Linux: das kleine Programm, das angeklickt wird. Es lädt das eigentliche (`exoimagebrowser.app`, eine Bibliothek) und sagt in einem Fenster, was nicht stimmt, wenn das nicht geht. In `entry.rs` beginnt das Programm selbst |
| `plugins/` | die Erweiterungen, die mit dem Programm kommen |
| `src/keeps.rs` | die zwei Orte für Einstellungen und Daten: Jede eigene Datei steht dort, und nur dort. Die Arbeit selbst (umziehen, auswählen, die Seite **Speicherorte**) macht exocommon |
| `lang/` | die Übersetzungen. (Die Skins aller Exo-Programme liegen in [exocommon](https://github.com/JoeSz/exocommon), in `skins/`.) |
| `docs/` | die Anleitung und diese Seiten |
| `tools/` | die Skripte für die Pakete und die Übersetzungen |

Alle Dateien, die Typen, die Threads, und wo man für eine Änderung anfängt: **[Der Quellcode](code.de.md)**.

### Wie die Bilder auf den Bildschirm kommen

1. `src/dirs.rs` liest den Ordner, `src/layout.rs` sagt, wo welche Kachel liegt.
2. `src/thumbs/` gibt das kleine Bild: aus dem Arbeitsspeicher, aus dem Speicher auf der Platte, oder einige Threads machen es neu. Was zu sehen ist, kommt zuerst. Unter Linux ist es derselbe Speicher, den auch Dolphin und andere Programme benutzen.
3. `src/app/grid.rs` behält nur die sichtbaren Kacheln. Ein Ordner mit fünfzigtausend Bildern ist deshalb so schnell wie einer mit fünfzig.

**Im Thread des Fensters läuft nichts Langsames.** Die Arbeit geht in einen eigenen Thread und schickt ihre Nachrichten (`News` in `src/app/work.rs`) an das Fenster zurück.

### Wie Dateien verschoben werden

`src/ops/plan.rs` sagt zuerst, was geschehen würde und was im Weg steht. `run.rs` führt es aus, `journal.rs` schreibt auf, wie es zurückgenommen wird. Eine Kopie auf einer anderen Platte wird noch einmal gelesen und verglichen, bevor das Original verschwindet. Ohne den Papierkorb wird nichts gelöscht, außer der Benutzer verlangt es.

## Bauen

Die kurze Fassung für Arch Linux. Ubuntu, Fedora und das Programm für Windows, mit Zeiten, Größen und den üblichen Fehlern: **[Bauen auf einem frischen System](building.de.md)**.

Sie brauchen ein aktuelles stabiles Rust ([rustup](https://rustup.rs)). Unter Linux außerdem Qt 6 mit seinen Header-Dateien, einen C++-Compiler, clang, cmake, nasm und libjpeg-turbo. Die drei Projekte müssen nebeneinander liegen.

```bash
sudo pacman -Syu --needed base-devel git rustup clang cmake nasm pkgconf qt6-base qt6-svg qt6-wayland libjpeg-turbo
rustup default stable
git clone https://github.com/JoeSz/ExoImageViewer.git
git clone https://github.com/JoeSz/exocommon.git
git clone https://github.com/JoeSz/ExoImageBrowser.git
cd ExoImageBrowser
QMAKE=/usr/bin/qmake6 cargo build --release
bash tools/pack-linux.sh     # dist/linux/…tar.gz: das Programm mit seinen Erweiterungen und Skins, startbereit
```

Debian 13 und macOS: Jeder Schritt steht in [.github/workflows/build.yml](../../.github/workflows/build.yml), mit den Namen aller Pakete. `VIEWER` und `COMMON` in dieser Datei sind die Stände von ExoImageViewer und exocommon (das Einstellungsfenster und die Skins aller Exo-Programme), die zu diesem hier gehören. Das Programm für Windows lässt sich auch unter Linux bauen, mit `--target x86_64-pc-windows-gnu`.

Ein nur gebautes, nicht gepacktes Programm findet seine Erweiterungen nicht: Sie gehören neben das Programm nach `plugins/NAME`, jede mit ihrer `plugin.toml`. `bash tools/pack-plugins.sh target/release ORDNER` legt sie dorthin.

## Testen

```bash
cargo build -p local-ai -p cloud-ai -p ollama-setup -p encrypted-pictures -p calendar -p map -p layered-pictures -p example-program -p example-library   # die Tests starten sie
QT_QPA_PLATFORM=offscreen cargo test --workspace                            # alle Tests
cargo test --lib journal                                                    # nur die mit diesem Wort im Namen
cargo fmt
```

- Die Tests stehen am Ende der Datei, zu der sie gehören; die, die das Fenster mit Maus und Tasten wie ein Benutzer bedienen, sind in `src/app/tests.rs`. Sie brauchen keinen Bildschirm.
- Die Bilder dafür werden während des Laufs gezeichnet. Server werden nachgeahmt: Kein Test braucht das Internet oder ein echtes Modell.
- Mit `EXOIMAGEBROWSER_DATA=ORDNER` benutzt das Programm andere Einstellungen als Ihre eigenen, samt Index, Erweiterungen und Skins. Nehmen Sie es immer, wenn Sie etwas ausprobieren.

## Texte und Sprachen

Der Text im Programm ist englisch: `@tr("Quick sorting")` in den `.slint`-Dateien. Alle Übersetzungen stehen an einer Stelle, in `tools/lang.py`, eine Zeile je Text: Englisch, Ungarisch, Deutsch. Das hier schreibt die Dateien in `lang/` und sagt, was fehlt:

```bash
python tools/lang.py
```

**Einen Text verbessern:** Ändern Sie dort seine Zeile und starten Sie das Skript.

**Eine neue Sprache**, zum Beispiel Französisch:

1. Ergänzen Sie die Zeilen in `tools/lang.py` um eine Spalte, und das Kürzel dort, wo `("hu", "de")` steht. Was fehlt, bleibt englisch.
2. Tragen Sie die Sprache in die Liste der Namen in `src/app/options.rs` (`spoken`) ein, in `LANGUAGES` in `src/app/options.rs`, und ihr Kürzel in `language` in `src/app/mod.rs`.
3. Die Wörter des Suchfelds (`year:`, `tag:` …) stehen in `src/index/query.rs`; die englischen gelten immer.
4. Die Anleitung: Kopieren Sie `docs/guide/en.md` nach `fr.md` und übersetzen Sie sie. Das kann später kommen.
5. Die Erweiterungen sagen ihre Namen selbst: `names` und `labels` in jeder `plugin.toml`.

Eine Schaltfläche ist auf Deutsch oder Ungarisch leicht doppelt so lang wie auf Englisch. Sehen Sie sich die Fenster deshalb einmal in Ihrer Sprache an.

## Skins

Ein Skin ist ein Ordner oder eine Zip-Datei mit Farben und, wenn Sie möchten, Symbolen. Das Format ist in ExoImageViewer, ExoImageBrowser und ExoMotion dasselbe, ein Skin passt zu allen dreien: **[Einen Skin machen](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/skins.md)**.

Die Namen der 33 Symbole dieses Programms stehen in `ICONS` in `src/app/skins.rs`, daneben (`ALSO`) die Namen, die die Symbolsätze von Linux dafür haben. Die eigenen Symbole des Programms liegen in `ui/icons/color`.

![Die Seite der Skins](../guide/pictures/appearance-de.webp)

## Erweiterungen

Eine Erweiterung ist ein eigenes Programm in einem Ordner mit einer `plugin.toml`. Der Browser startet es, schreibt den Auftrag in seine Eingabe, ein JSON-Objekt je Zeile, und liest die Antworten aus seiner Ausgabe. Große Dinge wie Bilder liegen in einem Speicher, den beide sehen. Die Nachrichten und die `plugin.toml` sind dieselben wie im Betrachter: **[Eine Erweiterung schreiben](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/plugins.md)**.

**Was hier anders ist:** Der Betrachter nimmt die Aktionen jeder Erweiterung in sein Menü auf. In ExoImageBrowser stehen die Aktionen fremder Erweiterungen im Menü eines Bildes unter **Erweiterungen**. Seine eigenen sechs ruft es dagegen an bestimmten Stellen auf:

| Erweiterung | Auftrag | Wo er benutzt wird |
|---|---|---|
| `local-ai`, `cloud-ai` | `models`: die Liste der Modelle eines Servers | das Fenster für Beschreibungen, der Vergleich von Modellen |
| | `ask`: eine Frage, mit oder ohne Bild; die Antwort kommt in Stücken | beschreiben, übersetzen, vergleichen |
| `local-ai` | `ollama`: startet Ollama und hält es, bis der Auftrag zurückgenommen wird | immer wenn ein Modell gebraucht wird |
| `cloud-ai` | `key`, `has-key`: der Schlüssel eines Dienstes im Passwortspeicher des Systems | die Seite der Erweiterungen |
| `ollama-setup` | `set-up`, `load`, `remove`: Ollama und seine Modelle | die Frage im Fenster für Beschreibungen und in den Einstellungen |
| `encrypted-pictures` | `open`: entschlüsselt eine Datei in gemeinsamen Speicher; `seal`: verschlüsselt, was dort liegt, mit demselben Passwort | überall, wo ein Bild gelesen oder geschrieben wird (`src/sealed.rs`) |
| `layered-pictures` | `picture`: das fertige Bild einer Datei von Photoshop, Krita, OpenRaster oder GIMP, in gemeinsamem Speicher | kleine Bilder, Vorschau, Vergleich, Index |
| `calendar` | `days`: wie viele Bilder jeder Tag oder Monat hat, und das beste davon | der Kalender |
| `map` | `draw`: die Karte eines beliebigen Ortes in beliebiger Größe, als Bild | die Karte |

Die Einstellungen und Antworten jedes Auftrags stehen am Anfang seiner Quelle: [`plugins/common/work.rs`](../../plugins/common/work.rs), [`plugins/ollama-setup/main.rs`](../../plugins/ollama-setup/main.rs), [`plugins/encrypted-pictures/main.rs`](../../plugins/encrypted-pictures/main.rs). So wird zum Beispiel nach den Modellen eines Ollama gefragt:

```json
{"type":"run","action":"models","settings":{"server":"http://127.0.0.1:11434","kind":"ollama","farthest":"here"}}
```

Und die Antwort:

```json
{"type":"data","data":[{"name":"qwen3.5:9b","sees":true,"cloud":""}]}
{"type":"done"}
```

![Die Seite der Erweiterungen](../guide/pictures/extensions-de.webp)

### Die erste Erweiterung

Eine Erweiterung kann in jeder Sprache geschrieben werden. Diese ist in Python, für Linux und macOS, und sagt, wie groß ein Bild ist.

1. **Einstellungen → Erweiterungen → Erweiterungen anderer → Ordner öffnen.** Legen Sie dort einen Ordner `picture-size` an.
2. Legen Sie eine Datei `plugin.toml` hinein:

   ```toml
   api = 2
   type = "program"
   name = "Picture size"
   version = "1.0.0"
   file = "picture-size"

   [[action]]
   id = "size"
   label = "Size of the picture"
   output = "text"
   ```

3. Und daneben das Programm `picture-size`:

   ```python
   #!/usr/bin/env python3
   import json, sys

   def say(**message):
       print(json.dumps(message), flush=True)

   for line in sys.stdin:
       message = json.loads(line)
       if message["type"] == "run":
           million = message["width"] * message["height"] / 1_000_000
           say(type="text", text=f"{message['width']} x {message['height']}, {million:.1f} megapixels")
           say(type="done")
   ```

4. Öffnen Sie die Einstellungen noch einmal und schalten Sie sie ein. Halten Sie dann die rechte Maustaste auf einem Bild gedrückt: **Erweiterungen → Size of the picture**. Sind mehrere Bilder ausgewählt, stehen die Größen von allen in einem Fenster.

Die Ordner [plugins/example-program](../../plugins/example-program) und [plugins/example-library](../../plugins/example-library) zeigen mehr und eignen sich als Anfang. Jeder ist eine einzige Quelldatei mit ihrer `plugin.toml`:

| | `example-program` | `example-library` |
|---|---|---|
| Was es ist | ein eigenes Programm | eine Bibliothek, die in den Browser geladen wird |
| Wenn es abstürzt | nur diese Aktion misslingt | der Browser schließt sich auch |
| **Schwarzweiß** | ein Bild kommt zurück: Es wird eine neue Datei | dasselbe |
| **Größe und Helligkeit** | ein Text kommt zurück | dasselbe |
| **Größe der Datei** | nur der Name der Datei wird gebraucht (`input = "path"`) | – |
| **Zehn Sekunden nichts** | wie etwas Langes angehalten wird | dasselbe |

```bash
cargo build --release -p example-program      # target/release/example-program
rustc --edition 2021 -O --crate-type cdylib -o example-library.so plugins/example-library/main.rs
```

Bauen Sie sie im Ordner des Projekts und legen Sie jede mit ihrer `plugin.toml` in einen eigenen Ordner, wie oben. (Die Bibliothek endet unter Windows auf `.dll`, unter macOS auf `.dylib`; das Programm unter Windows auf `.exe`.)

Beide kommen auch mit dem Programm, samt Quellcode, im Ordner `plugins` daneben, und stehen auf der Seite **Erweiterungen**, ausgeschaltet: Zum Ausprobieren muss nichts gebaut werden. Unter dem Namen einer Erweiterung steht das `label` ihrer ersten Aktion; die Beispiele haben dafür eine eigene, die in keinem Menü steht (`output = "data"`). Wenn Sie eine ändern möchten, kopieren Sie ihren Ordner unter **einem anderen Namen** in den Ordner Ihrer eigenen Erweiterungen. `the_examples_work` in `src/ops/action.rs` testet beide.

Jede Nachricht ist in [Eine Erweiterung schreiben](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/plugins.de.md) von ExoImageViewer beschrieben, und die meisten Erweiterungen laufen in beiden Programmen. Was hier anders ist:

- Ein Ergebnis mit `output = "image"` wird eine neue Datei neben dem Original, benannt nach dem `label`: `IMG_1 - Negativ.jpg`.
- `input = "selection"` bekommt das ganze Bild: Innerhalb eines Bildes lässt sich hier nichts auswählen.
- Aktionen mit `input = "marked"`, mit `output = "data"` oder mit Modellen (`needs`) stehen nicht im Menü.
- Bei mehreren ausgewählten Bildern wird die Aktion für jedes einzeln aufgerufen, nacheinander.

**Eine neue Erweiterung des Programms selbst** braucht ihren Ordner in `plugins/`, eine Zeile in `[workspace]` der `Cargo.toml` und ihren Namen in `src/plugins.rs`; dort steht auch, ob sie von selbst an ist. Mit `build = "../build.rs"` in ihrer `Cargo.toml` zeigt Windows, was die Datei ist (Name, Version, Lizenz). Die Regel: Was nicht jeder braucht, oder nur selten, ist eine Erweiterung; was ins Internet geht, ist immer eine, und ist aus. (Die Karte hat dafür einen eigenen Schalter: Nur die Kacheln von OpenStreetMap werden geladen, und nur, wenn sie eingeschaltet wurden.)

**Die einfache Karte** ist `plugins/map/world.map`, erzeugt von [`tools/map-data.py`](../../tools/map-data.py) aus den Daten von [Natural Earth](https://www.naturalearthdata.com) (gemeinfrei). Ein anderer Server für die Kacheln lässt sich in der `settings.json` als `map_tiles` angeben; bitte vorher dessen Nutzungsbedingungen ansehen.

`cloud-ai` ist der einzige Teil des Programms, der ein Bild ins Internet schicken kann, und `local-ai` lehnt jede Adresse außerhalb des eigenen Netzwerks ab.

## Am Programm etwas ändern

- **Ein Thema, eine Datei.** Die Arbeit kennt die Fenster nicht (`src/`), die Fenster tun die Arbeit nicht (`src/app/`, `ui/`). So lässt sich das meiste ohne Fenster testen.
- **Kommentare sagen, warum**, auf Englisch und in einfachen Worten. Was geschieht, sagt der Code.
- **Keine neue Abhängigkeit ohne Not.** Jede Zeile in `Cargo.toml` sagt, wozu sie da ist.
- **Was dem Benutzer gehört, darf nicht verloren gehen.** Jede Änderung an Dateien lässt sich zurücknehmen oder geht über den Papierkorb, und was von Hand geschrieben wurde, überschreibt kein Modell.
- **Bilder bleiben auf dem Rechner.** Nichts geht ins Internet, solange der Benutzer es nicht eingeschaltet hat, und was verschlüsselt ist, kommt nie unverschlüsselt auf die Platte. Änderungen, die daran rütteln, werden nicht übernommen.
- Eine Änderung am gemeinsamen Code gehört zuerst in den ExoImageViewer.

## Veröffentlichungen

Die Version steht in `Cargo.toml`. Ein Tag mit derselben Nummer (`v0.21.0`) startet den Bau auf GitHub: Tests, dann die Pakete für Linux, Windows und macOS, am Ende die Veröffentlichung mit den Prüfsummen. Hat GitHub keinen freien Mac, erscheint sie ohne dieses Paket.

## Fehler und Vorschläge

Bitte schreiben Sie in die [Issues](https://github.com/JoeSz/ExoImageBrowser/issues): was Sie getan haben, was Sie erwartet haben und was stattdessen geschehen ist. Die Version zeigt **F1**. Macht eine bestimmte Datei Ärger, hilft es am meisten, sie zu haben; sehen Sie vorher nach, ob etwas Privates darin ist.

Bei einer größeren Änderung fragen Sie bitte dort, bevor Sie Arbeit hineinstecken. Die Lizenz ist GPL-3.0-or-later; was Sie beitragen, steht unter derselben.
