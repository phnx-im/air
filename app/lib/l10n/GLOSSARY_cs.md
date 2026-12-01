# Glosář lokalizace (čeština)

Tento glosář stanovuje základní pojmy rozhraní aplikace Air, aby překlady zůstaly jednotné.

Šablona `app_en.arb` určuje, co text říká. Glosář určuje, jakými pojmy to říká. Pokud si šablona a glosář odporují, nahlaste rozpor a nevybírejte sami jednu z možností.

## Varianta

Air používá spisovnou češtinu podle Pravidel českého pravopisu a Internetové jazykové příručky Ústavu pro jazyk český AV ČR. Kód překladu je `cs` a výběr jazyka zobrazuje „Čeština“.

Jazyková varianta dostává vlastní soubory, vlastní soubor ARB a vlastní glosář. S výchozím jazykem se nemísí.

Slovní zásoba je neutrální a spisovná, jako v Androidu: „mohou“, „budete moci“, „pokud chcete“, „už“, „teď“. Hovorové tvary („můžou“, „moct“) ani knižní tvary („jež“, „chcete-li“) nepoužíváme.

## Oslovení

Air uživateli vyká ve všech textech, stejně jako Android a Microsoft. Forma se mezi texty nemění.

Zájmena, která označují uživatele, píšeme uprostřed věty malým písmenem: vy, vás, vám, vámi, váš, vaše, vašeho a další tvary. Tak to dělají Android i Microsoft. Velké písmeno má jen název karty „Vy“. Pokud je uživatel podmětem věty, použijte zvratné „svůj“: „Vyberte server, na kterém chcete vytvořit svůj účet.“ Přivlastňovací zájmeno často můžete vynechat, protože angličtina ho používá víc než čeština: „Na starém zařízení otevřete aplikaci Air“.

Tlačítka a položky nabídky jsou v infinitivu: „Zrušit“, „Smazat“, „Odeslat“, „Zkusit znovu“. Tak to dělá Android.

Název potvrzovacího dialogu ve formě otázky je infinitiv s otazníkem: „Smazat zprávu?“, „Zablokovat uživatele {displayName}?“. Android to dělá stejně („Zapomenout síť?“).

Pokyny a chybové zprávy jsou v rozkazovacím způsobu 2. osoby množného čísla: „Zkuste to znovu.“, „Zadejte kód pozvánky“.

Nadpisy sekcí a řádky nastavení jsou podstatná jména: „Účet“, „Nápověda“, „Potvrzení o přečtení“. Přepínač, který popisuje trvalé chování, má nedokonavý infinitiv: „Odesílat klávesou Enter“, „Vytvářet náhledy odkazů“.

Ustálené formulace:

- „Are you sure you want to…“ je „Opravdu chcete …?“: „Opravdu chcete odebrat uživatele {displayName} ze skupiny?“
- „Failed to…“ a „Couldn't…“ jsou „… se nepodařilo …“: „Zprávu se nepodařilo odeslat. Zkuste to znovu.“ Pokud angličtina činnost pojmenuje podstatným jménem, je to „… se nezdařilo“: „Přejmenování se nezdařilo.“
- „Something went wrong“ je „Něco se pokazilo“.
- Probíhající činnost je podstatné jméno slovesné: „Odesílání…“, „Připojování...“.
- „If turned on, …“ je „Pokud je tato možnost zapnutá, …“.
- „Tap to …“ je „Klepnutím …“ s 2. osobou budoucího času: „Klepnutím zkopírujete“. Na počítači „Kliknutím zkopírujete“.
- Účelové „To …, …“ a „… to …“, kde činnost dělá uživatel, je „Pokud chcete …, …“: „Pokud chcete pokračovat, aktualizujte aplikaci Air.“ Vazbu „pro“ s podstatným jménem slovesným používáme jen v krátkém popisku pole: „Pro potvrzení napište 'delete'.“ Text pro přátele ve schránce nikoho neoslovuje: „K připojení stačí jeden z těchto kódů pozvánek:“
- „(required)“ je „(povinné)“ a „(optional)“ je „(nepovinné)“.
- Pokud anglický text neobsahuje „please“, překlad nepřidává „prosím“.

Text, který uživatel posílá přátelům (pozvánka zkopírovaná do schránky), nikoho nevyká ani netyká. Používá neosobní vazbu: „Pojďme si psát v aplikaci Air: https://air.ms/download. Kód pozvánky: {code}.“

## Gramatický rod

Aplikace nezná pohlaví uživatele ani osob, jejichž jména vkládá do zástupných symbolů. Proto:

- Minulý čas jiné osoby má tvar s „(a)“: „{user1} přidal(a) uživatele {user2}“, „{displayName} přijal(a) vaši žádost o kontakt.“ Tvar s „(a)“ platí jen pro osoby, nikdy pro věci. Volte slovesa, jejichž ženský tvar jen přidá „a“: „{user} opustil(a) skupinu“, ne „odešel/odešla ze skupiny“.
- Trpný rod jiné osoby nese obecné podstatné jméno a shoduje se s ním: „Uživatel {user1} byl přidán do chatu“, „Uživatel {user1} byl odebrán z chatu“. Ne „{user1} byl(a) přidán(a)“. Mužský rod slova „uživatel“ je podle Microsoftu neutrální tvar pro všechny.
- Budoucí čas tvoříme s infinitivem, který rod nemá: „budete dostávat“, „budete moci“.
- Podmiňovací způsob („mohl byste“, „mohli byste“) rod má. Použijte „můžete“ nebo „lze“.
- Žádná přídavná jména ani příčestí o uživateli: „Opravdu chcete zavřít?“, ne „Jste si jistý?“. To platí i pro „sám“, „sama“, „sami“ a „jediný“: „Žádost o kontakt nemůžete poslat sobě.“, „číst je můžete jen vy“.
- Žádná podstatná jména mužského rodu o uživateli: „Do tohoto chatu už nepatříte.“, ne „Už nejste členem tohoto chatu.“
- Zájmena „on“, „ona“, „ho“, „ji“, „jí“, „jeho“ a „její“ prozrazují u lidí pohlaví. Anglické „they“ a „them“ o jedné osobě je „tato osoba“ v potřebném pádě: „dokud tuto osobu neodblokujete“, „pošlete této osobě novou žádost“. Zájmeno „ji“ nepoužíváme ani s odkazem na slovo „osoba“, protože se čte jako „ona“.
- Pravidlo platí jen pro lidi. U věcí, jako je uživatelské jméno, kód, aplikace nebo adresa URL, používáme tato zájmena běžně: „Zkontrolujte ho a zkuste to znovu.“, „Pokud chcete aplikaci Air dál používat, aktualizujte ji“.

### Minulé činnosti uživatele

Spisovné vykání jedné osobě má v minulém čase jednotné číslo příčestí, a tím i rod: „smazal jste“, „smazala jste“. Tvar „smazali jste“ patří oslovení více osob. Air proto nepoužívá žádný z těchto tvarů, ani „smazal(a) jste“. Minulou činnost uživatele vyjadřuje jedním z těchto způsobů:

- trpný rod s věcí jako podmětem: „Tato zpráva byla smazána.“
- neosobní tvar středního rodu ve stavech a krátkých potvrzeních: „Odesláno“, „Zkopírováno do schránky“
- přítomný čas nebo stav, pokud to význam dovolí: „Do tohoto chatu už nepatříte.“
- přivlastňovací „váš“ s podstatným jménem: „Vaše reakce“

Událost v minulosti má krátký tvar s „byl“: „byla smazána“. Stav má dlouhý tvar přídavného jména, jak doporučuje Microsoft: „je vyčerpaný“, „je zapnutá“. Limit, který se obnovuje (denní limit žádostí), „je vyčerpaný“. U stropu počtu (limit zařízení) píšeme „Byl dosažen limit zařízení“, jako Android.

Časté případy ze šablony:

| Angličtina | Čeština | Způsob |
|------------|---------|--------|
| Sent | Odesláno | Neosobní tvar |
| You sent a contact request | Žádost o kontakt byla odeslána | Trpný rod |
| You sent a contact request to {displayName}. | Uživateli {displayName} byla odeslána žádost o kontakt. | Trpný rod |
| You deleted this message. | Tato zpráva byla smazána. | Trpný rod. O jiné osobě: {senderName} smazal(a) tuto zprávu. |
| They won’t be able to see that you blocked them. | Tato osoba neuvidí, že je zablokovaná. | Stav |
| Leave group | Opustit skupinu | Infinitiv. O jiné osobě: {user} opustil(a) skupinu |
| You're no longer a member of this chat. | Do tohoto chatu už nepatříte. | Přítomný čas |
| You linked a new device named {device} to your account. {viewDevicesAction} | S vaším účtem bylo propojeno nové zařízení {device}. {viewDevicesAction} | Trpný rod |
| You unlinked the device {device} from your account. {viewDevicesAction} | Zařízení {device} bylo odpojeno od vašeho účtu. {viewDevicesAction} | Trpný rod |
| You accepted {displayName}'s contact request made through a mutual group chat. | Byla přijata žádost o kontakt od uživatele {displayName} přes společný skupinový chat. | Trpný rod |
| You marked {displayName} as verified. | Uživatel {displayName} byl označen jako ověřený. | Trpný rod |
| You reacted {emoji} to "{message}" | Vaše reakce {emoji} na „{message}“ | „Váš“ s podstatným jménem |
| You've reached today's limit for contact requests. Try again tomorrow. | Dnešní limit žádostí o kontakt je vyčerpaný. Zkuste to znovu zítra. | Stav |
| If you didn't allow push notifications for Air, … | Pokud aplikace Air nemá povolená nabízená oznámení, … | Stav |

V popisu potvrzení o přečtení vyjadřuje „you’ve read their messages“ stav zpráv: „Pokud je tato možnost zapnutá, ostatní uvidí, zda jsou jejich zprávy přečtené, a vy uvidíte, zda jsou přečtené ty vaše.“

## Skloňování a zástupné symboly

Aplikace jména a názvy v zástupných symbolech neskloňuje. Proto:

- Jako podmět stojí jméno v 1. pádě bez doplňku: „{displayName} vám poslal(a) žádost o kontakt přes vaše uživatelské jméno {username}.“
- Pokud by jméno mělo stát v jiném pádě, pád nese obecné podstatné jméno před zástupným symbolem a jméno se nemění: „uživatele {displayName}“, „od uživatele {displayName}“, „uživateli {displayName}“, „s uživatelem {displayName}“, „ve skupině {groupName}“, „ze skupiny {groupName}“, „do chatu {chatTitle}“, „zařízení {deviceName}“, „na uživatelské jméno {username}“.
- Obecné podstatné jméno je ve výchozím stavu „uživatel“. Pokud anglický text říká „contact“, je jím „kontakt“: „Opravdu chcete smazat kontakt Air {displayName}?“ Před názvem skupiny stojí „skupina“, nebo „skupinový chat“, pokud angličtina říká „group chat“. Před názvem chatu stojí „chat“, před názvem zařízení „zařízení“ a před uživatelským jménem „uživatelské jméno“.
- K zástupnému symbolu nic nepřipojujeme, ani přímo, ani za apostrof nebo spojovník. Nepíšeme „{displayName}a“, „{displayName}'ovi“ ani „{displayName}-ovi“.
- Předložka nestojí přímo před jménem ani názvem. Mezi nimi je vždy obecné podstatné jméno: „{user} změnil(a) název skupiny {old_name} na název {new_name}“. Výjimkou jsou čísla, data a časy: „za {count} dní“, „{date} v {time}“.
- Seznam jmen stojí za dvojtečkou v 1. pádě, jak to pro zástupné symboly doporučuje Microsoft: „Vaše skupina {groupName} byla vytvořena, ale tyto osoby se nepodařilo přidat: {memberNames}.“, „Komu: {first} a {second}“.
- Zástupné symboly `{termsOfUseLink}` a `{settingsLink}` vyplňuje text odkazu z vlastního klíče. Pád, který věta potřebuje, nese tento text. Věta „Vytvořením účtu souhlasíte s našimi {termsOfUseLink}.“ proto potřebuje text odkazu „Podmínkami použití“.

## Velká písmena

Platí český pravopis, ne anglický. V nadpisech a na tlačítkách píšeme velké písmeno jen u prvního slova a u vlastních jmen, i když anglická šablona píše velké písmeno u každého slova: „Kódy pozvánek“, „Bezpečnostní kód“. Názvy dnů, měsíců a jazyků píšeme malým písmenem: „Do nejbližšího pondělí“, „čeština“. Název jazyka ve výběru jazyka je samostatný popisek, proto „Čeština“. Názvy dokumentů, jako „Podmínky použití“, mají velké písmeno jen u prvního slova. Text, který šablona píše velkými písmeny, píšeme také velkými písmeny: „NÁZEV DOMÉNY“. Zájmena označující uživatele píšeme malým písmenem, jak je popsáno výše.

## Interpunkce

Uvozovky jsou „…“, dolní otevírací a horní zavírací (U+201E a U+201C). Vnitřní uvozovky jsou ‚…‘. Anglické "..." a “...” v překladu nahrazujeme „...“. Výjimkou je `deleteAccountScreen_confirmationInputLabel`, kde slovo 'delete' zůstává nepřeložené v rovných apostrofech, protože aplikace porovnává přesně toto slovo: „Pro potvrzení napište 'delete'.“

Název tlačítka, karty nebo možnosti ve větě stojí v uvozovkách, i když je šablona nemá: klepněte na „Propojit zařízení“. Každý krok cesty nabídkou má vlastní uvozovky: přejděte na „Vy“ > „Zařízení“. Oddělovač v cestě nabídkou zůstává stejný jako v šabloně, včetně znaku šipky.

Čárka odděluje vedlejší větu a stojí před spojkami „že“, „který“, „aby“, „pokud“, „když“, „zda“, „dokud“ a „jakmile“, i když anglická věta čárku nemá: „Psát si budete moci, jakmile tato osoba žádost přijme.“

Text končí stejným znakem jako originál. Může to být tečka, otazník, vykřičník nebo dvojtečka. Pokud originál na konci znak nemá, překlad ho také nemá. To platí i pro zkratky: „{count} min“ bez tečky. Výpustka odpovídá zápisu v šabloně. Pokud šablona má tři tečky „...“, překlad je má také. Pokud má jeden znak „…“, překlad ho má také.

Dlouhou pomlčku čeština nepoužívá. Dlouhou pomlčku ze šablony nahraďte čárkou, závorkou nebo novou větou.

Mezery jsou obyčejné. Nezlomitelné mezery po jednopísmenných předložkách do souborů ARB nevkládáme.

## Čísla a jednotky

Mezi číslem a jednotkou je mezera: „5 MB“. Jednotky bajtů jsou B, kB, MB, GB, TB, PB, EB, ZB a YB, s malým „k“. Desetinnou čárku formátuje aplikace.

Časový údaj pro minuty je „{count} min“, bez tečky.

Číslice ze šablony zůstávají číslicemi: „Můžete mít až 5 uživatelských jmen.“, „8 hodin“.

## Množné číslo

Čeština používá kategorie CLDR `one`, `few`, `many` a `other`. Pro celá čísla `one` zahrnuje jen 1 („1 den“), `few` čísla 2, 3 a 4 („3 dny“) a `other` všechna ostatní celá čísla včetně 0 („5 dní“). `many` zahrnuje desetinná čísla a má 2. pád jednotného čísla („1,5 dne“). Počty v Air jsou celá čísla, a proto se `many` nezobrazí. Píšeme ho přesto, stejně jako Android. Větev `other` je povinná, bez ní kontrola neprojde.

Sloveso a přídavné jméno se řídí stejnou kategorií jako podstatné jméno:

`{count, plural, one {Zbývá {count} úprava} few {Zbývají {count} úpravy} many {Zbývá {count} úpravy} other {Zbývá {count} úprav}}`

Větev `=0` formulujeme bez čísla, pokud to zní lépe: „Není propojeno žádné zařízení.“ Pokud je text ve všech tvarech stejný, stačí jedna větev `other`. Shodě se můžete vyhnout dvojtečkou: „Propojená zařízení: {count} z {maxDevices}.“ Větve `=1` a `=2` ze šablony zachováváme.

## Air

„Air“ se nepřekládá a neskloňuje. Nepíšeme „Airu“, „Airem“ ani „v Airu“. Pokud věta potřebuje jiný pád než 1., pád nese obecné podstatné jméno před názvem: „aplikace Air“ („v aplikaci Air“, „do aplikace Air“, „Otevřete aplikaci Air“), „účet Air“, „kontakt Air“ a pro lidi, kteří aplikaci vyvíjejí, „tým Air“. Jako podmět v 1. pádě může Air stát bez doplňku: „Air nikdy nevidí obsah chatů.“ Pokud by se s názvem musel shodovat minulý čas nebo přídavné jméno, použijte „aplikace Air“.

„Air account“ je „účet Air“, „Air contact“ je „kontakt Air“, „on Air“ je „v aplikaci Air“, „Join Air“ je „Připojit se k aplikaci Air“, „Contact Air“ je „Kontaktovat tým Air“, „Update Air“ je „Aktualizovat aplikaci Air“ a „Share to Air“ je „Sdílet do aplikace Air“.

## Základní pojmy

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Air** | Název aplikace | Nepřekládá se a neskloňuje. Pád nese „aplikace“, „účet“, „kontakt“ nebo „tým“ |
| **Účet** | Účet uživatele v aplikaci Air | „účet Air“, „Smazat účet Air“ |
| **Uživatelské jméno** | Jedinečné jméno, které uživatel sdílí, aby s ním ostatní mohli navázat kontakt | Jen k navazování kontaktu. Množné číslo „uživatelská jména“ |
| **Zobrazované jméno** | Jméno, které ostatní vidí v chatech | Angl. „display name“. Něco jiného než uživatelské jméno. Ne „přezdívka“ ani „jméno profilu“ |
| **Chat** | Výměna zpráv mezi dvěma nebo více lidmi | Angl. „chat“. Rod mužský: „v chatu“, „Chaty“. Ne „konverzace“ ani „rozhovor“. „Chat“ je v českých aplikacích pro zasílání zpráv nejběžnější termín. Sloveso „chat“ je „psát si“ |
| **Kontakt** | Jiný uživatel, se kterým si můžete psát | „kontakt Air“, „Nový kontakt Air“ |
| **Člen** | Účastník skupinového chatu | Ve skupinách. Množné číslo „členové“. Ne v obratech o uživateli |
| **Osoba, lidé** | Angl. „person, people“ | „Přidat lidi“, „5 osob“. Také pro „they“ a „them“ o jedné osobě: „tato osoba“ |
| **Uživatel** | Kdokoli, kdo používá Air | Výchozí obecné podstatné jméno před zástupným symbolem |
| **Aplikace** | Angl. „app“ | „aplikace Air“. Ne „apka“ |
| **Klient** | Aplikace Air v jednom zařízení | Angl. „client“, jen v technických textech |

## Zprávy

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Zpráva** | Text, obrázek nebo soubor odeslaný v chatu | „historie zpráv“, „Nové zprávy“ |
| **Smazat u mě**, **Smazat u všech** | Smazání zprávy jen z vlastních zařízení, nebo u všech v chatu | |
| **Koncept** | Napsaná, ale neodeslaná zpráva | V seznamu chatů |
| **Příloha** | Soubor nebo obrázek odeslaný se zprávou | |
| **Napsat** | Angl. „compose“ | „Napsat e-mail“ |
| **Upravit** | Změna už odeslané zprávy | Označení „Upraveno“, záhlaví „Úprava zprávy“, „Historie úprav“. Angl. „change“ je „Změnit“: „Změnit název skupiny“, „Změnit zobrazované jméno“ |
| **Odpovědět** | Odpověď na konkrétní zprávu | |
| **Reagovat** | Přidání emoji ke zprávě | Podstatné jméno „reakce“. O jiné osobě „reagoval(a)“, o uživateli „Vaše reakce“ |
| **Emoji** | Obrázkový znak | Rod střední, nesklonné: „toto emoji“, „Hledat emoji“. Ne „emodži“ ani „smajlík“ |
| **Skupina** | Chat s více členy | Samotný chat je „skupinový chat“. „Název skupiny“, „obrázek skupiny“ |
| **Komu:** | Chaty, kam se sdílený obsah odešle | Angl. „To:“ |

## Akce a rozhraní

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Žádost o kontakt** | Žádost odeslaná přes uživatelské jméno nebo přes skupinu | Angl. „contact request“. Množné číslo „žádosti o kontakt“ |
| **Navázat kontakt** | Angl. „connect“ o lidech | „lidé, se kterými navážete kontakt“. Nikdy „propojit“ ani „připojit“ |
| **Přidat** | Přidání někoho do skupiny nebo do kontaktů | |
| **Odebrat** | Angl. „remove“ | Člen ze skupiny, uživatelské jméno, reakce, použité kódy. Ne „odstranit“ |
| **Smazat** | Angl. „delete“ | Trvalé smazání obsahu: zpráva, chat, kontakt, účet. Ne „vymazat“ ani „odstranit“ |
| **Opustit** | Vlastní odchod ze skupiny | „Opustit skupinu“. Něco jiného než odebrání, které se týká jiné osoby |
| **Zablokovat** | Zastavení zpráv od někoho | Stav „Zablokováno“, podstatné jméno „blokování“ |
| **Odblokovat** | Zrušení blokování | Stejné slovo na tlačítkách i v textu dialogů |
| **Ztlumit** | Vypnutí oznámení chatu | „Ztlumit chat?“ |
| **Zrušit ztlumení** | Opětovné zapnutí oznámení chatu | Vždy tento výraz. Ne „Zapnout zvuk“, to v Androidu zapíná zvuk zařízení |
| **Propojit** | Udělení přístupu k účtu jinému zařízení | Jen o zařízeních. „Propojit zařízení“, „propojení“, „Propojená zařízení“. Ne „připojit“ ani „spárovat“, ty Android používá pro Bluetooth |
| **Odpojit** | Odebrání přístupu propojenému zařízení | Jen o zařízeních. „Odpojit zařízení“, „odpojení“. Ne „Zrušit propojení“, protože by v dialogu stálo vedle tlačítka „Zrušit“ |
| **Připojit se** | Spojení se serverem nebo se sítí, připojení k aplikaci Air | „Připojování...“, „připojení k síti“, „Připojit se k aplikaci Air“. Ne o kontaktech ani o propojování zařízení |
| **Odkaz** | Angl. „link“ na webovou adresu | „Otevřít odkaz?“, „náhledy odkazů“. Nezaměňovat s „propojit“ |
| **Přijmout** | Přijetí žádosti o kontakt | O jiné osobě „přijal(a)“ |
| **Odmítnout** | Odmítnutí žádosti o kontakt | Odesílatel se to nedozví |
| **Odvolat** | Vzetí zpět odeslané žádosti o kontakt | „Odvolat žádost“. Ne „stáhnout“, to znamená stahování |
| **Nahlásit spam** | Označení někoho jako odesílatele nevyžádaných zpráv | Moderace. „Spam byl nahlášen“ |
| **Odeslat** | Angl. „send“ na tlačítku a ve stavu | „Odeslat“, „Odesláno“. Ve větě o osobě, která něco někomu posílá, „poslat“: „{displayName} vám poslal(a) žádost o kontakt“ |
| **Klepnout** | Angl. „tap“ | Telefony a tablety: „Klepněte na“, „Klepnutím zkopírujete“. Také v textu o jiném zařízení. Ne „ťuknout“ |
| **Kliknout** | Angl. „click“ | Počítač, klíče `_desktop` |
| **Zrušit**, **Hotovo**, **Další**, **Zavřít** | Angl. „Cancel“, „Done“, „Next“, „Close“ | Jako v Androidu |

## Soubory a data

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Jednotky bajtů** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Mezera mezi číslem a jednotkou |
| **Velikost přílohy** | Velikost nahrávaného souboru | „Maximální velikost je {maxSize}“ |
| **Nahrát** | Odeslání souboru na server | Angl. „upload“. Podstatné jméno „nahrávání“ |
| **Uložit** | Uložení přílohy do zařízení | „Příloha byla uložena“ |
| **Sdílet** | Předání obsahu jiné aplikaci nebo do chatu | „Sdílet do aplikace Air“ |
| **Kopírovat** | Zkopírování do schránky | „Zkopírováno do schránky“, „Kopírovat vše“ |
| **Obrázky** | Výběr obrázku z galerie | „Fotoaparát“ pro nový snímek, „Jiné soubory“ pro ostatní soubory |
| **Knihovna fotek** | Angl. „photo library“ v textech oprávnění iOS | Jako v iOS. „fotky“, ne „fotografie“ |

## Stav a čas

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Teď** | Právě teď | Časový údaj velmi nové zprávy |
| **{count} min** | Před několika minutami | Krátce, bez tečky |
| **Dnes**, **Včera** | Dnešní a včerejší den | Oddělovače dat v seznamu zpráv |
| **Odesílání** | Zpráva je na cestě na server | Stav zprávy |
| **Neodesláno** | Zprávu se nepodařilo odeslat | Stav zprávy |
| **Odesláno** | Zpráva dorazila na server | Stav zprávy. Stavy mají neosobní tvar středního rodu |
| **Doručeno** | Zpráva dorazila do zařízení příjemce | Stav zprávy |
| **Přečteno** | Zpráva byla přečtena | Stav zprávy |
| **Potvrzení o přečtení** | Nastavení, které určuje, zda se sdílí stav přečtení | |
| **Upraveno** | Zpráva byla po odeslání změněna | Označení u zprávy. „Upraveno {date} v {time}“ |
| **Vyprší** | Vypršení platnosti žádosti o kontakt | „Vyprší za 3 dny“, „Platnost žádosti o kontakt vypršela.“, „žádosti o kontakt s vypršelou platností“ |
| **Ověřeno**, **Neověřeno** | Stav kontaktu po porovnání bezpečnostního kódu | Neosobní tvar bez rodu. Přepínač „Označit jako ověřený kontakt“ |

## Nastavení a nápověda

| Pojem | Význam | Kontext |
|-------|--------|---------|
| **Profil a nastavení** | Obrazovka nastavení | |
| **Nastavení** | Angl. „settings“ | Nastavení telefonu jsou „systémová nastavení“ |
| **Profil** | Zobrazované jméno a profilový obrázek | „profilový obrázek“ |
| **Předvolby** | Angl. „Preferences“, sekce | |
| **Vy** | Angl. karta „You“ | Také v seznamu členů, v náhledech chatů a u reakcí |
| **Poznámky pro sebe** | Chat s poznámkami mezi vlastními zařízeními | Angl. „Notes to self“ |
| **Bezpečnostní kód** | Kód, který porovnávají dva kontakty, aby ověřily, že chat nikdo neodposlouchává | |
| **End-to-end šifrování** | Angl. „end-to-end encryption“ | Přídavné jméno „end-to-end šifrovaný“: „Zprávy jsou na všech zařízeních end-to-end šifrované.“ Ne „koncové šifrování“ |
| **Kód pozvánky** | Kód potřebný k připojení k aplikaci Air | Vždy „kód pozvánky“. Množné číslo „kódy pozvánek“. Ne „zvací kód“ |
| **Zařízení** | Angl. řádek „Devices“ | Tvar je v jednotném i množném čísle stejný |
| **Propojená zařízení** | Další zařízení přihlášená ke stejnému účtu | Aktuální zařízení je „Toto zařízení“ |
| **QR kód** | Kód k propojení zařízení | Jako v Androidu |
| **Číselný kód** | Kód z číslic k propojení zařízení | |
| **Server** | Počítač, na kterém je účet | Pole serveru má zástupný text „NÁZEV DOMÉNY“ |
| **Oznámení** | Angl. „notifications“ | „push notifications“ jsou „nabízená oznámení“ |
| **Protokoly** | Diagnostické protokoly | Angl. „logs“. Ne „logy“ |
| **Nápověda** | Pomoc a podpora | Ne „Pomoc“ |
| **Kontaktovat tým Air** | Kontakt s týmem podpory | |
| **Licence** | Právní informace o komponentách s otevřeným zdrojovým kódem | |
| **Informace o verzi** | Technické údaje o verzi aplikace | |
| **Aktualizovat** | Instalace nové verze aplikace | „Aktualizovat aplikaci Air“, „Je nutná aktualizace“ |
| **OK** | Angl. tlačítko „Okay“ | |

## Pro překladatele

- **Air** se nepřekládá ani neskloňuje. Pád nese „aplikace“, „účet“, „kontakt“ nebo „tým“
- **Uživatelské jméno** slouží k hledání lidí, **zobrazované jméno** k jejich rozpoznání v chatech
- **Odebrat** a **smazat** kopírují anglické sloveso. „Remove“ je vždy „odebrat“, „delete“ je vždy „smazat“
- **Navázat kontakt** a **žádost o kontakt** se týkají lidí, **propojit** a **odpojit** zařízení, **připojit se** serveru a sítě a **odkaz** webové adresy. Tyto pojmy nemísíme
- **Zablokovat** a **odblokovat** jsou stejné ve všech textech, i v dialozích
- Zájmena označující uživatele píšeme malým písmenem: vy, vás, váš
- Minulý čas jiné osoby má tvar s „(a)“. Minulé činnosti uživatele mají trpný rod, neosobní tvar nebo přítomný čas, nikdy „smazal jste“ ani „smazali jste“
- Pád nese obecné podstatné jméno před zástupným symbolem: „uživatele {displayName}“
- Pokud se anglický text změnil, přeložte ho znovu a neopravujte starý překlad
