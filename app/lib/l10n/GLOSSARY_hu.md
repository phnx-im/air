# Lokalizációs szójegyzék (magyar)

Ez a szójegyzék rögzíti az Air felületének alapvető kifejezéseit, hogy a fordítások egységesek maradjanak.

Az `app_en.arb` sablon határozza meg, mit mond egy szöveg. A szójegyzék azt határozza meg, milyen kifejezésekkel mondja. Ha a sablon és a szójegyzék ellentmond egymásnak, jelezze az ellentmondást, és ne válasszon önállóan.

## Változat

Az Air a magyar köznyelvet használja, és a helyesírásban az MTA szabályzatának 12. kiadását (2015) követi. A nyelvkód `hu`, a nyelvválasztóban a nyelv neve „Magyar”.

Egy nyelvváltozat saját fájlokat kap, külön ARB-fájlt és külön szójegyzéket, és nem keveredik az alapnyelvvel.

## Megszólítás

Az Air minden szövegben önözi a felhasználót, ahogy az Android és a Microsoft is. A megszólítás szövegről szövegre nem változik. Tegező alakot („Próbáld újra”, „te”) nem használunk.

Az „Ön” névmást elhagyjuk, ha az igealakból vagy a birtokos személyjelből kiderül, kiről van szó: „Folytatja?”, „Törli az üzenetet?”, „Próbálja újra.”, „Legfeljebb 5 felhasználóneve lehet.”

Az „Ön” névmást kiírjuk, ha nélküle nem egyértelmű, hogy a felhasználóról van szó. A múlt idejű ige alakja ugyanaz a felhasználóra és egy harmadik személyre. Ezért a felhasználó saját cselekvéséről szóló rendszerüzenetek „Ön” szóval kezdődnek: „Ön törölte ezt az üzenetet.”, „Ön ismerőskérést küldött a(z) {displayName} felhasználónak.” Az Android is így ír: „Ön helytelenül adta meg a jelszót”. Akkor is kiírjuk, ha a mondat a felhasználót egy másik személlyel állítja szembe, ha a birtokos személyjel mást is jelölhet, és ha a névmás ragos alakja kell:

- „Ő nem fogja látni, hogy Ön letiltotta.”
- „{displayName} elfogadta az Ön ismerőskérését.”
- „Válasszon egy felhasználónevet, amellyel mások kapcsolatba léphetnek Önnel.”

Az „Ön” névmást minden alakjában nagy kezdőbetűvel írjuk, a mondat közepén is: Ön, Önt, Önnek, Önnel, Öntől, az Ön fiókja. A visszaható névmás kisbetűs: „Saját magának nem küldhet ismerőskérést.” A más személyekre és a dolgokra vonatkozó névmások kisbetűsek.

A gombok és a menüpontok cselekvést jelentő főnevek, ahogy az Androidban: „Törlés”, „Küldés”, „Mentés”, „Eltávolítás”, „Letiltás”. Gyakori gombok még: „Mégse”, „OK”, „Tovább”, „Kész”, „Bezárás”, „Hozzáadás”, „Létrehozás”, „Megerősítés”, „Megnyitás”, „Másolás”, „Megosztás”, „Frissítés”, „Újratöltés”, „Újrapróbálkozás”.

A kérdés formájú megerősítő cím önöző kérdés, ahogy az Androidban: „Törli az üzenetet?”, „Letiltja a(z) {displayName} felhasználót?”. A nem kérdő cím főnévi szerkezet: „Tag eltávolítása”, „Kilépés a csoportból”.

Az utasítások és a hibaüzenetek önöző felszólító módban állnak: „Próbálja újra.”, „Adja meg a meghívókódját...”, „Koppintson a másoláshoz”.

Az Air többes szám első személyben beszélhet magáról, ha a sablon is így tesz: „Korlátozzuk, hány fiók hozható létre rövid idő alatt, hogy az Air zavartalanul működjön.”

A felhasználó nevében másoknak küldött szöveg (a vágólapra másolt meghívó) senkit sem önöz és senkit sem tegez. Személytelen szerkezetet használ: „Csevegjünk az Air alkalmazásban: https://air.ms/download. Meghívókód: {code}.”

Rögzített fordulatok:

- Az „Are you sure you want to…” megfelelője „Biztosan …?”: „Biztosan kilép a(z) {chatName} csoportból?”
- A „Failed to…” és a „Couldn't…” megfelelője „Nem sikerült …”: „Nem sikerült elküldeni az üzenetet. Próbálja újra.” Rövid hibacímben a főnév áll elöl: „Az átnevezés nem sikerült.”
- A „Something went wrong” megfelelője „Hiba történt”.
- A „Wait a moment, then try again.” megfelelője „Várjon egy kicsit, majd próbálja újra.”
- A „Check your network connection and try again.” megfelelője „Ellenőrizze a hálózati kapcsolatot, és próbálja újra.”
- Az „is not available” megfelelője „nem érhető el”, az „is no longer available” megfelelője „már nem érhető el”.
- A „Tap to…” és a „Click to…” célhatározós szerkezet, ahogy az Androidban: „Koppintson a másoláshoz”, „Koppintson az eszközei megtekintéséhez.”
- Az „If turned on, …” megfelelője „Ha be van kapcsolva, …”.
- A „(required)” megfelelője „(kötelező)”, az „(optional)” megfelelője „(nem kötelező)”.
- A folyamatban lévő műveletet cselekvést jelentő főnév és három pont jelzi: „Küldés…”, „Csatlakozás...”, „Társítás...”. Ha a sablonban nincs három pont, a „folyamatban” szó jelzi: „Küldés folyamatban”.
- Ha az angol szövegben nincs „please”, a fordítás sem tesz hozzá „kérjük” szót.
- A „want” megfelelője „szeretne”, nem „kíván” és nem „akar”. A terpeszkedő szerkezeteket kerüljük: „törlődik”, nem „törlésre kerül”, és „ha”, nem „amennyiben”. Szenvedő szerkezetet („törölve lett”) nem használunk.

## Nyelvtani nem

A magyarban nincs nyelvtani nem. Az igék, a melléknevek és az igenevek alakja nem függ attól, hogy a felhasználó vagy a megnevezett személy férfi vagy nő. Ezért:

- A más személyről szóló múlt idő egyetlen alakú: „{user1} hozzáadta a(z) {user2} felhasználót”.
- Az angol egyes számú „they” és „them” megfelelője „ő”, „őt”, „neki”, „vele” vagy „tőle”, ha a mondat egyáltalán igényli a névmást. Ha a névmás félreérthető, a személy szerepét nevezzük meg: „a címzett”, „ez a személy”.
- Nőnemű képzős alakot („felhasználónő”, „tagnő”) nem használunk.

## Ragozás és helyőrzők

Az alkalmazás nem ragozza a helyőrzőbe kerülő neveket. A rag alakja a név hangzásától függ (hangrend, illeszkedés), a névelő („a” vagy „az”) pedig az első hangjától. Az alkalmazás egyiket sem ismeri előre, mert a megjelenített nevek, a csoportnevek és az eszköznevek bármilyen nyelvűek lehetnek, és emojival vagy számmal is kezdődhetnek. Ezért:

- A helyőrző után soha nem áll közvetlenül betű vagy kötőjel, a számot tartalmazó helyőrzők után sem. Nem írjuk: „{displayName}t”, „{displayName}-nak”, „{groupName}-ban”, „{count}-ból”. A `just check-l10n` ellenőrzés elutasítja az ilyen fordítást.
- A ragot a helyőrző után álló általános főnév kapja: „a(z) {displayName} felhasználót”, „a(z) {groupName} csoportban”, „a(z) {deviceName} eszközt”, „a(z) {username} felhasználónévre”.
- A határozott névelő a helyőrző előtt „a(z)”, ahogy az Android is írja az alkalmazásnevek előtt. Mondat elején „A(z)”. Ha a névelő után nem helyőrző, hanem ismert szó áll, a megfelelő névelőt írjuk: „az Air alkalmazás”.
- A névelő és az általános főnév határozottá teszi a tárgyat, ezért az ige tárgyas ragozású: „Letiltja a(z) {displayName} felhasználót?”
- A „nevű” szerkezet akkor megengedett, ha a rövid alak nehézkes, vagy ha az angol szöveg „named” szót használ: „Biztosan törli a(z) {displayName} nevű Air-ismerősét?”, „Ön egy új, {device} nevű eszközt társított a fiókjához.” Határozatlan névelő („egy”) után nincs szükség „a(z)” alakra.
- A személy neve alanyként ragtalanul és névelő nélkül áll: „{displayName} elfogadta az Ön ismerőskérését.” Birtokosként is ragtalan, a birtokszó kapja a személyjelet: „Ön elfogadta {displayName} ismerőskérését, amelyet egy közös csoportos csevegésen keresztül küldött.” Nem írjuk: „{displayName}-nak az ismerőskérése”.
- Más nevek alanyként is általános főnévvel állnak: „A(z) {username} felhasználónév nem található.”
- Ha nem tudjuk, ki végezte a cselekvést, többes szám harmadik személyű, általános alanyú igét használunk, és a tárgy az általános főnév: „A(z) {user1} felhasználót hozzáadták a csevegéshez”. Szenvedő szerkezetet („hozzá lett adva”) nem használunk.
- A névutók és a kötőszók külön szavak, ezért a helyőrző után is állhatnak: „{memberNames} és még {count} személy”, „{count} nap múlva lejár”. A ragok és a „-val, -vel” nem.
- Nevek felsorolása, dátum és időpont kettőspont után áll, ahogy az Androidban: „Társítva: {date}, {time}”, „A(z) {groupName} csoport létrejött, de a következő személyeket nem sikerült hozzáadni: {memberNames}.” Egyetlen névnél a `one` ág egyes számot használ: „a következő személyt nem sikerült hozzáadni”.
- Az idézőjelbe tett helyőrző előtt is „a(z)” áll, utána is általános főnév: `{displayName} a(z) „{groupTitle}” csoportos csevegés tagja, de nem az Ön Air-ismerőse.`
- A `{termsOfUseLink}` és a `{settingsLink}` helyőrzőt a saját kulcsában lévő linkszöveg tölti ki. A mondat által megkívánt rag ebbe a linkszövegbe kerül, és a névelő a linkszöveg első hangjához igazodik. Az `introScreen_termsLinkText` értéke „Felhasználási feltételeinket”, az `introScreen_termsText` értéke „Fiók létrehozásával elfogadja a {termsOfUseLink}.”
- A `{viewDevicesAction}` önálló mondat. Az előtte álló mondat után szóközzel következik.

| Helyőrző | Általános főnév | Ragos alakok | Példa |
|----------|-----------------|--------------|-------|
| `{displayName}`, `{user}`, `{user1}`, `{user2}`, `{senderName}` | felhasználó | felhasználót, felhasználónak, felhasználótól, felhasználóval | `Nem kap üzeneteket a(z) {displayName} felhasználótól, amíg fel nem oldja a letiltását.` |
| `{displayName}`, ha az angol szöveg „contact” szót használ | ismerős | ismerőst, ismerősnek, ismerőssel, nevű ismerősét | `Biztosan törli a(z) {displayName} nevű Air-ismerősét?` |
| `{groupName}`, `{groupTitle}`, `{chatName}` (csoport) | csoport, csoportos csevegés | csoportot, csoportban, csoportból, csoportos csevegésen keresztül | `Ön ismerőskérést küldött a(z) {displayName} felhasználónak a(z) {groupName} csoportos csevegésen keresztül.` |
| `{chatTitle}` | nincs, kettőspont áll előtte | nincs | `Üzenet ide: {chatTitle}`. A cím személy neve is lehet, ezért a „csevegés” főnév nem illik hozzá. |
| `{device}`, `{deviceName}` | eszköz | eszközt, eszközön, eszközről, eszköz társítását | `Nem sikerült átnevezni a(z) {deviceName} eszközt.` |
| `{username}` | felhasználónév | felhasználónevet, felhasználónévre, felhasználónevén keresztül | `Ön ismerőskérést küldött a(z) {username} felhasználónévre.` Ha az angolban „your username” áll, a névelő helyén „az Ön” áll, mert a „felhasználónevén” egyedül a másik személy felhasználónevének is olvasható: `{displayName} ismerőskérést küldött Önnek az Ön {username} felhasználónevén keresztül.` Ugyanígy „your group”: `az Ön {groupName} csoportján keresztül` |
| `{old_name}`, `{new_name}` | név | nevet, névről, névre | `{user} a csoport nevét a(z) {old_name} névről a(z) {new_name} névre módosította` |
| `{message}` | üzenet | üzenetet, üzenetre | `{user} reagált a(z) „{message}” üzenetre: {emoji}` |
| `{date}`, `{time}` | kettőspont, ha rag kell: időpont | a következő időpontban | `Elküldve: {date}, {time}` |
| `{count}`, `{maxDevices}`, `{max}`, `{current}`, `{total}`, `{rest}` | a szám utáni főnév | nap múlva, fájlt, eszközből | `Egyszerre legfeljebb {max} fájlt oszthat meg.` |
| `{memberNames}`, `{first}`, `{second}`, `{third}` | kettőspont | | `Címzettek: {first} és {second}` |
| `{code}`, `{codes}`, `{error}`, `{url}` | kettőspont | | `Nem sikerült ellenőrizni a meghívókódot: {error}` |

## Nagybetűk

A magyar helyesírás érvényes, nem az angol. Címekben és gombokon csak az első szó és a tulajdonnevek kezdődnek nagybetűvel, akkor is, ha az angol sablon minden szót nagybetűvel ír: „Meghívókódok”, „Biztonsági kód”, „Társított eszközök”.

A napok, a hónapok és a nyelvek nevét kisbetűvel írjuk: „Jövő hétfőig”, „december”, „angol”. A nyelvválasztóban a nyelv neve önálló címke, ezért nagybetűs: „Magyar”. A dokumentumcímekben csak az első szó nagybetűs: „Felhasználási feltételek”.

Az „Ön” minden alakja nagybetűs. A termék- és márkanevek megtartják a nagybetűt: Air, App Store, Google Play, Microsoft Store. A billentyűnevek is: Enter. Az „internet” és a „web” kisbetűs.

A sablonban csupa nagybetűvel írt szöveg a fordításban is csupa nagybetűs: „DOMAINNÉV”.

A címsort folytató sor kisbetűvel kezdődik, ha a sablon szerint is így kezdődik: `sentContactRequest_toUsername` „a(z) {username} felhasználónévre”.

## Írásjelek

Az idézőjel „…”, alsó nyitó (U+201E) és felső záró (U+201D) jellel. A belső idézőjel »…«. Az angol "..." és “...” helyére a fordításban „...” kerül. Kivétel a `deleteAccountScreen_confirmationInputLabel`, ahol a 'delete' szó lefordítatlanul, egyenes aposztrófok között marad, mert az alkalmazás pontosan ezzel a szóval veti össze a beírt szöveget: „A megerősítéshez írja be a 'delete' szót.”

Gomb, lap vagy lehetőség neve a mondatban idézőjelben áll, akkor is, ha a sablonban nincs idézőjel. A ragot utána a „gomb”, a „lap”, a „menüpont” vagy a „lehetőség” főnév kapja. A „lehetőség” akkor áll, ha a felhasználó több felirat közül választ: válassza a „QR-kód beolvasása” lehetőséget. A névelő a felirat első hangjához igazodik:

- A(z) {username} felhasználónév létezik. Ismerőskérés küldéséhez koppintson a „Küldés” gombra.
- Koppintson az „Eszköz társítása” gombra, majd olvassa be a fenti QR-kódot, vagy adja meg a fent látható számkódot.

A menüútvonal egészében idézőjelben áll, utána a „menüpont” főnév jön. Az elválasztó jel ugyanaz, mint a sablonban, például > vagy a nyíl karakter (U+2192). Az idézőjel azért is kell, mert az „Ön” lapnév idézőjel nélkül birtokos névmásnak olvasható:

- Nyissa meg az Air alkalmazást a régi eszközén, lépjen az „Ön > Eszközök” menüpontra, majd koppintson az „Eszköz társítása” gombra.

Tagmondatok között mindig vessző áll, a „hogy”, „ha”, „mert”, „amely”, „aki”, „amíg” és „majd” előtt is, akkor is, ha az angol mondatban nincs vessző: „Válassza ki, kinél törlődjön ez az üzenet.” Két tagmondatot összekötő „és” elé is vessző kerül: „Nyissa meg az App Store-t, és frissítse az Air alkalmazást.”

A szöveg ugyanazzal az írásjellel végződik, mint a forrás. Ez lehet pont, kérdőjel, felkiáltójel vagy kettőspont. Ha a forrás végén nincs írásjel, a fordítás végén sincs, akkor sem, ha a magyar helyesírás egyébként pontot kívánna. Felszólító mondat végére pont kerül, nem felkiáltójel, ahogy a Microsoft is javasolja, kivéve ha a forrás felkiáltójellel végződik.

A három pont a sablon írásmódját követi. Ha a sablonban három külön pont „...” áll, a fordításban is az áll. Ha egyetlen „…” karakter, akkor az. A három pont előtt nincs szóköz.

Az angol hosszú gondolatjel (U+2014) helyére szóközök közé tett nagykötőjel (U+2013) vagy vessző kerül. A kettőspont után kisbetűvel folytatjuk, kivéve ha tulajdonnév, helyőrző vagy teljes mondat következik.

## Számok és mértékegységek

A szám és a mértékegység között szóköz áll: „5 MB”. A bájtegységek B, kB, MB, GB, TB, PB, EB, ZB és YB, kis „k” betűvel. A tizedesjel vessző, ezt az alkalmazás formázza.

A percek időbélyege „{count} perce”, pont nélkül, ahogy az Android rövid időkijelzése.

A számot tartalmazó helyőrzőhöz sem kapcsolunk ragot vagy kötőjeles toldalékot. A ragot a szám után álló főnév kapja, vagy névutót használunk:

- „{count} nap múlva lejár”, nem „{count}-n belül”.
- „{count} elemet nem sikerült megosztani.”
- „{count}/{maxDevices} eszköz társítva.”, nem „{maxDevices}-ból {count}”.
- „Feltöltés: {current}/{total}…”, nem „{current}. feltöltése”. Sorszámnévi pont sem állhat a helyőrző után.
- „{count} alkalommal”, nem „{count}-szor”.

A forrásban számjeggyel írt szám nem helyőrző. Ahhoz a helyesírás szerint kapcsolódhat toldalék: „Az üzenetek csak 10-szer szerkeszthetők.”

A dátumot és az időt az alkalmazás formázza. Ragot ezek sem kapnak, kettőspont után állnak: „Társítva: {date}, {time}”, nem „{date}-án {time}-kor”.

## Többes szám

A magyar a CLDR `one` és `other` kategóriáját használja. Számnév után a főnév egyes számban áll: „1 eszköz”, „5 eszköz”, „{count} személy”. Az ige is egyes számú: „{count} elemet nem sikerült megosztani.” Ezért ha a `one` és az `other` ág szövege ugyanaz, elég egyetlen `other` ág. A forrásban külön megfogalmazott `=0`, `=1` és `=2` ágakat megtartjuk. Az `other` ág kötelező, nélküle az ellenőrzés nem megy át.

Az `=0` ágat szám nélkül fogalmazzuk meg, ha úgy jobban hangzik: `{count, plural, =0 {Nincs társított eszköz.} other {{count} eszköz társítva.}}`

## Air

Az „Air” nevet nem fordítjuk, és soha nem kap ragot vagy toldalékot, kötőjellel sem. Nem írjuk: „Airt”, „Air-t”, „Airben”, „Air-ben”, „Airrel”. Ez eltér a Microsoft gyakorlatától, amely ragozza a terméknevet. A névelője „az”, mert magánhangzóval ejtjük: „az Air”, mondat elején „Az Air”.

Alanyként és birtokosként ragtalanul áll: „Az Air soha nem látja a csevegések tartalmát.”, „Ez azt jelenti, hogy senki más, még az Air sem olvashatja el őket.”, „Az Air frissítése”.

Ha rag kell, egy általános főnév kapja:

- Az alkalmazásra „az Air alkalmazás”: „az Air alkalmazásban”, „az Air alkalmazást”, „az Air alkalmazáshoz”. Például: „A folytatáshoz frissítse az Air alkalmazást.”
- Az Air mögött álló csapatra „az Air csapata”: „az Air csapatával”, „az Air csapatának”. Például: „Naplók megosztása (ezzel segít az Air csapatának kijavítani a hibákat)”.

Összetételben kötőjellel kapcsolódik, ahogy a Microsoft stílusútmutatója a tulajdonnévi előtagú összetételeket írja, és a toldalék az utótagra kerül: „Air-fiók”, „Air-fiókja”, „Air-ismerős”, „Air-ismerősei”.

Rögzített megfelelők: az „Air account” „Air-fiók”, az „Air contact” „Air-ismerős”, az „on Air” „az Air alkalmazásban”, a „Join Air” „Csatlakozás az Air alkalmazáshoz”, a „Contact Air” „Kapcsolatfelvétel az Air csapatával”, a „Share to Air” „Megosztás az Air alkalmazással”, az „Update Air” „Az Air frissítése”.

## Alapfogalmak

| Kifejezés | Jelentés | Használat |
|-----------|----------|-----------|
| **Air** | Az alkalmazás neve | Nem fordítjuk és nem ragozzuk: „az Air alkalmazásban”, „Air-fiók” |
| **Fiók** | A felhasználó Air-fiókja | „Air-fiók”, „Air-fiókja”. Nem „számla” és nem „profil” |
| **Felhasználónév** | Egyedi név, amelyet a felhasználó megoszt, hogy mások kapcsolatba léphessenek vele | Csak kapcsolatfelvételre. Egybeírva. Többes szám „felhasználónevek”, tárgyeset „felhasználónevet” |
| **Megjelenített név** | A név, amelyet mások a csevegésekben látnak | Angolul „display name”. Nem azonos a felhasználónévvel. Nem „becenév” és nem „profilnév”. Birtokos alak „megjelenített neve” |
| **Csevegés** | Két vagy több személy üzenetváltása | Angolul „chat”. Többes szám „csevegések”, ige „csevegni”. Nem „chat” és nem „beszélgetés” |
| **Ismerős** | Egy másik felhasználó, akinek üzenetet küldhet | Angolul „contact”. „Air-ismerős”, „Air-ismerősei”. Nem „névjegy”, nem „partner” és nem „kontakt” |
| **Tag** | Csoportos csevegés résztvevője | „Tagok hozzáadása”, „Csoport tagjai”. Nőkre is |
| **Személy, személyek** | Angolul „person, people” | „Személyek hozzáadása”, „{count} személy”. Az egyes számú „they” helyett is: „ez a személy” |
| **Felhasználó** | Bárki, aki az Air alkalmazást használja | Az alapértelmezett általános főnév a név helyőrzője után |
| **Alkalmazás** | Angolul „app” | Nem „app” és nem „applikáció” |
| **Kliens** | Angolul „client”, az Air alkalmazás egy adott eszközön | Csak technikai szövegben. Elavult alkalmazásról szólva inkább „alkalmazásverzió” |

## Üzenetek

| Kifejezés | Jelentés | Használat |
|-----------|----------|-----------|
| **Üzenet** | Csevegésben elküldött szöveg, kép vagy fájl | |
| **Törlés nálam**, **Törlés mindenkinél** | Az üzenet törlése csak a saját eszközökről, illetve a csevegés minden tagjánál | |
| **Piszkozat** | Megírt, de el nem küldött üzenet | A csevegéslistában. Nem „vázlat” |
| **Melléklet** | Üzenettel küldött fájl vagy kép | „A melléklet mérete”, „Melléklet mentve” |
| **Írás**, **megír** | Új üzenet vagy e-mail megírása | Angolul „compose”. „E-mail írása” |
| **Szerkesztés**, **szerkeszt** | Már elküldött üzenet módosítása | Jelölés az üzeneten „Szerkesztve”. Az angol „change” megfelelője „módosít”: „Csoportnév módosítása”. A „rename” megfelelője „átnevez” |
| **Válasz**, **válaszol** | Válasz egy adott üzenetre | A menüpont „Válasz” |
| **Reagálás**, **reagál** | Emoji hozzáadása egy üzenethez | Főnév „reakció”, múlt idő „reagált” |
| **Emoji** | Képkarakter | Többes szám „emojik”, tárgyeset „emojit”. Nem „hangulatjel” |
| **Csoport** | Több tagú csevegés | Maga a csevegés „csoportos csevegés”. Nem „csapat” |
| **Címzett** | Angolul „To:” | „Címzett: {first}”, több csevegésnél „Címzettek:” |
| **Előzmények** | Angolul „history” | „üzenetelőzmények”, „Szerkesztési előzmények” |

## Műveletek és felület

| Kifejezés | Jelentés | Használat |
|-----------|----------|-----------|
| **Ismerőskérés** | Felhasználónéven vagy közös csoporton keresztül küldött kérés | Angolul „contact request”. Ha a szövegkörnyezet egyértelmű, röviden „kérés”: „Kérés visszavonása” |
| **Kapcsolatba lép** | Angolul „connect”, emberekről | „Ossza meg a felhasználóneveit bárkivel, akivel kapcsolatba szeretne lépni.” Emberekre soha nem „társít” és nem „csatlakozik” |
| **Hozzáadás**, **hozzáad** | Valaki felvétele egy csoportba vagy az ismerősök közé | |
| **Eltávolítás**, **eltávolít** | Angolul „remove” | Tag a csoportból, felhasználónév, reakció, felhasznált kódok. Soha nem „töröl” |
| **Törlés**, **töröl** | Angolul „delete” | Tartalom végleges törlése: üzenet, csevegés, ismerős, fiók. Soha nem „eltávolít”. Visszaható alak „törlődik” |
| **Kilépés**, **kilép** | Saját kilépés egy csoportból | „Kilépés a csoportból”. Más személy kivétele „eltávolítás” |
| **Letiltás**, **letilt** | Valakitől érkező üzenetek leállítása | A csevegéslistában „Letiltva” |
| **Letiltás feloldása** | A letiltás visszavonása | Gombon és szövegben ugyanígy: „Feloldja a(z) {displayName} felhasználó letiltását?”, „A letiltást bármikor feloldhatja.” |
| **Némítás**, **lenémít** | Egy csevegés értesítéseinek leállítása | „Lenémítja a csevegést?” |
| **Némítás feloldása** | A némítás visszavonása | Mindig ez a kifejezés |
| **Társítás**, **társít** | Angolul „link”: egy másik eszköz hozzáférést kap a fiókhoz | Csak eszközökre. „Eszköz társítása”, „Társítás meglévő fiókhoz”. Nem „összekapcsol”, „csatlakoztat” vagy „párosít”, mert az Android ezeket a Bluetooth-eszközökre használja |
| **Társítás megszüntetése** | Angolul „unlink”: a társított eszköz hozzáférésének visszavonása | Az Android is így nevezi. Ige „megszünteti a társítást”. Nem „leválasztás”, mert az a hálózati és a Bluetooth-kapcsolat bontása |
| **Elfogadás**, **elfogad** | Ismerőskérés elfogadása | |
| **Elutasítás**, **elutasít** | Ismerőskérés elutasítása | A küldő nem kap értesítést |
| **Visszavonás**, **visszavon** | Elküldött ismerőskérés visszavonása | „Kérés visszavonása”, „Visszavonja az ismerőskérést?” |
| **Spam bejelentése** | Valaki megjelölése kéretlen üzenetek küldőjeként | Moderálás. „Spam bejelentve” |
| **Koppintás**, **koppint** | Angolul „tap” | Telefonon és táblagépen. Másik eszközt leíró szövegben is „koppint”. Nem „érint” és nem „nyom” |
| **Kattintás**, **kattint** | Angolul „click” | Számítógépen, a `_desktop` kulcsokban |
| **Gomb** | Angolul „button” | A gomb neve idézőjelben, a rag a „gomb” szón: koppintson a „Küldés” gombra |
| **Link** | Angolul „link”, webcímre mutató | „Megnyitja a linket?”, „linkelőnézet”. Nem „hivatkozás”. Nem keverendő a „társít” igével |
| **Csatlakozás**, **csatlakozik** | Kapcsolódás a szerverhez, illetve új felhasználóként az Air alkalmazáshoz | „Csatlakozás...”, „Csatlakozás az Air alkalmazáshoz”. Ismerősökre nem |
| **Megad**, **beír** | Angolul „enter” és „type” | „Adja meg a meghívókódját...”, „Írja be a felhasználónevet” |
| **Kiválaszt** | Angolul „choose”, „select” | „Válasszon egy szervert, ahol létre szeretné hozni a fiókját.” |
| **Frissítés**, **frissít** | Az alkalmazás új verziójának telepítése | „Frissítés szükséges”, „Szoftverfrissítés szükséges”. Csak az alkalmazásra. A profil és más adatok angol „update” szava „módosít”: „Nem sikerült módosítani a profilt”. Az „updates to your profile” „a profilja változásai” |
| **Fiók létrehozása** | Angolul „create account”, „sign up” | A gomb „Fiók létrehozása”. A „sign in” megfelelője „bejelentkezés” |

## Fájlok és adatok

| Kifejezés | Jelentés | Használat |
|-----------|----------|-----------|
| **Bájtegységek** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Szám és egység között szóköz |
| **Melléklet mérete** | A feltöltött tartalom fájlmérete | „A melléklet túl nagy.” |
| **Feltöltés**, **feltölt** | Fájl küldése a szerverre | Angolul „upload” |
| **Képek** | Kép kiválasztása a galériából | Új fénykép készítéséhez „Kamera”. Minden más fájlhoz „Egyéb fájlok” |
| **Mentés**, **ment** | Melléklet mentése az eszközre | „Melléklet mentve” |
| **Vágólap** | Angolul „clipboard” | „Vágólapra másolva” |

## Állapot és idő

| Kifejezés | Jelentés | Használat |
|-----------|----------|-----------|
| **Most** | Ebben a pillanatban | Nagyon friss üzenet időbélyege |
| **{count} perce** | Néhány perccel ezelőtt | Röviden, pont nélkül |
| **Ma**, **Tegnap** | A mai és a tegnapi nap | Dátumelválasztók az üzenetlistában |
| **Küldés folyamatban** | Az üzenet úton van a szerver felé | Üzenetállapot |
| **Nem sikerült elküldeni** | Az üzenetet nem sikerült elküldeni | Üzenetállapot |
| **Elküldve** | Az üzenet megérkezett a szerverre | Üzenetállapot. A lezárult állapotok „-va, -ve” végű határozói igenevek |
| **Kézbesítve** | Az üzenet megérkezett a címzett eszközére | Üzenetállapot |
| **Elolvasva** | A címzett elolvasta az üzenetet | Üzenetállapot |
| **Olvasási visszaigazolások** | A beállítás, amely szabályozza, hogy az olvasási állapot látható-e mások számára | |
| **Szerkesztve** | Az üzenetet elküldése után módosították | Jelölés az üzenet mellett |
| **Lejár** | Az ismerőskérés lejárata | „{count} nap múlva lejár”, „Az ismerőskérés lejárt.” |
| **Ellenőrzött**, **Nem ellenőrzött** | Angolul „Verified”, „Unverified” | A kapcsoló felirata „Megjelölés ellenőrzöttként” |

## Beállítások és súgó

| Kifejezés | Jelentés | Használat |
|-----------|----------|-----------|
| **Profil és beállítások** | A beállítások képernyője | |
| **Profil** | A felhasználó megjelenített neve és profilképe | Csoportnál „csoportkép” |
| **Ön** | Angolul „You”, lap | A taglistában és a reakcióknál is. Menüútvonalban idézőjelben: az „Ön > Eszközök” menüpontra |
| **Saját jegyzetek** | Jegyzetcsevegés a saját eszközök között | Angolul „Notes to self” |
| **Biztonsági kód** | Kód, amelyet két ismerős összevet, hogy meggyőződjenek róla, hogy senki sem hallgatja le a csevegésüket | |
| **Végpontok közötti titkosítás** | Angolul „end-to-end encryption” | Jelzőként „végpontok közötti titkosítással védett”: „Az üzeneteket minden eszközön végpontok közötti titkosítás védi.” |
| **Meghívókód** | Az Air alkalmazáshoz való csatlakozáshoz szükséges kód | Mindig „meghívókód”, egybeírva. Nem „meghívási kód”. Az „invite” főnév megfelelője „meghívó” |
| **Eszközök** | Angolul „Devices”, sor | |
| **Társított eszközök** | Az ugyanabba a fiókba bejelentkezett többi eszköz | Az aktuális eszköz „Ez az eszköz” |
| **QR-kód** | Kód az eszköz társításához | Kötőjellel. „QR-kód beolvasása” |
| **Számkód** | Csak számjegyekből álló kód az eszköz társításához | Angolul „numeric code”. „Számkód megadása” |
| **Szerver** | A számítógép, amelyen a fiók található | Az Androidhoz igazodva nem „kiszolgáló”. A mező helyőrzője „DOMAINNÉV” |
| **Értesítések** | Angolul „notifications” | A „push notifications” megfelelője „leküldéses értesítések” |
| **Rendszerbeállítások** | A telefon vagy a táblagép saját beállításai | Nem az Air beállításai |
| **Naplók** | Diagnosztikai naplók | Angolul „logs”. „Naplók megosztása” |
| **Súgó** | Súgó és támogatás | |
| **Kapcsolatfelvétel az Air csapatával** | Kapcsolat a támogatási csapattal | Angolul „Contact Air” |
| **Licencek** | A nyílt forráskódú összetevők jogi adatai | |
| **Verzióinformáció** | Az alkalmazásverzió műszaki adatai | |
| **Beállítások** | Angolul „Preferences”, szakaszcím | Nem „preferenciák” |
| **Felhasználási feltételek** | Angolul „Terms of Use” | Dokumentumcím, csak az első szó nagybetűs |
| **OK** | Angolul „Okay”, gomb | |

## A fordítónak

- Az **Air** nevet nem fordítjuk és nem ragozzuk: „az Air alkalmazásban”, „Air-fiók”
- A **felhasználónév** emberek megtalálására szolgál, a **megjelenített név** a csevegésekben azonosítja őket
- Az **eltávolít** és a **töröl** az angol igét követi. A „remove” mindig „eltávolít”, a „delete” mindig „töröl”
- A **kapcsolatba lép** és az **ismerőskérés** emberekre vonatkozik, a **társít** eszközökre. A kettőt nem keverjük
- A **letiltás** és a **letiltás feloldása** minden szövegben ugyanaz, a párbeszédpanelek szövegében is
- A helyőrző után nem áll betű vagy kötőjel. A ragot az általános főnév kapja: „a(z) {displayName} felhasználót”
- Az „Ön” mindig nagybetűs, és csak akkor írjuk ki, ha az igealak nem elég
- A magyar mondat szórendje eltér az angoltól. Ne fordítson szó szerint, hanem építse újra a mondatot
- Ha az angol szöveg megváltozott, fordítsa újra a jelenlegi szövegből, és ne a régi fordítást javítgassa
