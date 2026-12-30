# ExoImageBrowser: Benutzerhandbuch

Sprachen: [English](en.md) · [Magyar](hu.md) · Deutsch

Mit ExoImageBrowser sehen Sie Ihre Fotos durch, sortieren sie und räumen auf, unter Linux, Windows und macOS. Das Programm arbeitet allein oder zusammen mit dem Bildbetrachter [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer).

![Das Hauptfenster: Ordnerbaum, Bilder, Seitenleiste](pictures/main-de.webp)

## Erste Schritte

Eine Installation ist nicht nötig: Programm entpacken und starten. Links steht der **Ordnerbaum**, in der Mitte die Bilder, rechts die Seitenleiste mit den Angaben zum Bild. Ein Klick auf einen Ordner zeigt seine Bilder; der Pfeil oder ein Doppelklick klappt ihn auf.

Soll das Programm auch im Menü des Systems stehen: **Einstellungen → Allgemein → In das System integrieren**. Unter Linux erscheint es außerdem bei Ordnern unter „Öffnen mit“, unter Windows im Menü der Ordner. Dieselbe Schaltfläche entfernt es wieder. Eine neuere AppImage-Datei im selben Ordner übernimmt den Eintrag.

**Von sich aus löscht das Programm nichts.** Was Sie löschen, kommt in den Papierkorb, und **Strg+Z** nimmt die letzten 50 Schritte zurück. Sichern Sie wichtige Fotos trotzdem.

## Tasten und Maus

| Taste | Wirkung |
|---|---|
| **Pfeile**, **Bild auf**, **Bild ab**, **Pos1**, **Ende** | durch die Bilder gehen; mit **Umschalt** auswählen |
| **Eingabe**, Doppelklick | im Bildbetrachter öffnen |
| **F3** | große Vorschau |
| **Leertaste**, **Einfg** | auswählen oder abwählen; Einfg geht auch weiter |
| **Strg+A**, **Esc**, **\*** | alle, keine, Auswahl umkehren |
| **+**, **-** | nach Muster auswählen, abwählen (`*.png IMG_21*`) |
| **Strg+C**, **Strg+X**, **Strg+V** | Dateien kopieren, ausschneiden, einfügen |
| **F5**, **F6** | in einen Ordner kopieren, verschieben; bei zwei Fenstern in das andere |
| **Strg+1 … Strg+0**, **Alt+1 … Alt+0** | in einen Lieblingsordner kopieren, verschieben |
| **Entf**, **Umschalt+Entf** | in den Papierkorb; endgültig löschen (mit Rückfrage) |
| **Strg+Z**, **Strg+Umschalt+Z** | rückgängig; vorherige Auswahl |
| **F2** | umbenennen; mehrere Bilder mit einem Muster |
| **F7** | neuer Ordner |
| **Q**, **Umschalt+Q** | markieren; nur die markierten |
| **Strg+F** | suchen |
| **Strg+I** | Titel, Schlagwörter, Zeit, Ort, Autor |
| **Strg+F3** | schnell sortieren |
| **Strg+F4**, **Tab** | zwei Fenster nebeneinander; in das andere wechseln |
| **Strg+F5**, **Strg+F6** | ähnliche Bilder; ähnliche wie dieses |
| **Strg+B** | bei ähnlichen Bildern: das ist das beste der Gruppe |
| **F1** | Über das Programm: Version, GitHub-Seite, Anleitung, ob es eine neuere Version gibt |
| **F8** | vergleichen |
| **F4** oder **Strg+E** | in einem anderen Programm bearbeiten |
| **Strg+F1**, **Strg+F2** | Bilder, Liste |
| **F9**, **Alt+Eingabe** | Ordnerbaum, Seitenleiste |
| **F11** | Vollbild |
| **Rücktaste**, **Alt+Links**, **Alt+Rechts** | einen Ordner höher, zurück, vor |
| **Strg+L** | Pfad eingeben |
| **Strg+R** | neu einlesen |
| **Strg+,** | Einstellungen |
| **Umschalt+F10** | Menü |
| **Strg+Q** | beenden |

Die Maus: Ein Klick wählt aus, **Strg** und **Umschalt** erweitern wie gewohnt. Ziehen Sie mit der **rechten Taste** über Bilder, um alle berührten auszuwählen; von einer freien Stelle aus zieht die linke Taste einen Rahmen auf. Ein kurzer Rechtsklick auf ein Bild wählt es aus oder ab, ein langer öffnet das Menü. **Strg** + Mausrad ändert die Größe der Bilder.

## Bilder durch Ziehen verschieben

![Ein Ordner wird im Baum gezogen](pictures/drag-de.webp)

Bilder und ganze Ordner lassen sich auf den Baum, den Pfad, eine Ordnerkachel, den Papierkorb oder „Neuer Ordner“ ziehen, auch aus und in andere Programme. Normalerweise wird verschoben, mit **Strg** kopiert; unter **Einstellungen → Allgemein** lässt sich das umkehren.

Beim Ziehen zeigt ein bernsteinfarbener Rahmen mit „von hier“, wo es begann, und unter dem Ziel öffnet sich der Platz dafür. Halten Sie über einem geschlossenen Ordner an, klappt er auf.

**Sie haben es sich anders überlegt?** Drücken Sie **Esc**, oder lassen Sie dort los, wo Sie begonnen haben. Einen Ordner können Sie auch über den Bildern loslassen. Dann passiert nichts, und unterwegs aufgeklappte Ordner schließen sich wieder.

Eine Kopie auf einen anderen Datenträger wird geprüft, bevor das Original gelöscht wird. Gibt es dort schon eine Datei mit diesem Namen, sehen Sie beide Bilder nebeneinander und werden gefragt.

## Schnell sortieren

![Schnell sortieren](pictures/sort-de.webp)

**Strg+F3**: Ein Bild wird groß gezeigt, eine Taste schickt es an seinen Platz.

- **1 … 0**: in diesen Lieblingsordner verschieben, mit **Strg** kopieren. Lieblingsordner legen Sie per Rechtsklick im Baum oder unter **Einstellungen → Lieblingsordner** fest.
- **R**: dorthin, wohin das vorherige ging.
- **Leertaste**: Es bleibt, das nächste kommt.
- **X**: Ausschuss. Es wird nur markiert; am Ende kommen alle zusammen in den Papierkorb.
- **Entf**: sofort in den Papierkorb.

## Suche und Filter

![Suche mit den Filtern](pictures/search-de.webp)

**Strg+F** sucht im geöffneten Ordner und darunter, nach einem Klick auf **Hier** auch **Überall**. Dateinamen werden in jedem Ordner gefunden. Passt nichts genau, werden auch Wörter mit ein, zwei falschen Buchstaben verstanden.

Mehr ist möglich, wenn ein Ordner im **Index** ist: Titel, Beschreibungen, Schlagwörter, Daten, Orte, Kameras, Sterne. Der Index entsteht im Hintergrund, zuerst von Ihrem Bilderordner. Weitere Ordner nehmen Sie per Rechtsklick im Baum auf.

| Eingabe | Gefunden wird |
|---|---|
| `Hund Strand` | beide Wörter |
| `"kühler Morgen"` | genau so |
| `-Katze` | ohne dies |
| `jahr:2024`, `jahr:2020-2024` | damals aufgenommen |
| `tag:Hund+Meer` | hat beide Schlagwörter |
| `ort:"Lake Balaton"` | dort aufgenommen |
| `sterne:4+` | mindestens 4 Sterne |
| `medien:Video`, `ext:png` | Videos, PNG-Dateien |

Dasselbe per Klick: Der Reiter **Filter** neben dem Ordnerbaum zeigt jeden Wert mit der Anzahl der Bilder. **Strg** + Klick schließt ihn aus, **Umschalt** + Klick auf ein Schlagwort verlangt es zusammen mit den anderen.

## Ähnliche Bilder und Vergleichen

![Ähnliche Bilder in Gruppen](pictures/alike-de.webp)

**Strg+F5** fasst ähnliche Bilder in Gruppen zusammen: gleiche Dateien, kleinere oder gedrehte Kopien, kurz nacheinander aufgenommene Fotos. In jeder Gruppe steht das beste vorn. Der Regler bestimmt, wie ähnlich sie sein müssen. **Die anderen auswählen** nimmt alle außer dem besten; was damit geschieht, entscheiden Sie.

Halten Sie ein anderes Bild für das beste, wählen Sie es aus und drücken Sie **Strg+B** (oder **Das ist das beste** im Menü; beim Vergleichen die Schaltfläche oder **B**). Das Programm merkt es sich, auch nach dem Verschieben oder Umbenennen. Ein zweites Mal gedrückt, entscheidet es wieder selbst.

**Strg+F6** sucht Bilder, die dem aktuellen ähneln. **F8** stellt zwei bis vier Bilder nebeneinander: Das Mausrad vergrößert alle gemeinsam, **Entf** legt das aktuelle in den Papierkorb. Eine gedrehte Kopie wird wie das erste Bild ausgerichtet gezeigt, mit einem Hinweis, um wie viel sie gedreht wurde; die Datei bleibt unverändert.

Unter **Einstellungen → Ähnliche Bilder** legen Sie fest, dass beim Löschen immer ein Bild der Gruppe bleibt, und aus welchen Ordnern dabei nichts gelöscht wird.

## Titel, Schlagwörter, Zeit, Ort

**Strg+I** ändert die Angaben zu einem oder vielen Bildern auf einmal: Titel, Beschreibung, Schlagwörter, Sterne, Aufnahmezeit, Ort, Autor, Copyright. Sie stehen in der Datei selbst, andere Programme sehen sie also auch. Ging die Uhr der Kamera falsch, lässt sich die Zeit verschieben. **Die Dateien** im Menü bietet noch mehr:

- **Alle Felder (EXIF, IPTC, XMP)…**: jede einzelne Angabe.
- **Zusatzdaten entfernen…**: den Ort oder alles, aus den Dateien oder in saubere Kopien.
- **Dateien verkleinern…**: kleinere JPEG- und HEIC-Dateien an ihrem Platz, verlustfrei oder mit gewählter Qualität. Probieren Sie es zuerst an einem Bild.
- **In Ordner nach Datum…**: vier Aufteilungen, mit Vorschau.

**Umbenennen mit Muster:** mehrere Bilder auswählen und **F2** drücken, zum Beispiel `{datum} {ort} {nummer:3}`.

## KI-Beschreibungen

![Das Fenster für KI-Beschreibungen](pictures/ai-de.webp)

Rechtsklick auf einen Ordner oder auf die ausgewählten Bilder: **KI-Beschreibungen…** Ein Modell schreibt Titel, Beschreibung und Schlagwörter, beurteilt die Qualität und liest Text im Bild. Danach können Sie nach allem suchen.

- Das Modell läuft auf Ihrem Rechner: Nötig ist **Ollama**, **LM Studio** oder **Lemonade** mit einem Modell, das Bilder sieht. Kein Bild verlässt Ihren Rechner. (Für ein Modell im Internet braucht es eine eigene Erweiterung, siehe **Erweiterungen**.)
- **Wenn Sie noch kein solches Programm haben:** In diesem Fenster und unter **Einstellungen → KI-Beschreibungen** lädt die Schaltfläche **Für mich einrichten…** nach einer einzigen Frage Ollama mit einem Modell, das Bilder versteht, richtet es ein und startet es. Sie sehen vorher, wie viel geladen wird und wohin; Sie können anhalten, später geht es dort weiter. Es startet, wenn es gebraucht wird, endet zusammen mit dem Programm und lässt sich mit einer Schaltfläche wieder entfernen. ExoImageViewer verwendet dasselbe, nichts wird zweimal geladen.
- Die angebotenen Modelle sind nur Empfehlungen: Jedes Modell von ollama.com lässt sich über seinen Namen laden.
- Beschrieben wird auf Englisch, danach wird ins Deutsche oder Ungarische übersetzt. Beide Modelle wählen Sie selbst.
- Sie können jederzeit anhalten, später geht es dort weiter. Von Hand Geschriebenes bleibt.
- **Ortsnamen** entstehen aus den Koordinaten, ohne Internet. Die Daten dafür werden einmal gebraucht: Die Schaltfläche **Laden (14 MB)** erledigt alles (GeoNames, CC BY 4.0).
- **Modelle vergleichen…**: Mehrere Modelle beschreiben dieselben Bilder, die Ergebnisse stehen nebeneinander.
- Unter **Einstellungen → KI-Beschreibungen** gehen die Texte auf Wunsch auch in die Bilder, an Dolphin und an digiKam.

Die Datenbank der Beschreibungen ist dieselbe wie bei photo-describe; beide Programme lassen sich abwechselnd benutzen.

## Verschlüsselte Bilder

Mit einem Passwort verschlüsselte Bilder (zum Beispiel `urlaub.jpg.age`, das Format **age**; auch ExoImageViewer erstellt sie) stehen zwischen den anderen, mit einem Schloss an der Stelle des Bildes.

- **Öffnen:** Doppelklick oder **Enter**, dann das Passwort und, falls vorhanden, die Schlüsseldatei. Passt das Passwort, erscheint das normale kleine Bild mit einem kleinen grünen Schloss in der rechten oberen Ecke. Es wird auch bei den anderen verschlüsselten Bildern versucht.
- Danach ist das Bild auch in der großen Vorschau (**F3**) und beim Vergleichen (**F8**) zu sehen. Ein weiterer Doppelklick öffnet es in ExoImageViewer, der das Passwort mitbekommt.
- **Sicherheit:** Das Passwort und das entschlüsselte Bild sind nur im Speicher, bis das Programm endet. **Passwörter verschlüsselter Bilder vergessen** im Menü löscht sie schon vorher. Weder die kleinen Bilder noch ihre Daten kommen in den Zwischenspeicher, den Index oder die Datenbank; suchen lassen sie sich nur nach dem Namen.
- Verschieben, kopieren, umbenennen und löschen geht wie bei den anderen. Beschreibungen, Sterne oder Schlagwörter lassen sich nicht hineinschreiben, und die KI-Beschreibungen lassen sie aus.
- Das Öffnen dauert etwa eine Sekunde, weil das Passwort absichtlich langsam ist; es wird immer nur ein Bild geöffnet, zuerst die sichtbaren.

## Erweiterungen

Unter **Einstellungen → Erweiterungen** sehen Sie, welche Erweiterungen eingeschaltet sind. Ein Schalter wirkt sofort.

- **KI auf diesem Rechner:** Beschreibungen und Übersetzungen mit den Modellen von Ollama, LM Studio oder Lemonade. Das Internet kann sie nicht erreichen.
- **KI im Internet:** dasselbe mit einem Dienst im Internet (OpenAI oder ein anderer mit dessen Schnittstelle) und Ihrem eigenen Schlüssel. **Sie ist aus, bis Sie sie einschalten.** Dann geben Sie hier den Dienst und den Schlüssel an; der Schlüssel liegt im Passwortspeicher des Systems. Ein Modell im Internet wird nur verwendet, wenn Sie es im Fenster für Beschreibungen wählen; dort steht auch, wohin die Bilder gehen. Das kann Geld kosten.
- **Verschlüsselte Bilder:** öffnet mit einem Passwort verschlüsselte Bilder. Schalten Sie sie aus, werden die Passwörter sofort vergessen, und an der Stelle der Bilder steht ein Schloss.

Die Erweiterungen liegen im Ordner `plugins` neben dem Programm: Kopieren Sie das Programm an einen anderen Ort, nehmen Sie ihn mit. Erweiterungen anderer gehören in den Ordner, der auf der Seite genannt ist; sie sind aus, bis Sie sie einschalten. [So entsteht eine Erweiterung](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/plugins.md) (englisch).

## Aussehen

**Einstellungen → Aussehen**: hell, dunkel oder die Farben des Systems, dazu **Skins** mit anderen Farben und Symbolen. Üblich ist Papirus: farbige Symbole wie im Betrachter. Sechzehn Skins liegen bei; **Salon** bringt die früheren dünnen Liniensymbole zurück. Eigene gehören in den dort angezeigten Ordner. Wie die Bilder liegen, wählen Sie auf der Seite **Ansicht**: Raster, Spalten oder gefüllte Reihen.

## Kommandozeile

```bash
exoimagebrowser --search Hund jahr:2024 ort:"Lake Balaton"   # gibt die Bilder aus
exoimagebrowser --search Hund --open                         # zeigt sie im Fenster
exoimagebrowser --index-only                                 # bringt den Index auf den neuesten Stand
exoimagebrowser --help                                       # alle Möglichkeiten
```

## Wo liegen die Einstellungen?

Neben dem Programm im Ordner `exoimagebrowser-data`, wenn dort geschrieben werden kann, sonst in Ihrem Benutzerordner. Den genauen Ort zeigt **Einstellungen → Allgemein**. Der Index lässt sich jederzeit neu erstellen; was zählt, steht in den Bildern selbst.
