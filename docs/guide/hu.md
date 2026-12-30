# ExoImageBrowser: használati útmutató

Nyelvek: [English](en.md) · Magyar · [Deutsch](de.md)

Az ExoImageBrowser a fényképeid átnézésére, válogatására és rendezésére való, Linuxon, Windowson és macOS-en. Magában is működik, vagy együtt az [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer) képnézegetővel.

![A főablak: mappafa, képek, oldalsáv](pictures/main-hu.webp)

## Első lépések

A program nem igényel telepítést: csomagold ki, és indítsd el. Bal oldalon van a **mappafa**, középen a képek, jobb oldalon az oldalsáv a kép adataival. Egy mappára kattintva annak a képei jelennek meg; a nyíl vagy a dupla kattintás kinyitja a mappát.

Ha a rendszer menüjében is ott legyen: **Beállítások → Általános → Integrálás a rendszerbe**. Linuxon a mappák „Megnyitás ezzel” listájába is bekerül, Windowson a mappák menüjébe. Ugyanez a gomb ki is veszi. Az AppImage helyére ugyanabba a mappába tett újabb változatot a bejegyzés követi.

**Magától semmit nem töröl.** Amit törölsz, a Kukába kerül, és a **Ctrl+Z** az utolsó 50 műveletet visszavonja. A fontos képekről ettől még legyen mentésed.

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
| **F1** | névjegy: verzió, GitHub oldal, útmutató, van-e újabb verzió |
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

Az egér: kattintás kijelöl, **Ctrl** és **Shift** a szokásos módon bővít. A **jobb gombbal végighúzva** a képeken mindet kijelölöd, amit érintesz; üres helyről a bal gombbal keretet húzhatsz. Rövid jobb kattintás egy képen kijelöli vagy leveszi, hosszan nyomva menüt nyit. **Ctrl** + görgő a képek méretét állítja.

## Képek áthelyezése húzással

![Egy mappa húzása a fában](pictures/drag-hu.webp)

Képeket és egész mappákat a fára, az útvonalra, egy mappacsempére, a Kukára vagy az „Új mappa” sorra húzhatsz, más programokból és más programokba is. Alapból áthelyez, **Ctrl**-lal másol; ez a **Beállítások → Általános** oldalon megfordítható.

Húzás közben a fában borostyánszínű keret és az „innen” felirat jelzi, honnan indult, a cél alatt pedig megnyílik a helye. Ha egy csukott mappa fölött megállsz, az kinyílik.

**Ha meggondolod magad:** nyomj **Esc**-et, vagy engedd el ott, ahonnan elvitted. Egy mappát a képek fölött is elengedhetsz. Ilyenkor nem történik semmi, és a közben kinyílt mappák visszacsukódnak.

Másik lemezre másolva a program ellenőrzi a másolatot, mielőtt az eredeti törlődne. Ha már van ott ilyen nevű fájl, a két képet egymás mellett mutatja, és megkérdezi, mi legyen.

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
| `média:videó`, `ext:png` | videók, PNG-fájlok |

Ugyanezek kattintással is mennek: a mappafa melletti **Szűrők** fülön minden érték mellett ott a darabszám. **Ctrl** + kattintás kizárja, **Shift** + kattintás egy címkén a többivel együtt kéri.

## Hasonló képek és összehasonlítás

![Hasonló képek csoportokban](pictures/alike-hu.webp)

A **Ctrl+F5** csoportokba teszi a hasonló képeket: azonos fájlokat, kisebb vagy elforgatott másolatokat, egymás után készült fotókat. Minden csoport elején a legjobb áll. A csúszkával állítod, mennyire hasonlítsanak. **A többit kijelöli** minden csoportból a legjobbat hagyja ki; hogy mi legyen a kijelöltekkel, te döntöd el.

Ha szerinted egy másik kép a legjobb, válaszd ki, és nyomj **Ctrl+B**-t (vagy a menüben **Ez a legjobb**, az összehasonlításban a gomb vagy a **B**). A program megjegyzi, áthelyezés és átnevezés után is. Még egyszer megnyomva megint ő dönt.

A **Ctrl+F6** az aktuális képhez hasonlókat keresi. Az **F8** két-négy képet tesz egymás mellé: a görgő mindet egyszerre nagyítja, a **Delete** az aktuálisat a Kukába küldi. Az elforgatott másolatot az elsővel egy irányban mutatja, és kiírja, mennyivel fordította el; a fájl nem változik.

A **Beállítások → Hasonló képek** oldalon megadhatod, hogy törléskor egy kép mindig maradjon meg a csoportból, és azokat a mappákat is, amelyekből ilyenkor semmi ne törlődjön.

## Cím, címkék, idő, hely

A **Ctrl+I** egy vagy sok kép adatait írja át egyszerre: cím, leírás, címkék, csillag, a felvétel ideje, hely, szerző, copyright. A képfájlba kerül, így más programok is látják. Rosszul járó fényképezőnél az időt el is tolhatod. A menü **A fájlok** pontjában van még:

- **Minden mező (EXIF, IPTC, XMP)…**: minden adat egyenként.
- **Extra adatok törlése…**: a hely vagy minden adat kivétele, a fájlokból vagy tiszta másolatokba.
- **Tömörítés…**: kisebb JPEG és HEIC a helyén, veszteségmentesen vagy választott minőséggel. Előbb egy képen kipróbálhatod.
- **Mappákba dátum szerint…**: négyféle felosztás, előnézettel.

**Átnevezés mintával:** jelölj ki több képet, és nyomd meg az **F2**-t. Például: `{dátum} {hely} {sorszám:3}`.

## AI-leírás

![Az AI-leírás ablaka](pictures/ai-hu.webp)

Jobb kattintás egy mappán, vagy a kijelölt képeken: **AI-leírás…** Egy modell címet, leírást és címkéket ír, megállapítja a minőséget, és kiolvassa a képen lévő szöveget. Ezekre utána keresni is lehet.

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

- **Megnyitás:** dupla kattintás vagy **Enter**, aztán a jelszó, és ha van, a kulcsfájl. Ha a jelszó jó, a rendes kis kép jelenik meg, a jobb felső sarkában kis zöld lakattal. A többi titkosított képen is magától kipróbálja.
- Ezután a nagy előnézetben (**F3**) és az összehasonlításban (**F8**) is látszik. Újabb dupla kattintásra az ExoImageViewer nyitja meg, és a jelszót is megkapja.
- **Biztonság:** a jelszó és a visszafejtett kép csak a memóriában van, a program bezárásáig. A menü **A titkosított képek jelszavának elfelejtése** pontja előbb is törli. Sem a kis képük, sem az adataik nem kerülnek a gyorsítótárba, az indexbe vagy az adatbázisba; keresni csak a nevükre lehet.
- Áthelyezni, másolni, átnevezni és törölni úgy lehet, mint a többit. Leírást, csillagot vagy címkét nem lehet beléjük írni, és az AI-leírás kihagyja őket.
- Egy kép megnyitása kb. 1 másodperc, mert a jelszó szándékosan lassú; egyszerre egyet nyit meg, a láthatókkal kezdve.

## Bővítmények

A **Beállítások → Bővítmények** oldalon látod, melyik bővítmény van bekapcsolva. A kapcsoló azonnal hat.

- **AI ezen a gépen:** leírás és fordítás az Ollama, az LM Studio vagy a Lemonade modelljeivel. Az internetre nem tud kimenni.
- **AI az interneten:** ugyanez egy internetes szolgáltatással (OpenAI, vagy más, amelyik ugyanazt a nyelvet beszéli), a saját kulcsoddal. **Alapból ki van kapcsolva.** Ha bekapcsolod, itt adod meg a szolgáltatást és a kulcsot; a kulcs a rendszer jelszótárába kerül. Internetes modellt csak akkor használ, ha a leírás ablakában te választod ki, és ott kiírja, hová mennek a képek. Ez pénzbe kerülhet.
- **Titkosított képek:** a jelszóval titkosított képek megnyitása. Ha kikapcsolod, a jelszavak azonnal törlődnek, és a képek helyén lakat marad.

A bővítmények a program melletti `plugins` mappában vannak: ha a programot átmásolod máshová, ezt is vidd magaddal. Mások bővítményeit az oldalon kiírt mappába tedd; ezek ki vannak kapcsolva, amíg be nem kapcsolod őket. [Így készül egy bővítmény](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/plugins.md) (angolul).

## Megjelenés

**Beállítások → Megjelenés**: világos, sötét vagy a rendszer színei, és **skinek** más színekkel és ikonokkal. Az alap a Papirus: színes ikonok, mint a nézőben. Tizenhat skin jön a programmal; a **Szalon** a korábbi vékony vonalas ikonokat hozza vissza. Saját skint a kiírt mappába tehetsz. A képek elrendezése a **Nézet** oldalon választható: rács, oszlopok vagy kitöltött sorok.

## Parancssor

```bash
exoimagebrowser --search kutya év:2024 hely:"Lake Balaton"   # kiírja a képeket
exoimagebrowser --search kutya --open                        # az ablakban mutatja
exoimagebrowser --index-only                                 # frissíti az indexet
exoimagebrowser --help                                       # minden lehetőség
```

## Hol vannak a beállítások?

A program mellett, az `exoimagebrowser-data` mappában, ha oda írhat; különben a felhasználói mappádban. A pontos hely a **Beállítások → Általános** oldalon látszik. Az index bármikor újraépíthető, ami számít, az magukban a képfájlokban van.
