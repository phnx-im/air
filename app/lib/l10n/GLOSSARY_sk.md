# Glosár lokalizácie (slovenčina)

Tento glosár určuje základné pojmy rozhrania Air, aby preklady zostali jednotné.

Šablóna `app_en.arb` určuje, čo daný text hovorí. Glosár určuje, akými pojmami to hovorí. Ak si šablóna a glosár odporujú, nahláste konflikt a nevyberajte sami.

## Variant

Air používa spisovnú slovenčinu podľa Pravidiel slovenského pravopisu a Krátkeho slovníka slovenského jazyka. Kód prekladu je `sk` a výber jazyka zobrazuje „Slovenčina“.

Jazykový variant dostáva vlastné súbory, vlastný súbor ARB a vlastný glosár. So základným jazykom sa nemieša.

## Oslovenie používateľa

Air oslovuje používateľa vykaním vo všetkých textoch, tak ako Android a Microsoft. Forma sa medzi textami nemení.

Zámená vy, vás, vám, vami, váš a ich ďalšie tvary píšeme v strede vety malým písmenom, tak ako Android a Microsoft. Zvratné zámeno „svoj“ používame, keď je podmetom vety používateľ: „Zadajte svoj pozývací kód...“. Ak je podmetom niečo iné, píšeme „váš“: „Váš účet Air bol odstránený.“ Zámeno vynechávame, ak ho veta nepotrebuje: „Skontrolujte pripojenie k sieti“, nie „Skontrolujte svoje pripojenie k sieti“.

Tlačidlá a položky ponuky sú v neurčitku: „Zrušiť“, „Odstrániť“, „Odoslať“, „Skúsiť znova“. V neurčitku je aj nadpis dialógu bez otáznika: „Odobrať člena“, „Opustiť skupinu“. Pokyny a chybové hlásenia sú v rozkazovacom spôsobe s vykaním: „Skúste to znova.“, „Zadajte pozývací kód“.

Nadpis potvrdenia vo forme otázky začína slovom „Chcete“. Hneď za ním nasleduje neurčitok a potom predmet: „Chcete odstrániť správu?“, „Chcete zablokovať používateľa {displayName}?“. Tak to robí väčšina otázok v nadpisoch systému Android. Holý neurčitok s otáznikom („Odstrániť správu?“) nepoužívame.

Ustálené formulácie:

- „Are you sure you want to…“ je „Naozaj chcete …?“: „Naozaj chcete opustiť skupinu {chatName}?“
- „Failed to…“ a „Couldn't…“ je „Nepodarilo sa …“: „Nepodarilo sa odoslať správu. Skúste to znova.“
- „Something went wrong“ je „Niečo sa pokazilo“.
- „Try again.“ v pokyne je „Skúste to znova.“ Tlačidlo „Try again“ je „Skúsiť znova“.
- „To do X, do Y“ je „Ak chcete X, Y“: „Ak chcete toto zariadenie prepojiť, znova načítajte kódy a skúste to znova.“
- „If turned on, …“ je „Ak je táto možnosť zapnutá, …“.
- „Tap to …“ je „Klepnutím …“ s tvarom slovesa pre vy: „Klepnutím skopírujete“. Na počítači je to „Kliknutím skopírujete“.
- Prebiehajúca činnosť má zvratný tvar so „sa“: „Odosiela sa…“, „Pripája sa...“, „Účet sa odstraňuje“. Nie „Prebieha odosielanie“.
- Ak anglický text neobsahuje „please“, preklad nepridáva „prosím“.

Text, ktorý používateľ posiela priateľom (pozvánka skopírovaná do schránky), nikomu nevyká ani netyká. Používa neosobnú väzbu: „Píšme si v aplikácii Air: https://air.ms/download. Pozývací kód: {code}.“ a „Pridať sa možno pomocou jedného z týchto pozývacích kódov:“.

## Gramatický rod

Aplikácia nepozná rod používateľa ani osôb, ktorých mená sa dosadzujú do zástupných symbolov. Preto:

- Minulý čas inej osoby má tvar s „(a)“: „{user1} pridal(a) používateľa {user2}“, „{displayName} prijal(a) vašu žiadosť o kontakt.“ Tvar s „(a)“ platí len pre osoby, nikdy pre veci. Sloveso, ktorého ženský tvar mení kmeň („mohol, mohla“, „prišiel, prišla“), nahradíme iným slovesom.
- Minulý čas používateľa má pri vykaní tvar množného čísla a rod neprezrádza: „Odstránili ste túto správu.“, „Odoslali ste žiadosť o kontakt používateľovi {displayName}.“
- Prídavné mená a trpné príčastia majú pri vykaní jednotné číslo a rod („istý, istá“, „odobratý, odobratá“). O používateľovi ich preto nepoužívame: „Naozaj chcete zavrieť?“, nie „Ste si istý?“. „Čítať ich môžete iba vy.“, nie „Ste jediný, kto ich môže čítať.“
- O používateľovi nepoužívame ani podstatné mená mužského rodu: „Už nie ste v tejto konverzácii.“, nie „Už nie ste členom tejto konverzácie.“
- Podmieňovací spôsob („mohli by ste“) a budúci čas („budete dostávať“) rod neprezrádzajú a môžeme ich používať.
- Trpný rod o inej osobe má v podmete všeobecné podstatné meno a príčastie sa zhoduje s ním: „Používateľ {user1} bol pridaný do konverzácie“. Nie „{user1} bol(a) pridaný(-á) do konverzácie“.
- Zámená „on“, „ona“, „ho“, „ju“, „jeho“ a „jej“ o menovanej osobe prezrádzajú rod. Anglické „they“ a „them“ o jednej osobe je „táto osoba“ alebo zopakované všeobecné podstatné meno so zástupným symbolom. Ďalšie zámeno sa potom zhoduje so slovom „osoba“: „kým túto osobu neodblokujete“, „Táto osoba neuvidí, že ste ju zablokovali.“

## Skloňovanie a zástupné symboly

Aplikácia neskloňuje mená ani názvy v zástupných symboloch. Týka sa to zobrazovaných mien, názvov skupín a konverzácií, názvov zariadení a používateľských mien. Preto:

- Ako podmet stojí meno v nominatíve bez doplnkov: „{displayName} vám poslal(a) žiadosť o kontakt cez vaše používateľské meno {username}.“
- Ak by meno malo stáť v inom páde, pád preberá všeobecné podstatné meno pred zástupným symbolom a meno sa nemení: „používateľa {displayName}“, „od používateľa {displayName}“, „používateľovi {displayName}“, „v skupine {groupName}“, „zo skupiny {groupName}“, „cez skupinovú konverzáciu {groupName}“, „do konverzácie {chatTitle}“, „zariadenie {deviceName}“, „na používateľské meno {username}“.
- Všeobecné podstatné meno je predvolene „používateľ“. Ak anglický text hovorí „contact“, je ním „kontakt“: „Naozaj chcete odstrániť kontakt Air {displayName}?“. Pred názvom skupiny stojí „skupina“, pred názvom skupinovej konverzácie „skupinová konverzácia“, pred názvom konverzácie „konverzácia“, pred názvom zariadenia „zariadenie“ a pred používateľským menom „používateľské meno“. Pri premenovaní skupiny stojí pred novým názvom „názov“: „{user} zmenil(a) názov skupiny {old_name} na názov {new_name}“.
- K zástupnému symbolu nepripájame koncovky, ani priamo, ani za apostrofom či spojovníkom. Nepíšeme „{displayName}a“, „{displayName}'a“ ani „{displayName}-ovi“.
- Predložka nestojí priamo pred menom ani názvom. Medzi nimi je vždy všeobecné podstatné meno. Výnimkou sú čísla, dátumy a časy, napríklad `o {count} dní` a `{date} o {time}`. Výnimkou je aj citovaný text správy v úvodzovkách, napríklad `reagoval(a) {emoji} na „{message}“`.
- Zoznam mien stojí za dvojbodkou: „nepodarilo sa pridať týchto ľudí: {memberNames}“. Príjemcov zdieľania uvádza „Komu:“, napríklad „Komu: {first} a {second}“.
- Text odkazu, ktorý sa vkladá do inej vety, má jeden pevný tvar. Veta sa preto stavia tak, aby text odkazu stál v nominatíve alebo v páde s rovnakým tvarom: „Vytvorením účtu prijímate naše {termsOfUseLink}.“ s textom odkazu „Podmienky používania“. Pri „súhlasíte s našimi …“ by text odkazu musel byť v inštrumentáli.

## Veľké písmená

Platí slovenský pravopis, nie anglický. V nadpisoch a na tlačidlách píšeme veľké písmeno iba na začiatku a vo vlastných menách, aj keď anglická šablóna píše veľkým písmenom každé slovo: „Pozývacie kódy“, „Bezpečnostný kód“. Názvy dní, mesiacov a jazykov píšeme malým písmenom: „pondelok“, „angličtina“. Výnimkou je samostatný názov jazyka vo výbere jazyka, ktorý stojí na začiatku: „Slovenčina“. Názvy dokumentov ako „Podmienky používania“ majú veľké písmeno iba v prvom slove. Zámená vykania píšeme malým písmenom, ako opisuje časť o oslovení.

Slová „internet“ a „schránka“ píšeme malým písmenom, tak ako Android. Názvy produktov a klávesov si ponechávajú veľké písmená: App Store, Google Play, Microsoft Store, Enter.

## Interpunkcia

Úvodzovky sú „…“, s dolnou otváracou a hornou zatváracou. Vnútorné úvodzovky sú ‚…‘. Anglické "..." a “...” v preklade nahrádzame za „...“. Výnimkou je `deleteAccountScreen_confirmationInputLabel`, kde slovo 'delete' zostáva nepreložené v rovných apostrofoch, lebo aplikácia porovnáva presne toto slovo.

Názov tlačidla, karty alebo možnosti vo vete stojí v úvodzovkách, aj keď ich šablóna nemá: klepnite na „Prepojiť zariadenie“. Android a Microsoft názvy prvkov rozhrania do úvodzoviek nedávajú. Air ich tam dáva, aby bolo jasné, ktorý prvok treba hľadať.

Čiarka stojí pred vedľajšou vetou a pred spojkami ako „že“, „ktorý“, „aby“, „ak“, „keď“, „kým“ a „či“, aj keď anglická veta čiarku nemá: „Skontrolujte, či je kód správny.“ Pred „a“ a „alebo“ na konci výpočtu čiarka nestojí, aj keď ju angličtina má: „Pridajte, zmeňte alebo odoberte používateľské mená“.

Text končí rovnakým znakom ako originál. Môže to byť bodka, otáznik, výkričník alebo dvojbodka. Ak originál na konci znak nemá, nemá ho ani preklad. Tri bodky zodpovedajú zápisu v šablóne. Ak má šablóna tri samostatné bodky „...“, má ich aj preklad. Ak má jeden znak „…“, má ho aj preklad.

Anglickú dlhú pomlčku nahrádzame čiarkou alebo zátvorkou. Ak je pomlčka nevyhnutná, píšeme krátku pomlčku s medzerami. V zátvorkách nie sú medzery: „(povinné)“.

Oddeľovač v ceste ponukou zostáva taký istý ako v šablóne, napríklad „>“ alebo šípka.

## Čísla a jednotky

Medzi číslom a jednotkou stojí medzera: „5 MB“. Jednotky bajtov sú B, kB, MB, GB, TB, PB, EB, ZB a YB, s malým „k“. Desatinným oddeľovačom je čiarka, ktorú formátuje aplikácia.

Časová značka pre minúty je „{count} min“ bez bodky. „min“ je značka jednotky, nie skratka. Dátum a čas spája predložka „o“: „{date} o {time}“.

## Množné číslo

Slovenčina používa kategórie CLDR `one`, `few`, `many` a `other`. Pre celé čísla `one` zahŕňa iba 1 („1 zariadenie“). `few` zahŕňa iba 2, 3 a 4, nie 22 ani 23 („3 zariadenia“). `other` zahŕňa 0 a všetky čísla od 5 („5 zariadení“, „22 zariadení“). `many` zahŕňa iba desatinné čísla. Všetky počty v Air sú celé čísla, preto vetvu `many` nepíšeme. Vetva `other` je povinná, bez nej kontrola neprejde. Vetvu `=0` formulujeme bez čísla, ak to znie lepšie: „Nie je prepojené žiadne zariadenie.“

Sloveso sa zhoduje podľa vetvy. Pri `one` je v jednotnom čísle, pri `few` v množnom čísle a pri `other` v jednotnom čísle stredného rodu: „Zostáva {count} úprava“, „Zostávajú {count} úpravy“, „Zostáva {count} úprav“. Celý text so všetkými vetvami vyzerá takto:

`{count, plural, =0 {Nie je prepojené žiadne zariadenie.} one {{count} prepojené zariadenie.} few {{count} prepojené zariadenia.} other {{count} prepojených zariadení.}}`

Ak je text vo všetkých tvaroch rovnaký, stačí jedna vetva `other`.

Vetvy `=1` a `=2` zo šablóny zachovávame, napríklad v `shareScreen_recipients`. Nástroj `flutter gen-l10n` ich mapuje na kategórie `one` a `two`. To je v slovenčine bezpečné, lebo `one` zahŕňa iba 1 a kategória `two` v slovenčine neexistuje.

## Air

„Air“ sa neprekladá ani neskloňuje. Nepíšeme „Airu“, „v Airi“ ani „Air-u“ a netvoríme prídavné meno „airový“. Ako podmet v nominatíve stojí holé „Air“: „Air nikdy nevidí obsah konverzácií.“

Ak treba iný pád, pád preberá všeobecné podstatné meno pred názvom Air. Predvolene je to „aplikácia“: „v aplikácii Air“, „do aplikácie Air“, „Otvorte aplikáciu Air“. Ak sa so slovom Air musí zhodovať príčastie alebo prídavné meno, podmetom je „aplikácia Air“. Ak Air označuje ľudí, ktorí za aplikáciou stoja, všeobecným podstatným menom je „tím“: „Kontaktovať tím Air“, „pomôže to tímu Air opraviť chyby“.

„Air account“ je „účet Air“, „Air contact“ je „kontakt Air“, „on Air“ je „v aplikácii Air“, „Join Air“ je „Pridať sa k aplikácii Air“, „Share to Air“ je „Zdieľať do aplikácie Air“ a „Contact Air“ je „Kontaktovať tím Air“.

Rovnako postupujeme pri iných názvoch produktov. Názov sa nemení a pád preberá všeobecné podstatné meno: „Otvorte obchod Google Play“, „v obchode App Store“.

## Základné pojmy

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Air** | Názov aplikácie | Neprekladá sa ani neskloňuje |
| **Účet** | Účet používateľa v Air | „účet Air“. Nie „konto“ |
| **Používateľské meno** | Jedinečné meno, ktoré používateľ zdieľa, aby s ním iní mohli nadviazať kontakt | Len na nadviazanie kontaktu. Množné číslo „používateľské mená“ |
| **Zobrazované meno** | Meno, ktoré ostatní vidia v konverzáciách | Angl. „display name“. Nie je to používateľské meno. Nie „prezývka“ ani „meno profilu“ |
| **Konverzácia** | Výmena správ medzi dvoma alebo viacerými ľuďmi | Angl. „chat“. Množné číslo „konverzácie“. Nie „chat“, „čet“ ani „rozhovor“. Sloveso „chat“ je „písať si“: „Píšme si v aplikácii Air“ |
| **Kontakt** | Iný používateľ, s ktorým si môžete písať | „kontakt Air“ |
| **Člen** | Účastník skupinovej konverzácie | V skupinách. Aj o ženách. Nie vo vetách o používateľovi |
| **Osoba, ľudia** | Angl. „person, people“ | „Pridať ľudí“, „1 osoba“, „2 osoby“, „5 osôb“. Aj za „they“ a „them“ o jednej osobe |
| **Používateľ** | Ktokoľvek, kto používa Air | Predvolené všeobecné podstatné meno pred zástupným symbolom. Nie „užívateľ“ |
| **Aplikácia** | Angl. „app“ | „aplikácia Air“. Nie „apka“ |

## Správy

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Správa** | Text, obrázok alebo súbor odoslaný v konverzácii | |
| **Odstrániť pre mňa**, **Odstrániť pre všetkých** | Odstránenie správy len z vlastných zariadení alebo u všetkých v konverzácii | |
| **Koncept** | Napísaná, ale neodoslaná správa | V zozname konverzácií |
| **Príloha** | Súbor alebo obrázok odoslaný so správou | |
| **Napísať** | Angl. „compose“ | „Napísať e-mail“ |
| **Upraviť** | Zmena už odoslanej správy | Podstatné meno „úprava“, „História úprav“. Označenie pri správe „Upravené“. Angl. „change“ je „Zmeniť“: „Zmeniť názov skupiny“ |
| **Odpovedať** | Odpoveď na konkrétnu správu | |
| **Reagovať** | Pridanie emoji k správe | V texte o inej osobe „reagoval(a)“, o používateľovi „reagovali ste“ |
| **Emoji** | Obrázkový znak | Stredný rod, neskloňuje sa: „toto emoji“, „žiadne emoji“. Nie „emotikon“ ani „smajlík“ |
| **Skupina** | Konverzácia s viacerými členmi | Samotná konverzácia je „skupinová konverzácia“ |

## Akcie a rozhranie

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Žiadosť o kontakt** | Žiadosť odoslaná cez používateľské meno alebo cez skupinu | Angl. „contact request“. Angl. „connect“ o ľuďoch je „nadviazať kontakt“, stav „byť v kontakte“. Nikdy „pripojiť“ ani „prepojiť“ |
| **Pridať** | Pridanie niekoho do skupiny alebo do kontaktov | |
| **Odobrať** | Angl. „remove“ | Odobratie človeka zo skupiny, ale aj používateľského mena, reakcie a použitých kódov. Nedokonavý tvar „odoberať“ |
| **Odstrániť** | Angl. „delete“ | Trvalé odstránenie obsahu, napríklad správy, konverzácie, kontaktu alebo účtu. Nedokonavý tvar „odstraňovať“. Nie „vymazať“ ani „zmazať“ |
| **Opustiť** | Vlastný odchod zo skupiny | „Opustiť skupinu“. Na rozdiel od odobratia, ktoré sa týka inej osoby |
| **Zablokovať** | Zastavenie správ od niekoho | |
| **Odblokovať** | Zrušenie blokovania | Rovnaké slovo na tlačidlách aj v texte dialógov |
| **Stlmiť** | Vypnutie upozornení konverzácie | „Chcete stlmiť konverzáciu?“. Nie „vypnúť zvuk“ |
| **Zrušiť stlmenie** | Opätovné zapnutie upozornení | Vždy toto spojenie |
| **Prepojiť** | Udelenie prístupu k účtu ďalšiemu zariadeniu | Len o zariadeniach. Podstatné meno „prepojenie“, priebeh „prepájanie“. „Prepojené zariadenia“, nie Android „Pripojené zariadenia“ |
| **Odpojiť** | Odobratie prístupu prepojenému zariadeniu | Len o zariadeniach. Podstatné meno „odpojenie“. Nie „Zrušiť prepojenie“, lebo v tom istom dialógu stojí tlačidlo „Zrušiť“ (Cancel). Air nemá funkciu Bluetooth, s ktorou by sa „odpojiť“ zamieňalo |
| **Pripojiť sa** | Sieťové spojenie so serverom | Len o sieti a serveri: „Pripája sa...“, „pripojenie k sieti“ |
| **Prijať** | Prijatie žiadosti o kontakt | |
| **Odmietnuť** | Odmietnutie žiadosti o kontakt | Odosielateľ sa o tom nedozvie |
| **Odvolať** | Zrušenie odoslanej žiadosti o kontakt | „Odvolať žiadosť“. Nie „stiahnuť“, ktoré znamená sťahovanie, ani „zrušiť“, ktoré je tlačidlo Cancel |
| **Nahlásiť spam** | Označenie niekoho ako odosielateľa nevyžiadaných správ | Moderovanie |
| **Klepnúť** | Angl. „tap“ | „Klepnite na“, „Klepnutím zobrazíte“. Telefóny a tablety. Aj v texte o inom zariadení. Nie „ťuknúť“ ani „dotknúť sa“ |
| **Kliknúť** | Angl. „click“ | Počítač, kľúče `_desktop`: „Kliknite na“, „Kliknutím zobrazíte“ |
| **Odkaz** | Angl. „link“ na webovú adresu | „Chcete otvoriť odkaz?“, „ukážky odkazov“. Nezamieňať s „prepojiť“, ktoré sa týka zariadení |
| **Pridať sa** | Angl. „join“ | „Pridať sa k aplikácii Air“. Nie „pripojiť sa“ |
| **Spojovník** | Znak „-“ v používateľskom mene | Angl. „dash“ v textoch o používateľských menách. Nie „pomlčka“, čo je znak „–“ |
| **Bežné tlačidlá** | Cancel, Save, Close, Open, Next, Done, Confirm, Send, Copy, Share | „Zrušiť“, „Uložiť“, „Zavrieť“, „Otvoriť“, „Ďalej“, „Hotovo“, „Potvrdiť“, „Odoslať“, „Skopírovať“, „Zdieľať“ |
| **Hľadať** | Pole na vyhľadávanie | „Hľadať balíky“, „Hľadať emoji“ |

## Súbory a údaje

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Jednotky bajtov** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Medzera medzi číslom a jednotkou |
| **Veľkosť prílohy** | Veľkosť nahrávaného súboru | „Príloha je príliš veľká.“ |
| **Nahrať** | Odoslanie súboru na server | Angl. „upload“. Podstatné meno „nahrávanie“. „Stiahnuť“ znamená sťahovanie, ktoré žiadny text nepotrebuje |
| **Obrázky** | Výber obrázka z galérie | „Fotoaparát“ na nasnímanie novej fotky |
| **Fotoaparát** | Angl. „camera“ | Ako Android. Aj v texte o povolení. Nie „kamera“ |
| **Profilová fotka** | Angl. „profile picture“ | Skupina má „fotku skupiny“. Nie „profilový obrázok“ |
| **GIF** | Animovaný obrázok | Neskloňuje sa: „animácie GIF“, „automatické prehrávanie animácií GIF“ |

## Stav a čas

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Teraz** | Práve teraz | Časová značka veľmi novej správy |
| **{count} min** | Pred niekoľkými minútami | Krátko, bez bodky |
| **Dnes**, **Včera** | Dnešný a predchádzajúci deň | Oddeľovače dátumov v zozname správ |
| **Odosiela sa** | Správa je na ceste na server | Stav správy |
| **Nepodarilo sa odoslať** | Správu sa nepodarilo odoslať | Stav správy |
| **Odoslané** | Správa dorazila na server | Stav správy. Stavy majú stredný rod |
| **Doručené** | Správa dorazila do zariadenia príjemcu | Stav správy |
| **Prečítané** | Príjemca správu videl | Stav správy |
| **Potvrdenia o prečítaní** | Nastavenie, ktoré určuje, či sa stav prečítania zdieľa | |
| **Upravené** | Správa bola po odoslaní zmenená | Označenie pri správe. Stredný rod ako ostatné stavy |
| **Overené**, **Neoverené** | Stav kontaktu po porovnaní bezpečnostného kódu | Stredný rod ako ostatné stavy. Vo vete sa zhoduje s „kontakt“: „Kontakt {displayName} ste označili ako overený.“ Tlačidlo je „Označiť kontakt ako overený“, lebo samotné „ako overené“ by sa nezhodovalo so žiadnym slovom |
| **Vyprší** | Vypršanie platnosti žiadosti o kontakt | „Vyprší o 3 dni“, „Platnosť žiadosti o kontakt vypršala.“, „žiadosti o kontakt s vypršanou platnosťou“ |

## Nastavenia a pomoc

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Profil a nastavenia** | Obrazovka nastavení | Nastavenia telefónu alebo počítača sú „nastavenia systému“ |
| **Vy** | Angl. „You“, karta | Aj v zozname členov, pri reakciách a v náhľadoch: „Vy“ |
| **Profil**, **Predvoľby**, **Pre vývojárov**, **Účet** | Sekcie na karte „Vy“ | |
| **Poznámky pre seba** | Konverzácia s poznámkami medzi vlastnými zariadeniami | Angl. „Notes to self“ |
| **Bezpečnostný kód** | Kód, ktorý porovnávajú dva kontakty, aby si overili, že konverzáciu nikto neodpočúva | |
| **Šifrovanie end-to-end** | Angl. „end-to-end encryption“ | Ako Android. Prídavné meno nahrádza spojenie „chránené šifrovaním end-to-end“: „Správy sú na všetkých zariadeniach chránené šifrovaním end-to-end.“ |
| **Pozývací kód** | Kód potrebný na pridanie sa k aplikácii Air | Vždy „pozývací kód“. Angl. „invites“ sú „pozvánky“ |
| **Zariadenia** | Angl. „Devices“, riadok | |
| **Prepojené zariadenia** | Ostatné zariadenia prihlásené do toho istého účtu | Aktuálne zariadenie je „Toto zariadenie“ |
| **QR kód** | Kód na prepojenie zariadenia | „Naskenujte QR kód“ |
| **Číselný kód** | Kód zo samých číslic na prepojenie zariadenia | |
| **Server** | Počítač, na ktorom je účet | |
| **Upozornenia** | Angl. „notifications“ | Angl. „push notifications“ sú „push upozornenia“. Nie „notifikácie“ |
| **Denníky** | Diagnostické denníky | Angl. „logs“. Nie „logy“ ani „protokoly“ |
| **Aktualizovať**, **aktualizácia** | Inštalácia novej verzie aplikácie | „Aktualizujte aplikáciu Air“, „Vyžaduje sa aktualizácia softvéru“ |
| **Resetovať** | Návrat zariadenia do pôvodného stavu po odstránení účtu | Ako Android. Nie „obnoviť“ |
| **Pomocník** | Pomoc a podpora | Ako Android a Microsoft |
| **Kontaktovať tím Air** | Kontakt s tímom podpory | |
| **Licencie** | Právne informácie o komponentoch s otvoreným zdrojovým kódom | |
| **Informácie o verzii** | Technické údaje o verzii aplikácie | |
| **Skopírované do schránky** | Potvrdenie po skopírovaní | |
| **OK** | Angl. „Okay“, tlačidlo | |

## Pre prekladateľa

- **Air** sa neprekladá ani neskloňuje. Pád preberá „aplikácia“, „účet“, „kontakt“ alebo „tím“
- **Používateľské meno** slúži na hľadanie ľudí, **zobrazované meno** na ich rozpoznanie v konverzáciách
- **Odobrať** a **odstrániť** nasledujú anglické sloveso. „Remove“ je vždy „odobrať“ a „delete“ vždy „odstrániť“
- **Nadviazať kontakt** a **žiadosť o kontakt** sa týkajú ľudí, **prepojiť** sa týka zariadení a **pripojiť sa** siete. Tieto pojmy nemiešame
- **Zablokovať** a **odblokovať** sú rovnaké vo všetkých textoch, aj v dialógoch
- Otázka v nadpise potvrdenia začína „Chcete“ a hneď za ním stojí neurčitok
- Minulý čas inej osoby má tvar s „(a)“. Činnosti používateľa majú tvar „odstránili ste“. Prídavné mená a trpné príčastia o používateľovi nepoužívame
- Pád preberá všeobecné podstatné meno pred zástupným symbolom: „používateľa {displayName}“
- Ak sa anglický text zmenil, preložte ho nanovo a neopravujte starý preklad
