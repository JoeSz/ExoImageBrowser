# ExoImageBrowser: Benutzerhandbuch

Sprachen: [English](en.md) · [Magyar](hu.md) · Deutsch

Mit ExoImageBrowser sehen Sie Ihre Fotos durch, sortieren sie und räumen auf, unter Linux, Windows und macOS. Das Programm arbeitet allein oder zusammen mit dem Bildbetrachter [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer).

![Das Hauptfenster: Ordnerbaum, Bilder, Seitenleiste](pictures/main-de.webp)

**Inhalt:** [Erste Schritte](#erste-schritte) · [Das Fenster](#das-fenster) · [Tasten und Maus](#tasten-und-maus) · [Bilder durch Ziehen verschieben](#bilder-durch-ziehen-verschieben) · [Zwei Ordner nebeneinander](#zwei-ordner-nebeneinander) · [Schnell sortieren](#schnell-sortieren) · [Suche und Filter](#suche-und-filter) · [Ähnliche Bilder und Vergleichen](#ähnliche-bilder-und-vergleichen) · [Kalender](#kalender) · [Karte](#karte) · [Titel, Schlagwörter, Zeit, Ort](#titel-schlagwörter-zeit-ort) · [Kleinere Dateien, ohne Zusatzdaten](#kleinere-dateien-ohne-zusatzdaten) · [KI-Beschreibungen](#ki-beschreibungen) · [Verschlüsselte Bilder](#verschlüsselte-bilder) · [Erweiterungen](#erweiterungen) · [Darstellung](#darstellung) · [Die Einstellungen, Seite für Seite](#die-einstellungen-seite-für-seite) · [Kommandozeile](#kommandozeile) · [Wo liegen die Einstellungen?](#wo-liegen-die-einstellungen)

## Erste Schritte

Eine Installation ist nicht nötig: Programm entpacken und starten. Links steht der **Ordnerbaum**, in der Mitte die Bilder, rechts die Seitenleiste mit den Angaben zum Bild. Ein Klick auf einen Ordner zeigt seine Bilder; der Pfeil oder ein Doppelklick klappt ihn auf.

Soll das Programm auch im Menü des Systems stehen: **Einstellungen → Allgemein → In das System integrieren**. Unter Linux erscheint es außerdem bei Ordnern unter „Öffnen mit“, unter Windows im Menü der Ordner. Dieselbe Schaltfläche entfernt es wieder. Eine neuere AppImage-Datei im selben Ordner übernimmt den Eintrag.

**Von sich aus löscht das Programm nichts.** Was Sie löschen, kommt in den Papierkorb, und **Strg+Z** nimmt die letzten 50 Schritte zurück. Sichern Sie wichtige Fotos trotzdem.

## Das Fenster

- **Oben:** zurück, vorwärts, einen Ordner nach oben; der Pfad (ein Klick auf einen Teil führt dorthin, mit dem Stift oder **Strg+L** tippen Sie ihn ein); das Suchfeld; auch die Bilder der Unterordner; nur die markierten; die Sortierung; Bilder oder Liste; hell oder dunkel; das Menü.
- **Ganz links:** ansehen, **schnell sortieren**, **zwei Fenster**, **ähnliche Bilder**, der **Kalender**, die **Karte**; unten das **Protokoll** und die Einstellungen.
- **Der Ordnerbaum** mit Ihren Laufwerken, daneben die Karte **Filter**. Ein Rechtsklick auf einen Ordner legt darin einen neuen an, benennt ihn um, macht ihn zum Lieblingsordner, nimmt ihn in den Index auf oder zeigt nur diesen Ordner im Baum. **F9** blendet den Baum aus.
- **In der Mitte** die Bilder. Eine RAW-Datei und ihr JPEG sind eine Kachel. Videos haben ein kleines Bild und ihre Länge; ruht die Maus darauf, laufen sie im Zeitraffer durch: drei Bilder in der Sekunde, in höchstens zehn Sekunden, dann wieder von vorn (dafür ist ffmpeg nötig).
- **Die Seitenleiste** (**Alt+Enter**) ist aufgebaut wie die Eigenschaften von ExoImageViewer: Vorschau, Histogramm und je eine Karte für die Kamera (mit Blende, Belichtungszeit, ISO und Brennweite), die Datei, die Beschreibung mit Sternen und Schlagwörtern, die **KI-Beschreibung** und den Ort. **Details** zeigt alles Zeile für Zeile, in Gruppen: Datei, Kamera, Belichtung, Beschreibung (Titel und Beschreibung in jeder Sprache, was Dolphin dazu abgelegt hat, Autor, Copyright, Programm) und Position; **Weitere EXIF-Daten** öffnet alle übrigen Werte mit den englischen Namen der Norm. Ein Doppelklick auf einen Wert kopiert ihn, **Alles kopieren** alle. Ein Klick auf eines der kleinen Wörter (Schlagwort, Kategorie, Qualität, Ort, Serie …) sucht alle Bilder, die dasselbe haben. Der Ort lässt sich im Browser auf der Karte von fünf Diensten öffnen, und **Karte laden** zeigt ihn auf einer kleinen Karte: beides nur mit einem Klick. Ein Klick auf den Titel einer Karte klappt sie zu.
- **Breite:** Ziehen Sie den Rand des Ordnerbaums oder der Seitenleiste mit der Maus; die Breite wird gemerkt. Ein Doppelklick auf den Rand stellt die übliche wieder her, das Menü (⋮) oder **Einstellungen → Ansicht** beide zugleich.
- **In den Ecken der Bilder** stehen links oben die Dateigröße und rechts oben die Art der Datei, mit einem kleinen Zeichen für Bild oder Video; rechts unten die Abmessungen, links unten die Länge eines Videos. Auf einem kleinen Bild fehlt, was keinen Platz hat; die Dateigröße bleibt am längsten. Unter **Einstellungen → Ansicht** lässt sich einstellen, dass auf den Bildern nur die Art bleibt, und gesondert, dass unter dem Namen keine Auflösung steht.
- **Die KI-Beschreibung** enthält alles, was das Modell über das Bild geschrieben hat, hier oder mit dem Skript photo-describe: Titel, Beschreibung und Schlagwörter, auch in der zweiten Sprache, Kategorien, Art, Zahl der Personen, Qualität mit den gesehenen Fehlern, Ort (mit einem Hinweis, wenn er nur geschätzt ist), eine Warnung vor persönlichen Daten, die Serie und die ähnlichen Bilder mit dem besten davon und den Text auf dem Bild. Was im Bild steht, kommt immer zuerst; die Datenbank von photo-describe ergänzt nur, was dort fehlt. Unter **Einstellungen → Index** lässt sie sich für die Seitenleiste ausschalten. Hat das Modell das Bild noch nicht gesehen, steht das dort. Ist eine Erweiterung für KI eingeschaltet, gibt es auch den Knopf **Mit KI beschreiben** oder **Nochmals mit KI**. Er gilt nur für dieses eine Bild und beginnt sofort mit dem zuletzt benutzten Modell; das Fenster öffnet sich nur, wenn Sie ein Modell wählen müssen oder das Bild ins Internet ginge.
- **Ein Symbol neben der Uhr:** Unter **Einstellungen → Allgemein** lässt es sich einschalten. Ohne es endet das Programm mit seinem Fenster. Ist es an und Sie schließen das Fenster, bleibt das Programm dort, und der Index läuft weiter. Ein Klick holt das Fenster zurück, ebenso ein erneuter Start des Programms; in seinem Menü stehen Ihre Lieblingsordner, und **Beenden** schließt das Programm (auch **Strg+Q**). Es ist einfarbig, hell oder dunkel, wie die Leiste es braucht. Die Liste **Farbe dieses Symbols** macht es immer hell oder immer dunkel, unabhängig von allen anderen Einstellungen, oder farbig. Mit dem Symbol läuft immer nur eine Instanz; ohne es entscheidet der Schalter **Nur eine Instanz**. Hat die Arbeitsfläche keinen Platz für solche Symbole, endet das Programm mit seinem Fenster.
- **Unten:** wie viele ausgewählt sind, das Bild unter der Maus, wie weit die Arbeit im Hintergrund ist, und die Größe der kleinen Bilder.

Ein Doppelklick öffnet das Bild im ExoImageViewer, wenn er da ist, sonst in der großen Vorschau; unter **Einstellungen → Programme** lässt sich ein anderes Programm angeben. **Öffnen mit** und **Bearbeiten** im Menü eines Bildes zeigen die Programme Ihres Rechners, am Ende steht **Anderes Programm…**. Bei mehr als zehn Bildern auf einmal wird vorher gefragt. **Strg+Umschalt+B** führt im Betrachter hierher zurück.

![Das Menü eines Bildes mit den Programmen des Computers](pictures/open-with-de.webp)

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
| **F1** | Über das Programm: Version, GitHub-Seite, Anleitung, ob es eine neuere Version gibt, und ein Pinguin, der aufräumt |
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

![Über das Programm: Der Pinguin hat aufgeräumt](pictures/about-de.webp)

Die Maus: Ein Klick wählt aus, **Strg** und **Umschalt** erweitern wie gewohnt. Ziehen Sie mit der **rechten Taste** über Bilder, um alle berührten auszuwählen; von einer freien Stelle aus zieht die linke Taste einen Rahmen auf. Ein kurzer Rechtsklick auf ein Bild wählt es aus oder ab, ein langer öffnet das Menü. Ein Rechtsklick auf eine freie Stelle öffnet das Menü des Ordners und des Programms (einfügen, neuer Ordner, Einstellungen); dasselbe steht oben rechts unter **⋯**. Ruht die Maus auf einem **Video** oder einem bewegten Bild, läuft es auf seiner Kachel, ohne Ton; ruht sie auf einem Symbol, erscheint daneben, was es ist. **Strg** + Mausrad ändert die Größe der Bilder.

## Bilder durch Ziehen verschieben

![Ein Ordner wird im Baum gezogen](pictures/drag-de.webp)

Bilder und ganze Ordner lassen sich auf den Baum, den Pfad, eine Ordnerkachel, den Papierkorb oder „Neuer Ordner“ ziehen, auch aus und in andere Programme. Normalerweise wird verschoben, mit **Strg** kopiert; unter **Einstellungen → Allgemein** lässt sich das umkehren.

Beim Ziehen zeigt ein bernsteinfarbener Rahmen mit „von hier“, wo es begann, und unter dem Ziel öffnet sich der Platz dafür. Halten Sie über einem geschlossenen Ordner an, klappt er auf.

**Sie haben es sich anders überlegt?** Drücken Sie **Esc**, oder lassen Sie dort los, wo Sie begonnen haben. Einen Ordner können Sie auch über den Bildern loslassen. Dann passiert nichts, und unterwegs aufgeklappte Ordner schließen sich wieder.

Eine Kopie auf einen anderen Datenträger wird geprüft, bevor das Original gelöscht wird. Gibt es dort schon eine Datei mit diesem Namen, sehen Sie beide Bilder nebeneinander und werden gefragt.

## Zwei Ordner nebeneinander

![Zwei Ordner nebeneinander](pictures/panes-de.webp)

**Strg+F4** zeigt einen zweiten Ordner neben dem ersten. **Tab** wechselt die Seite, **F5** kopiert dorthin, **F6** verschiebt dorthin, und Sie können von einer Seite zur anderen ziehen.

**Das Protokoll** links unten merkt sich die letzten 50 Schritte: was verschoben, kopiert, umbenannt, gelöscht oder in Bilder geschrieben wurde. **Strg+Z** nimmt den letzten zurück, auch wenn das Programm inzwischen geschlossen war.

**Markierungen** (**Q**) bleiben beim Bild, auch wenn es verschoben wird. Das hilft, wenn Sie über mehrere Tage etwas zusammensuchen: **Umschalt+Q** zeigt nur die markierten.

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
| `karte:46.8,17.9,47,18.2` | in diesem Gebiet aufgenommen: Süd, West, Nord, Ost (das schreibt die Karte selbst) |
| `datum:2024-07-15`, `monat:7`, `jahreszeit:sommer` | nach dem Zeitpunkt |
| `kamera:canon`, `ordner:urlaub` | mit dieser Kamera, in einem solchen Ordner |
| `text:balaton`, `qualität:gut`, `personen:3+` | was ein Modell gefunden hat: Text auf dem Bild, Qualität, wie viele Menschen |
| `beschrieben:nein` | noch ohne Beschreibung |
| `medien:Video`, `ext:png` | Videos, PNG-Dateien |

Dasselbe per Klick: Der Reiter **Filter** neben dem Ordnerbaum zeigt jeden Wert mit der Anzahl der Bilder. **Strg** + Klick schließt ihn aus, **Umschalt** + Klick auf ein Schlagwort verlangt es zusammen mit den anderen.

## Ähnliche Bilder und Vergleichen

![Ähnliche Bilder in Gruppen](pictures/alike-de.webp)

**Strg+F5** fasst ähnliche Bilder in Gruppen zusammen: gleiche Dateien, kleinere oder gedrehte Kopien, kurz nacheinander aufgenommene Fotos. In jeder Gruppe steht das beste vorn und hat einen Stern in der linken unteren Ecke. Unter jedem Bild steht auch sein Ordner; ist er zu lang, fehlt der Anfang, und wenn Sie mit der Maus darauf zeigen, sehen Sie ihn ganz. Dasselbe tut die Schaltfläche mit dem Bilderstapel, links und in der oberen Leiste. Der Regler bestimmt, wie ähnlich sie sein müssen. **Die anderen auswählen** nimmt alle außer dem besten; was damit geschieht, entscheiden Sie.

Halten Sie ein anderes Bild für das beste, wählen Sie es aus und drücken Sie **Strg+B** (oder **Das ist das beste** im Menü; beim Vergleichen die Schaltfläche oder **B**). Das Programm merkt es sich, auch nach dem Verschieben oder Umbenennen. Ein zweites Mal gedrückt, entscheidet es wieder selbst.

**Strg+F6** sucht Bilder, die dem aktuellen ähneln.

![Zwei Bilder nebeneinander](pictures/compare-de.webp)

**F8** stellt zwei bis vier Bilder nebeneinander: Das Mausrad vergrößert alle gemeinsam, **Entf** legt das aktuelle in den Papierkorb. Eine gedrehte Kopie wird wie das erste Bild ausgerichtet gezeigt, mit einem Hinweis, um wie viel sie gedreht wurde; die Datei bleibt unverändert.

Unter **Einstellungen → Ähnliche Bilder** legen Sie fest, dass beim Löschen immer ein Bild der Gruppe bleibt, und aus welchen Ordnern dabei nichts gelöscht wird.

## Kalender

Die Schaltfläche mit dem Kalender links zeigt einen Monat: jeden Tag mit seinem besten Bild und der Anzahl. Mit den Pfeilen (oder den Tasten **links** und **rechts**) blättern Sie, **Jahr** zeigt zwölf Monate auf einmal, und die Liste links führt direkt zu einem Monat. Ein Klick auf einen Tag zeigt unten seine Bilder; **Bilder zeigen** (oder ein Doppelklick) holt sie ins Fenster, aus allen Ordnern. **Esc** führt zurück.

![Der Kalender](pictures/calendar-de.webp)

Der Tag kommt aus den Daten der Kamera oder aus dem, was ein Modell gefunden hat. Das beste Bild ist das mit den meisten Sternen, dann das mit der besten Qualität in den Beschreibungen, dann das größte. Bilder ohne Datum werden nur gezählt.

## Karte

Die Schaltfläche mit der Karte zeigt, wo die Bilder aufgenommen wurden. Bilder, die nahe beieinander liegen, sind eine Blase mit ihrer Anzahl. Die Karte lässt sich mit der Maus ziehen und mit dem Mausrad oder einem Doppelklick vergrößern. Ein Klick auf eine Blase zeigt rechts den Ort, die Jahre und einige der Bilder; **Bilder zeigen** holt alle ins Fenster.

![Die Karte](pictures/map-de.webp)

- **Die einfache Karte** kommt mit dem Programm und braucht kein Internet: Land, Wasser, Flüsse und Grenzen. Die Namen der Städte erscheinen, sobald die Ortsdaten geladen sind (siehe **KI-Beschreibungen**).
- **OpenStreetMap** hat Straßen und Häuser, kommt aber aus dem Internet. **Sie ist aus, bis Sie sie einschalten**, neben der Karte. Der Server sieht dann, welchen Teil der Karte Sie ansehen; über Ihre Bilder erfährt er nichts. Die Quadrate erscheinen nacheinander, die in der Mitte zuerst; bis dahin steht dort vergrößert die Karte der vorigen Stufe. Was einmal geladen ist, bleibt im Ordner der Einstellungen und wird so bald nicht wieder geladen.

Kalender und Karte zeigen die Bilder des Index (**Einstellungen → Index**), und beide sind Erweiterungen: Wer sie nicht braucht, schaltet sie aus, und die Schaltfläche verschwindet.

## Titel, Schlagwörter, Zeit, Ort

![Titel, Schlagwörter, Zeit und Ort eines Bildes](pictures/notes-de.webp)

**Strg+I** ändert die Angaben zu einem oder vielen Bildern auf einmal: Titel, Beschreibung, Schlagwörter, Sterne, Aufnahmezeit, Ort, Autor, Copyright. Sie stehen in der Datei selbst, andere Programme sehen sie also auch. Ging die Uhr der Kamera falsch, lässt sich die Zeit verschieben. **Die Dateien** im Menü bietet noch mehr:

- **Alle Felder (EXIF, IPTC, XMP)…**: jede einzelne Angabe.
- **In Ordner nach Datum…**: vier Aufteilungen, mit Vorschau.

**Umbenennen mit Muster:** mehrere Bilder auswählen und **F2** drücken, zum Beispiel `{datum} {ort} {nummer:3}`. Es gibt `{datum}`, `{zeit}`, `{jahr}`, `{monat}`, `{tag}`, `{ort}`, `{titel}`, `{name}` (den alten) und `{nummer}`; die Vorschau zeigt jeden neuen Namen, bevor etwas umbenannt wird.

## Kleinere Dateien, ohne Zusatzdaten

![Dateien verkleinern](pictures/smaller-de.webp)

**Die Dateien → Dateien verkleinern…** arbeitet mit den ausgewählten Bildern oder mit dem ganzen Ordner:

- **Verlustfrei:** dieselben Bildpunkte, nur besser gepackt. Einige Prozent.
- **Verlustbehaftet:** viel kleiner. Bei 85 ist der Unterschied kaum zu sehen. **Am aktuellen Bild versuchen** zeigt beide nebeneinander, bevor etwas geschieht.

Größe, Datum, Schlagwörter und alle Daten bleiben. Die Originale kommen in den Papierkorb, der Platz ist also erst frei, wenn er geleert wird. Bewegte Fotos und HDR-Fotos bleiben aus, HEIC kommt nur mit, wenn Sie es ankreuzen.

**Die Dateien → Zusatzdaten entfernen…** ist für Bilder, die Sie weitergeben. **Nur den Ort (GPS)** oder **Alles**: Kamera, Zeit, Titel, Schlagwörter, Kommentare. Entweder aus den Dateien selbst oder als **saubere Kopien in einen Ordner**; dann bleiben Ihre eigenen Bilder, wie sie sind.

## KI-Beschreibungen

![Das Fenster für KI-Beschreibungen](pictures/ai-de.webp)

Rechtsklick auf einen Ordner, oder die rechte Taste auf den ausgewählten Bildern gedrückt halten: **KI-Beschreibungen…** Ein Modell schreibt Titel, Beschreibung und Schlagwörter, beurteilt die Qualität und liest Text im Bild. Danach können Sie nach allem suchen.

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

![Verschlüsselte Bilder, geöffnet und noch verschlossen](pictures/locked-de.webp)

- **Öffnen:** Doppelklick oder **Enter**, dann das Passwort und, falls vorhanden, die Schlüsseldatei. Passt das Passwort, erscheint das normale kleine Bild mit einem kleinen grünen Schloss in der rechten oberen Ecke. Es wird auch bei den anderen verschlüsselten Bildern versucht.
- Danach ist das Bild auch in der großen Vorschau (**F3**) und beim Vergleichen (**F8**) zu sehen. Ein weiterer Doppelklick öffnet es in ExoImageViewer, der das Passwort mitbekommt.
- **Alles andere wie bei anderen Bildern:** Titel, Beschreibung, Schlagwörter, Sterne, Zeit und Ort lassen sich ändern, ein Modell kann sie beschreiben, sie lassen sich verkleinern und von Zusatzdaten befreien, und die Suche, der Kalender, die Karte und die Suche nach ähnlichen Bildern finden sie. Der einzige Unterschied ist, wie sie auf der Festplatte liegen: Nach jeder Änderung wird das Bild mit demselben Passwort wieder verschlüsselt. Das dauert je Bild etwa zwei Sekunden.
- **Sicherheit:** Das Passwort und alles Entschlüsselte sind nur im Speicher, bis das Programm endet. **Passwörter verschlüsselter Bilder vergessen** im Menü löscht sie schon vorher. Weder die kleinen Bilder noch das, was in den Bildern steht, kommen in den Zwischenspeicher, den Index oder die Datenbank. Deshalb findet die Suche sie nach dem nächsten Start nur nach dem Namen, bis Sie ein Passwort eingeben: Danach öffnet das Programm die übrigen, zu denen es passt, im Hintergrund von selbst.
- Verschieben, Kopieren, Umbenennen und Löschen geht wie bei den anderen.
- **Was das Modell schreibt**, steht nur im Bild selbst, nicht in der Datenbank: Titel, Beschreibung, Schlagwörter, der Text auf dem Bild und die zweite Sprache, alles verschlüsselt. Was Sie selbst geschrieben haben, bleibt auch dann, wenn das Modell das Bild noch einmal ansieht.
- **Rückgängig** (**Strg+Z**) holt geänderte Angaben nur zurück, bis das Programm endet, weil in der Liste auf der Festplatte nichts darüber steht.
- **Andere Programme** können sie nicht lesen; **F4** öffnet sie in ExoImageViewer, das sie auch ändert und wieder verschlüsselt.
- Das Öffnen dauert etwa eine Sekunde, weil das Passwort absichtlich langsam ist; es wird immer nur ein Bild geöffnet, zuerst die sichtbaren.

## Erweiterungen

Unter **Einstellungen → Erweiterungen** sehen Sie, welche Erweiterungen eingeschaltet sind. Ein Schalter wirkt sofort.

![Die Seite der Erweiterungen](pictures/extensions-de.webp)

- **KI auf diesem Rechner:** Beschreibungen und Übersetzungen mit den Modellen von Ollama, LM Studio oder Lemonade. Das Internet kann sie nicht erreichen. Sie startet auch Ollama, wenn es gebraucht wird, und beendet es mit dem Programm; was sie nicht gestartet hat, lässt sie in Ruhe.
- **KI im Internet:** dasselbe mit einem Dienst im Internet (OpenAI oder ein anderer mit dessen Schnittstelle) und Ihrem eigenen Schlüssel. **Sie ist aus, bis Sie sie einschalten.** Dann hat sie unter dieser Seite eine eigene, auf der Sie den Dienst und den Schlüssel angeben; der Schlüssel liegt im Passwortspeicher des Systems. Ein Modell im Internet wird nur verwendet, wenn Sie es im Fenster für Beschreibungen wählen; dort steht auch, wohin die Bilder gehen. Das kann Geld kosten.
- **Ollama einrichten:** lädt Ollama und die Modelle, richtet es ein und entfernt es auch wieder. Das wird nur einmal gebraucht: Danach können Sie die Erweiterung ausschalten, Beschreibungen und der Vergleich von Modellen funktionieren weiter.
- **Photoshop, Krita, GIMP:** zeigt die Dateien dieser Programme und von OpenRaster (`psd`, `psb`, `kra`, `ora`, `xcf`). Schalten Sie sie aus, stehen sie nicht mehr im Ordner.
- **Kalender** und **Karte:** die beiden Ansichten mit diesen Namen.
- **Verschlüsselte Bilder:** öffnet mit einem Passwort verschlüsselte Bilder. Schalten Sie sie aus, werden die Passwörter sofort vergessen, und an der Stelle der Bilder steht ein Schloss.
- **Beispiel (Programm)** und **Beispiel (Bibliothek):** für alle, die selbst eine Erweiterung schreiben möchten; der Quellcode liegt daneben. **Sie sind aus,** und sonst braucht sie niemand. Eingeschaltet stehen sie im Menü eines Bildes unter **Erweiterungen**: eine Kopie in Schwarzweiß, Größe und Helligkeit. [Die erste Erweiterung](../developer/de.md#die-erste-erweiterung).

Die Erweiterungen liegen im Ordner `plugins` neben dem Programm: Kopieren Sie das Programm an einen anderen Ort, nehmen Sie ihn mit. **Erweiterungen anderer** gehören in den Ordner, der auf der Seite genannt ist. Sie sind aus, bis Sie sie einschalten; danach steht im Menü eines Bildes unter **Erweiterungen**, was sie können, auch für mehrere ausgewählte (der letzte Eintrag dort führt auf diese Seite). Ist das Ergebnis ein Bild, wird es eine neue Datei neben dem Original, das nie verändert wird (**Strg+Z** nimmt die neue Datei wieder weg); ein Text erscheint in einem Fenster, aus dem er sich kopieren lässt. Eine Erweiterung ist ein Programm wie jedes andere: Schalten Sie nur solche ein, deren Herausgeber Sie vertrauen. Ein geöffnetes verschlüsseltes Bild bekommen sie im Speicher, und auch das Ergebnis wird verschlüsselt; eine Erweiterung, die die Datei selbst braucht, kann sie nicht lesen. [Wie sie arbeiten](../developer/de.md#erweiterungen).

## Darstellung

![Die Seite der Skins](pictures/appearance-de.webp)

**Einstellungen → Darstellung**: hell, dunkel oder die Farben des Systems, dazu **Skins** mit anderen Farben und Symbolen. Üblich ist Papirus: farbige Symbole wie im Betrachter. Siebzehn Skins liegen bei; **Salon** bringt die früheren dünnen Liniensymbole zurück. Eigene gehören in den dort angezeigten Ordner ([so entsteht einer](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/skins.de.md)). **Die Farben jedes Skins lassen sich ändern:** Sie stehen unter den Skins. Ein Klick auf eine öffnet eine kleine Farbauswahl, in der sich ihr Wert (`#c58be6`) auch eintippen lässt. Das gilt für diesen Skin, getrennt für hell und dunkel; der Skin selbst bleibt, wie er ist, und die Farben lassen sich einzeln oder alle zurückholen. Die **Symbole** können auch aus einem anderen Skin kommen. Wie die Bilder liegen, wählen Sie auf der Seite **Ansicht**: Raster, Spalten oder gefüllte Reihen.

## Die Einstellungen, Seite für Seite

**Strg+,** öffnet sie. **Alles gilt sofort**: ein Schalter beim Klick, eine Zeile, wenn Sie sie verlassen oder **Enter** drücken. Die Suche links oben (**Strg+F**) findet eine Seite oder eine einzelne Einstellung. **Esc** schließt das Fenster.

| Seite | Was dort steht |
|---|---|
| **Allgemein** | die Größe der Schrift (Zeilen, Knöpfe und Menüs wachsen mit); ein Symbol neben der Uhr (üblich: aus), sein Aussehen (einfarbig oder farbig), und ob das Programm dort bleibt, wenn sein Fenster geschlossen wird; ob nur eine Instanz läuft; ob gezogene Bilder verschoben oder kopiert werden; der Eintrag im Startmenü |
| **Ansicht** | die Anordnung der Bilder (Raster, Spalten, gefüllte Reihen), ganze Bilder oder gefüllte Kacheln, Namen, Dateigröße und Abmessungen auf den Bildern, RAW und JPEG als eines, ob Videos unter der Maus laufen, ob nach dem letzten Bild der nächste Ordner kommt, Ordnerbaum und Seitenleiste und ihre üblichen Breiten |
| **Darstellung** | hell oder dunkel, die Sprache, das Symbol des Programms, Skins, eigene Farben |
| **Index** | die Ordner, deren Bilder erfasst werden, Namen von Ordnern, die ausgelassen werden, wie weit er ist, neu aufbauen, wo der Index und die Datenbank der Beschreibungen liegen |
| **Ähnliche Bilder** | ob immer eines einer Gruppe bleibt, und Ordner, aus denen nichts gelöscht wird |
| **KI-Beschreibungen** | Ollama einrichten, ein anderes Modell, die Adresse eines Servers, die Größe des Bildes für das Modell, eine eigene Frage, Copyright und Autor, Dolphin und digiKam |
| **Lieblingsordner** | die zehn Ordner für **Strg** und **Alt** mit einer Zahl und für das schnelle Sortieren |
| **Programme** | womit ein Doppelklick ein Bild öffnet und womit es bearbeitet wird (**F4**), eingetippt oder aus den Programmen Ihres Rechners gewählt, und wo `ffmpeg` für Videos liegt |
| **Erweiterungen** | was eingeschaltet ist. Eine Erweiterung mit Einstellungen hat darunter eine eigene Seite: **KI im Internet** (der Dienst und Ihr Schlüssel), **Karte** (OpenStreetMap, die Adresse der Karte) |
| **Speicherorte** | wo die Einstellungen und die Daten des Programms liegen ([mehr](#wo-liegen-die-einstellungen)) |

## Kommandozeile

```bash
exoimagebrowser --search Hund jahr:2024 ort:"Lake Balaton"   # gibt die Bilder aus
exoimagebrowser --search Hund --open                         # zeigt sie im Fenster
exoimagebrowser --index-only                                 # bringt den Index auf den neuesten Stand
exoimagebrowser --search Hund --in ~/Bilder/2024 --limit 20  # nur in diesem Ordner und darunter, höchstens 20
exoimagebrowser --search Hund --null | xargs -0 cp -t /tmp/hunde  # für ein anderes Programm: nur die Pfade, alle
exoimagebrowser --integrate                                  # in das Startmenü; --remove-integration nimmt es heraus
exoimagebrowser --help                                       # alle Möglichkeiten
```

Jedes Wort nach `--search` ist eine Bedingung, wie im Suchfeld. Auf einem Bildschirm zeigt es höchstens 50 Bilder mit ihren Beschreibungen (`--limit 0`: alle). Der Rückgabewert ist 0, wenn etwas gefunden wurde, 1, wenn nicht, 2 nach einem Fehler. Unter Windows warten `cmd` und PowerShell nicht auf ein Programm mit Fenster: `start /wait` oder `| more` hilft.

## Wo liegen die Einstellungen?

Es gibt zwei Ordner. **Einstellungen → Speicherorte** zeigt beide, und für jeden können Sie einen anderen Ort wählen:

| | Was darin liegt | Üblich unter Linux | Üblich unter Windows | Neben dem Programm |
|---|---|---|---|---|
| **Einstellungen** | was Sie eingestellt haben, eigene Erweiterungen und Skins; klein, eine Sicherung wert | `~/.config/exo/browser` | `%APPDATA%\exo\browser` | `exo-data/browser/settings` |
| **Daten** | der Index, das Protokoll zum Rückgängigmachen, Markierungen, Beschreibungen, die Karte, unter Windows auch die kleinen Bilder; kann groß werden | `~/.local/share/exo/browser` | `%LOCALAPPDATA%\exo\browser` | `exo-data/browser/data` |

![Die Seite Speicherorte](pictures/storage-de.webp)

- **Wenn Sie nichts gewählt haben,** liegen die Einstellungen eines neuen Programms neben ihm, wenn dort geschrieben werden kann, sonst in Ihrem Benutzerordner; die Daten liegen in Ihrem Benutzerordner.
- **Aus Version 0.33 oder älter** kommt beim ersten Start alles mit. Was neben dem Programm lag (`exoimagebrowser-data`), bleibt neben ihm, jetzt in `exo-data/browser`. Kleine Dateien werden kopiert und verglichen, und die alten bleiben, bis Sie sie auf dieser Seite löschen; was groß ist und wieder geladen werden kann (kleine Bilder, Karte, Ortsnamen), wird verschoben.
- **Ein anderer Ort:** Wählen Sie ihn, sagen Sie, ob das Vorhandene mitkommen soll, und drücken Sie **Jetzt neu starten**, oder arbeiten Sie weiter: Dann geschieht es beim nächsten Start. Überschrieben wird nie etwas.
- **Ist das Programm noch einmal geöffnet,** auch in einer älteren Version, wird nichts verschoben. Das Programm sagt es und holt es beim nächsten Start nach, bei dem es allein läuft.
- **Fehlt ein Ordner, den Sie gewählt haben,** etwa weil sein Laufwerk nicht angeschlossen ist, fragt das Programm, bevor es anderswo etwas beginnt.
- **Ollama und Modelle** bleiben, wo sie sind, wenn Ihr Computer den gemeinsamen Ordner der KI-Programme hat (`~/.ai`).

Der Index lässt sich jederzeit neu erstellen; was zählt, steht in den Bildern selbst.
