"""Writes lang/<language>/LC_MESSAGES/exoimagebrowser.po and says which texts of the window have no translation."""
import pathlib
import re
import sys

BASE = pathlib.Path(__file__).resolve().parent.parent
# English | Hungarian | German; plurals: the forms are separated by " || ".
TEXTS = """
Description by AI | AI-leírás | KI-Beschreibung
Again with AI | Újra AI-val | Nochmals mit KI
Describe with AI | Leírás AI-val | Mit KI beschreiben
The model is being started… | A modell indul… | Das Modell wird gestartet…
The model is at work… | A modell dolgozik… | Das Modell arbeitet…
Not described yet. | Még nincs leírva. | Noch nicht beschrieben.
Not written in the picture, only in the database. | A képben nincs benne, csak az adatbázisban. | Steht nicht im Bild, nur in der Datenbank.
Not written in the picture, only in the database of its folder. | A képben nincs benne, csak a mappa saját adatbázisában. | Steht nicht im Bild, nur in der Datenbank seines Ordners.
The sidebar also shows what only the database knows | Az oldalsáv azt is mutatja, ami csak az adatbázisban van | Die Seitenleiste zeigt auch, was nur in der Datenbank steht
What is written in the picture always comes first. Off: only that is shown. | Mindig az az első, ami a képben van. Kikapcsolva csak az látszik. | Was im Bild steht, kommt immer zuerst. Aus: Nur das wird gezeigt.
Series | Sorozat | Serie
Alike | Hasonlók | Ähnliche
the best one | a legjobb | das beste
(estimated) | (becsült) | (geschätzt)
Personal data | Személyes adat | Persönliche Daten
picture {} | {}. kép | Bild {}
Tags of KDE | KDE-címkék | Schlagwörter von KDE
Comment of KDE | KDE-megjegyzés | Kommentar von KDE
Shows the place in your browser | A hely megmutatása a böngésződben | Zeigt den Ort in Ihrem Browser
Encrypted, opened with a password | Titkosított, jelszóval megnyitva | Verschlüsselt, mit Passwort geöffnet
Marked (Q) | Megjelölve (Q) | Markiert (Q)
Selected | Kijelölve | Ausgewählt
Alike and compare | Hasonlók és összehasonlítás | Ähnliche und Vergleich
Folder and program | Mappa és program | Ordner und Programm
Order of the pictures | A képek sorrendje | Reihenfolge der Bilder
Stars and marks | Csillag és jelölés | Sterne und Markierungen
Videos play under the mouse | A videók az egér alatt lejátszódnak | Videos laufen unter der Maus
Without sound, when the mouse rests on them; moving pictures, too. Videos need ffmpeg for it. | Hang nélkül, ha az egér megáll rajtuk; a mozgó képek is. A videókhoz ffmpeg kell. | Ohne Ton, wenn die Maus darauf ruht; auch bewegte Bilder. Für Videos ist ffmpeg nötig.
Nothing is written in the file. | A képfájlban nincs semmi. | In der Datei steht nichts.
Flash | Vaku | Blitz
Turned | Elforgatva | Gedreht
fired | villant | ausgelöst
did not fire | nem villant | nicht ausgelöst
Choose… | Válassz… | Auswählen…
From the programs of this computer | A gép programjai közül | Aus den Programmen dieses Computers
What is set here, plugins and skins of your own. Small: worth a backup. | Amit itt beállítasz, és a saját bővítményeid és skinjeid. Kicsi, érdemes róla mentést készíteni. | Was hier eingestellt wird, eigene Erweiterungen und Skins. Klein: eine Sicherung wert.
The index, the journal for undoing, marks, descriptions, the map. Can be large. | Az index, a visszavonás naplója, a jelölések, a leírások és a térkép. Nagy is lehet. | Der Index, das Protokoll zum Rückgängigmachen, Markierungen, Beschreibungen, die Karte. Kann groß werden.
The index, the small pictures, the journal for undoing, marks, descriptions, the map. Can be large. | Az index, a kis képek, a visszavonás naplója, a jelölések, a leírások és a térkép. Nagy is lehet. | Der Index, die kleinen Bilder, das Protokoll zum Rückgängigmachen, Markierungen, Beschreibungen, die Karte. Kann groß werden.
A folder that you have chosen is missing | Hiányzik egy mappa, amit te választottál | Ein Ordner, den Sie gewählt haben, fehlt
Perhaps its disk is not plugged in. If you go on, the usual folder is used this time; nothing of the other one is lost. | Lehet, hogy nincs bedugva a lemeze. Ha továbbmész, most a szokásos mappát használja; a másikból semmi nem vész el. | Vielleicht ist das Laufwerk nicht angeschlossen. Wenn Sie fortfahren, wird diesmal der übliche Ordner verwendet; aus dem anderen geht nichts verloren.
Go on without it | Tovább nélküle | Ohne ihn fortfahren
Quit | Kilépés | Beenden
The service in the internet: OpenAI, or another one with its language. | Az internetes szolgáltatás: OpenAI, vagy más, amelyik ugyanazt a nyelvet beszéli. | Der Dienst im Internet: OpenAI oder ein anderer mit dessen Sprache.
Your key | A kulcsod | Ihr Schlüssel
Plugins | Bővítmények | Erweiterungen
A key is kept. Type another one to replace it. | Van elmentett kulcs. Ha újat írsz be, lecseréli. | Ein Schlüssel ist gespeichert. Ein neuer ersetzt ihn.
Remove the key | A kulcs törlése | Schlüssel entfernen
The key lies in the password store of the system. A model in the internet is only used if you choose it in the window for descriptions; then small copies of the pictures go to that service, and it may cost money. | A kulcs a rendszer jelszótárába kerül. Internetes modellt csak akkor használ, ha a leírás ablakában azt választod; ilyenkor a képek kicsinyített másolata ehhez a szolgáltatáshoz megy, és ez pénzbe kerülhet. | Der Schlüssel liegt im Passwortspeicher des Systems. Ein Modell im Internet wird nur verwendet, wenn Sie es im Fenster für Beschreibungen wählen; dann gehen kleine Kopien der Bilder an diesen Dienst, und das kann Geld kosten.
Plugins of others belong into this folder; they are off until you switch them on: {} | Mások bővítményeit ebbe a mappába tedd; ki vannak kapcsolva, amíg be nem kapcsolod őket: {} | Erweiterungen anderer gehören in diesen Ordner; sie sind aus, bis Sie sie einschalten: {}
The plugin for models in the internet is on: small copies of pictures go there only if you choose such a model. | Az internetes modellek bővítménye be van kapcsolva: a képek kicsinyített másolata csak akkor megy ki, ha ilyen modellt választasz. | Die Erweiterung für Modelle im Internet ist an: Kleine Kopien von Bildern gehen nur dorthin, wenn Sie ein solches Modell wählen.
Only models in the internet were found. Choose one if small copies of the pictures may go there. | Csak internetes modellt találtam. Válassz egyet, ha a képek kicsinyített másolata kimehet oda. | Es wurden nur Modelle im Internet gefunden. Wählen Sie eines, wenn kleine Kopien der Bilder dorthin gehen dürfen.
The model runs in the internet: small copies of the pictures go to {}. | A modell az interneten fut: a képek kicsinyített másolata ide megy: {}. | Das Modell läuft im Internet: Kleine Kopien der Bilder gehen an {}.
The descriptions go to {} in the internet for the translation; the pictures stay here. | A leírások szövege fordításra ide megy az interneten: {}. A képek itt maradnak. | Die Beschreibungen gehen zur Übersetzung an {} im Internet; die Bilder bleiben hier.
Encrypted pictures are opened by a plugin that is switched off: Settings → Plugins. | A titkosított képeket egy bővítmény nyitja meg, és az most ki van kapcsolva: Beállítások → Bővítmények. | Verschlüsselte Bilder öffnet eine Erweiterung, die ausgeschaltet ist: Einstellungen → Erweiterungen.
The plugins for AI are switched off: Settings → Plugins. | Az AI bővítményei ki vannak kapcsolva: Beállítások → Bővítmények. | Die Erweiterungen für KI sind ausgeschaltet: Einstellungen → Erweiterungen.
The plugin that loads Ollama and models is switched off: Settings → Plugins. | Az Ollamát és a modelleket letöltő bővítmény ki van kapcsolva: Beállítások → Bővítmények. | Die Erweiterung, die Ollama und Modelle lädt, ist ausgeschaltet: Einstellungen → Erweiterungen.
There is no key for this service yet: Settings → Plugins. | Ehhez a szolgáltatáshoz még nincs kulcs: Beállítások → Bővítmények. | Für diesen Dienst gibt es noch keinen Schlüssel: Einstellungen → Erweiterungen.
It is not there. It comes with the program, in the folder plugins beside it: take that along, too. | Nincs meg. A programmal együtt jön, a mellette lévő „plugins” mappában: azt is vidd magaddal. | Sie fehlt. Sie kommt mit dem Programm, im Ordner „plugins“ daneben: Nehmen Sie ihn mit.
This plugin was made for an older version of the program. | Ez a bővítmény a program egy régebbi verziójához készült. | Diese Erweiterung ist für eine ältere Version des Programms gemacht.
Version {} | {} verzió | Version {}
Look through pictures, sort them, find them again and tidy up: with ExoImageViewer, or alone. | Képek nézegetése, rendezése, keresése és rendrakás: az ExoImageViewerrel együtt vagy önállóan. | Bilder ansehen, sortieren, wiederfinden und aufräumen: mit ExoImageViewer oder allein.
User guide | Útmutató | Anleitung
To the new version | Az új verzióhoz | Zur neuen Version
Newer version? | Van újabb verzió? | Neuere Version?
About ExoImageBrowser… (F1) | Az ExoImageBrowser névjegye… (F1) | Über ExoImageBrowser… (F1)
Version {} is there. | Megjelent a(z) {} verzió. | Version {} ist da.
This is the newest version. | Ez a legújabb verzió. | Das ist die neueste Version.
GitHub does not answer: {} | A GitHub nem válaszol: {} | GitHub antwortet nicht: {}
This picture is encrypted. The password is tried with the other encrypted pictures, too. It stays only in the memory, until the program ends. | Ez a kép titkosított. A jelszót a többi titkosított képen is kipróbálja. Csak a memóriában marad meg, a program bezárásáig. | Dieses Bild ist verschlüsselt. Das Passwort wird auch bei den anderen verschlüsselten Bildern versucht. Es bleibt nur im Speicher, bis das Programm endet.
Password | Jelszó | Passwort
Key file, if there is one | Kulcsfájl, ha van | Schlüsseldatei, falls vorhanden
Is being checked… | Ellenőrzés… | Wird geprüft…
Encrypted. Enter asks for the password. | Titkosított. Enter: jelszó megadása. | Verschlüsselt. Enter fragt nach dem Passwort.
Forget the passwords of encrypted pictures | A titkosított képek jelszavának elfelejtése | Passwörter verschlüsselter Bilder vergessen
This password does not fit. | Ez a jelszó nem jó. | Dieses Passwort passt nicht.
The picture cannot be opened: {} | A képet nem lehet megnyitni: {} | Das Bild lässt sich nicht öffnen: {}
The passwords are forgotten. | A jelszavakat elfelejtettem. | Die Passwörter sind vergessen.
Other programs cannot read encrypted pictures. ExoImageViewer shows and changes them. | Más programok nem tudják olvasni a titkosított képeket. Az ExoImageViewer megmutatja és módosítja őket. | Andere Programme können verschlüsselte Bilder nicht lesen. ExoImageViewer zeigt und ändert sie.
Encrypted, and no password has opened it. | Titkosított, és még egyik jelszó sem nyitotta meg. | Verschlüsselt, und noch kein Passwort hat es geöffnet.
Encrypted: this can only be written into the picture itself, not into the database. | Titkosított: ez csak magába a képbe írható, az adatbázisba nem. | Verschlüsselt: Das lässt sich nur in das Bild selbst schreiben, nicht in die Datenbank.
Encrypted: this plugin needs the file itself and cannot read it. | Titkosított: ennek a bővítménynek maga a fájl kell, és nem tudja elolvasni. | Verschlüsselt: Diese Erweiterung braucht die Datei selbst und kann sie nicht lesen.
Encrypted pictures are among them: what the model says about these is written only into the pictures themselves, which are encrypted again. | Titkosított képek is vannak köztük: amit a modell ezekről ír, az csak magukba a képekbe kerül, és újra titkosítva. | Darunter sind verschlüsselte Bilder: Was das Modell über diese sagt, wird nur in die Bilder selbst geschrieben, und diese werden wieder verschlüsselt.
Everything at once: Ollama and a model that understands pictures are loaded, set up and started. | Mindent egyben: letöltöm, beállítom és elindítom az Ollamát egy képet értő modellel. | Alles auf einmal: Ollama und ein Modell, das Bilder versteht, werden geladen, eingerichtet und gestartet.
Set it up for me… | Beállítás helyettem… | Für mich einrichten…
Ollama (the program in which the model runs) and a model of the family Qwen3.5, which sees pictures. Both are free. Nothing else on the computer is changed, and it can be removed again with one button. It starts when it is needed and ends together with this program. | Az Ollama (ebben a programban fut a modell) és egy modell a Qwen3.5 családból, amely látja a képeket. Mindkettő ingyenes. A gépen semmi más nem változik, és egy gombbal eltávolítható. Akkor indul, amikor kell, és ezzel a programmal együtt leáll. | Ollama (das Programm, in dem das Modell läuft) und ein Modell der Familie Qwen3.5, das Bilder sieht. Beides ist kostenlos. Sonst wird am Computer nichts geändert, und mit einer Schaltfläche lässt es sich wieder entfernen. Es startet, wenn es gebraucht wird, und endet zusammen mit diesem Programm.
With qwen3.5:9b: more exact, for a graphics card with 8 GB (recommended) | qwen3.5:9b modellel: pontosabb, 8 GB-os videokártyához (ajánlott) | Mit qwen3.5:9b: genauer, für eine Grafikkarte mit 8 GB (empfohlen)
With qwen3.5:4b: smaller and faster | qwen3.5:4b modellel: kisebb és gyorsabb | Mit qwen3.5:4b: kleiner und schneller
Without a model: I have one, or choose it later | Modell nélkül: van sajátom, vagy később választok | Ohne Modell: Ich habe eines oder wähle es später
Also qwen3.6:35b-a3b, which translates better ({} GB more, for 32 GB of memory) | A qwen3.6:35b-a3b is, ez jobban fordít (még {} GB, 32 GB memóriához) | Auch qwen3.6:35b-a3b, das besser übersetzt ({} GB mehr, für 32 GB Speicher)
These are only recommendations: every other model of ollama.com can be loaded later, too. | Ezek csak ajánlások: később az ollama.com bármelyik modelljét letöltheted. | Das sind nur Empfehlungen: Später lässt sich auch jedes andere Modell von ollama.com laden.
Download: about {0} GB. Room on the disk: about {1} GB, free are {2} GB. | Letöltés: kb. {0} GB. Hely a lemezen: kb. {1} GB, szabad: {2} GB. | Download: etwa {0} GB. Platz auf der Festplatte: etwa {1} GB, frei sind {2} GB.
Folder of the program | A program mappája | Ordner des Programms
Folder of the models | A modellek mappája | Ordner der Modelle
No graphics card was found that helps with it: a description would take some minutes. | Nem találtam olyan videokártyát, amelyik segítene: egy leírás néhány percig tartana. | Es wurde keine Grafikkarte gefunden, die dabei hilft: Eine Beschreibung würde einige Minuten dauern.
There is not enough room on the disk. Choose another folder. | Nincs elég hely a lemezen. Válassz másik mappát. | Auf der Festplatte ist nicht genug Platz. Bitte wählen Sie einen anderen Ordner.
No, thanks | Nem, köszönöm | Nein, danke
Yes, load it and set it up | Igen, töltse le és állítsa be | Ja, laden und einrichten
Is being stopped… | Leállítom… | Wird angehalten…
Ollama is loaded and unpacked… | Az Ollama letöltése és kicsomagolása… | Ollama wird geladen und entpackt…
The model is loaded… | A modell letöltése… | Das Modell wird geladen…
The model is started for the first time. With a new graphics card this can take some minutes, but only once… | A modell első indítása. Új videokártyával ez néhány percig is tarthat, de csak egyszer… | Das Modell wird zum ersten Mal gestartet. Mit einer neuen Grafikkarte kann das einige Minuten dauern, aber nur einmal…
The model for translations is loaded… | A fordító modell letöltése… | Das Modell für Übersetzungen wird geladen…
Is being prepared… | Előkészítés… | Wird vorbereitet…
You can go on working and close this window. What has come so far stays if you stop. | Közben dolgozhatsz tovább, ez az ablak is bezárható. Ha leállítod, az eddig letöltött rész megmarad. | Sie können weiterarbeiten und dieses Fenster schließen. Wenn Sie anhalten, bleibt das bisher Geladene erhalten.
Remove all of it? ExoImageViewer uses it, too, and models in its folder go with it: {} | Törlöd az egészet? Az ExoImageViewer is ezt használja, és a mappájában lévő modellek is törlődnek: {} | Alles entfernen? Auch ExoImageViewer verwendet es, und Modelle in seinem Ordner werden mit gelöscht: {}
Ollama was set up by this program or by ExoImageViewer: {} | Az Ollamát ez a program vagy az ExoImageViewer állította be: {} | Ollama wurde von diesem Programm oder von ExoImageViewer eingerichtet: {}
Yes, remove it | Igen, törlöm | Ja, entfernen
Remove… | Törlés… | Entfernen…
Start Ollama by itself when it is needed | Az Ollama magától induljon, amikor kell | Ollama von selbst starten, wenn es gebraucht wird
Load another model (its name on ollama.com) | Másik modell letöltése (a neve az ollama.com oldalon) | Ein anderes Modell laden (sein Name auf ollama.com)
Load down | Letöltés | Laden
Load a model (its name on ollama.com) | Modell letöltése (a neve az ollama.com oldalon) | Ein Modell laden (sein Name auf ollama.com)
Ollama runs, but it has no model that sees pictures yet. {} | Az Ollama fut, de még nincs benne képet látó modell. {} | Ollama läuft, hat aber noch kein Modell, das Bilder sieht. {}
Ollama is set up: pictures can be described now. | Az Ollama készen áll: jöhetnek a leírások. | Ollama ist eingerichtet: Bilder können jetzt beschrieben werden.
Ollama could not be set up: {} | Az Ollamát nem sikerült beállítani: {} | Ollama konnte nicht eingerichtet werden: {}
This is no name of a model: {} | Ez nem egy modell neve: {} | Das ist kein Modellname: {}
Length | Hossz | Länge
Small pictures and length of videos come from ffmpeg. Empty: it is looked for; without it, ffmpegthumbnailer or the system itself is used. | A videók kis képe és hossza az ffmpeg-től jön. Üresen: megkeresi; ha nincs, az ffmpegthumbnailer vagy maga a rendszer adja. | Vorschaubilder und Länge von Videos kommen von ffmpeg. Leer: Es wird gesucht; fehlt es, liefern ffmpegthumbnailer oder das System selbst die Bilder.
Open folder | Mappa megnyitása | Ordner öffnen
Check again | Újraellenőrzés | Erneut prüfen
Papirus (usual) | Papirus (alap) | Papirus (üblich)
System | Rendszer | System
Compare models… | Modellek összehasonlítása… | Modelle vergleichen…
Compare models | Modellek összehasonlítása | Modelle vergleichen
Every combination describes the same pictures, in English. Nothing is written into the pictures or the database. | Minden összeállítás ugyanazokat a képeket írja le, angolul. Sem a képekbe, sem az adatbázisba nem ír semmit. | Jede Kombination beschreibt dieselben Bilder, auf Englisch. In die Bilder und in die Datenbank wird nichts geschrieben.
Question | Kérés | Anfrage
Usual question | Szokásos | Übliche
Add a file… | Szövegfájl… | Datei hinzufügen…
Pictures | Képek | Bilder
{n} answer || {n} answers | {n} válasz || {n} válasz | {n} Antwort || {n} Antworten
{} per picture | {} képenként | {} pro Bild
{n} failed || {n} failed | {n} nem sikerült || {n} nem sikerült | {n} fehlgeschlagen || {n} fehlgeschlagen
This one is used now | Most ezt használja | Wird jetzt verwendet
Use this one | Ez legyen | Dieses verwenden
Last one: {} | Az utolsó: {} | Letzter: {}
New comparison | Új összehasonlítás | Neuer Vergleich
As a text file | Szövegfájlként | Als Textdatei
Compare | Összehasonlítás | Vergleichen
From now on: {} | Mostantól ez: {} | Ab jetzt: {}
As it is | Eredeti | Original
Descriptions by AI… | AI-leírás… | KI-Beschreibungen…
Descriptions by AI | AI-leírás | KI-Beschreibungen
{} pictures, {} of them to be described | {} kép, ebből {} vár leírásra | {} Bilder, davon {} noch zu beschreiben
How long it takes is known after the first pictures. | Hogy meddig tart, az első képek után derül ki. | Wie lange es dauert, ist nach den ersten Bildern bekannt.
About {}, as fast as the last time with this model. | Kb. {}, ha olyan gyors, mint legutóbb ezzel a modellel. | Etwa {}, so schnell wie zuletzt mit diesem Modell.
Model | Modell | Modell
Looking for models… | Modellek keresése… | Modelle werden gesucht…
No model that sees pictures was found. Start Ollama, LM Studio or Lemonade, or enter an address in the settings. {} | Nem találtam képet látó modellt. Indítsd el az Ollamát, az LM Studiót vagy a Lemonade-et, vagy adj meg egy címet a beállításokban. {} | Es wurde kein Modell gefunden, das Bilder sieht. Starten Sie Ollama, LM Studio oder Lemonade, oder geben Sie in den Einstellungen eine Adresse an. {}
Also those that have a description (what was written by hand stays) | Azokat is, amiknek már van leírása (amit kézzel írtál, megmarad) | Auch die mit Beschreibung (von Hand Geschriebenes bleibt)
The model runs on your computer, no picture leaves it. | A modell a gépeden fut, a képek nem hagyják el. | Das Modell läuft auf Ihrem Rechner, kein Bild verlässt ihn.
The model runs on another computer in your network: small copies of the pictures go there. | A modell egy másik gépen fut a hálózatodon, a képek kicsinyített másolata oda megy. | Das Modell läuft auf einem anderen Rechner in Ihrem Netzwerk: Verkleinerte Kopien der Bilder gehen dorthin.
Translation | Fordítás | Übersetzung
Translation: | Fordítás: | Übersetzung:
None | Nincs | Keine
Translate | Fordítás indítása | Übersetzen
{n} description is only in English and will be translated. || {n} descriptions are only in English and will be translated. | {n} leírás még csak angolul van meg, ezt lefordítja. || {n} leírás még csak angolul van meg, ezeket lefordítja. | {n} Beschreibung gibt es nur auf Englisch, sie wird übersetzt. || {n} Beschreibungen gibt es nur auf Englisch, sie werden übersetzt.
Title, description and tags are written into the database of photo-describe, first in English, because the models see better in it. You can stop at any time and go on later. | A cím, a leírás és a címkék a photo-describe adatbázisába kerülnek, először angolul, mert a modellek így pontosabbak. Bármikor leállíthatod, és később onnan megy tovább. | Titel, Beschreibung und Tags kommen in die Datenbank von photo-describe, zuerst auf Englisch, weil die Modelle so genauer sind. Sie können jederzeit anhalten und später weitermachen.
Stopped: {} | Leállt: {} | Angehalten: {}
Stopped. It goes on from here the next time. | Leállítva. Legközelebb innen megy tovább. | Angehalten. Beim nächsten Mal geht es hier weiter.
Done. | Kész. | Fertig.
Paused | Szünetel | Pausiert
photo-describe is writing just now: waiting for it | Épp a photo-describe ír, megvárom | photo-describe schreibt gerade: es wird gewartet
The model is being loaded… | A modell betöltése… | Das Modell wird geladen…
Still about {}, until {} | Még kb. {}, várhatóan eddig: {} | Noch etwa {}, bis {}
{n} picture could not be described; it comes again the next time. || {n} pictures could not be described; they come again the next time. | {n} képet nem sikerült leírni, legközelebb újra sorra kerül. || {n} képet nem sikerült leírni, legközelebb újra sorra kerülnek. | {n} Bild konnte nicht beschrieben werden; es kommt beim nächsten Mal wieder dran. || {n} Bilder konnten nicht beschrieben werden; sie kommen beim nächsten Mal wieder dran.
In the background | Háttérben | Im Hintergrund
Describe | Leírás indítása | Beschreiben
Show | Mutasd | Anzeigen
Descriptions are not finished: {} | Befejezetlen AI-leírás: {} | Beschreibungen nicht fertig: {}
Leave it | Hagyjuk | Nicht weitermachen
{n} day {} h || {n} days {} h | {n} nap {} óra || {n} nap {} óra | {n} Tag {} Std. || {n} Tage {} Std.
{} h {} min | {} óra {} perc | {} Std. {} Min.
{} min | {} perc | {} Min.
{} s | {} mp | {} Sek.
Descriptions stopped: {} | Az AI-leírás leállt: {} | Beschreibungen angehalten: {}
{n} picture described || {n} pictures described | {n} kép leírva || {n} kép leírva | {n} Bild beschrieben || {n} Bilder beschrieben
Ollama, LM Studio and Lemonade on this computer are found by themselves. Another address, if there is one: | Az Ollamát, az LM Studiót és a Lemonade-et ezen a gépen magától megtalálja. Más cím, ha van: | Ollama, LM Studio und Lemonade auf diesem Rechner werden von selbst gefunden. Eine andere Adresse, falls vorhanden:
The longer side of the picture for the model | A modellnek küldött kép hosszabb oldala | Längere Seite des Bildes für das Modell
The whole picture | Az eredeti méret | Das ganze Bild
Larger pictures show small things and texts better, but take longer. | A nagyobb képen jobban látszanak az apró részletek és feliratok, de tovább tart. | Größere Bilder zeigen Kleines und Texte besser, dauern aber länger.
Models in the internet are not used: no picture leaves your computer or your network. | Internetes modellt nem használ: a képek nem hagyják el a gépedet, illetve a hálózatodat. | Modelle im Internet werden nicht verwendet: Kein Bild verlässt Ihren Rechner oder Ihr Netzwerk.
Tags for KDE: | KDE-címkék: | Tags für KDE:
Into the files: | A képfájlokba: | In die Dateien:
Write title, description and tags into the pictures, too (what you have written there stays) | A cím, a leírás és a címkék a képfájlokba is (amit te írtál bele, megmarad) | Texte auch in die Bilder schreiben (was Sie dort geschrieben haben, bleibt)
digiKam is open. It gets the descriptions as soon as it is closed. | A digiKam nyitva van. Amint bezárod, megkapja a leírásokat. | digiKam ist geöffnet. Es erhält die Beschreibungen, sobald es geschlossen ist.
digiKam uses a MySQL database; the descriptions can only be written into an SQLite one. | A digiKam MySQL-adatbázist használ, a leírásokat csak SQLite-ba tudom írni. | digiKam verwendet eine MySQL-Datenbank; die Beschreibungen können nur in eine SQLite-Datenbank geschrieben werden.
This digiKam keeps its data in a way the program does not know, so nothing was written ({}). | Ennek a digiKamnak az adatbázisát nem ismeri a program, ezért nem írt bele ({}). | Dieses digiKam speichert seine Daten auf eine unbekannte Weise, daher wurde nichts geschrieben ({}).
digiKam knows none of the described pictures. Let it read your folders once. | A digiKam a leírt képek egyikét sem ismeri. Hagyd, hogy egyszer beolvassa a mappáidat. | digiKam kennt keines der beschriebenen Bilder. Lassen Sie es Ihre Ordner einmal einlesen.
Nothing was written for digiKam: {} | A digiKamba nem sikerült írni: {} | Für digiKam konnte nichts geschrieben werden: {}
Names of places from the coordinates: {} (GeoNames, CC BY 4.0) | Helynevek a koordinátákból: {} (GeoNames, CC BY 4.0) | Ortsnamen aus den Koordinaten: {} (GeoNames, CC BY 4.0)
Names of places: {} % loaded | Helynevek: {} % letöltve | Ortsnamen: {} % geladen
Names of places: the data is being prepared… | Helynevek: az adatok előkészítése… | Ortsnamen: Die Daten werden vorbereitet…
Names of places could not be loaded: {} | A helyneveket nem sikerült letölteni: {} | Die Ortsnamen konnten nicht geladen werden: {}
Names of places from the coordinates need data that is not there yet. It is loaded once from GeoNames (14 MB, CC BY 4.0) into: {}. Nothing about your pictures is sent. | A helynevekhez a koordinátákból még hiányzik az adat. Egyszer kell letölteni a GeoNames-től (14 MB, CC BY 4.0) ide: {}. A képeidről semmi nem megy ki. | Für Ortsnamen aus den Koordinaten fehlen noch die Daten. Sie werden einmal von GeoNames (14 MB, CC BY 4.0) hierher geladen: {}. Über Ihre Bilder wird nichts gesendet.
Load (14 MB) | Letöltés (14 MB) | Laden (14 MB)
Try again | Újra | Erneut versuchen
The names of places are ready. | A helynevek készen állnak. | Die Ortsnamen sind bereit.
The names of places are ready, {n} picture has got one. || The names of places are ready, {n} pictures have got one. | A helynevek készen állnak, {n} kép kapott helynevet. || A helynevek készen állnak, {n} kép kapott helynevet. | Die Ortsnamen sind bereit, {n} Bild hat einen bekommen. || Die Ortsnamen sind bereit, {n} Bilder haben einen bekommen.
When the texts are written into the pictures: copyright and author for photos of a camera or a phone that have none ({{year}} is the year of the picture). Empty: nothing. | Ha a szövegek a képfájlokba is kerülnek: copyright és szerző azokba a fényképezővel vagy telefonnal készült képekbe, amelyekben nincs ilyen ({{year}} a kép éve). Üresen: semmi. | Wenn die Texte auch in die Bilder kommen: Copyright und Autor für Fotos einer Kamera oder eines Telefons, die keine haben ({{year}} ist das Jahr des Bildes). Leer: nichts.
New field: | Új mező: | Neues Feld:
Add | Hozzáadás | Hinzufügen
HEIC files, too (what they know about depth is lost) | HEIC is (a mélységadat elvész) | Auch HEIC (Tiefendaten gehen verloren)
HEIC (only with lower quality, and when it is switched on) | HEIC (csak a veszteséges módban, a HEIC-pipával) | HEIC (nur verlustbehaftet und wenn eingeschaltet)
There is no such field: {} | Nincs ilyen mező: {} | Dieses Feld gibt es nicht: {}
The files | A fájlok | Die Dateien
All fields (EXIF, IPTC, XMP)… | Minden mező (EXIF, IPTC, XMP)… | Alle Felder (EXIF, IPTC, XMP)…
Take the extra data out… | Extra adatok törlése… | Zusatzdaten entfernen…
Make the files smaller… | Tömörítés… | Dateien verkleinern…
Make JPEG and HEIC files smaller | JPEG és HEIC képek tömörítése | JPEG- und HEIC-Dateien verkleinern
Making smaller | Tömörítés | Verkleinern
Show only: | Csak ezek: | Nur zeigen:
An empty field is taken out of the picture. New ones are written like photoshop:City, xmp:Label or IPTC:Headline. Title, tags, stars and author are in the other window (Ctrl+I). | Az üres mező kikerül a képből. Új mező így írható: photoshop:City, xmp:Label vagy IPTC:Headline. A cím, a címkék, a csillag és a szerző a másik ablakban van (Ctrl+I). | Ein leeres Feld wird aus dem Bild entfernt. Neue schreibt man so: photoshop:City, xmp:Label oder IPTC:Headline. Titel, Schlagwörter, Sterne und Autor sind im anderen Fenster (Strg+I).
Everything | Mindent | Alles
Only the place (GPS) | Csak a helyet (GPS) | Nur den Ort (GPS)
The position goes, wherever it is written in the file. Everything else stays. | A helyadat kikerül, bárhol áll a fájlban. Minden más marad. | Die Position wird entfernt, wo immer sie in der Datei steht. Alles andere bleibt.
Camera, day, place, title, description, tags, stars, comments and the small preview go, and the XMP file beside the picture, too. The picture, which way up it is and its colour profile stay. The database of photo-describe is not changed. | Kikerül a fényképező, az idő, a hely, a cím, a leírás, a címkék, a csillag, a megjegyzések és a kis előnézet, és a kép melletti XMP-fájl is. A kép, a tájolása és a színprofilja marad. A photo-describe adatbázisa nem változik. | Kamera, Zeit, Ort, Titel, Beschreibung, Schlagwörter, Sterne, Kommentare und die kleine Vorschau werden entfernt, auch die XMP-Datei neben dem Bild. Das Bild, seine Ausrichtung und sein Farbprofil bleiben. Die Datenbank von photo-describe wird nicht geändert.
From the files: the originals go into the bin, undo brings them back. | A fájlokból: az eredetik a Kukába kerülnek, a visszavonás visszahozza őket. | Aus den Dateien: Die Originale kommen in den Papierkorb, Rückgängig holt sie zurück.
From the files | A fájlokból | Aus den Dateien
Clean copies into a folder… | Tiszta másolatok egy mappába… | Saubere Kopien in einen Ordner…
{n} selected picture || {n} selected pictures | {n} kijelölt kép || {n} kijelölt kép | {n} ausgewähltes Bild || {n} ausgewählte Bilder
with everything below | az almappákkal is | mit allen Unterordnern
Without loss | Veszteségmentes | Verlustfrei
Lower quality | Veszteséges | Verlustbehaftet
Much smaller. The picture is stored anew; with 85 the difference can hardly be seen. | Sokkal kisebb. A kép újrakódolódik; 85-nél a különbség alig látszik. | Viel kleiner. Das Bild wird neu gespeichert; bei 85 ist der Unterschied kaum zu sehen.
The same pixels, only packed better: a few percent smaller. | Ugyanazok a képpontok, csak jobban csomagolva: néhány százalékkal kisebb. | Dieselben Bildpunkte, nur besser gepackt: einige Prozent kleiner.
Also files with a preview of the camera behind the picture (it is kept) | A fényképező beágyazott előnézetével is (az előnézet megmarad) | Auch Dateien mit einer Vorschau der Kamera hinter dem Bild (sie bleibt erhalten)
Also those that were made smaller before | Azok is, amelyek már tömörítve lettek | Auch bereits verkleinerte
Size, date, tags and all data of the pictures stay. The originals go into the bin: the space is free when it is emptied. Motion photos and HDR photos are left out. | A képek mérete, dátuma, címkéi és minden adata marad. Az eredetik a Kukába kerülnek: a hely az ürítése után szabadul fel. A mozgóképes és a HDR-fotók kimaradnak. | Größe, Datum, Schlagwörter und alle Daten der Bilder bleiben. Die Originale kommen in den Papierkorb: Der Platz wird frei, wenn er geleert wird. Bewegte Fotos und HDR-Fotos werden ausgelassen.
Trying… | Próba… | Versuch…
Try with the current one | Próba az aktuális képen | Am aktuellen Bild versuchen
Make smaller | Tömörítés | Verkleinern
Left as they are: | Ezek kimaradtak: | Unverändert geblieben:
Delete the originals in the bin for good… | Az eredetik végleges törlése a Kukából… | Originale im Papierkorb endgültig löschen…
The data of this file cannot be changed: {} | Ennek a fájlnak az adatai nem írhatók: {} | Die Daten dieser Datei können nicht geändert werden: {}
{n} field changes || {n} fields change | {n} mező változik || {n} mező változik | {n} Feld ändert sich || {n} Felder ändern sich
Altitude (m) | Magasság (m) | Höhe (m)
Make | Gyártó | Hersteller
Camera model | Típus | Modell
Lens | Objektív | Objektiv
Exposure time | Záridő | Belichtungszeit
Aperture | Rekesz | Blende
Focal length | Gyújtótávolság | Brennweite
Focal length (35 mm) | Gyújtótávolság (35 mm) | Brennweite (35 mm)
Comment | Megjegyzés | Kommentar
Owner of the camera | A fényképező tulajdonosa | Besitzer der Kamera
Serial number of the camera | A fényképező gyári száma | Seriennummer der Kamera
Take the extra data out of {n} picture || Take the extra data out of {n} pictures | Extra adatok törlése {n} képből || Extra adatok törlése {n} képből | Zusatzdaten aus {n} Bild entfernen || Zusatzdaten aus {n} Bildern entfernen
{n} picture without extra data || {n} pictures without extra data | {n} kép extra adatok nélkül || {n} kép extra adatok nélkül | {n} Bild ohne Zusatzdaten || {n} Bilder ohne Zusatzdaten
Counting… | Számolás… | Wird gezählt…
{n} file, {}; made smaller before: {} || {n} files, {}; made smaller before: {} | {n} fájl, {}; ebből már tömörített: {} || {n} fájl, {}; ebből már tömörített: {} | {n} Datei, {}; bereits verkleinert: {} || {n} Dateien, {}; bereits verkleinert: {}
Trial | Próba | Versuch
{n} picture made smaller || {n} pictures made smaller | {n} kép tömörítve || {n} kép tömörítve | {n} Bild verkleinert || {n} Bilder verkleinert
{} will be free when the bin is emptied | {} szabadul fel a Kuka ürítése után | {} werden frei, wenn der Papierkorb geleert wird
without loss, by {} % | veszteségmentes, {}%-kal kisebb | verlustfrei, um {} % kleiner
quality {}, by {} % | {}-ös minőség, {}%-kal kisebb | Qualität {}, um {} % kleiner
No JPEG or HEIC file | Nem JPEG és nem HEIC | Weder JPEG noch HEIC
A link, or a file with several names | Hivatkozás, vagy több helyre linkelt fájl | Ein Link oder eine Datei mit mehreren Namen
A motion photo or an HDR photo: that would be lost | Mozgóképes vagy HDR-fotó: az elveszne | Ein bewegtes oder HDR-Foto: Das ginge verloren
A CMYK picture: its colours might change | CMYK-kép: elcsúszhatnának a színei | Ein CMYK-Bild: Die Farben könnten sich ändern
With a preview of the camera (can be switched on) | A fényképező előnézetével (bekapcsolható) | Mit einer Vorschau der Kamera (einschaltbar)
There is something else behind the picture, a video perhaps | A kép után más is van a fájlban, talán videó | Hinter dem Bild liegt noch etwas, vielleicht ein Video
Was made smaller before | Már tömörítve lett | Bereits verkleinert
Its quality is not better than the chosen one | A minősége nem jobb a választottnál | Die Qualität ist nicht besser als die gewählte
Would hardly be smaller | Nem lenne elég kisebb | Würde kaum kleiner
Delete these originals for good? | Véglegesen törlöd ezeket az eredetiket? | Diese Originale endgültig löschen?
Only the originals of the pictures that were made smaller just now go out of the bin. After that this step cannot be undone. | Csak a most tömörített képek eredetijei törlődnek a Kukából. Utána ez a lépés nem vonható vissza. | Nur die Originale der eben verkleinerten Bilder werden aus dem Papierkorb gelöscht. Danach kann dieser Schritt nicht rückgängig gemacht werden.
{n} original deleted for good || {n} originals deleted for good | {n} eredeti véglegesen törölve || {n} eredeti véglegesen törölve | {n} Original endgültig gelöscht || {n} Originale endgültig gelöscht
Title | Cím | Titel
Tags are parted by commas. | A címkéket vessző választja el. | Schlagwörter werden durch Kommas getrennt.
Tags are parted by commas. Many of them have: {} | A címkéket vessző választja el. Sok képen van: {} | Schlagwörter werden durch Kommas getrennt. Viele haben: {}
Add tags | Címkék hozzá | Schlagwörter dazu
Take tags away | Címkék el | Schlagwörter weg
Set | Beállítás | Setzen
Move the day it was taken | Felvétel ideje eltolva | Aufnahmezeit verschieben
days | nap | Tage
hours | óra | Stunden
minutes | perc | Minuten
Location (GPS) | Helyszín (GPS) | Ort (GPS)
Day: 2024-07-15 14:03. Place: 46.9076, 18.0465 (copied from a map). | Idő: 2024-07-15 14:03. Hely: 46.9076, 18.0465 (térképről bemásolva). | Zeit: 2024-07-15 14:03. Ort: 46.9076, 18.0465 (aus einer Karte kopiert).
For a camera with a wrong clock: +1 or -1 hours. Place: 46.9076, 18.0465; empty takes it away. | Rossz órájú fényképezőnél: +1 vagy -1 óra. Hely: 46.9076, 18.0465; üresen törli. | Bei falsch gestellter Kamera: +1 oder -1 Stunden. Ort: 46.9076, 18.0465; leer entfernt ihn.
Author | Szerző | Autor
Copyright | Copyright | Copyright
The date of the file becomes the day the picture was taken | A fájl dátuma legyen a felvétel ideje | Das Dateidatum wird die Aufnahmezeit
The picture and the database of photo-describe say different things; the fields show the database. | A képfájlban más áll, mint a photo-describe adatbázisában; a mezőkben az adatbázisé látszik. | Im Bild steht etwas anderes als in der Datenbank von photo-describe; die Felder zeigen die Datenbank.
Take from the picture | Átvétel a képfájlból | Aus dem Bild übernehmen
Only into the database | Csak az adatbázisba | Nur in die Datenbank
Only into the picture | Csak a képfájlba | Nur ins Bild
Save | Mentés | Speichern
First number | Első sorszám | Erste Nummer
with | erre | durch
Letters as they are | Betűk maradnak | Schreibweise bleibt
small letters | kisbetűk | kleinbuchstaben
CAPITAL LETTERS | NAGYBETŰK | GROSSBUCHSTABEN
In this folder: | Ebbe a mappába: | In diesen Ordner:
The date is the day the picture was taken; without one, the date of the file. | A dátum a felvétel ideje; ha nincs, a fájlé. | Es zählt die Aufnahmezeit, sonst das Dateidatum.
Writing | Írás | Schreiben
Into folders by date… | Mappákba dátum szerint… | In Ordner nach Datum…
Title, tags, day, place… (Ctrl+I) | Cím, címkék, idő, hely… (Ctrl+I) | Titel, Schlagwörter, Zeit, Ort… (Strg+I)
No stars | Nincs csillag | Keine Sterne
Date of the file: the day the picture was taken | A fájl dátuma: a felvétel ideje | Dateidatum: die Aufnahmezeit
{n} picture: what is written about it was changed || {n} pictures: what is written about them was changed | {n} kép adatai mentve || {n} kép adatai mentve | Daten von {n} Bild gespeichert || Daten von {n} Bildern gespeichert
Nothing changes | Nem változik semmi | Nichts ändert sich
Into the picture, too, where it says something else: {} | A képfájlba is bekerül, mert ott más áll: {} | Kommt auch ins Bild, dort steht etwas anderes: {}
Into the database, too, where it says something else: {} | Az adatbázisba is bekerül, mert ott más áll: {} | Kommt auch in die Datenbank, dort steht etwas anderes: {}
This is no day: {} | Ez nem dátum: {} | Das ist kein Datum: {}
This is no place: {} | Ez nem hely: {} | Das ist kein Ort: {}
This is no number: {} | Ez nem szám: {} | Das ist keine Zahl: {}
photo-describe is running, its database gets it later | a photo-describe épp fut, az adatbázisa később kapja meg | photo-describe läuft gerade, seine Datenbank bekommt es später
New name for {n} picture || New names for {n} pictures | {n} kép átnevezése || {n} kép átnevezése | {n} Bild umbenennen || {n} Bilder umbenennen
{n} picture has a new name || {n} pictures have new names | {n} kép átnevezve || {n} kép átnevezve | {n} Bild umbenannt || {n} Bilder umbenannt
date | dátum | Datum
time | idő | Zeit
year | év | Jahr
month | hónap | Monat
day | nap | Tag
place | hely | Ort
title | cím | Titel
name | név | Name
number | sorszám | Nummer
{n} picture into a folder by its date || {n} pictures into folders by their dates | {n} kép mappába a dátuma szerint || {n} kép mappákba a dátumuk szerint | {n} Bild in einen Ordner nach Datum || {n} Bilder in Ordner nach Datum
Reads the dates: {} / {} | Dátumok olvasása: {} / {} | Liest die Daten: {} / {}
{n} group with {} pictures || {n} groups with {} pictures | {n} csoport, {} kép || {n} csoport, {} kép | {n} Gruppe mit {} Bildern || {n} Gruppen mit {} Bildern
{n} picture like this one || {n} pictures like this one | {n} hasonló kép || {n} hasonló kép | {n} ähnliches Bild || {n} ähnliche Bilder
Looks at the pictures: {} / {} | Képek megnézése: {} / {} | Bilder werden angesehen: {} / {}
There are no pictures that are alike here | Itt nincsenek hasonló képek | Hier gibt es keine ähnlichen Bilder
Best | Legjobb | Bestes
Same file | Azonos fájl | Gleiche Datei
Chosen by you | Te választottad | Von Ihnen gewählt
First show the pictures that are alike (Ctrl+F5), then choose the best one of a group | Előbb jelenítsd meg a hasonló képeket (Ctrl+F5), aztán válaszd ki egy csoport legjobbját | Zeigen Sie zuerst die ähnlichen Bilder an (Strg+F5), dann wählen Sie das beste einer Gruppe
This is the best one, or not (Ctrl+B) | Ez a legjobb / mégsem (Ctrl+B) | Das ist das beste / doch nicht (Strg+B)
The best one (B) | Ez a legjobb (B) | Das beste (B)
This one | Ez az | Dieses
Remove integration | Integráció eltávolítása | Integration entfernen
Integrate into the system | Integrálás a rendszerbe | In das System integrieren
Integrated into the system. | A rendszerbe integrálva. | In das System integriert.
Not integrated. | Nincs integrálva. | Nicht integriert.
Integrated for another copy of the program ({}). Integrate again to use this one. | A program egy másik másolata van integrálva ({}). Integráld újra, ha ezt szeretnéd használni. | Für eine andere Kopie des Programms integriert ({}). Integrieren Sie erneut, um diese Kopie zu verwenden.
shown turned by {}° | {}°-kal elforgatva látszik | um {}° gedreht gezeigt
{} %, turned | {} %, elforgatva | {} %, gedreht
There are no others to select | Nincs mit kijelölni | Es gibt keine anderen zum Auswählen
{n} picture stays, because of the settings || {n} pictures stay, because of the settings | {n} kép marad, a beállítások miatt || {n} kép marad, a beállítások miatt | {n} Bild bleibt, wegen der Einstellungen || {n} Bilder bleiben, wegen der Einstellungen
Select two to four pictures to compare them | Jelölj ki két-négy képet az összehasonlításhoz | Wählen Sie zwei bis vier Bilder zum Vergleichen aus
Looks at the pictures, to find those that are alike: {} | Képek megnézése a hasonlókhoz: {} | Bilder werden für den Vergleich angesehen: {}
Pictures that are alike | Hasonló képek | Ähnliche Bilder
Pictures that are alike (Ctrl+F5) | Hasonló képek (Ctrl+F5) | Ähnliche Bilder (Strg+F5)
Pictures like this one (Ctrl+F6) | Hasonlók ehhez (Ctrl+F6) | Ähnliche wie dieses (Strg+F6)
Compare (F8) | Összehasonlítás (F8) | Vergleichen (F8)
How much alike they have to be | Mennyire legyenek hasonlók | Wie ähnlich sie sein müssen
Only the same files | Csak azonos fájlok | Nur gleiche Dateien
Select the others | A többit kijelöli | Die anderen auswählen
Back to the folder | Vissza a mappához | Zurück zum Ordner
Back (Esc) | Vissza (Esc) | Zurück (Esc)
Prints: {} / {} | Ujjlenyomat: {} / {} | Abdrücke: {} / {}
Wheel: zoom all · drag: move all · arrows: the next one · Del: this one into the bin · 0: whole pictures · Esc: back | Görgő: mind nagyít · húzás: mind mozog · nyilak: a következő · Del: ez a Kukába · 0: teljes képek · Esc: vissza | Mausrad: alle vergrößern · Ziehen: alle bewegen · Pfeile: das nächste · Entf: dieses in den Papierkorb · 0: ganze Bilder · Esc: zurück
One picture of a group always stays when I delete | Törléskor egy kép mindig maradjon meg a csoportból | Beim Löschen bleibt immer ein Bild einer Gruppe
From these folders nothing is deleted while pictures that are alike are shown: | Ezekből a mappákból nem töröl, amíg a hasonló képek látszanak: | Aus diesen Ordnern wird nichts gelöscht, solange ähnliche Bilder gezeigt werden:
The program itself never deletes anything: it only selects, and what you delete goes into the bin. | A program magától semmit nem töröl: csak kijelöl, és amit törölsz, a Kukába kerül. | Das Programm löscht selbst nichts: es wählt nur aus, und was Sie löschen, kommt in den Papierkorb.
Search (Ctrl+F) | Keresés (Ctrl+F) | Suchen (Strg+F)
End the search (Esc) | Keresés vége (Esc) | Suche beenden (Esc)
Here | Itt | Hier
Everywhere | Mindenhol | Überall
Search only in this folder and below it, or everywhere | Csak ebben a mappában és alatta keres, vagy mindenhol | Nur in diesem Ordner und darunter suchen, oder überall
With the folders inside | Almappákkal is | Mit den Unterordnern
Nothing was found | Nincs találat | Nichts gefunden
Nothing was found yet; the index is not complete | Még nincs találat; az index nincs kész | Noch nichts gefunden; der Index ist nicht fertig
No file name fits. This folder is not in the index: descriptions, tags and dates cannot be searched in it | Nincs ilyen fájlnév. Ez a mappa nincs az indexben, ezért leírásra, címkére és dátumra itt nem lehet keresni | Kein Dateiname passt. Dieser Ordner ist nicht im Index: Beschreibungen, Schlagwörter und Daten können hier nicht durchsucht werden
Looking through the file names… | Fájlnevek keresése… | Dateinamen werden durchsucht…
Found by the file name. This folder is not in the index: descriptions, tags and dates are not searched | Fájlnév alapján. Ez a mappa nincs az indexben, leírásra, címkére és dátumra itt nem keres | Nach dem Dateinamen gefunden. Dieser Ordner ist nicht im Index: Beschreibungen, Schlagwörter und Daten werden nicht durchsucht
Nothing fits exactly, these are similar | Pontos találat nincs, ezek hasonlók | Nichts passt genau, diese sind ähnlich
goes here | ide kerül | kommt hierher
Let go here: nothing happens | Itt elengedve nem történik semmi | Hier loslassen: Es passiert nichts
from here | innen | von hier
{} from: {}  ·  Esc, or back to where it was: nothing happens | {} innen: {}  ·  Esc, vagy tedd vissza a helyére: nem történik semmi | {} aus: {}  ·  Esc oder zurück an den alten Platz: Es passiert nichts
Take this folder into the index | Mappa felvétele az indexbe | Diesen Ordner in den Index aufnehmen
Take into the index | Felvétel az indexbe | In den Index aufnehmen
Take out of the index | Kivétel az indexből | Aus dem Index nehmen
Is in the index | Az indexben van | Ist im Index
{} goes into the index | {} bekerül az indexbe | {} kommt in den Index
{} is not in the index any more | {} már nincs az indexben | {} ist nicht mehr im Index
Go to its folder | Ugrás a mappájába | Zu seinem Ordner
Filters | Szűrők | Filter
Click: these too · Ctrl + click: without these · Shift + click on a tag: together with the other tags | Kattintás: ezek is · Ctrl + kattintás: ezek nélkül · Shift + kattintás egy címkén: a többi címkével együtt | Klick: auch diese · Strg + Klick: ohne diese · Umschalt + Klick auf ein Schlagwort: zusammen mit den anderen
Remove all filters | Minden szűrő törlése | Alle Filter entfernen
Here you see what there is in the index: years, places, cameras, tags … | Itt látszik, mi van az indexben: évek, helyek, fényképezők, címkék … | Hier sehen Sie, was im Index ist: Jahre, Orte, Kameras, Schlagwörter …
Tags | Címkék | Schlagwörter
Category | Kategória | Kategorie
Kind | Fajta | Art
Quality | Minőség | Qualität
Faults | Hibák | Fehler
Year | Év | Jahr
Month | Hónap | Monat
Season | Évszak | Jahreszeit
Place | Hely | Ort
Country | Ország | Land
Text on it | Szöveg a képen | Text auf dem Bild
Camera | Fényképezőgép | Kamera
Description | Leírás | Beschreibung
Series and similar ones | Sorozat és hasonlók | Serien und ähnliche
People | Emberek | Personen
Pictures and videos | Kép és videó | Bilder und Videos
Stars | Csillag | Sterne
Taken | Készült | Aufgenommen
no faults | nincs hiba | keine Fehler
in a series | sorozatfotó | in einer Serie
in a group of similar ones | hasonlók csoportjában | in einer Gruppe ähnlicher
described | leírva | beschrieben
not described yet | még nincs leírva | noch nicht beschrieben
Index | Index | Index
Index: {} / {} | Index: {} / {} | Index: {} / {}
Index: {} pictures | Index: {} kép | Index: {} Bilder
{} % ready, {} of {} pictures, {} | {} % kész, {} / {} kép, {} | {} % fertig, {} von {} Bildern, {}
Up to date | Naprakész | Aktuell
Looks for pictures: {} | Képeket keres: {} | Sucht nach Bildern: {}
Looks into the pictures: {} | Képek adatait olvassa: {} | Liest die Bilder: {}
Paused | Szünetel | Angehalten
Waits until the copying is done | A másolás végére vár | Wartet auf das Ende des Kopierens
Not there now, its pictures stay in the index: {} | Most nem elérhető, a képei az indexben maradnak: {} | Gerade nicht erreichbar, die Bilder bleiben im Index: {}
Copy of the index: {} | Az index másolata: {} | Kopie des Index: {}
The index could not be copied: {} | Az index másolása nem sikerült: {} | Der Index konnte nicht kopiert werden: {}
Collect the pictures of these folders in the background, for searching and filters | Ezeknek a mappáknak a képeit gyűjtse a háttérben, a kereséshez és a szűrőkhöz | Die Bilder dieser Ordner im Hintergrund erfassen, für die Suche und die Filter
Leave out folders with these names | Az ilyen nevű mappák kimaradnak | Ordner mit diesen Namen auslassen
Pause | Szünet | Anhalten
Go on | Folytatás | Fortsetzen
Make it anew | Újraépítés | Neu aufbauen
Open the file | Fájl megnyitása | Datei öffnen
Save a copy… | Másolat mentése… | Kopie speichern…
The index is in this folder (index.db, an SQLite database); it goes along when you change it: | Az index ebben a mappában van (index.db, SQLite-adatbázis); ha átírod, a fájl is átkerül oda: | Der Index liegt in diesem Ordner (index.db, eine SQLite-Datenbank); wenn Sie ihn ändern, zieht die Datei mit um:
Two panes (Ctrl+F4) | Két panel (Ctrl+F4) | Zwei Fenster (Strg+F4)
Other pane | Másik panel | Andere Seite
Copy | Másolás | Kopieren
Move | Áthelyezés | Verschieben
Edit | Szerkesztés | Bearbeiten
Copy to the other pane (F5) | Másolás a másik panelbe (F5) | Auf die andere Seite kopieren (F5)
Move to the other pane (F6) | Áthelyezés a másik panelbe (F6) | Auf die andere Seite verschieben (F6)
Copy to a folder… | Másolás mappába… | In einen Ordner kopieren…
Open in the other pane | Megnyitás a másik panelben | Auf der anderen Seite öffnen
Both panes show the same folder | Mindkét panel ugyanazt a mappát mutatja | Beide Seiten zeigen denselben Ordner
Mark, or not (Q) | Jelölés be / ki (Q) | Markieren oder nicht (Q)
Only the marked ones (Shift+Q) | Csak a jelöltek (Shift+Q) | Nur die markierten (Umschalt+Q)
marked | jelölt | markiert
No marked pictures in this folder. Shift+Q shows all. | Ebben a mappában nincs jelölt kép. A Shift+Q mindet mutatja. | Keine markierten Bilder in diesem Ordner. Umschalt+Q zeigt alle.
Next folder: {} | Következő mappa: {} | Nächster Ordner: {}
This was the last picture, no other folder with pictures follows | Ez volt az utolsó kép, és nincs több képes mappa utána | Das war das letzte Bild, es folgt kein Ordner mit Bildern mehr
Show only this folder in the tree | Ez legyen a fa gyökere | Diesen Ordner als Anfang des Baums zeigen
Show all folders | Minden mappa mutatása | Alle Ordner zeigen
Only one instance | Csak egy példány | Nur eine Instanz
Started once more, the window that is open comes to the front. | Ha még egyszer elindítod, a már nyitott ablak jön előre. | Bei einem weiteren Start kommt das offene Fenster nach vorn.
With the icon beside the clock there is always only one. | Az óra melletti ikonnal mindig csak egy fut. | Mit dem Symbol neben der Uhr läuft immer nur eine.
RAW + JPEG of the same picture are one | Egy kép RAW és JPEG fájlja egy csempe | RAW + JPEG desselben Bildes als eines zeigen
After the last picture the next folder comes (preview, quick sorting) | Az utolsó kép után a következő mappa jön (előnézet, gyors válogatás) | Nach dem letzten Bild kommt der nächste Ordner (Vorschau, schnelles Sortieren)
{n} picture || {n} pictures | {n} kép || {n} kép | {n} Bild || {n} Bilder
{n} moved to {} || {n} moved to {} | {n} kép áthelyezve ide: {} || {n} kép áthelyezve ide: {} | {n} Bild verschoben nach: {} || {n} Bilder verschoben nach: {}
{n} copied to {} || {n} copied to {} | {n} kép átmásolva ide: {} || {n} kép átmásolva ide: {} | {n} Bild kopiert nach: {} || {n} Bilder kopiert nach: {}
{n} in the bin || {n} in the bin | {n} kép a Kukában || {n} kép a Kukában | {n} Bild im Papierkorb || {n} Bilder im Papierkorb
New name: {} | Új név: {} | Neuer Name: {}
{n} was there already || {n} were there already | {n} már ott volt || {n} már ott volt | {n} war schon da || {n} waren schon da
{n} left out || {n} left out | {n} kihagyva || {n} kihagyva | {n} ausgelassen || {n} ausgelassen
{n} failed: {} || {n} failed: {} | {n} nem sikerült: {} || {n} nem sikerült: {} | {n} fehlgeschlagen: {} || {n} fehlgeschlagen: {}
stopped | leállítva | abgebrochen
Undone | Visszavonva | Rückgängig gemacht
Undone, but {n} could not go back: {} || Undone, but {n} could not go back: {} | Visszavonva, de {n} nem került vissza: {} || Visszavonva, de {n} nem került vissza: {} | Rückgängig gemacht, aber {n} konnte nicht zurück: {} || Rückgängig gemacht, aber {n} konnten nicht zurück: {}
Nothing to undo | Nincs mit visszavonni | Nichts rückgängig zu machen
Select a picture first | Előbb jelölj ki egy képet | Wählen Sie zuerst ein Bild aus
There is no such folder: {} | Nincs ilyen mappa: {} | Diesen Ordner gibt es nicht: {}
This folder cannot be read now: {} | Ez a mappa most nem olvasható: {} | Dieser Ordner ist gerade nicht lesbar: {}
No pictures in this folder. Drop some here. | Ebben a mappában nincs kép. Húzz ide párat. | Keine Bilder in diesem Ordner. Ziehen Sie welche hierher.
Reading the folder… | Mappa olvasása… | Ordner wird gelesen…
New folder | Új mappa | Neuer Ordner
In: {} | Itt: {} | In: {}
Rename | Átnevezés | Umbenennen
Select by pattern | Kijelölés minta szerint | Nach Muster auswählen
Deselect by pattern | Levétel minta szerint | Nach Muster abwählen
For example: *.png IMG_21* | Például: *.png IMG_21* | Zum Beispiel: *.png IMG_21*
Could not be started: {} | Nem indítható el: {} | Konnte nicht gestartet werden: {}
Video | Videó | Video
Cancel | Mégse | Abbrechen
There is another file with this name: {} | Már van ilyen nevű fájl: {} | Es gibt schon eine Datei mit diesem Namen: {}
The one that comes | Ami érkezik | Die neue Datei
The one that is there | Ami már ott van | Die vorhandene Datei
Keep both: the new one is called {}. Replace: the old one goes into the bin. | Mindkettő marad: az új neve {} lesz. Csere: a régi a Kukába kerül. | Beide behalten: die neue heißt dann {}. Ersetzen: die alte kommt in den Papierkorb.
Do this for all that follow | A továbbiaknál is így | Für alle weiteren übernehmen
Stop | Leállítás | Anhalten
Stop all | Leállítás | Abbrechen
Replace | Csere | Ersetzen
Leave out | Kihagyás | Auslassen
Keep both | Mindkettő marad | Beide behalten
selected | kijelölve | ausgewählt
This file cannot be shown. | Ez a fájl nem jeleníthető meg. | Diese Datei kann nicht angezeigt werden.
Arrows, wheel: next · Insert: select and next · Q: mark · Del: bin · F11: full screen · Esc: back | Nyilak, görgő: lapozás · Insert: kijelöl és továbblép · Q: jelölés · Del: Kuka · F11: teljes képernyő · Esc: vissza | Pfeile, Mausrad: blättern · Einfg: auswählen und weiter · Q: markieren · Entf: Papierkorb · F11: Vollbild · Esc: zurück
Folders | Mappák | Ordner
not available | nem elérhető | nicht verfügbar
Bin | Kuka | Papierkorb
Name | Név | Name
Date | Dátum | Datum
Pixels | Képpont | Pixel
Size | Méret | Größe
Type | Típus | Typ
Folder | Mappa | Ordner
Open | Megnyitás | Öffnen
Large preview (F3) | Nagy előnézet (F3) | Große Vorschau (F3)
Into the bin: {} selected (Del) || Into the bin: {} selected (Del) | A Kukába: {} kijelölt (Del) || A Kukába: {} kijelölt (Del) | In den Papierkorb: {} ausgewählt (Entf) || In den Papierkorb: {} ausgewählt (Entf)
Into the bin (Del) | A Kukába (Del) | In den Papierkorb (Entf)
New folder… (F7) | Új mappa… (F7) | Neuer Ordner… (F7)
Selection | Kijelölés | Auswahl
All (Ctrl+A) | Mind (Ctrl+A) | Alle (Strg+A)
None (Esc) | Semmi (Esc) | Keine (Esc)
The other ones (*) | Megfordítás (*) | Umkehren (*)
The previous selection (Ctrl+Shift+Z) | Az előző vissza (Ctrl+Shift+Z) | Die vorige Auswahl (Strg+Umschalt+Z)
By pattern… (+) | Minta szerint… (+) | Nach Muster… (+)
Deselect by pattern… (-) | Levétel minta szerint… (-) | Nach Muster abwählen… (-)
Show in the file manager | Megnyitás a fájlkezelőben | Im Dateimanager zeigen
Names below the pictures | Nevek a képek alatt | Namen unter den Bildern
File size and dimensions on the pictures | Fájlméret és felbontás a képeken | Dateigröße und Abmessungen auf den Bildern
In small letters in the corners, beside the kind of the file | Kis betűkkel a sarkokban, a fájl típusa mellett | Klein in den Ecken, neben der Art der Datei
A picture | Kép | Ein Bild
Not again! | Már megint?! | Nicht schon wieder!
A video | Videó | Ein Video
Resolution below the name | Felbontás a név alatt | Auflösung unter dem Namen
In the grid. Among similar pictures “Best” and “98 %” stay there without it, too. | A rácsban. A hasonló képeknél a „Legjobb” és a „98 %” enélkül is ott marad. | Im Raster. Bei ähnlichen Bildern bleiben „Bestes“ und „98 %“ auch ohne sie stehen.
Width of folder tree and sidebar | A mappafa és az oldalsáv szélessége | Breite von Ordnerbaum und Seitenleiste
Drag their edge with the mouse; the width is remembered. A double click on the edge brings back the usual one. | A szélüket az egérrel húzhatod, a szélességet megjegyzi. Dupla kattintás a szélükön: vissza az eredetire. | Ziehen Sie den Rand mit der Maus; die Breite wird gemerkt. Ein Doppelklick auf den Rand stellt die übliche wieder her.
Usual widths | Eredeti szélesség | Übliche Breiten
Usual widths of the sidebars | Az oldalsávok eredeti szélessége | Übliche Breiten der Seitenleisten
Drag: wider or narrower. Double click: the usual width | Húzás: szélesebb vagy keskenyebb. Dupla kattintás: eredeti szélesség | Ziehen: breiter oder schmaler. Doppelklick: übliche Breite
More EXIF data | További EXIF-adatok | Weitere EXIF-Daten
Fewer EXIF data | Kevesebb EXIF-adat | Weniger EXIF-Daten
All data of the camera… | A fényképező összes adata… | Alle Daten der Kamera…
Copy all | Összes másolása | Alles kopieren
Properties | Tulajdonságok | Eigenschaften
Details | Részletek | Details
Exposure | Expozíció | Belichtung
Latitude | Szélesség | Breitengrad
Longitude | Hosszúság | Längengrad
Load map | Térkép betöltése | Karte laden
Loading map… | Térkép betöltése… | Karte wird geladen…
No connection to the map server | Nincs kapcsolat a térképkiszolgálóval | Keine Verbindung zum Kartenserver
From OpenStreetMap: its server sees which place you look at | Az OpenStreetMapről: a kiszolgálója látja, melyik helyet nézed | Von OpenStreetMap: Dessen Server sieht, welchen Ort Sie ansehen
Remove the location… | Hely törlése… | Ort entfernen…
Remove all data… | Minden adat törlése… | Alle Daten entfernen…
Read again (Ctrl+R) | Frissítés (Ctrl+R) | Neu einlesen (Strg+R)
Select all pictures (Ctrl+A); once more: none | Minden kép kijelölése (Ctrl+A); újra: egyik sem | Alle Bilder auswählen (Strg+A); noch einmal: keines
Colour profile | Színprofil | Farbprofil
Undo (Ctrl+Z) | Visszavonás (Ctrl+Z) | Rückgängig (Strg+Z)
New folder inside… | Új mappa ebben… | Neuer Ordner darin…
Read again | Újraolvasás | Neu einlesen
Back (Alt+Left) | Vissza (Alt+Balra) | Zurück (Alt+Links)
Forward (Alt+Right) | Előre (Alt+Jobbra) | Vorwärts (Alt+Rechts)
One folder up (Backspace) | Egy mappával feljebb (Backspace) | Ein Ordner nach oben (Rücktaste)
Type the path (Ctrl+L) | Útvonal beírása (Ctrl+L) | Pfad eingeben (Strg+L)
Light colours | Világos színek | Helle Farben
Dark colours | Sötét színek | Dunkle Farben
Browse | Böngészés | Ansehen
Click a picture to see its details here. | Kattints egy képre, itt látod az adatait. | Klicken Sie auf ein Bild, hier stehen dann seine Daten.
Copying | Másolás | Kopieren
Moving | Áthelyezés | Verschieben
Into the bin | A Kukába | In den Papierkorb
Undoing | Visszavonás | Rückgängig machen
Loading {} / {} | Betöltés {} / {} | Laden {} / {}
Order | Rendezés | Sortierung
Reversed | Fordítva | Umgekehrt
Whole pictures in the grid | Egész kép a rácsban | Ganze Bilder im Raster
Preview | Előnézet | Vorschau
File | Fájl | Datei
{} into the bin | {} a Kukába | {} in den Papierkorb
Copy to: {} | Másolás ide: {} | Kopieren nach: {}
Copy {} into a new folder | {} másolása új mappába | {} in einen neuen Ordner kopieren
Move {} into a new folder | {} áthelyezése új mappába | {} in einen neuen Ordner verschieben
Copy {} to: {} | {} másolása ide: {} | {} kopieren nach: {}
Move {} to: {} | {} áthelyezése ide: {} | {} verschieben nach: {}
Undo | Visszavonás | Rückgängig
{n} selected ({}) || {n} selected ({}) | {n} kijelölve ({}) || {n} kijelölve ({}) | {n} ausgewählt ({}) || {n} ausgewählt ({})
Copy to a folder: {} | Másolás mappába: {} | In einen Ordner kopieren: {}
Move to a folder: {} | Áthelyezés mappába: {} | In einen Ordner verschieben: {}
Favourite folder {} is not set. Set it in the settings. | A(z) {}. kedvenc mappa nincs beállítva. Beállíthatod a Beállításokban. | Lieblingsordner {} ist nicht festgelegt. Sie können ihn in den Einstellungen festlegen.
{} is favourite folder {} now | {} mostantól kedvenc mappa, a száma: {} | {} ist jetzt Lieblingsordner {}
All ten favourite folders are taken. Change one in the settings. | Mind a tíz kedvenc mappa foglalt. A Beállításokban lecserélhetsz egyet. | Alle zehn Lieblingsordner sind belegt. In den Einstellungen können Sie einen ändern.
Choose the program for editing first. | Előbb válaszd ki, melyik programmal szerkesztesz. | Wählen Sie zuerst das Programm zum Bearbeiten.
{n} file on the clipboard || {n} files on the clipboard | {n} fájl a vágólapon || {n} fájl a vágólapon | {n} Datei in der Zwischenablage || {n} Dateien in der Zwischenablage
{n} path on the clipboard || {n} paths on the clipboard | {n} útvonal a vágólapon || {n} útvonal a vágólapon | {n} Pfad in der Zwischenablage || {n} Pfade in der Zwischenablage
There are no files on the clipboard | Nincs fájl a vágólapon | In der Zwischenablage sind keine Dateien
Delete {n} file for good? || Delete {n} files for good? | Végleg törlöd ezt a(z) {n} fájlt? || Végleg törlöd ezt a(z) {n} fájlt? | {n} Datei endgültig löschen? || {n} Dateien endgültig löschen?
It does not go into the bin and cannot be undone. | Nem kerül a Kukába, és nem vonható vissza. | Das geht nicht in den Papierkorb und kann nicht rückgängig gemacht werden.
Delete for good | Végleges törlés | Endgültig löschen
{n} deleted for good || {n} deleted for good | {n} fájl véglegesen törölve || {n} fájl véglegesen törölve | {n} Datei endgültig gelöscht || {n} Dateien endgültig gelöscht
Rename the folder | Mappa átnevezése | Ordner umbenennen
Rename… | Átnevezés… | Umbenennen…
Rename… (F2) | Átnevezés… (F2) | Umbenennen… (F2)
Edit in another program (F4) | Szerkesztés másik programban (F4) | In anderem Programm bearbeiten (F4)
Open with | Megnyitás ezzel | Öffnen mit
A text file as for photo-describe --prompt. Empty: the usual one. | Szövegfájl, mint a photo-describe --prompt kapcsolójánál. Üresen: a szokásos. | Eine Textdatei wie bei photo-describe --prompt. Leer: die übliche.
AI in the internet | AI az interneten | KI im Internet
Address of a server | Kiszolgáló címe | Adresse eines Servers
Address of the map | A térkép címe | Adresse der Karte
Also a server in my own network | Kiszolgáló a saját hálózaton is | Auch ein Server in meinem Netzwerk
Also for Dolphin | A Dolphinnak is | Auch für Dolphin
Also for digiKam, while it is closed | A digiKamnak is, amíg be van zárva | Auch für digiKam, solange es geschlossen ist
A plugin is a program like any other: switch on only those from people you trust. What they can do then stands in the menu of a picture. | A bővítmény ugyanolyan program, mint bármelyik másik: csak olyat kapcsolj be, amelyiknek a készítőjében megbízol. Amit tud, az utána a kép menüjében lesz. | Eine Erweiterung ist ein Programm wie jedes andere: Schalten Sie nur solche ein, deren Herausgeber Sie vertrauen. Was sie können, steht danach im Menü eines Bildes.
Another server for it. Look at its terms of use first. Empty: the one of OpenStreetMap. | Másik kiszolgáló hozzá. Előbb nézd meg a felhasználási feltételeit. Üresen: az OpenStreetMapé. | Ein anderer Server dafür. Bitte vorher dessen Nutzungsbedingungen ansehen. Leer: der von OpenStreetMap.
As for photo-describe --system. Empty: none. | Mint a photo-describe --system kapcsolójánál. Üresen: nincs. | Wie bei photo-describe --system. Leer: keiner.
Around the picture | A kép körül | Um das Bild
Collect pictures for the search | Képek gyűjtése a kereséshez | Bilder für die Suche sammeln
Database of photo-describe | A photo-describe adatbázisa | Datenbank von photo-describe
Edit in another program (F4, Ctrl+E) | Szerkesztés másik programban (F4, Ctrl+E) | In anderem Programm bearbeiten (F4, Strg+E)
Plugins of others | Mások bővítményei | Erweiterungen anderer
Folder of the index | Az index mappája | Ordner des Index
Go on with the next folder | Folytatás a következő mappával | Mit dem nächsten Ordner weitermachen
In the menu of the system | A rendszer menüjében | Im Menü des Systems
Names of places | Helynevek | Ortsnamen
Own question | Saját kérdés | Eigene Frage
Own system prompt | Saját rendszerprompt | Eigener System-Prompt
Pictures open with | Ezzel nyílnak a képek | Bilder öffnen mit
Protected folders | Védett mappák | Geschützte Ordner
Service | Szolgáltatás | Dienst
State | Állapot | Stand
Tags and descriptions; your own ones stay. | Címkék és leírások; a sajátjaid megmaradnak. | Schlagwörter und Beschreibungen; Ihre eigenen bleiben.
Tags below AI/; your own ones stay. | Címkék az AI/ alatt; a sajátjaid megmaradnak. | Schlagwörter unter AI/; Ihre eigenen bleiben.
The pictures go there. | A képek oda mennek. | Die Bilder gehen dorthin.
The program runs from any folder without installing. This only adds it to the Start menu and to the menu of folders, for your user only and without administrator rights. | A program bármelyik mappából fut, telepítés nélkül. Ez csak a Start menübe és a mappák menüjébe teszi be, csak a te felhasználódnak, rendszergazdai jog nélkül. | Das Programm läuft ohne Installation aus jedem Ordner. Hier kommt es nur in das Startmenü und in das Menü von Ordnern, nur für Ihren Benutzer und ohne Administratorrechte.
The program runs from any folder without installing. This only adds it to the start menu and, for folders, to the programs that can open them. | A program bármelyik mappából fut, telepítés nélkül. Ez csak az indítómenübe teszi be, a mappáknál pedig azok közé a programok közé, amelyek megnyithatják őket. | Das Programm läuft ohne Installation aus jedem Ordner. Hier kommt es nur in das Startmenü und bei Ordnern zu den Programmen, die sie öffnen können.
Their folder | A mappájuk | Ihr Ordner
What I type about pictures, and where they went | Amit a képekről beírok, és hogy hová kerültek | Was ich über Bilder eintrage, und wohin sie gekommen sind
With a double click or Enter. Empty: ExoImageViewer, or the large preview where it is missing. | Dupla kattintásra vagy Enterre. Üresen: ExoImageViewer, vagy ha az nincs meg, a nagy előnézet. | Mit Doppelklick oder Enter. Leer: ExoImageViewer, oder die große Vorschau, wenn er fehlt.
With streets and houses, from the internet. The server sees which part of the map you look at, but nothing about your pictures. | Utcákkal és házakkal, az internetről. A kiszolgáló látja, a térkép melyik részét nézed, de a képeidről semmit. | Mit Straßen und Häusern, aus dem Internet. Der Server sieht, welchen Teil der Karte Sie ansehen, aber nichts über Ihre Bilder.
Write into the database, too | Írás az adatbázisba is | Auch in die Datenbank schreiben
Another program… | Másik program… | Anderes Programm…
Set up plugins… | Bővítmények beállítása… | Erweiterungen einrichten…
{n} new picture beside the original || {n} new pictures beside the originals | {n} új kép az eredeti mellett || {n} új kép az eredetiek mellett | {n} neues Bild neben dem Original || {n} neue Bilder neben den Originalen
Done: {} | Kész: {} | Fertig: {}
The text is on the clipboard | A szöveg a vágólapon van | Der Text ist in der Zwischenablage
Copy the text | Szöveg másolása | Text kopieren
A plugin is at work | Egy bővítmény dolgozik | Eine Erweiterung arbeitet
Calendar | Naptár | Kalender
Map | Térkép | Karte
Mon | H | Mo
Tue | K | Di
Wed | Sze | Mi
Thu | Cs | Do
Fri | P | Fr
Sat | Szo | Sa
Sun | V | So
Earlier | Korábbi | Früher
Later | Későbbi | Später
Month | Hónap | Monat
Year | Év | Jahr
Without a day: {} | Dátum nélkül: {} | Ohne Datum: {}
Show these pictures | Képek mutatása | Bilder zeigen
Nearer | Közelebb | Näher
Farther | Távolabb | Weiter weg
Click a bubble to see its pictures. | Kattints egy buborékra, és itt látod a képeit. | Klicken Sie auf eine Blase, um ihre Bilder zu sehen.
OpenStreetMap (internet) | OpenStreetMap (internet) | OpenStreetMap (Internet)
The server sees which part of the map you look at, but nothing about your pictures. | A kiszolgáló látja, a térkép melyik részét nézed, de a képeidről semmit. | Der Server sieht, welchen Teil der Karte Sie ansehen, aber nichts über Ihre Bilder.
This simple map needs no internet. | Ehhez az egyszerű térképhez nem kell internet. | Diese einfache Karte braucht kein Internet.
Without a place: {} | Hely nélkül: {} | Ohne Ort: {}
There are no pictures in the index yet. Which folders it looks through: Settings → Index. | Az indexben még nincs kép. Hogy melyik mappákat nézi át: Beállítások → Index. | Im Index sind noch keine Bilder. Welche Ordner er durchsieht: Einstellungen → Index.
None of the pictures knows where it was taken. | Egyik képben sincs benne, hogy hol készült. | In keinem der Bilder steht, wo es aufgenommen wurde.
The map from the internet did not come: {} | Az internetes térkép nem jött meg: {} | Die Karte aus dem Internet kam nicht: {}
{n} picture, {} || {n} pictures, {} | {n} kép, {} || {n} kép, {} | {n} Bild, {} || {n} Bilder, {}
{n} picture, {} to {} || {n} pictures, {} to {} | {n} kép, {} és {} között || {n} kép, {} és {} között | {n} Bild, {} bis {} || {n} Bilder, {} bis {}
Open {n} picture in {}? || Open {n} pictures in {}? | {n} kép megnyitása ebben: {}? || {n} kép megnyitása ebben: {}? | {n} Bild in {} öffnen? || {n} Bilder in {} öffnen?
Copy to a folder… (F5) | Másolás mappába… (F5) | In einen Ordner kopieren… (F5)
Move to a folder… (F6) | Áthelyezés mappába… (F6) | In einen Ordner verschieben… (F6)
Move to a folder… | Áthelyezés mappába… | In einen Ordner verschieben…
Clipboard | Vágólap | Zwischenablage
Copy the files (Ctrl+C) | Fájlok másolása (Ctrl+C) | Dateien kopieren (Strg+C)
Cut the files (Ctrl+X) | Fájlok kivágása (Ctrl+X) | Dateien ausschneiden (Strg+X)
Copy the paths (Ctrl+Shift+C) | Útvonalak másolása (Ctrl+Shift+C) | Pfade kopieren (Strg+Umschalt+C)
Paste into this folder (Ctrl+V) | Beillesztés ebbe a mappába (Ctrl+V) | In diesen Ordner einfügen (Strg+V)
Make it a favourite folder | Legyen kedvenc mappa | Zum Lieblingsordner machen
Choose a folder… | Mappa választása… | Ordner wählen…
New folder… | Új mappa… | Neuer Ordner…
The favourite folders and the ones used last will be here. | Itt lesznek a kedvenc és a legutóbb használt mappák. | Hier stehen dann die Lieblingsordner und die zuletzt benutzten.
Journal | Napló | Protokoll
Nothing has been done yet. | Még nem történt semmi. | Es ist noch nichts geschehen.
Undo the last one | Az utolsó visszavonása | Das letzte rückgängig machen
Close | Bezárás | Schließen
Deleting | Törlés | Löschen
Pictures (Ctrl+F1) | Képek (Ctrl+F1) | Bilder (Strg+F1)
List (Ctrl+F2) | Lista (Ctrl+F2) | Liste (Strg+F2)
Folder tree (F9) | Mappafa (F9) | Ordnerbaum (F9)
Sidebar (Alt+Enter) | Oldalsáv (Alt+Enter) | Seitenleiste (Alt+Enter)
Settings | Beállítások | Einstellungen
Settings (Ctrl+,) | Beállítások (Ctrl+,) | Einstellungen (Strg+,)
Settings… (Ctrl+,) | Beállítások… (Ctrl+,) | Einstellungen… (Strg+,)
Size of the small pictures (Ctrl + wheel) | A kis képek mérete (Ctrl + görgő) | Größe der kleinen Bilder (Strg + Mausrad)
File size | Fájlméret | Dateigröße
Changed | Módosítva | Geändert
Format | Formátum | Format
Choose from the disk | Tallózás | Durchsuchen
Program | Program | Programm
System language | A rendszer nyelve | Systemsprache
Pictures dragged onto a folder | A mappára húzott képek | Auf einen Ordner gezogene Bilder
are moved, with Ctrl copied | áthelyeződnek, Ctrl-lal másolódnak | werden verschoben, mit Strg kopiert
are copied, with Shift moved | másolódnak, Shifttel áthelyeződnek | werden kopiert, mit Umschalt verschoben
How the pictures lie | A képek elrendezése | Anordnung der Bilder
Grid: cards of one size | Rács: egyforma kártyák | Raster: gleich große Karten
Masonry: columns, whole pictures | Masonry: oszlopok, egész képek | Masonry: Spalten, ganze Bilder
Filled rows: whole pictures | Kitöltött sorok, egész képek | Gefüllte Reihen, ganze Bilder
Icon of the program | A program ikonja | Symbol des Programms
Cards | Kártyák | Karten
Folder with a photo | Mappa fotóval | Ordner mit Foto
Pile of photos | Fotókupac | Fotostapel
Cards in a frame | Kártyák keretben | Karten im Rahmen
Folder tree and pictures | Mappafa és képek | Ordnerbaum und Bilder
{n} reject into the bin || {n} rejects into the bin | {n} selejt a Kukába || {n} selejt a Kukába | {n} aussortiertes in den Papierkorb || {n} aussortierte in den Papierkorb
Back to the pictures (Esc) | Vissza a képekhez (Esc) | Zurück zu den Bildern (Esc)
Done, there are no more pictures in this folder. | Kész, ebben a mappában nincs több kép. | Fertig, in diesem Ordner sind keine Bilder mehr.
Video: Enter plays it. | Videó: az Enter lejátssza. | Video: Enter spielt es ab.
Reject | Selejt | Aussortiert
Move to: {} (with Ctrl: copy) | Áthelyezés ide: {} (Ctrl-lal: másolás) | Verschieben nach: {} (mit Strg: kopieren)
Again: {} | Ismét: {} | Nochmal: {}
Space | Szóköz | Leertaste
Stays | Marad | Bleibt
The picture stays, the next one comes | A kép marad, jön a következő | Das Bild bleibt, das nächste kommt
Only marks it; all rejects go into the bin together at the end | Csak megjelöli; a végén egyszerre mehet az összes selejt a Kukába | Markiert es nur; am Ende kommen alle zusammen in den Papierkorb
Into the bin at once | Azonnal a Kukába | Sofort in den Papierkorb
Favourite folder… | Kedvenc mappa… | Lieblingsordner…
Choose a folder that gets the next number | Válassz mappát, ez kapja a következő számot | Wählen Sie einen Ordner, er bekommt die nächste Nummer
Quick sorting (Ctrl+F3) | Gyors válogatás (Ctrl+F3) | Schnell sortieren (Strg+F3)
Mark as reject, or not | Selejt jelölés be / ki | Als aussortiert markieren, oder nicht
Rejects of this folder into the bin ({}) | A mappa selejtjei a Kukába ({}) | Aussortierte dieses Ordners in den Papierkorb ({})
This was the last picture | Ez volt az utolsó kép | Das war das letzte Bild
No picture has been sent to a folder yet | Még nem küldtél képet mappába | Es wurde noch kein Bild in einen Ordner geschickt
Show the folder tree | Mappafa mutatása | Ordnerbaum zeigen
Show the sidebar | Oldalsáv mutatása | Seitenleiste zeigen
Favourite folders: Ctrl+number copies the pictures there, Alt+number moves them. F5 and F6 offer them, too. | Kedvenc mappák: a Ctrl+szám odamásolja a képeket, az Alt+szám áthelyezi. Az F5 és az F6 is felkínálja őket. | Lieblingsordner: Strg+Zahl kopiert die Bilder dorthin, Alt+Zahl verschiebt sie. F5 und F6 bieten sie auch an.
Videos open in the player of the system. | A videókat a rendszer lejátszója nyitja. | Videos öffnet der Player des Systems.
"""


def quoted(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def main():
    known = {}
    for line in TEXTS.strip().splitlines():
        english, *others = re.split(r" \| ", line)
        known[tuple(english.split(" || "))] = [o.split(" || ") for o in others]
    used = set()
    for file in sorted((BASE / "ui").glob("*.slint")):
        for found in re.finditer(r'@tr\(\s*"((?:[^"\\]|\\.)*)"(?:\s*\|\s*"((?:[^"\\]|\\.)*)")?', file.read_text("utf8")):
            used.add(tuple(part for part in found.groups() if part is not None))
    for index, language in enumerate(("hu", "de")):
        out = ['msgid ""', 'msgstr ""', '"Content-Type: text/plain; charset=UTF-8\\n"', f'"Language: {language}\\n"',
               '"Plural-Forms: nplurals=2; plural=(n != 1);\\n"', ""]
        for english, others in known.items():
            out.append("msgid " + quoted(english[0]))
            if len(english) == 2:
                out.append("msgid_plural " + quoted(english[1]))
                out += [f"msgstr[{n}] {quoted(form)}" for n, form in enumerate(others[index])]
            else:
                out.append("msgstr " + quoted(others[index][0]))
            out.append("")
        target = BASE / "lang" / language / "LC_MESSAGES" / "exoimagebrowser.po"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text("\n".join(out), "utf8", newline="\n")
    missing, extra = sorted(used - set(known)), sorted(set(known) - used)
    print("missing:", missing, "\nnot used:", extra)
    return 1 if missing else 0


sys.exit(main())
