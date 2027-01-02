# ExoImageBrowser: használati útmutató

Nyelvek: [English](en.md) · Magyar · [Deutsch](de.md)

Az ExoImageBrowser a fényképeid átnézésére, válogatására és rendezésére való, Linuxon, Windowson és macOS-en. Magában is működik, vagy együtt az [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer) képnézegetővel.

![A főablak: mappafa, képek, oldalsáv](pictures/main-hu.webp)

**Tartalom:** [Első lépések](#első-lépések) · [Az ablak](#az-ablak) · [Billentyűk és egér](#billentyűk-és-egér) · [Képek áthelyezése húzással](#képek-áthelyezése-húzással) · [Két mappa egymás mellett](#két-mappa-egymás-mellett) · [Gyors válogatás](#gyors-válogatás) · [Keresés és szűrők](#keresés-és-szűrők) · [Hasonló képek és összehasonlítás](#hasonló-képek-és-összehasonlítás) · [Naptár](#naptár) · [Térkép](#térkép) · [Cím, címkék, idő, hely](#cím-címkék-idő-hely) · [Kisebb fájlok, extra adatok nélkül](#kisebb-fájlok-extra-adatok-nélkül) · [AI-leírás](#ai-leírás) · [Titkosított képek](#titkosított-képek) · [Bővítmények](#bővítmények) · [Megjelenés](#megjelenés) · [A beállítások, oldalanként](#a-beállítások-oldalanként) · [Parancssor](#parancssor) · [Hol vannak a beállítások?](#hol-vannak-a-beállítások)

## Első lépések

A program nem igényel telepítést: csomagold ki, és indítsd el. Bal oldalon van a **mappafa**, középen a képek, jobb oldalon az oldalsáv a kép adataival. Egy mappára kattintva annak a képei jelennek meg; a nyíl vagy a dupla kattintás kinyitja a mappát.

Ha a rendszer menüjében is ott legyen: **Beállítások → Általános → Integrálás a rendszerbe**. Linuxon a mappák „Megnyitás ezzel” listájába is bekerül, Windowson a mappák menüjébe. Ugyanez a gomb ki is veszi. Az AppImage helyére ugyanabba a mappába tett újabb változatot a bejegyzés követi.

**Magától semmit nem töröl.** Amit törölsz, a Kukába kerül, és a **Ctrl+Z** az utolsó 50 műveletet visszavonja. A fontos képekről ettől még legyen mentésed.

## Az ablak

- **Fent:** vissza, előre, egy mappával feljebb; az útvonal (egy részére kattintva odaugrik, a ceruzával vagy a **Ctrl+L**-lel beírhatod); a keresőmező; az almappák képei is; csak a jelöltek; a rendezés; képek vagy lista; világos vagy sötét; a menü.
- **A bal szélen:** böngészés, **gyors válogatás**, **két panel**, **hasonló képek**, **naptár**, **térkép**; alul a **napló** és a beállítások.
- **A mappafa** a meghajtóiddal, mellette a **Szűrők** fül. Jobb kattintás egy mappán: új mappa benne, átnevezés, kedvenc mappa, felvétel az indexbe, vagy ez legyen a fa gyökere. Az **F9** elrejti a fát.
- **Középen** a képek. Egy RAW fájl és a JPEG párja egy csempe. A videóknak kis képük és hosszuk van; ha az egér megáll rajtuk, gyorsított képsorként végigmennek: másodpercenként három képpel, legfeljebb tíz másodperc alatt, aztán elölről (ehhez ffmpeg kell).
- **Az oldalsáv** (**Alt+Enter**) úgy épül fel, mint az ExoImageViewer tulajdonságai: előnézet, hisztogram, aztán egy-egy kártya a fényképezőnek (rekesz, záridő, ISO, gyújtótávolság), a fájlnak, a leírásnak a csillagokkal és a címkékkel, az **AI-leírásnak** és a helynek. A **Részletek** mindezt soronként mutatja, csoportokban: fájl, fényképező, expozíció, leírás (cím és leírás minden nyelven, amit a Dolphin a fájl mellé tett, szerző, copyright, program) és helyadat; a **További EXIF-adatok** az összes többi értéket is kinyitja, a szabvány angol neveivel. Dupla kattintás egy értéken: a vágólapra másolja, az **Összes másolása** mindent. Egy kis szóra (címke, kategória, minőség, hely, sorozat …) kattintva megkeresi az összes ilyen képet. A helyet öt szolgáltatás térképén nyithatod meg a böngésződben, a **Térkép betöltése** pedig egy kis térképen mutatja: mindkettő csak kattintásra. Egy kártya a címére kattintva becsukható.
- **Szélesség:** a mappafa és az oldalsáv szélét az egérrel húzhatod, a szélességet megjegyzi. Dupla kattintás a szélen visszaállítja az eredetit, a menü (⋮) vagy a **Beállítások → Nézet** pedig egyszerre mindkettőt.
- **A képek sarkaiban** balra fent a fájlméret, jobbra fent a típus áll, előtte kis jel mutatja, hogy kép vagy videó. Jobbra lent a felbontás, balra lent a videók hossza. Kis képen az marad ki, ami már nem fér el; a fájlméret marad ott a legtovább. A **Beállítások → Nézet** oldalon beállíthatod, hogy a képeken csak a típus maradjon, és külön azt is, hogy a név alatt ne legyen ott a felbontás.
- **Az AI-leírás** részben minden ott van, amit a modell a képről írt, akár itt, akár a photo-describe scripttel: cím, leírás és címkék, a második nyelven is, kategóriák, fajta, az emberek száma, a minőség a látott hibákkal, a hely (jelezve, ha csak becsült), figyelmeztetés személyes adatra, a sorozat és a hasonló képek a legjobbal, és a képen olvasható szöveg. Mindig az az első, ami a képfájlban van; a photo-describe adatbázisa csak azt pótolja, ami onnan hiányzik. A **Beállítások → Index** lapon az adatbázis az oldalsávhoz kikapcsolható. Ha a modell még nem látta a képet, azt is kiírja. Ha egy AI-bővítmény be van kapcsolva, itt van a **Leírás AI-val** vagy az **Újra AI-val** gomb is. Csak erre az egy képre szól, és rögtön indul a legutóbb használt modellel; az ablak csak akkor nyílik meg, ha modellt kell választanod, vagy ha a kép az internetre menne.
- **Ikon az óra mellett:** a **Beállítások → Általános** oldalon kapcsolható be. Nélküle a program az ablakával együtt kilép. Ha be van kapcsolva és bezárod az ablakot, a program ott marad, és az index tovább készül. Kattintásra, vagy ha még egyszer elindítod a programot, az ablak visszajön; a menüjében a kedvenc mappáid is ott vannak, a **Kilépés** pedig bezárja a programot (a **Ctrl+Q** is). Egyszínű, és a panelhez igazodva világos vagy sötét. **Ennek az ikonnak a színe** listában kézzel is választhatsz világosat vagy sötétet, minden más beállítástól függetlenül, vagy a színeset. Az ikonnal mindig csak egy példány fut; nélküle a **Csak egy példány** kapcsolóval választhatod ezt. Ha az asztalon nincs hely ilyen ikonnak, a program az ablakával együtt bezárul.
- **Lent:** hány kép van kijelölve, melyik kép van az egér alatt, hol tart a háttérben futó munka, és mekkorák a kis képek.

Dupla kattintásra a kép az ExoImageViewerben nyílik meg, ha megvan, különben a nagy előnézetben; a **Beállítások → Programok** oldalon mást is megadhatsz. A kép menüjében a **Megnyitás ezzel** és a **Szerkesztés** a gépeden lévő programokat sorolja fel, a végén a **Másik program…** ponttal. Tíznél több képnél előbb rákérdez. A nézőből a **Ctrl+Shift+B** visszavisz hozzá.

![Egy kép menüje a gép programjaival](pictures/open-with-hu.webp)

## Billentyűk és egér

| Billentyű | Mit csinál |
|---|---|
| **nyilak**, **PageUp**, **PageDown**, **Home**, **End** | lépés a képek között; **Shift**-tel kijelöl |
| **Enter**, dupla kattintás | megnyitás a képnézőben |
| **F3** | nagy előnézet |
| **Szóköz**, **Insert** | kijelölés be / ki; az Insert tovább is lép |
| **Ctrl+A**, **Esc**, **\*** | mind, semmi, a kijelölés megfordítása |
| **+**, **-** | kijelölés, illetve levétel minta szerint (`*.png IMG_21*`) |
| **Ctrl+C**, **Ctrl+X**, **Ctrl+V** | fájlok másolása, kivágása, beillesztése |
| **F5**, **F6** | másolás, áthelyezés mappába; két panelnél a másikba |
| **Ctrl+1 … Ctrl+0**, **Alt+1 … Alt+0** | másolás, áthelyezés egy kedvenc mappába |
| **Delete**, **Shift+Delete** | a Kukába; végleges törlés (előbb rákérdez) |
| **Ctrl+Z**, **Ctrl+Shift+Z** | visszavonás; az előző kijelölés vissza |
| **F2** | átnevezés; több képnél mintával |
| **F7** | új mappa |
| **Q**, **Shift+Q** | jelölés be / ki; csak a jelöltek |
| **Ctrl+F** | keresés |
| **Ctrl+I** | cím, címkék, idő, hely, szerző |
| **Ctrl+F3** | gyors válogatás |
| **Ctrl+F4**, **Tab** | két panel; váltás köztük |
| **Ctrl+F5**, **Ctrl+F6** | hasonló képek; hasonlók ehhez |
| **Ctrl+B** | a hasonló képek közt: ez a legjobb a csoportban |
| **F1** | névjegy: verzió, GitHub oldal, útmutató, van-e újabb verzió, és egy pingvin, aki rendet rak |
| **F8** | összehasonlítás |
| **F4** vagy **Ctrl+E** | szerkesztés másik programban |
| **Ctrl+F1**, **Ctrl+F2** | képek, lista |
| **F9**, **Alt+Enter** | mappafa, oldalsáv |
| **F11** | teljes képernyő |
| **Backspace**, **Alt+Balra**, **Alt+Jobbra** | egy mappával feljebb, vissza, előre |
| **Ctrl+L** | útvonal beírása |
| **Ctrl+R** | újraolvasás |
| **Ctrl+,** | beállítások |
| **Shift+F10** | menü |
| **Ctrl+Q** | kilépés |

![A névjegy: a pingvin rendet rakott](pictures/about-hu.webp)

Az egér: kattintás kijelöl, **Ctrl** és **Shift** a szokásos módon bővít. A **jobb gombbal végighúzva** a képeken mindet kijelölöd, amit érintesz; üres helyről a bal gombbal keretet húzhatsz. Rövid jobb kattintás egy képen kijelöli vagy leveszi, hosszan nyomva menüt nyit. Üres helyen a jobb kattintás a mappa és a program menüje (beillesztés, új mappa, beállítások), ugyanez van a jobb felső **⋯** gomb alatt. Ha az egér egy **videón** vagy mozgó képen megáll, a csempén lejátszódik, hang nélkül; ha egy ikonon, megjelenik mellette, mi az. **Ctrl** + görgő a képek méretét állítja.

## Képek áthelyezése húzással

![Egy mappa húzása a fában](pictures/drag-hu.webp)

Képeket és egész mappákat a fára, az útvonalra, egy mappacsempére, a Kukára vagy az „Új mappa” sorra húzhatsz, más programokból és más programokba is. Alapból áthelyez, **Ctrl**-lal másol; ez a **Beállítások → Általános** oldalon megfordítható.

Húzás közben a fában borostyánszínű keret és az „innen” felirat jelzi, honnan indult, a cél alatt pedig megnyílik a helye. Ha egy csukott mappa fölött megállsz, az kinyílik.

**Ha meggondolod magad:** nyomj **Esc**-et, vagy engedd el ott, ahonnan elvitted. Egy mappát a képek fölött is elengedhetsz. Ilyenkor nem történik semmi, és a közben kinyílt mappák visszacsukódnak.

Másik lemezre másolva a program ellenőrzi a másolatot, mielőtt az eredeti törlődne. Ha már van ott ilyen nevű fájl, a két képet egymás mellett mutatja, és megkérdezi, mi legyen.

## Két mappa egymás mellett

![Két panel](pictures/panes-hu.webp)

A **Ctrl+F4** egy második mappát mutat az első mellett. A **Tab** átlép a másik oldalra, az **F5** odamásol, az **F6** áthelyez, és húzni is lehet egyikből a másikba.

**A napló** balra lent az utolsó 50 műveletet őrzi: mit helyeztél át, másoltál, neveztél át, töröltél, vagy írtál képekbe. A **Ctrl+Z** az utolsót visszavonja, akkor is, ha közben bezártad a programot.

**A jelölés** (**Q**) a képpel marad, áthelyezéskor is. Akkor jó, ha több napon át válogatsz össze valamit: a **Shift+Q** csak a jelölteket mutatja.

## Gyors válogatás

![Gyors válogatás](pictures/sort-hu.webp)

**Ctrl+F3**: egy kép látszik nagyban, és egy gombnyomás elküldi a helyére.

- **1 … 0**: áthelyezés a megfelelő kedvenc mappába, **Ctrl**-lal másolás. Kedvenc mappa a fában jobb kattintással lesz („Legyen kedvenc mappa”), vagy a **Beállítások → Kedvenc mappák** oldalon.
- **R**: ugyanoda, ahová az előző ment.
- **Szóköz**: marad, jön a következő.
- **X**: selejt. Csak megjelöli; a végén egyszerre küldheted az összeset a Kukába.
- **Delete**: azonnal a Kukába.

## Keresés és szűrők

![Keresés a szűrőkkel](pictures/search-hu.webp)

A **Ctrl+F** abban a mappában és az almappáiban keres, ahol állsz, vagy az **Itt** gombra kattintva **Mindenhol**. A fájlneveket bármelyik mappában megtalálja. Ha nincs pontos találat, az egy-két betűvel elütött szavakat is megérti.

Többre is képes ott, ahol a mappa az **indexben** van: címre, leírásra, címkére, dátumra, helyre, fényképezőre, csillagra. Az index a háttérben készül, alapból a Képek mappádról. Másik mappát a fában jobb kattintással vehetsz fel („Felvétel az indexbe”).

| Beírod | Ezt találja |
|---|---|
| `kutya tengerpart` | mindkét szó szerepel |
| `"hűvös reggel"` | pontosan így |
| `-macska` | ez ne legyen benne |
| `év:2024`, `év:2020-2024` | akkor készült |
| `címke:kutya+tenger` | mindkét címke rajta van |
| `hely:"Lake Balaton"` | ott készült |
| `csillag:4+` | legalább 4 csillag |
| `térkép:46.8,17.9,47,18.2` | ezen a területen készült: dél, nyugat, észak, kelet (ezt a térkép magától beírja) |
| `dátum:2024-07-15`, `hónap:7`, `évszak:nyár` | az időpont szerint |
| `gép:canon`, `mappa:nyaralás` | ezzel a fényképezővel, ilyen nevű mappában |
| `szöveg:balaton`, `minőség:jó`, `ember:3+` | amit egy modell talált: a képen lévő szöveg, a minőség, hány ember van rajta |
| `leírt:nem` | amihez még nincs leírás |
| `média:videó`, `ext:png` | videók, PNG-fájlok |

Ugyanezek kattintással is mennek: a mappafa melletti **Szűrők** fülön minden érték mellett ott a darabszám. **Ctrl** + kattintás kizárja, **Shift** + kattintás egy címkén a többivel együtt kéri.

## Hasonló képek és összehasonlítás

![Hasonló képek csoportokban](pictures/alike-hu.webp)

A **Ctrl+F5** csoportokba teszi a hasonló képeket: azonos fájlokat, kisebb vagy elforgatott másolatokat, egymás után készült fotókat. Minden csoport elején a legjobb áll, csillaggal a bal alsó sarkában. Minden kép alatt ott a mappája is; ha nem fér ki, az eleje marad le, és az egérrel rámutatva az egészet látod. Ugyanezt teszi az egymásra rakott képek gombja, a bal szélen és a felső sávban. A csúszkával állítod, mennyire hasonlítsanak. **A többit kijelöli** minden csoportból a legjobbat hagyja ki; hogy mi legyen a kijelöltekkel, te döntöd el.

Ha szerinted egy másik kép a legjobb, válaszd ki, és nyomj **Ctrl+B**-t (vagy a menüben **Ez a legjobb**, az összehasonlításban a gomb vagy a **B**). A program megjegyzi, áthelyezés és átnevezés után is. Még egyszer megnyomva megint ő dönt.

A **Ctrl+F6** az aktuális képhez hasonlókat keresi.

![Két kép egymás mellett](pictures/compare-hu.webp)

Az **F8** két-négy képet tesz egymás mellé: a görgő mindet egyszerre nagyítja, a **Delete** az aktuálisat a Kukába küldi. Az elforgatott másolatot az elsővel egy irányban mutatja, és kiírja, mennyivel fordította el; a fájl nem változik.

A **Beállítások → Hasonló képek** oldalon megadhatod, hogy törléskor egy kép mindig maradjon meg a csoportból, és azokat a mappákat is, amelyekből ilyenkor semmi ne törlődjön.

## Naptár

A bal oldali naptár gomb egy hónapot mutat: minden napon ott a legjobb kép, és hogy hány készült. A nyilakkal (vagy a **balra** és a **jobbra** billentyűvel) lapozhatsz, az **Év** gomb tizenkét hónapot mutat egyszerre, a bal oldali lista pedig egyből a hónapra visz. Ha egy napra kattintasz, alul látod a képeit; a **Képek mutatása** (vagy a dupla kattintás) az ablakba hozza őket, minden mappából. Az **Esc** visszavisz.

![A naptár](pictures/calendar-hu.webp)

A napot a fényképezőgép adataiból veszi, vagy abból, amit a leíró modell talált. A legjobb kép az, amelyiknek a legtöbb csillaga van, aztán amelyiknek a leírásban a legjobb a minősége, végül a legnagyobb. A dátum nélküli képeket csak megszámolja.

## Térkép

A térkép gomb azt mutatja, hol készültek a képek. Az egymáshoz közeliek egy buborékba kerülnek, rajta a számukkal. A térképet az egérrel húzhatod, a görgővel vagy dupla kattintással nagyíthatod. Ha egy buborékra kattintasz, jobb oldalt látod a helyet, az éveket és néhány képet; a **Képek mutatása** mindet az ablakba hozza.

![A térkép](pictures/map-hu.webp)

- **Az egyszerű térkép** a programmal jön, és nem kell hozzá internet: szárazföld, víz, folyók és határok. A városok neve akkor látszik, ha a helynevek adatai már le vannak töltve (lásd **AI-leírás**).
- **Az OpenStreetMap** utcákat és házakat is mutat, de az internetről jön. **Alapból ki van kapcsolva**, a térkép mellett kapcsolhatod be. A kiszolgáló ilyenkor látja, a térkép melyik részét nézed; a képeidről semmi nem megy ki. A négyzetek egymás után jelennek meg, a középsők először; addig az előző nagyítás térképe látszik a helyükön. Amit egyszer letöltött, azt a beállítások mappájában megőrzi, és egy ideig nem tölti le újra.

A naptár és a térkép is az index képeit mutatja (**Beállítások → Index**), és mindkettő bővítmény: akinek nem kell, kikapcsolja, és a gombja is eltűnik.

## Cím, címkék, idő, hely

![Egy kép címe, címkéi, ideje és helye](pictures/notes-hu.webp)

A **Ctrl+I** egy vagy sok kép adatait írja át egyszerre: cím, leírás, címkék, csillag, a felvétel ideje, hely, szerző, copyright. A képfájlba kerül, így más programok is látják. Rosszul járó fényképezőnél az időt el is tolhatod. A menü **A fájlok** pontjában van még:

- **Minden mező (EXIF, IPTC, XMP)…**: minden adat egyenként.
- **Mappákba dátum szerint…**: négyféle felosztás, előnézettel.

**Átnevezés mintával:** jelölj ki több képet, és nyomd meg az **F2**-t. Például: `{dátum} {hely} {sorszám:3}`. Használható: `{dátum}`, `{idő}`, `{év}`, `{hónap}`, `{nap}`, `{hely}`, `{cím}`, `{név}` (a régi) és `{sorszám}`; az előnézet minden új nevet megmutat, mielőtt bármit átnevezne.

## Kisebb fájlok, extra adatok nélkül

![Tömörítés](pictures/smaller-hu.webp)

**A fájlok → Tömörítés…** a kijelölt képekkel vagy az egész mappával dolgozik:

- **Veszteségmentes:** ugyanazok a képpontok, csak jobban csomagolva. Néhány százalék.
- **Veszteséges:** sokkal kisebb. 85-nél a különbség alig látszik. A **Próba az aktuális képen** egymás mellett mutatja a kettőt, mielőtt bármi történne.

A méret, a dátum, a címkék és minden adat megmarad. Az eredetik a Kukába kerülnek, így a hely csak az ürítése után szabadul fel. A mozgóképes és a HDR-fotók kimaradnak, a HEIC csak akkor kerül sorra, ha bejelölöd.

**A fájlok → Extra adatok törlése…** azokhoz a képekhez való, amelyeket kiadsz a kezedből. **Csak a helyet (GPS)**, vagy **Mindent**: fényképező, idő, cím, címkék, megjegyzések. Vagy magukból a fájlokból, vagy **tiszta másolatként egy mappába**; ilyenkor a saját képeid nem változnak.

## AI-leírás

![Az AI-leírás ablaka](pictures/ai-hu.webp)

Jobb kattintás egy mappán, vagy a kijelölt képeken nyomva tartott jobb gomb: **AI-leírás…** Egy modell címet, leírást és címkéket ír, megállapítja a minőséget, és kiolvassa a képen lévő szöveget. Ezekre utána keresni is lehet.

- A modell a saját gépeden fut: **Ollama**, **LM Studio** vagy **Lemonade** kell hozzá, benne egy olyan modellel, amelyik látja a képet. A képek nem hagyják el a gépedet. (Internetes modellhez külön bővítmény kell, lásd **Bővítmények**.)
- **Ha még nincs ilyen programod:** az ablakban és a **Beállítások → AI-leírás** oldalon a **Beállítás helyettem…** gomb egyetlen kérdés után letölti, beállítja és elindítja az Ollamát egy képet értő modellel. Kiírja, mennyit tölt le és hová; leállíthatod, később onnan folytatja. Akkor indul, amikor kell, a programmal együtt leáll, és egy gombbal eltávolítható. Az ExoImageViewer ugyanezt használja, nem kell kétszer letölteni.
- A felajánlott modellek csak ajánlások: az ollama.com bármelyik modelljét letöltheted a neve alapján.
- A leírás angolul készül, a végén magyarra vagy németre fordítja. Mindkét modellt te választod ki.
- Bármikor leállíthatod, később onnan folytatja. Amit kézzel írtál, megmarad.
- **Helynevek:** a koordinátákból helynév lesz, internet nélkül. Az adat egyszer kell hozzá, a **Letöltés (14 MB)** gomb mindent elintéz (GeoNames, CC BY 4.0).
- **Modellek összehasonlítása…**: több modell ugyanazokat a képeket írja le, egymás mellett látod az eredményt.
- A **Beállítások → AI-leírás** oldalon a képfájlba, a Dolphinnak és a digiKamnak is továbbadhatod.

A leírások adatbázisa ugyanaz, mint a photo-describe programé, a kettő felváltva is használható.

## Titkosított képek

A jelszóval titkosított képek (például `nyaralás.jpg.age`, az **age** formátum; az ExoImageViewer is ilyet készít) a többi közt látszanak, lakattal a kép helyén.

![Titkosított képek, nyitva és még lezárva](pictures/locked-hu.webp)

- **Megnyitás:** dupla kattintás vagy **Enter**, aztán a jelszó, és ha van, a kulcsfájl. Ha a jelszó jó, a rendes kis kép jelenik meg, a jobb felső sarkában kis zöld lakattal. A többi titkosított képen is magától kipróbálja.
- Ezután a nagy előnézetben (**F3**) és az összehasonlításban (**F8**) is látszik. Újabb dupla kattintásra az ExoImageViewer nyitja meg, és a jelszót is megkapja.
- **Minden más úgy megy, mint a többi képnél:** módosítható a cím, a leírás, a címkék, a csillagok, az idő és a hely, leírathatók egy modellel, kisebbíthetők, kivehetők belőlük az extra adatok, és megtalálja őket a keresés, a naptár, a térkép és a hasonló képek keresése is. A különbség csak az, hogyan vannak a lemezen: minden módosítás után újra titkosítja a képet, ugyanazzal a jelszóval. Ez képenként nagyjából két másodperc.
- **Biztonság:** a jelszó és minden, amit visszafejtett, csak a memóriában van, a program bezárásáig. A menü **A titkosított képek jelszavának elfelejtése** pontja előbb is törli. Sem a kis képük, sem a bennük lévő adatok nem kerülnek a gyorsítótárba, az indexbe vagy az adatbázisba. Ezért a következő indítás után csak a nevükre lehet keresni, amíg meg nem adsz egy jelszót: utána a program a háttérben magától megnyitja a többit is, amelyikhez jó.
- Áthelyezhetők, másolhatók, átnevezhetők és törölhetők, mint a többi.
- **Amit a modell ír**, az csak magában a képben van, az adatbázisban nem: a cím, a leírás, a címkék, a képen lévő szöveg és a második nyelv, mind titkosítva. Amit te írtál bele, az megmarad akkor is, ha a modell újra megnézi.
- **Visszavonás** (**Ctrl+Z**): a módosított adatokat csak a program bezárásáig hozza vissza, mert a lemezen lévő listába ezekről semmi nem kerül.
- **Más programok** nem tudják olvasni őket; az **F4** az ExoImageViewerben nyitja meg, az módosítani is tudja, és újra titkosítja.
- Egy kép megnyitása kb. 1 másodperc, mert a jelszó szándékosan lassú; egyszerre egyet nyit meg, a láthatókkal kezdve.

## Bővítmények

A **Beállítások → Bővítmények** oldalon látod, melyik bővítmény van bekapcsolva. A kapcsoló azonnal hat.

![A bővítmények oldala](pictures/extensions-hu.webp)

- **AI ezen a gépen:** leírás és fordítás az Ollama, az LM Studio vagy a Lemonade modelljeivel. Az internetre nem tud kimenni. Ő indítja el az Ollamát, ha kell, és a program végén le is állítja; amit nem ő indított, ahhoz nem nyúl.
- **AI az interneten:** ugyanez egy internetes szolgáltatással (OpenAI, vagy más, amelyik ugyanazt a nyelvet beszéli), a saját kulcsoddal. **Alapból ki van kapcsolva.** Ha bekapcsolod, saját oldala lesz ez alatt az oldal alatt, ott adod meg a szolgáltatást és a kulcsot; a kulcs a rendszer jelszótárába kerül. Internetes modellt csak akkor használ, ha a leírás ablakában te választod ki, és ott kiírja, hová mennek a képek. Ez pénzbe kerülhet.
- **Ollama beállítása:** letölti, beállítja és eltávolítja az Ollamát, és letölti a modelleket. Csak egyszer kell: ha már kész, kikapcsolhatod, a leírás és a modellek összehasonlítása akkor is működik.
- **Photoshop, Krita, GIMP:** ezeknek a programoknak és az OpenRasternek a fájljait mutatja meg (`psd`, `psb`, `kra`, `ora`, `xcf`). Ha kikapcsolod, nem látszanak a mappában.
- **Naptár** és **Térkép:** a két ilyen nevű nézet.
- **Titkosított képek:** a jelszóval titkosított képek megnyitása. Ha kikapcsolod, a jelszavak azonnal törlődnek, és a képek helyén lakat marad.
- **Példa (program)** és **Példa (könyvtár):** annak, aki saját bővítményt szeretne írni; a forráskódjuk ott van mellettük. **Ki vannak kapcsolva,** és másnak nem kellenek. Bekapcsolva a kép menüjében, a **Bővítmények** alatt vannak: fekete-fehér másolat, méret és fényesség. [Az első bővítmény](../developer/hu.md#az-első-bővítmény).

A bővítmények a program melletti `plugins` mappában vannak: ha a programot átmásolod máshová, ezt is vidd magaddal. **Mások bővítményei** az oldalon kiírt mappába tehetők. Ki vannak kapcsolva, amíg be nem kapcsolod őket; utána a kép menüjében, a **Bővítmények** alatt ott van, mit tudnak, több kijelölt képre is (ott az utolsó pont erre az oldalra visz). Ha az eredmény kép, új fájl lesz belőle az eredeti mellett, az eredetihez soha nem nyúl (a **Ctrl+Z** az új fájlt elveszi); ha szöveg, egy ablakban jelenik meg, ahonnan kimásolható. A bővítmény ugyanolyan program, mint bármelyik másik: csak olyat kapcsolj be, amelyiknek a készítőjében megbízol. A megnyitott titkosított képet a memóriában kapják meg, és az eredmény is titkosítva lesz; amelyik bővítménynek maga a fájl kell, az nem tudja elolvasni. [Hogyan működnek](../developer/hu.md#bővítmények).

## Megjelenés

![A skinek oldala](pictures/appearance-hu.webp)

**Beállítások → Megjelenés**: világos, sötét vagy a rendszer színei, és **skinek** más színekkel és ikonokkal. Az alap a Papirus: színes ikonok, mint a nézőben. Tizenhét skin jön a programmal; a **Szalon** a korábbi vékony vonalas ikonokat hozza vissza. Saját skint a kiírt mappába tehetsz ([így készül](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/skins.hu.md)). **Bármelyik skin színei át is írhatók:** ott vannak a skinek alatt. Ha rákattintasz az egyikre, színválasztó nyílik, ahol az értékét (`#c58be6`) be is írhatod. Arra a skinre érvényes, külön a világosra és a sötétre; maga a skin nem változik, és a színek egyenként vagy egyszerre visszahozhatók. Az **ikonok** egy másik skinből is jöhetnek. A képek elrendezése a **Nézet** oldalon választható: rács, oszlopok vagy kitöltött sorok.

## A beállítások, oldalanként

A **Ctrl+,** nyitja meg. **Minden azonnal érvényes**: a kapcsoló, amikor rákattintasz, a beírt szöveg, amikor kilépsz a mezőből vagy **Entert** nyomsz. A bal felső keresővel (**Ctrl+F**) egy oldalt vagy egyetlen beállítást is megtalálsz. Az **Esc** bezárja az ablakot.

| Oldal | Mi van ott |
|---|---|
| **Általános** | a betűk mérete (a sorok, gombok és menük is igazodnak hozzá); ikon az óra mellett (alapból nincs), a kinézete (egyszínű vagy színes), és ott maradjon-e a program, ha bezárod az ablakát; csak egy példány fusson-e; a húzott képek áthelyeződjenek vagy másolódjanak; bejegyzés a Start menüben |
| **Nézet** | a képek elrendezése (rács, oszlopok, kitöltött sorok), egész kép vagy kitöltött csempe, nevek, fájlméret és felbontás a képeken, RAW és JPEG egyben, a videók lejátszása az egér alatt, az utolsó kép után jöjjön-e a következő mappa, mappafa és oldalsáv, és az eredeti szélességük |
| **Megjelenés** | világos vagy sötét, a nyelv, a program ikonja, skinek, saját színek |
| **Index** | melyik mappák képeit gyűjtse, milyen nevű mappák maradjanak ki, hol tart, újraépítés, hol van az index és a leírások adatbázisa |
| **Hasonló képek** | maradjon-e mindig egy kép a csoportból, és melyik mappákból ne töröljön |
| **AI-leírás** | az Ollama beállítása, másik modell, egy kiszolgáló címe, mekkora képet kapjon a modell, saját kérés, copyright és szerző, Dolphin és digiKam |
| **Kedvenc mappák** | a tíz mappa a **Ctrl**, illetve az **Alt** és egy szám billentyűhöz, és a gyors válogatáshoz |
| **Programok** | mivel nyíljon meg egy kép dupla kattintásra, mivel szerkeszd (**F4**), beírva vagy a gép programjaiból választva, és hol van az `ffmpeg` a videókhoz |
| **Bővítmények** | mi van bekapcsolva. Amelyik bővítménynek van beállítása, annak saját oldala van alatta: **AI az interneten** (a szolgáltatás és a kulcsod), **Térkép** (OpenStreetMap, a térkép címe) |
| **Tárolás** | hol vannak a program beállításai és adatai ([részletesen](#hol-vannak-a-beállítások)) |

## Parancssor

```bash
exoimagebrowser --search kutya év:2024 hely:"Lake Balaton"   # kiírja a képeket
exoimagebrowser --search kutya --open                        # az ablakban mutatja
exoimagebrowser --index-only                                 # frissíti az indexet
exoimagebrowser --search kutya --in ~/Képek/2024 --limit 20  # csak ebben a mappában és alatta, legfeljebb 20
exoimagebrowser --search kutya --null | xargs -0 cp -t /tmp/kutyak  # más programnak: csak az útvonalak, mind
exoimagebrowser --integrate                                  # felveszi a Start menübe; a --remove-integration kiveszi
exoimagebrowser --help                                       # minden lehetőség
```

A `--search` után minden szó egy feltétel, mint a keresőmezőben. Képernyőre legfeljebb 50 képet ír ki, a leírásukkal együtt (`--limit 0`: mind). A kilépési kód 0, ha van találat, 1, ha nincs, 2 hiba esetén. Windowson a `cmd` és a PowerShell nem várja meg az ablakos programokat: `start /wait` vagy `| more` segít.

## Hol vannak a beállítások?

Két mappa van. A **Beállítások → Tárolás** oldalon mindkettő látszik, és mindkettőnek választhatsz másik helyet:

| | Mi van benne | Szokásos hely Linuxon | Szokásos hely Windowson | A program mellett |
|---|---|---|---|---|
| **Beállítások** | amit beállítottál, a saját bővítményeid és skinjeid; kicsi, érdemes róla mentést készíteni | `~/.config/exo/browser` | `%APPDATA%\exo\browser` | `exo-data/browser/settings` |
| **Adatok** | az index, a visszavonás naplója, a jelölések, a leírások, a térkép, Windowson a kis képek is; nagy is lehet | `~/.local/share/exo/browser` | `%LOCALAPPDATA%\exo\browser` | `exo-data/browser/data` |

![A Tárolás oldal](pictures/storage-hu.webp)

- **Ha nem választottál semmit,** egy új program beállításai mellette vannak, ha oda írhat, különben a felhasználói mappádban; az adatok a felhasználói mappádban vannak.
- **A 0.33-as vagy régebbi változatból** az első indításkor minden átjön. Ami a program mellett volt (`exoimagebrowser-data`), az mellette marad, csak az `exo-data/browser` mappában. A kisebb fájlokat lemásolja és összehasonlítja, a régiek pedig megmaradnak, amíg ezen az oldalon ki nem törlöd őket; ami nagy és újra letölthető (kis képek, térkép, helynevek), azt áthelyezi.
- **Másik hely:** válaszd ki, mondd meg, átvigye-e a meglévőket, és nyomd meg az **Újraindítás most** gombot, vagy dolgozz tovább: a váltás a következő indításkor történik. Soha semmit nem ír felül.
- **Ha a program még egyszer nyitva van,** akár egy régebbi változata, semmit nem helyez át. Ezt kiírja, és a következő olyan indításkor pótolja, amikor egyedül fut.
- **Ha hiányzik egy mappa, amit te választottál,** például mert nincs bedugva a lemeze, a program megkérdez, mielőtt máshol bármit elkezdene.
- **Az Ollama és a modellek** a helyükön maradnak, ha a gépeden megvan az AI-programok közös mappája (`~/.ai`).

Az index bármikor újraépíthető; ami számít, az magukban a képfájlokban van.
