# Der Quellcode

Sprachen: [English](code.en.md) · [Magyar](code.hu.md) · Deutsch

Für alle, die diesen Code zum ersten Mal öffnen: was wo liegt, was zwischen dem Start und den Bildern auf dem Bildschirm geschieht, wem was gehört und wo man für eine Änderung anfängt. Wie gebaut wird, steht in [Bauen auf einem frischen System](building.de.md), die Regeln für Änderungen stehen in [Für Entwickler](de.md#am-programm-etwas-ändern).

**Inhalt:** [In fünf Minuten](#in-fünf-minuten) · [Vom Start bis zu den Bildern](#vom-start-bis-zu-den-bildern) · [Die wichtigsten Typen](#die-wichtigsten-typen) · [Die Threads](#die-threads) · [Wo anfangen](#wo-anfangen) · [Alle Dateien](#alle-dateien)

## In fünf Minuten

- **Drei Schichten.** `ui/` zeichnet. `src/app/` verbindet: Es nimmt entgegen, was Maus und Tasten tun, und bringt Ergebnisse ins Fenster. Alles andere in `src/` macht die Arbeit und kennt kein Fenster.
- **Ein Thread für das Fenster.** Darauf läuft nichts Langsames. Die Arbeit geht an andere Threads, die eine `News` zurückschicken.
- **Alles geht über den Pfad.** Ein Bild ist der Pfad seiner Datei. Es gibt keine Bibliothek, in die Bilder importiert werden müssten, und der Index lässt sich jederzeit wegwerfen.
- **Was Dateien ändert, ist ein `Job`.** Ein einziger Thread erledigt sie nacheinander, und jeder hinterlässt die Schritte, mit denen er zurückgenommen wird.
- **Zwei andere Projekte sind eingebaut:** `exoimage-core` (Bilddateien lesen und schreiben, Erweiterungen ausführen) aus [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer) und [exocommon](https://github.com/JoeSz/exocommon) (Einstellungsfenster, Skins, Menüs, Symbol neben der Uhr, die Orte der Dateien).

Diese Dateien lesen Sie am besten zuerst, in dieser Reihenfolge: `src/layout.rs` (nur Zahlen, leicht zu verfolgen), `src/app/folders.rs`, `src/app/grid.rs`, den Anfang von `src/app/work.rs` und dann `take_news` in `src/app/mod.rs`, wo alles zusammenkommt.

## Vom Start bis zu den Bildern

```mermaid
sequenceDiagram
    participant W as Thread des Fensters
    participant B as im Hintergrund
    W->>W: starter.rs → entry.rs → app::run
    W->>B: open_folder → work::read_folder
    B-->>W: News::Listed (Dateien, erste Größen)
    W->>W: take_files → layout::arrange → Grid::show
    W->>B: Loader: Diese sind zu sehen
    B-->>W: News::Thumbs (einige sind fertig)
    W->>W: Grid::show setzt sie in die Kacheln
```

1. **Die Datei, die gestartet wird.** Unter Linux ruft `src/main.rs` den `src/starter.rs` auf. Er lädt das eigentliche Programm, die Bibliothek `exoimagebrowser.app`, und sagt in einem eigenen Fenster, was fehlt, wenn das misslingt. Unter Windows und macOS geht `main.rs` direkt weiter.
2. **`src/entry.rs`** liest die Befehlszeile mit `start::parse`. `--search`, `--index-only` und Ähnliches erledigt `src/command.rs` ohne Fenster. Gibt es schon ein Fenster des Programms, kann `src/handover.rs` ihm den Wunsch übergeben, und dieser Start endet.
3. **`app::run`** in `src/app/mod.rs` öffnet die Orte für Einstellungen und Daten (`src/keeps.rs`), erzeugt das Fenster und die `App` und lässt die Schleife von Slint laufen, bis das Fenster geschlossen wird.
4. **`App::new`** liest die Einstellungen, startet die Threads, verbindet jeden Rückruf des Fensters (`connect`) und öffnet den letzten Ordner.
5. **`open_folder`** in `src/app/folders.rs` gibt dem Ordner eine neue Nummer (`round`), leert das Raster und lässt den Ordner von `work::read_folder` lesen. Die Antwort kommt als `News::Listed`, mit Breite und Höhe der ersten Bilder, damit nichts springt. Die übrigen folgen als `News::Pixels`. Eine Antwort mit einer alten Nummer wird verworfen: Der Benutzer ist schon weiter.
6. **`take_files`** übergibt die Dateien an das `Grid`. Es sortiert sie, und `layout::arrange` berechnet aus Breite und Höhe jedes Bildes, wo welche Kachel liegt. Das sind nur Zahlen, gezeichnet ist noch nichts.
7. **`App::show`** ruft `Grid::show` mit dem sichtbaren Teil des Rasters auf. Nur für diese Bilder gibt es Kacheln im Fenster, und eine, die hinausgescrollt wird, bekommt das nächste Bild.
8. **Die kleinen Bilder.** `Grid::show` sagt dem `Loader` (`src/thumbs/mod.rs`), was zu sehen ist. Seine Threads nehmen diese zuerst, dann die nächstgelegenen, dann den Rest des Ordners: aus dem Speicher auf der Platte, oder `decode::thumbnail` macht sie. `News::Thumbs` sagt nur, dass etwas fertig ist. `take_news` ruft `show` noch einmal auf, und die Kacheln bekommen ihre Bilder.

Scrollen beginnt bei Schritt 7, eine andere Bildgröße bei 6, eine Suche ebenfalls bei 6, nur kommen die Dateien dann aus dem Index statt aus einem Ordner.

## Die wichtigsten Typen

| Typ | Wo | Was es ist, und wem es gehört |
|---|---|---|
| `MainWindow` | `ui/main.slint` | das Fenster. Slint macht daraus den Rust-Typ; Eigenschaften werden gesetzt, Rückrufe kommen an |
| `App` | `src/app/mod.rs` | das Programm hinter dem Fenster, eines je Fenster. `app::run` hält es in einem `Rc`; Rückrufe und Zeitgeber kennen es nur schwach, darum verschwindet es mit dem Fenster |
| `State` | `src/app/mod.rs` | alles, was sich ändert: Einstellungen, Ordner, Raster, Baum, Suche, offene Dialoge. Es liegt in `App::st`, einer `RefCell`: nur kurz ausleihen, und nie, während Sie etwas aufrufen, das es ebenfalls ausleiht |
| `Pane` | `src/app/panes.rs` | was der andere von zwei Ordnern nebeneinander für sich hat. Aller Code arbeitet mit der aktiven Seite; `with_other` lässt die beiden für einen Moment die Plätze tauschen |
| `Grid` | `src/app/grid.rs` | die Dateien eines Ordners in ihrer Reihenfolge, ihre Plätze, die Auswahl und die sichtbaren Kacheln |
| `Arranged`, `Shape` | `src/layout.rs` | wo welche Kachel liegt; was an diesem Punkt ist; welche rechts daneben liegt |
| `Pick` | `src/pick.rs` | die Auswahl: Nummern der Plätze im Raster, und das aktuelle Bild |
| `Entry`, `Listing`, `Tree` | `src/dirs.rs` | eine Datei mit Größe und Datum; ein gelesener Ordner; der Baum links |
| `Loader`, `Cache` | `src/thumbs/mod.rs` | die kleinen Bilder einer Seite, mit eigenen Threads; dahinter der Speicher auf der Platte |
| `News`, `Tell` | `src/app/work.rs` | was der Hintergrund dem Fenster sagt, und der Weg dorthin. `Tell` kann jeder Thread als Kopie bekommen |
| `Job`, `Outcome` | `src/app/work.rs`, `src/ops/run.rs` | eine Aufgabe mit Dateien, und wie sie ausging: was erledigt wurde, was ausgelassen wurde und warum |
| `Entry`, `Back`, `Journal` | `src/ops/journal.rs` | ein Schritt in der Liste des Erledigten; wie jede Datei zurückkommt; die Liste selbst |
| `Index` | `src/index/mod.rs` | die SQLite-Datei des Index. Der Verwalter und der Sucher (siehe unten) öffnen sie jeweils für sich |
| `Plugin`, `Answer` | exoimage-core, über `src/plugins.rs` | eine gefundene Erweiterung; was sie geantwortet hat |
| `Settings` | `src/settings.rs` | `settings.json` |
| `Storage` | exocommon, über `src/keeps.rs` | wo unsere Dateien liegen. Fragen Sie es nach einem Pfad, setzen Sie nie selbst einen zusammen |

## Die Threads

Der Zustand des Fensters gehört dem Fenster allein; die anderen bekommen Kopien und schicken Nachrichten. Die wenigen Sperren liegen in `src/thumbs/mod.rs`, `src/plugins.rs`, `src/layers.rs`, `src/sealed.rs`, `src/video.rs` und `src/ai/ollama.rs` sowie um das Protokoll.

| Thread | Wo | Was er macht |
|---|---|---|
| das Fenster | `src/app/` | alles, was zu sehen ist |
| kleine Bilder, 2 bis 6 je `Loader` | `src/thumbs/mod.rs` | ein `Loader` für die linke Seite, einer für die rechte, einer für Kalender und Karte; die Threads schlafen, bis es etwas zu tun gibt |
| Arbeiter | `worker` in `src/app/work.rs` | erledigt jeden `Job`, einen nach dem anderen |
| Verwalter des Index | `src/index/keeper.rs` | geht mit niedriger Priorität durch die überwachten Ordner; wartet, während Dateien kopiert werden |
| Sucher | `finder` in `src/app/search.rs` | sucht im Index und zählt für die Filter |
| über das Bild | `about` in `src/app/work.rs` | liest, was die Seitenleiste zeigt; nur das letzte Bild zählt |
| große Bilder | `large_pictures` in `src/app/work.rs` | Vorschau und Vergleichen |
| Zähler | `counter` in `src/app/work.rs` | die Zahlen neben den Ordnern des Baums |
| Empfänger | `src/handover.rs` | nimmt Wünsche eines später gestarteten Programms entgegen |
| kurze | `thread::spawn`, wo es gebraucht wird | eine Frage, eine Antwort: ein Ordner, ein Dialog des Systems, eine Versionsnummer |

Zwei Muster kommen immer wieder. **„Nur der letzte zählt“:** Ein Thread nimmt alle wartenden Aufträge aus seinem Kanal und erledigt nur den letzten. **„Noch gewünscht?“:** Eine Antwort trägt die Nummer ihrer Frage (`round`, `asked`), und `take_news` lässt aus, worauf niemand mehr wartet.

## Wo anfangen

| Sie möchten … | Fangen Sie hier an |
|---|---|
| … einen Eintrag im Menü eines Bildes | `MenuItem` in `ui/main.slint` mit `root.act("my-word")`, dann eine Zeile für `"my-word"` in `act` in `src/app/actions.rs` |
| … eine Taste | `key` in `src/app/actions.rs`; Vorschau, Vergleichen und schnelles Sortieren haben eine eigene Funktion für Tasten |
| … eine Einstellung | ein Feld mit seinem üblichen Wert in `src/settings.rs`, seine Zeile in `list_all` und in `take` in `src/app/options.rs`, sein Text in `ui/settings_texts.slint`; was sofort geschehen muss, steht in `settings_changed` |
| … etwas Neues mit Dateien tun | eine Funktion in `src/ops/`, die ein `Outcome` mit dem Rückweg liefert; ein `Job` in `src/app/work.rs`; was darüber gesagt wird, in `job_done` in `src/app/actions.rs` |
| … etwas Neues über ein Bild zeigen | `About` in `src/app/work.rs` liest es im Hintergrund, `src/app/side.rs` macht Zeilen daraus, `ui/side.slint` zeigt sie |
| … ein Feld für die Suche | `Field` in `src/index/query.rs` mit seinen Namen, dann die Bedeutung in `src/index/mod.rs` |
| … etwas Neues über jedes Bild im Index behalten | `src/index/details.rs` liest es, die Tabelle steht in `src/index/mod.rs`. Mit einer anderen `VERSION` wird der Index neu gemacht |
| … eine weitere Art von Dateien zeigen | meistens in `exoimage-core`, oder als Erweiterung mit einem Teil `[pictures]`; was der Browser zeigt, sagt `src/decode.rs` |
| … ändern, wie die Bilder liegen | `src/layout.rs`, mit seinen Tests |
| … ein Fenster | eine eigene `.slint`-Datei und eine gleichnamige Datei in `src/app/`; am kleinsten ist `said.slint` mit `foreign.rs` |
| … etwas, das nicht jeder braucht | [eine Erweiterung](de.md#die-erste-erweiterung) |
| … einen Text ändern | `@tr("…")` in der `.slint`-Datei und seine Zeile in `tools/lang.py`: [Texte und Sprachen](de.md#texte-und-sprachen) |

Jede Datei sagt in ihren ersten Zeilen, wofür sie da ist, und hat ihre Tests am Ende. Was der Benutzer mit Maus und Tasten tut, wird in `src/app/tests.rs` getestet: mit dem echten Fenster, aber ohne Bildschirm. Für die meisten Änderungen gibt es dort einen Test, den man kopieren kann.

## Alle Dateien

### Das Programm selbst: `src/`

| Datei | Was darin ist |
|---|---|
| `main.rs`, `starter.rs`, `starter/window.rs` | die Datei, die gestartet wird; unter Linux das kleine Programm, das das eigentliche lädt, und sein Fenster für „das fehlt“ |
| `lib.rs`, `entry.rs` | die Liste der Teile; der Anfang des Programms selbst |
| `start.rs`, `command.rs` | die Befehlszeile; was ohne Fenster geschieht |
| `handover.rs` | Wünsche an das Fenster, das schon läuft |
| `keeps.rs`, `settings.rs` | wo unsere Dateien liegen; die Einstellungen |
| `integrate.rs` | der Eintrag im Startmenü |
| `dirs.rs`, `layout.rs`, `pick.rs` | Ordner und der Baum; die Plätze der Kacheln; die Auswahl |
| `decode.rs`, `layers.rs`, `video.rs` | Bilder für das Fenster; solche mit Ebenen, über die Erweiterung; Videos |
| `names.rs` | neue Namen nach einem Muster, Ordner nach Datum |
| `notes.rs`, `fields.rs`, `blocks.rs`, `held.rs` | Titel, Schlagwörter, Sterne und Ähnliches als Ganzes; jedes einzelne Feld von EXIF, XMP und IPTC; die Datenblöcke in HEIC und AVIF; eine Datei auf der Platte oder nur im Arbeitsspeicher |
| `camera.rs`, `seen.rs` | was die Seitenleiste über die Kamera sagt, und darüber, was ein Modell gesehen hat |
| `describe.rs` | schreibt in die Datenbank des Skripts photo-describe |
| `sealed.rs` | verschlüsselte Bilder: nur im Arbeitsspeicher geöffnet |
| `plugins.rs`, `programs.rs` | unsere Erweiterungen und die von anderen; die Programme für „Öffnen mit“ |
| `system_colours.rs`, `texts.rs`, `wheel.rs` | die Farben des Systems; Zahlen und Daten als Text; ganze Rasten des Mausrads |

### Fenster und Arbeit verbinden: `src/app/`

| Datei | Was darin ist |
|---|---|
| `mod.rs` | `App`, `State`, Start, `connect`, `take_news`, `show` |
| `work.rs` | `News`, `Tell`, `Job` und die meisten Threads |
| `grid.rs`, `folders.rs`, `panes.rs` | die Bilder; Ordner öffnen, der Baum; zwei Ordner nebeneinander |
| `mouse.rs`, `system_drag.rs` | Klicken, Auswählen, Ziehen; Ziehen aus dem Fenster hinaus unter Windows und macOS |
| `actions.rs` | Menü, Tasten, und was von einer Aufgabe zurückkommt |
| `search.rs`, `alike.rs`, `marks.rs` | Suche und Filter; ähnliche Bilder; aussortierte und markierte Bilder |
| `preview.rs`, `compare.rs`, `playing.rs`, `side.rs` | ein Bild groß; zwei bis vier nebeneinander; Videos unter der Maus; die Seitenleiste |
| `sorting.rs`, `naming.rs`, `notes.rs`, `tidy.rs` | schnelles Sortieren; neue Namen; das Fenster für Titel und Schlagwörter; Zusatzdaten und kleinere Dateien |
| `views.rs`, `calendar.rs`, `map.rs` | die zwei Seiten in der Mitte des Fensters, und was sie gemeinsam haben |
| `describing.rs`, `matrix.rs`, `ollama.rs`, `places.rs`, `digikam.rs` | KI-Beschreibungen, Modelle vergleichen, Ollama einrichten, Ortsnamen, digiKam |
| `options.rs`, `extensions.rs`, `skins.rs`, `about.rs`, `tray.rs` | die Einstellungen; die Seite der Erweiterungen; Skins; „Über“; das Symbol neben der Uhr |
| `foreign.rs`, `openers.rs`, `sealed.rs`, `front.rs` | Erweiterungen von anderen; „Öffnen mit“; nach einem Passwort fragen; das Fenster nach vorn holen |
| `tests.rs` | das Fenster ohne Bildschirm |

### Die größeren Themen

| Ordner | Dateien |
|---|---|
| `src/ops/` | `plan.rs` was geschehen würde · `run.rs` kopieren, verschieben, umbenennen · `bin.rs` der Papierkorb · `edit.rs` Notizen schreiben · `clean.rs` Daten entfernen · `shrink.rs` kleinere Dateien · `action.rs` Erweiterungen von anderen · `journal.rs` zurücknehmen · `testing.rs` Hilfen für Tests |
| `src/index/` | `mod.rs` die Datenbank und das Suchen darin · `keeper.rs` hält sie aktuell · `details.rs` was in einer Datei steht · `query.rs` die Sprache der Suche · `words.rs` Akzente, und Namen in drei Sprachen · `names.rs` Dateinamen, wo es keinen Index gibt · `alike.rs` was gleich aussieht · `shots.rs` für Kalender und Karte |
| `src/thumbs/` | `mod.rs` der `Loader` · `shared.rs` der Speicher der Linux-Desktops · `store.rs` unser eigener |
| `src/describing/` | `run.rs` geht durch die Bilder · `ask.rs`, `answer.rs` Frage und Antwort · `store.rs` die Datenbank · `goals.rs`, `inside.rs` wohin eine Beschreibung geschrieben wird · `translate.rs` übersetzen · `series.rs` Fotos in einem Zug · `labels.rs` Schlagwörter aus der Antwort · `geo.rs`, `geo_load.rs` Ortsnamen · `digikam.rs` · `matrix.rs` Modelle vergleichen |
| `src/ai/` | `server.rs` die Server mit Modellen, über die Erweiterungen · `ollama.rs` startet und beendet es · `net.rs` wie weit eine Adresse entfernt ist |

### Die Fenster: `ui/`

| Datei | Was darin ist |
|---|---|
| `main.slint` | das Hauptfenster mit seinen Menüs; hier kommen alle anderen zusammen |
| `theme.slint`, `controls.slint`, `tr.slint` | Farben, Größen und Symbole; Knöpfe und Felder; Texte, die Rust zeigt |
| `pane.slint`, `grid.slint`, `tree.slint`, `side.slint`, `filters.slint`, `drops.slint` | ein Ordner mit seinem Pfad; die Kacheln; der Baum; die Seitenleiste; die Filter; Stellen, die Gezogenes annehmen |
| `settings_window.slint`, `settings_texts.slint` | was das Einstellungsfenster von exocommon von uns bekommt |
| `dialogs.slint` | die kleinen Fragen: eine Zeile Text, ein vergebener Name, Ja oder Nein, einen Ordner wählen |
| `names.slint`, `said.slint`, `about_scene.slint` | neue Namen (`naming.rs`); der Text einer Erweiterung (`foreign.rs`); das Bild oben in „Über“ |
| alle anderen | je ein Fenster oder eine Seite, mit demselben Namen wie die Datei in `src/app/` |

### Alles andere

| Ordner | Was darin ist |
|---|---|
| `plugins/` | je Erweiterung ein Ordner mit ihrer `plugin.toml`. `common/` teilen sich die beiden für KI. `example-program` und `example-library` sind zum Anfangen da und kommen ausgeschaltet mit |
| `lang/`, `tools/lang.py` | die Übersetzungen, und die eine Liste, aus der sie entstehen |
| `tools/` | `pack-*.sh`, `make-appimage.sh`, `make-mac-app.sh` die Pakete · `map-data.py` die einfache Karte · `ci-run.sh` für GitHub |
| `build.rs` | macht aus den `.slint`-Dateien Rust |
| `docs/` | die Anleitung und diese Seiten |

### In den beiden anderen Projekten

| Wo | Was darin ist |
|---|---|
| ExoImageViewer, `crates/exoimage-core/` | `image_io/` Bilddateien und ihre Daten lesen und schreiben · `filetypes.rs` welche Dateien Bilder sind · `small.rs` kleine Bilder · `plugins/` Erweiterungen finden und ausführen · `setup/` Ollama |
| exocommon | `src/settings.rs`, `ui/` das Einstellungsfenster · `src/storage.rs`, `place/` die Orte für Einstellungen und Daten · `skins/` · `src/tray.rs` das Symbol neben der Uhr · `slint-compiler/`, `slint-winit/` zwei Teile von Slint mit kleinen Änderungen |
