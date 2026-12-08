# Pojmovnik lokalizacije (hrvatski)

Ovaj pojmovnik utvrđuje osnovne pojmove sučelja aplikacije Air kako bi prijevodi ostali dosljedni.

Predložak `app_en.arb` određuje što pojedini tekst kaže. Pojmovnik određuje kojim pojmovima to kaže. Ako se predložak i pojmovnik ne slažu, prijavite neslaganje i nemojte sami birati.

## Varijanta

Air upotrebljava hrvatski standardni jezik prema Hrvatskom pravopisu Instituta za hrvatski jezik i jezikoslovlje i prema Microsoftovu stilskom vodiču za hrvatski. Kôd prijevoda je `hr`, a birač jezika prikazuje „Hrvatski”.

Jezična varijanta dobiva vlastite datoteke, vlastitu datoteku ARB i vlastiti pojmovnik. Ne miješa se s osnovnim jezikom.

Izgovor je ijekavski: „uvijek”, „vrijeme”, „promijeniti”, „bilješka”, „istječe”, „sljedeći”, „ponedjeljak”.

Rječnik je hrvatski, kao u Androidu i kod Microsofta: „zaslon”, „postavke”, „izbornik”, „datoteka”, „poslužitelj”, „pogreška”, „obavijest”, „tipkovnica”, „tipka”, „međuspremnik”, „spremiti”, „znamenka”, „gumb”, „tko”, „što”, „tjedan”, „trenutačno”. Ne „ekran”, „podešavanja”, „meni”, „fajl”, „server”, „greška”, „obavještenje”, „tastatura”, „sačuvati”, „cifra”, „dugme”, „ko”, „šta”, „sedmica”. Za engleski „use” pišemo „upotrebljavati”, kao Android. „Again” je uvijek „ponovno”, nikad „ponovo”.

Uz glagole „željeti”, „moći”, „morati” i „trebati” stoji infinitiv, ne „da” i prezent: „Želite li izbrisati poruku?”, „Uređaj više neće moći slati ni primati poruke.” Namjeru izražava „da biste” s glagolskim pridjevom radnim, kao kod Microsofta: „Ažurirajte aplikaciju Air da biste nastavili.” Kratka uputa uz dodir ima „za” i glagolsku imenicu: „Dodirnite za kopiranje”.

Futur prvi pišemo prema hrvatskom pravopisu. Infinitiv gubi završno „i” kad iza njega stoji pomoćni glagol: „bit će”, „izbrisat ćemo”, „odbit ćete”. Infinitiv na „-ći” ostaje cijel: „doći će”.

## Obraćanje korisniku

Air se korisniku u svim tekstovima obraća s „vi”, kao Android i Microsoft. Oblik obraćanja ne mijenja se od teksta do teksta.

Zamjenice za korisnika usred rečenice pišu se malim slovom: vi, vas, vam, vaš, vaša, vaše. Microsoftov vodič za hrvatski to izričito traži. Veliko slovo ima samo kartica „Vi” jer je to prva riječ oznake.

Zamjenicu izostavite kad oblik glagola već pokazuje osobu: „Pokušajte ponovno.” Posvojnu zamjenicu izostavite kad je jasno čija je stvar: „Otvorite aplikaciju Air na starom uređaju.”, ne „na svojem starom uređaju”. Kad je posvojna zamjenica potrebna i odnosi se na subjekt, piše se „svoj”: „Dodirnite za prikaz svojih uređaja.” U skraćenoj odnosnoj rečenici poput „poslan putem …” zamjenica „svoj” mogla bi se odnositi na pošiljatelja. Ondje pišemo „vaš”: „Prihvatili ste zahtjev za kontakt korisnika {displayName} poslan putem vašeg korisničkog imena {username}.”

Oblik ovisi o vrsti teksta:

- Gumbi, stavke izbornika, prekidači i potvrdni okviri koji imenuju radnju su u imperativu 2. lica jednine, kao u Androidu: „Odustani”, „Izbriši”, „Ukloni”, „Pokušaj ponovno”, „Šalji tipkom Enter”. Prekidač čija se radnja ponavlja pri svakom događaju ima nesvršeni glagol: „Šalji tipkom Enter”, „Briši istekle zahtjeve za kontakt”. Prekidač koji jednom postavlja stanje ima svršeni glagol: „Ograniči automatsku reprodukciju GIF-ova”, „Označi kao provjereno”.
- Potvrdni okvir u kojem korisnik govori o sebi je u 1. licu, kao kod Microsofta: „Želim povezati ovaj uređaj.”
- Mogućnosti za predmet u obrascu za kontakt su izjava ili imenica, ne imperativ. Odabrana mogućnost postaje predmet e-poruke timu Air, a imperativ bi se čitao kao naredba timu: „Nešto ne radi”, „Imam pitanje”, „Zahtjev za novu značajku”, „Ostalo”.
- Upute, savjeti, opisi, poruke o pogreškama i svi ostali tekstovi obraćaju se korisniku s „vi”, dakle imperativom 2. lica množine: „Pokušajte ponovno.”, „Unesite kôd pozivnice...”, „Dodirnite za kopiranje”.
- Naslov potvrdnog dijaloga u obliku pitanja je „Želite li” s infinitivom: „Želite li izbrisati poruku?”, „Želite li blokirati korisnika {displayName}?”. Android uz to upotrebljava i goli infinitiv s upitnikom („Zaboraviti mrežu?”). Air upotrebljava samo „Želite li …?”.
- Naslov dijaloga, okna ili koraka koji imenuje radnju, a nije pitanje, je glagolska imenica, kao u Androidu („Promjena naziva uređaja”): „Uklanjanje člana”, „Promjena naziva grupe”, „Prekid veze s uređajem”, „Dodavanje članova”, „Brisanje Air kontakta”, „Izlazak iz grupe”, „Unos koda pozivnice”, „Izrada profila”. Isti engleski tekst zato može biti glagolska imenica u naslovu i imperativ na gumbu: naslov „Uklanjanje člana”, gumb „Ukloni člana”.
- Naslov kartice ili zaslona koji korisnika poziva na radnju koju nije sam pokrenuo je uputa, dakle imperativ 2. lica množine: „Ažurirajte aplikaciju Air”, kao i poruka „Ažurirajte da biste nastavili upotrebljavati aplikaciju Air”. Glagolska imenica „Ažuriranje aplikacije Air” čitala bi se kao status ažuriranja u tijeku.
- Iznimka je naslov zaslona koji pita za odredište i završava trotočjem, kao „Send to…”. On je u imperativu: „Pošalji u…”. Glagolska imenica „Slanje u…” čitala bi se kao status „Slanje…”, koji znači da se poruka već šalje.
- Naslov dijaloga koji javlja da radnja još traje, a u predlošku nema trotočja, je rečenica u prezentu: „Račun se briše” za „Deleting your account”. Glagolska imenica „Brisanje računa” naslov je dijaloga kojim brisanje počinje.

Česti gumbi su „Odustani”, „U redu”, „Spremi”, „Zatvori”, „Pošalji”, „Kopiraj”, „Dijeli”, „Potvrdi”, „Izradi”, „Dodaj”, „Dalje”, „Gotovo”, „Otvori”, „Provjeri”, „Osvježi”, „Ažuriraj” i „Prikaži sve”.

Ustaljene formulacije:

- „Are you sure you want to …” je „Želite li stvarno …?”: „Želite li stvarno zatvoriti?”, „Želite li stvarno ukloniti korisnika {displayName} iz grupe?”. Ne „Jeste li sigurni …?”.
- „Failed to …” i „Couldn't …” su glagolska imenica i „nije uspjelo”, kao u Androidu i kod Microsofta. Glagolski pridjev slaže se s imenicom: „Slanje poruke nije uspjelo. Pokušajte ponovno.”, „Prijenos privitka nije uspio. Pokušajte ponovno.”, „Izrada grupnog razgovora pod nazivom {chatName} nije uspjela”.
- Kad engleski subjekt nije radnja nego osoba ili stvar, „couldn't be …” je „… nije bilo moguće …” s infinitivom. Ta osoba ili stvar postaje objekt u akuzativu: „Neke osobe nije bilo moguće dodati”.
- Naslov s glagolskom imenicom, kao „Linking failed”, je „… nije uspjelo”: „Povezivanje nije uspjelo”, „Preimenovanje nije uspjelo.”, „Prekid veze nije uspio.” Status „Failed to send” je „Slanje nije uspjelo”.
- „Something went wrong” je „Nešto nije u redu”, kao u Androidu. „Something went wrong on our end” je „Došlo je do pogreške na našoj strani”. „An unknown error occurred.” je „Došlo je do nepoznate pogreške.”
- „Try again” je na gumbu „Pokušaj ponovno”, a u uputi „Pokušajte ponovno.”
- „If turned on, …” je „Ako je uključeno, …”.
- „… is not available” je „… nije dostupan” u rodu subjekta: „Kamera nije dostupna.”, „Privitak više nije dostupan.”
- „Copied to clipboard” je „Kopirano u međuspremnik”.
- „Learn more.” je „Saznajte više.”
- „Tap to …” je „Dodirnite za …” s glagolskom imenicom, kao u Androidu: „Dodirnite za kopiranje”. Na računalu je to „Kliknite za kopiranje”.
- Radnja u tijeku je glagolska imenica: „Slanje…”, „Uspostavljanje veze...”, „Prijenos {current} od {total}…”.
- „(required)” je „(obavezno)”, a „(optional)” je „(izborno)”, kao u Androidu.
- Ako engleski tekst nema „please”, prijevod ne dodaje „molimo”. Gdje ga ima, smijete ga izostaviti jer je obraćanje s „vi” već uljudno.

Tekst koji korisnik šalje prijateljima (pozivnica kopirana u međuspremnik) nikome se ne obraća ni s „vi” ni s „ti”. Upotrebljava bezličnu konstrukciju: „Dopisujmo se u aplikaciji Air: https://air.ms/download. Kôd pozivnice: {code}.” i „Za pridruživanje je dovoljan jedan od ovih kodova pozivnica:”.

## Rod

Aplikacija ne zna spol korisnika ni osoba čija su imena u rezerviranim mjestima. Zato:

- Prošlo vrijeme druge osobe ima oblik s kosom crtom, kao u aplikacijama za razmjenu poruka na hrvatskom: „{user1} je dodao/la korisnika {user2}”, „{displayName} je prihvatio/la vaš zahtjev za kontakt.”, „{senderName} je izbrisao/la ovu poruku.” Kod pravilnih glagola ženski oblik nastaje kad se završno „o” zamijeni s „la”. Tako „dodao/la” znači „dodao” ili „dodala”. Isto vrijedi za „uklonio/la”, „promijenio/la”, „poslao/la”, „izradio/la”, „reagirao/la” i „preimenovao/la”.
- Kad se osnova glagola mijenja, pišemo oba puna oblika s kosom crtom i bez razmaka: „otišao/otišla”, „došao/došla”, „mogao/mogla”, „rekao/rekla”. Gdje je moguće, odaberite glagol bez promjene osnove: „{user} je napustio/la grupu”, ne „{user} je otišao/otišla iz grupe”.
- Kosa crta vrijedi samo za osobe, nikad za stvari: „Ovaj je zahtjev zatvoren.”
- Korisnikovo prošlo vrijeme je glagolski pridjev radni u množini. U obraćanju s „vi” on je jednak za oba spola: „Izbrisali ste ovu poruku.”, „Poslali ste zahtjev za kontakt korisniku {displayName}.” Isto vrijedi za kondicional: „da biste nastavili”. Futur s infinitivom ne pokazuje rod: „Nećete primati poruke”. Miješani oblik poput „izbrisao ste” nije dopušten.
- Pasiv o drugoj osobi ima opću imenicu kao subjekt, a trpni pridjev slaže se s njom: „Korisnik {user1} dodan je u razgovor”, „Korisnik {user1} uklonjen je iz razgovora”. Ne „{user1} je dodan/a”.
- Pridjev o imenovanoj osobi slaže se s općom imenicom ispred imena: „Korisnika {displayName} označili ste kao provjerenog.” Status bez imenice je u srednjem rodu, kako preporučuje Microsoft: „Provjereno”, „Neprovjereno”, „Blokirano”.
- Bez pridjeva i trpnih pridjeva o korisniku: „Želite li stvarno zatvoriti?”, ne „Jeste li sigurni?”. Formalni pridjev u množini („sigurni”) je prihvaćen, ali glagol je bolji. To vrijedi i za „sam” i „jedini”: „Samo ih vi možete pročitati.”, „Ne možete sebi poslati zahtjev za kontakt.”
- Bez imenica muškog roda o korisniku: „Više ne sudjelujete u ovom razgovoru.”, ne „Više niste član ovog razgovora.”
- Zamjenice on, ona, njega, nju, njegov i njezin otkrivaju rod osobe. Engleski „they” i „them” za jednu osobu je „ta osoba”. Daljnje zamjenice slažu se s imenicom „osoba”: „dok tu osobu ne deblokirate”, „Ta osoba neće moći vidjeti da ste je blokirali.”, „pošaljite joj novi zahtjev”.
- Pravilo vrijedi samo za ljude. Za stvari, kao što su korisničko ime, kôd, uređaj ili aplikacija, zamjenice upotrebljavamo normalno: „Provjerite ga i pokušajte ponovno.”

## Sklonidba i rezervirana mjesta

Aplikacija ne sklanja imena u rezerviranim mjestima. To vrijedi za imena za prikaz, nazive grupa i razgovora, nazive uređaja i korisnička imena. Zato:

- Kao subjekt ime stoji u nominativu bez dodataka: „{displayName} vam je poslao/la zahtjev za kontakt putem vašeg korisničkog imena {username}.”
- Kad bi ime moralo biti u drugom padežu, padež preuzima opća imenica ispred rezerviranog mjesta, a ime ostaje nepromijenjeno: „korisnika {displayName}”, „od korisnika {displayName}”, „korisniku {displayName}”, „s korisnikom {displayName}”, „u grupi {groupName}”, „iz grupe {groupName}”, „putem grupnog razgovora {groupName}”, „uređaja {deviceName}”, „na korisničko ime {username}”. Microsoft isto preporučuje za nazive proizvoda: sklanja se samo opća imenica.
- Opća imenica je zadano „korisnik”. Kad engleski kaže „contact”, to je „kontakt”: „Želite li stvarno izbrisati Air kontakt {displayName}?” Ispred naziva grupe stoji „grupa”, a kad engleski kaže „group chat”, „grupni razgovor”. Ispred naziva razgovora stoji „razgovor”, ispred naziva uređaja „uređaj”, ispred korisničkog imena „korisničko ime”.
- Engleski „named” je „pod nazivom”: „S računom ste povezali novi uređaj pod nazivom {device}.”
- Rezerviranom mjestu ne dodajemo nastavke, ni izravno ni iza apostrofa ili spojnice. Ne „{displayName}a”, ne „{displayName}'u”, ne „{displayName}-u”.
- Prijedlog ne stoji izravno ispred imena. Između njih uvijek stoji opća imenica. To vrijedi za sve prijedloge, i za nepromjenjive kao „u”, „na”, „od”, „za” i „iz”.
- Prijedlozi „s/sa” i „k/ka” mijenjaju se prema prvom glasu sljedeće riječi, a aplikacija taj glas ne zna. Zato nikad ne stoje izravno ispred rezerviranog mjesta, ni ispred broja: „s korisnikom {displayName}”, „s grupom {groupName}”. Ne „s {displayName}”, ne „sa {displayName}”.
- Nepromjenjivi prijedlog smije stajati izravno ispred broja, datuma ili vremena („za {count} dana”, „Povezano {date} u {time}”, „Prijenos {current} od {total}…”) i ispred teksta poruke u navodnicima. Ime smije stajati i iza oznake s dvotočkom: „Za: {first}”.
- Tekst poruke u {message} stoji u navodnicima i ne sklanja se. Prijedlog „na” ispred njega zato je dopušten. Emoji preuzima instrumental opće imenice bez prijedloga: *{user} je reagirao/la emojijem {emoji} na „{message}”*.
- Kad su u rečenici dva naziva grupe, oba dobivaju opću imenicu: „{user} je preimenovao/la grupu {old_name} u grupu {new_name}”.
- Popis imena stoji iza dvotočke u nominativu: „Grupa {groupName} je izrađena, ali ove osobe nije bilo moguće dodati: {memberNames}.”
- Rezervirana mjesta {termsOfUseLink} i {settingsLink} zamjenjuje tekst poveznice iz vlastitog ključa. Taj tekst je u padežu koji rečenica traži i u rečenici se pojavljuje doslovno. `introScreen_termsLinkText` je „Uvjete korištenja” (akuzativ) za rečenicu „Izradom računa prihvaćate naše {termsOfUseLink}.” `invitationCodeScreen_notificationsLinkText` je „dodirnite ovdje” za rečenicu „Da biste dopustili push obavijesti, {settingsLink}.”
- Rezervirano mjesto {viewDevicesAction} je zasebna rečenica i stoji na kraju: „S računom ste povezali novi uređaj. {viewDevicesAction}”

## Velika slova

Vrijedi hrvatski pravopis, ne engleski. U naslovima i na gumbima veliko slovo ima samo prva riječ i vlastita imena, i kad engleski predložak piše svaku riječ velikim slovom: „Kodovi pozivnica”, „Sigurnosni kôd”. Dani, mjeseci i jezici pišu se malim slovom: „ponedjeljak”, „siječanj”, „engleski”. Birač jezika prikazuje „Hrvatski” jer je to prva riječ oznake. Naslovi dokumenata, kao „Uvjeti korištenja”, imaju veliko slovo samo na prvoj riječi.

Kratki tekst u zagradama koji nije rečenica piše se malim slovom, kako traži Microsoft: „Korisničko ime (obavezno)”, „Skeniraj QR kôd (nije dostupno)”. Tekst koji predložak piše velikim slovima ostaje takav: „NAZIV DOMENE”. Redak koji nastavlja naslov počinje malim slovom: „na korisničko ime {username}”.

Riječi „internet” i „e-pošta” pišu se malim slovom, kao kod Microsofta. Nazivi proizvoda i tipki zadržavaju velika slova: App Store, Google Play, Microsoft Store, Enter.

Zamjenice vi, vas, vam i vaš usred rečenice pišu se malim slovom. Kartica „Vi” ima veliko slovo jer je to prva riječ oznake.

## Interpunkcija

Navodnici su „…” (U+201E i U+201D), kako propisuje Microsoftov vodič za hrvatski. Unutarnji navodnici su ‚…’ (U+201A i U+2019). Engleske "..." i “...” u prijevodu zamjenjujemo s „...”. Iznimka je `deleteAccountScreen_confirmationInputLabel`. Ondje riječ 'delete' ostaje neprevedena u ravnim jednostrukim navodnicima jer je aplikacija uspoređuje doslovno: „Za potvrdu upišite 'delete'.” Microsoft inače ravne jednostruke navodnike ne dopušta.

Naziv gumba, kartice ili mogućnosti u rečenici stoji u navodnicima, i kad ih predložak nema: *dodirnite „Poveži uređaj”*. Microsoft nazive kontrola ne stavlja u navodnike. Air ih stavlja da bude jasno koji element treba tražiti. U putu kroz izbornik svaki element ima svoje navodnike, a znak između njih ostaje kao u predlošku, na primjer znak > ili strelica: *„Vi” > „Uređaji”*. Nazive tipki pišemo bez navodnika, osim gdje ih ima predložak.

Zarez slijedi hrvatski pravopis. Zavisna rečenica iza glavne nema zarez. Tu se hrvatski razlikuje od slovenskog, češkog i slovačkog: „Odaberite za koga želite izbrisati ovu poruku.”, „Dodirnite uređaj da biste uredili njegov naziv.”, „Moći ćete se dopisivati kad ta osoba prihvati zahtjev.” Zarez stoji kad zavisna rečenica dolazi ispred glavne: „Ako to učinite, razgovor i povijest poruka bit će izbrisani.”, „Da biste povezali ovaj uređaj, osvježite kodove i pokušajte ponovno.” Zarez uvijek stoji ispred suprotnih veznika „a”, „ali”, „nego” i „no”: „Privitak je prevelik. Najveća dopuštena veličina je {maxSize}, a stvarna veličina je {actualSize}.” Odnosna rečenica koja sužava značenje imenice nema zarez: „Odaberite poslužitelj na kojem želite izraditi račun.”

Tekst završava istim znakom kao izvornik. To može biti točka, upitnik, uskličnik ili dvotočka. Ako izvornik nema završni znak, nema ga ni prijevod. Uskličnik ostaje gdje ga ima predložak.

Trotočje slijedi predložak. Ako predložak ima tri točke „...”, ima ih i prijevod. Ako ima jedan znak „…”, ima ga i prijevod. Ispred trotočja nema razmaka, kako propisuje Microsoft i kako piše Android: „Slanje…”, „Dodajte ime...”.

Hrvatski ne upotrebljava dugu crticu. Englesku dugu crticu usred rečenice zamijenite zarezom ili zagradama.

Kratice dobivaju nastavak sa spojnicom: „GIF-ovi”, „URL-a”. Ispred imenice kratica ostaje bez spojnice: „QR kôd”. Za Air to ne vrijedi, Air nikad ne dobiva nastavak.

U zagradama nema razmaka uz tekst: „(obavezno)”. Razmaci su obični. U datoteke ARB ne umećemo neprelomive razmake.

## Brojevi i jedinice

Između broja i jedinice stoji razmak: „5 MB”. Jedinice za bajtove su B, kB, MB, GB, TB, PB, EB, ZB i YB, s malim k, kao kod Microsofta. Decimalni zarez oblikuje aplikacija.

Vremenska oznaka za minute je „{count} min”, bez točke. „min” je oznaka jedinice, a ne kratica. Datum i vrijeme spaja prijedlog „u”: „Poslano {date} u {time}”.

Brojke iz predloška ostaju brojke. Imenica uz njih ima oblik prema kategoriji broja, kao u grani množine: „najviše 63 znaka”, „najmanje 5 znakova”, „unutar 24 sata”, „1 sat”, „8 sati”, „10 puta”.

## Jednina i množina

Hrvatski upotrebljava kategorije CLDR `one`, `few` i `other`. Za cijele brojeve odlučuju posljednje dvije znamenke:

- `one`: 1, 21, 31, 101, ali ne 11 („1 uređaj”, „21 osoba”)
- `few`: 2 do 4, 22 do 24, 102 do 104, ali ne 12 do 14 („3 uređaja”, „3 osobe”)
- `other`: sve ostalo, i 0, 5 do 20 i 25 do 30 („5 uređaja”, „11 osoba”)

Brojevi u aplikaciji Air su cijeli brojevi.

Grana `=1` je zabranjena. Alat `flutter gen-l10n` pretvara je u argument `one`, a intl taj argument upotrebljava i za 21, 31 i 101. Grana `=1` bez broja zato bi se prikazala i za 21. Ako `=1` i `one` stoje jedna uz drugu, jedna od njih tiho prepisuje drugu. Pišemo granu `one` s rezerviranim mjestom {count}, nikad s riječi „jedan”.

Grana `=0` je sigurna jer hrvatski nema kategoriju CLDR `zero`. Formulirajte je bez broja kad se tako bolje čita: „Nema povezanih uređaja.” Grana `other` je obavezna. Bez nje provjera ne uspijeva.

Imenica, pridjev i glagol ravnaju se prema grani:

| Grana | Brojevi | Imenica | Iza „za” (akuzativ) | Glagol uz „uređaj” |
|-------|---------|---------|---------------------|--------------------|
| `one` | 1, 21, 31 | 1 uređaj, 1 osoba | za 1 minutu | je povezan |
| `few` | 2 do 4, 22 do 24 | 3 uređaja, 3 osobe | za 3 minute | su povezana |
| `other` | 0, 5 do 20, 25 do 30 | 5 uređaja, 5 osoba | za 5 minuta | je povezano |

Primjeri:

- `linkedDevicesScreen_deviceCount`: `{count, plural, =0 {Nema povezanih uređaja.} one {Povezan je {count} uređaj.} few {Povezana su {count} uređaja.} other {Povezano je {count} uređaja.}}`
- `groupDetails_memberCount`: `{count, plural, one {{count} osoba} few {{count} osobe} other {{count} osoba}}`
- `contactRequest_expiresInDays`: `{count, plural, one {Istječe za {count} dan} few {Istječe za {count} dana} other {Istječe za {count} dana}}`
- `contactRequest_expiresInMinutes`: `{count, plural, one {Istječe za {count} minutu} few {Istječe za {count} minute} other {Istječe za {count} minuta}}`
- `composer_editsLeft`: `{count, plural, one {Još {count} uređivanje} few {Još {count} uređivanja} other {Još {count} uređivanja}}`
- `shareScreen_tooManyAttachments`: `{max, plural, one {Previše datoteka. Odjednom možete podijeliti najviše {max} datoteku.} few {Previše datoteka. Odjednom možete podijeliti najviše {max} datoteke.} other {Previše datoteka. Odjednom možete podijeliti najviše {max} datoteka.}}`

Pišite sve tri grane i kad su dvije jednake, kao `few` i `other` kod „dana”. Jedna grana `other` dovoljna je samo kad je tekst u svim oblicima jednak.

Kad se u istom tekstu imenica ravna prema jednom broju, a glagol prema drugom, upotrijebite dvotočku. `linkedDevicesScreen_deviceCountWithLimit` je „Povezani uređaji: {count} od {maxDevices}.” i dovoljna je jedna grana `other`. Isto vrijedi za broj bez plurala ICU, na primjer `editDialog_characters_remaining`: „Znakovi: {characters}/{remaining}”.

`shareScreen_recipients` ima u predlošku grane `=1` i `=2`. Razgovora ovdje nikad nema više od tri jer dulji popis upotrebljava `shareScreen_recipientsMore`. U prijevodu `=1` postaje `one`, koji se za brojeve od 1 do 3 prikazuje samo za 1. Grana `=2` ostaje. Alat je pretvara u argument `two`, a hrvatska pravila taj argument nikad ne biraju pa se prikazuje samo za točno 2. Granu `few` ovdje ne smijete upotrijebiti jer obuhvaća i 3. Grana `other` pokriva 3: `{count, plural, one {Za: {first}} =2 {Za: {first} i {second}} other {Za: {first}, {second} i {third}}}`. `shareScreen_recipientsMore` ima jednu granu bez imenice uz broj: `{rest, plural, other {Za: {first}, {second} i još {rest}}}`.

## Air

„Air” se ne prevodi i ne sklanja. Nikad ne dobiva nastavak, ni izravno ni iza spojnice ili apostrofa: ne „Aira”, ne „Airu”, ne „Air-a”, ne „Air-u”, ne „Airov”. Ispred golog „Air” ne stoji prijedlog: „u aplikaciji Air”, „za aplikaciju Air”, ne „u Air”. Kad je potreban padež, preuzima ga opća imenica:

- „aplikacija Air”: „u aplikaciji Air”, „Otvorite aplikaciju Air na starom uređaju.”, „Ažurirajte aplikaciju Air da biste nastavili.”
- „Air račun”, po uzoru na Androidov „Google račun”. Air stoji ispred imenice i ne mijenja se, a padež preuzima „račun”: „Izbriši Air račun”, „Vaš Air račun je izbrisan.”, „Air računi ne prelaze automatski na nove uređaje.”
- „Air kontakt”, po istom uzorku: „Novi Air kontakt”, „Brisanje Air kontakta”, „vaši Air kontakti”.
- „tim Air”, kad je riječ o ljudima koji razvijaju aplikaciju: „Kontakt s timom Air”, „to timu Air pomaže ispraviti pogreške”.

Air stoji ispred imenice samo u ustaljenim spojevima „Air račun” i „Air kontakt”. U svim ostalim slučajevima opća imenica stoji ispred imena Air.

Kao subjekt u nominativu „Air” stoji sam: „Air je u fazi ograničenog pristupa.”, „Air nikad ne može vidjeti sadržaj razgovora.” Pridjev ili glagolski pridjev ne slaže se s golim „Air” jer rod nije određen. Tada upotrijebite opću imenicu: „Tim Air bit će obaviješten da ta osoba možda šalje neželjene poruke.”, ne „Air će biti obaviješten”.

Ustaljeni prijevodi: „Air account” je „Air račun”, „Air contact” je „Air kontakt”, „on Air” je „u aplikaciji Air”, „Join Air” je „Pridruži se aplikaciji Air”, „Contact Air” je „Kontakt s timom Air”, „Update Air” je „Ažurirajte aplikaciju Air”, „Share to Air” je „Dijeljenje putem aplikacije Air”.

I nazivi trgovina dobivaju opću imenicu, kako preporučuje Microsoft: „Otvorite trgovinu App Store i ažurirajte aplikaciju Air.” Isto „trgovinu Google Play” i „trgovinu Microsoft Store”.

## Osnovni pojmovi

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Air** | Naziv aplikacije | Ne prevodi se i ne sklanja. Padež preuzima opća imenica: „u aplikaciji Air”, „Air račun” |
| **Račun** | Korisnikov Air račun | „Air račun”, „Izradi račun”. Kao u Androidu („Google račun”). Ne „nalog” |
| **Korisničko ime** | Jedinstveno ime koje korisnik dijeli da bi drugi mogli stupiti u kontakt s njim | Samo za stupanje u kontakt. Množina „korisnička imena”, genitiv množine „korisničkih imena” |
| **Ime za prikaz** | Ime koje drugi vide u razgovorima | Engl. „display name”. Nije isto što i korisničko ime. Genitiv „imena za prikaz”. Ne „prikazno ime”, „ime profila” ni „nadimak” |
| **Razgovor** | Razmjena poruka između dviju ili više osoba | Engl. „chat”. Množina „razgovori”, kartica „Razgovori”. Kao u Androidu i u hrvatskim aplikacijama za razmjenu poruka. Glagol „chat” je „dopisivati se”: „Dopisujmo se u aplikaciji Air”. Ne „chat”, „čet” ni „čavrljanje” |
| **Kontakt** | Drugi korisnik kojem možete pisati | „Air kontakt”, množina „kontakti”. Kao u Androidu |
| **Član** | Sudionik grupnog razgovora | U grupama. Vrijedi i za žene. Ne u rečenicama o korisniku |
| **Osoba, osobe** | Engl. „person, people” | „Dodaj osobe”, „5 osoba”. I za „they” i „them” o jednoj osobi: „ta osoba” |
| **Korisnik** | Bilo tko tko upotrebljava Air | Zadana opća imenica ispred rezerviranog mjesta. „Nepoznati korisnik” |
| **Aplikacija** | Engl. „app” | „aplikacija Air”. Ne „app” ni „program” |
| **Ime, naziv** | Engl. „name” | „Ime” za ljude („ime za prikaz”, „korisničko ime”), „naziv” za stvari („naziv grupe”, „naziv uređaja”, „naziv domene”). Kao u Androidu i kod Microsofta |
| **Profilna slika** | Slika koju drugi vide uz ime za prikaz | Kao u Androidu. Grupa ima „sliku grupe” |
| **Klijent** | Engl. „client” | Samo u tehničkim tekstovima. Inače „verzija aplikacije”: „Jedan od kontakata ima nekompatibilnu verziju aplikacije” |

## Poruke

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Poruka** | Tekst, slika ili datoteka poslana u razgovoru | „Nove poruke”, „U ovom razgovoru nema poruka” |
| **Izbriši za mene**, **Izbriši za sve** | Brisanje poruke samo s vlastitih uređaja ili kod svih u razgovoru | |
| **Skica** | Napisana, ali neposlana poruka | Na popisu razgovora. Kao u hrvatskim aplikacijama za razmjenu poruka. Ne „nacrt” |
| **Privitak** | Datoteka ili slika poslana s porukom | „Privitak je spremljen”. Kao u hrvatskim aplikacijama za razmjenu poruka. Ne „prilog” |
| **Napisati** | Engl. „compose” | „Napiši e-poruku”, „gumb za pisanje” |
| **Urediti** | Izmjena već poslane poruke | Gumb „Uredi”, oznaka „Uređeno”, zaglavlje „Uređivanje poruke”, „Povijest uređivanja”. Engl. „change” je „promijeniti”: gumb „Promijeni”, naslov „Promjena naziva grupe”. Engl. „rename” je „preimenovati” |
| **Odgovoriti** | Odgovor na određenu poruku | Gumb „Odgovori” |
| **Reagirati** | Dodavanje emojija poruci | Gumb „Reagiraj”, imenica „reakcija”. O drugoj osobi „je reagirao/la”, o korisniku „reagirali ste”. Emoji u instrumentalu: „reagirali ste emojijem {emoji}” |
| **Emoji** | Slikovni znak | Muški rod: „emojija”, „emojijem”, množina „emojiji”. „Ton kože” za boju kože. Ne „emotikon” ni „smajlić” |
| **Grupa** | Razgovor s više članova | Sam razgovor je „grupni razgovor”. „Naziv grupe”, „slika grupe”, „Članovi grupe”. „zajednički grupni razgovor” za „mutual group chat” |
| **Pojedinosti** | Engl. „details” | „Pojedinosti o grupi”, „Pojedinosti o poruci”. I stavka izbornika poruke „Info” je „Pojedinosti” jer otvara zaslon „Pojedinosti o poruci”. „Version info” ostaje „Podaci o verziji”. Ne „detalji” |
| **Za:** | Razgovori u koje ide dijeljeni sadržaj | Engl. „To:”. Imena iza dvotočke u nominativu |

## Radnje i sučelje

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Zahtjev za kontakt** | Zahtjev poslan putem korisničkog imena ili grupe | Engl. „contact request”. Množina „zahtjevi za kontakt”. Kad je jasno, samo „zahtjev”: „Povuci zahtjev” |
| **Stupiti u kontakt** | Engl. „connect” o ljudima | „osobe s kojima stupite u kontakt”, stanje „biti u kontaktu”. Nikad „povezati se” |
| **Dodati** | Dodavanje osobe u grupu ili među kontakte | Gumb „Dodaj” |
| **Ukloniti** | Engl. „remove” | Uklanjanje osobe iz grupe, korisničkog imena, reakcije i iskorištenih kodova. U upozorenju o povezivanju i uklanjanje uređaja. Nesvršeni oblik „uklanjati”. Nije prijevod za „delete” |
| **Izbrisati** | Engl. „delete” | Trajno uklanjanje sadržaja: poruke, razgovora, kontakta, računa, zahtjeva za kontakt. Nesvršeni oblik „brisati”. Nije prijevod za „remove”. Ne „obrisati” |
| **Napustiti** | Vlastiti izlazak iz grupe | „Napusti grupu”, naslov dijaloga „Izlazak iz grupe”. Za razliku od „ukloniti”, što se odnosi na drugu osobu |
| **Blokirati** | Prestanak primanja poruka od nekoga | Status „Blokirano” |
| **Deblokirati** | Poništavanje blokiranja | Kao u Androidu. Ista riječ na gumbima i u tekstu dijaloga: „dok tu osobu ne deblokirate”. Ne „odblokirati” |
| **Utišati** | Isključivanje obavijesti za razgovor | „Želite li utišati razgovor?” |
| **Isključi utišavanje** | Poništavanje utišavanja | Uvijek taj izraz. Ne „Uključi zvuk” ni „Uključi obavijesti” |
| **Povezati** | Davanje pristupa računu drugom uređaju | Samo za uređaje: „Poveži uređaj”, „Poveži s postojećim računom”, „povezivanje”, „Povezani uređaji”. Ne za ljude i ne za mrežu |
| **Prekinuti vezu** | Oduzimanje pristupa povezanom uređaju | Engl. „unlink”. Gumb „Prekini vezu”, naslov „Prekid veze s uređajem”, pogreška „Prekid veze nije uspio.”, poruka „Prekinuli ste vezu računa s uređajem {device}.”. Ne „Ukloni”, to je „remove” |
| **Uspostaviti vezu** | Engl. „connect” za poslužitelj ili mrežu | „Uspostavljanje veze...”, „mrežna veza”: „Provjerite mrežnu vezu i pokušajte ponovno.” Ne za ljude i ne za povezivanje uređaja |
| **Poveznica** | Engl. „link” na web-adresu | „Želite li otvoriti poveznicu?”, „pretpregled poveznice”. Kao u hrvatskim aplikacijama za razmjenu poruka. Android piše „veza”, ali „veza” je u aplikaciji Air mrežna veza |
| **Prihvatiti** | Prihvaćanje zahtjeva za kontakt | Gumb „Prihvati”. O drugoj osobi „je prihvatio/la” |
| **Odbiti** | Odbijanje zahtjeva za kontakt | Gumb „Odbij”, kao u Androidu. Pošiljatelj to ne saznaje |
| **Povući** | Opoziv poslanog zahtjeva za kontakt | „Povuci zahtjev”. Ne „Otkaži” ni „Odustani”, što zatvara dijalog |
| **Prijaviti neželjene poruke** | Označavanje osobe koja šalje neželjene poruke | Engl. „report spam”. Moderiranje. Gumb „Prijavi neželjene poruke”, potvrda „Neželjene poruke su prijavljene”. Ne „spam” |
| **Prijaviti se** | Engl. „sign in” | Povratni glagol: „Za dijeljenje sadržaja najprije se prijavite u aplikaciju Air.” Drukčije od „prijaviti” kod neželjenih poruka |
| **Pridružiti se** | Engl. „join” | „Pridruži se aplikaciji Air”, „Svatko tko se želi pridružiti treba kôd pozivnice.” |
| **Dodirnuti** | Engl. „tap” | S akuzativom: „Dodirnite uređaj”. Telefoni i tableti, i u tekstu o drugom uređaju. Kao u Androidu |
| **Kliknuti** | Engl. „click” | Ključevi `_desktop`. S akuzativom i bez „na”, kao u Androidu i kod Microsofta: „Kliknite uređaj da biste uredili njegov naziv.” |
| **Gumb** | Engl. „button” | „Pomoću gumba za pisanje”. Naziv gumba u rečenici stoji u navodnicima bez riječi „gumb”: *Dodirnite „Pošalji” da biste poslali zahtjev za kontakt.* Ne „dugme” |
| **Zauzeto** | Engl. „taken”, „in use” o korisničkom imenu | „Korisničko ime već je zauzeto”, „može ga zauzeti netko drugi”. Ne „preuzeti”, to je „download” |
| **Pretraživanje** | Engl. „search” u polju za pretraživanje | Kao u Androidu: „Pretraživanje”, „Pretraživanje paketa”, „Pretraživanje emojija” |
| **Odabrati** | Engl. „choose”, „select” | „Odaberite razgovor”. Kao u Androidu i kod Microsofta. Ne „izabrati” |
| **Spojnica**, **znamenka** | Znak „-” i brojka u korisničkom imenu | Engl. „dash”, „digit”: „Upotrijebite slova, znamenke ili spojnice.” Kao u Androidu („znamenka”). Ne „crtica”, to je duži znak, ni „cifra” |
| **Česti gumbi** | Cancel, Save, Close, Open, Next, Done, Confirm, Send, Copy, Share, Create | „Odustani”, „Spremi”, „Zatvori”, „Otvori”, „Dalje”, „Gotovo”, „Potvrdi”, „Pošalji”, „Kopiraj”, „Dijeli”, „Izradi”. Kao u Androidu |

## Datoteke i podaci

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Jedinice za bajtove** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Razmak između broja i jedinice |
| **Veličina privitka** | Veličina prenesenog sadržaja | „Privitak je prevelik.” |
| **Prenijeti** | Slanje datoteke na poslužitelj | Engl. „upload”. Imenica „prijenos”: „Prijenos {current} od {total}…”. Kao kod Microsofta. Drukčije od „preuzeti” za „download”, koji nijedan tekst ne treba |
| **Spremiti** | Spremanje privitka na uređaj | Gumb „Spremi”, „Privitak je spremljen”. Kao u Androidu. Ne „sačuvati” |
| **Dijeliti** | Predaja sadržaja drugoj aplikaciji ili razgovoru | Gumb „Dijeli”, kao u Androidu. Svršeni oblik „podijeliti”: „Podijelite ove kodove s prijateljima” |
| **Kopirati** | Kopiranje u međuspremnik | „Kopiraj”, „Kopiraj sve”, „Kopirano u međuspremnik” |
| **Međuspremnik** | Engl. „clipboard” | Kao u Androidu |
| **Slike** | Odabir slike iz galerije | „Kamera” za novu fotografiju, „Druge datoteke” za ostale datoteke |
| **Kamera** | Engl. „camera” | Kao u Androidu, i u tekstu o dopuštenju. Ne „fotoaparat” |
| **Datoteka** | Engl. „file” | Ne „fajl” |
| **GIF** | Animirana slika | Nastavci sa spojnicom: „GIF-ovi”, „automatska reprodukcija GIF-ova” |
| **Zapisnici** | Dijagnostički zapisnici | Engl. „logs”. „Prijenos zapisnika nije uspio.” Ne „logovi” |

## Status i vrijeme

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Sad** | Ovaj trenutak | Vremenska oznaka vrlo nove poruke |
| **{count} min** | Prije nekoliko minuta | Kratko, bez točke |
| **Danas**, **Jučer** | Današnji i jučerašnji dan | Razdjelnici datuma na popisu poruka |
| **Slanje** | Poruka je na putu prema poslužitelju | Status poruke |
| **Slanje nije uspjelo** | Poruku nije bilo moguće poslati | Status poruke |
| **Poslano** | Poruka je stigla na poslužitelj | Status poruke. Statusi su u srednjem rodu |
| **Isporučeno** | Poruka je stigla na uređaj primatelja | Status poruke |
| **Pročitano** | Primatelj je pročitao poruku | Status poruke |
| **Potvrde o čitanju** | Postavka koja određuje dijeli li se status čitanja | |
| **Uređeno** | Poruka je izmijenjena nakon slanja | Oznaka uz poruku. „Uređeno {date} u {time}” |
| **Blokirano** | Oznaka na popisu razgovora | Srednji rod, kao ostali statusi |
| **Istječe** | Istek zahtjeva za kontakt | „Istječe za 3 dana”, „Istječe za manje od minute”, „Zahtjev za kontakt je istekao.”, „istekli zahtjevi za kontakt”. Ijekavski „istječe”, ne „ističe” |
| **Provjereno**, **Neprovjereno** | Status osobe nakon usporedbe sigurnosnog koda | Srednji rod jer nema imenice. Prekidač „Označi kao provjereno”. U rečenici se slaže s općom imenicom: „Korisnika {displayName} označili ste kao provjerenog.” |
| **Trajanje utišavanja** | Mogućnosti u izborniku za utišavanje | „1 sat”, „8 sati”, „Do ponoći”, „Do sljedećeg ponedjeljka”, „Uvijek” |

## Postavke i pomoć

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Profil i postavke** | Zaslon s postavkama | |
| **Profil** | Podaci o korisniku koje vide drugi | |
| **Postavke** | Mogućnosti aplikacije | „postavke sustava” su postavke telefona ili tableta. Ne „podešavanja” |
| **Preferencije** | Engl. „Preferences”, odjeljak na kartici „Vi” | Kao u Androidu |
| **Za razvojne programere** | Engl. „Developer”, odjeljak na kartici „Vi” | Kao u Androidu („Opcije za razvojne programere”) |
| **Vi** | Engl. kartica „You” | I na popisu članova, u pregledima razgovora i kod reakcija |
| **Bilješke za sebe** | Razgovor s bilješkama između vlastitih uređaja | Engl. „Notes to self” |
| **Sigurnosni kôd** | Kôd koji uspoređuju dva kontakta kako bi se uvjerili da nitko ne presreće njihov razgovor | Genitiv „sigurnosnog koda” |
| **Sveobuhvatno šifriranje** | Engl. „end-to-end encryption” | Pridjevski „sveobuhvatno šifriran”: „Poruke su sveobuhvatno šifrirane na svim uređajima.” Kao u hrvatskim aplikacijama za razmjenu poruka. Ne „end-to-end šifriranje” ni „enkripcija” |
| **Kôd pozivnice** | Kôd potreban za pridruživanje aplikaciji Air | Uvijek „kôd pozivnice”. Množina „kodovi pozivnica”. Engl. „invites” su „pozivnice” |
| **Kôd** | Engl. „code” | Sa znakom ô u nominativu i akuzativu jednine, kao u Androidu: „kôd”. Ostali oblici bez njega: „koda”, „kodom”, „kodovi” |
| **Uređaji** | Engl. redak „Devices” | |
| **Povezani uređaji** | Ostali uređaji prijavljeni u isti račun | Trenutačni uređaj je „Ovaj uređaj”. Android isti izraz upotrebljava za stranicu uređaja Bluetooth. Air nema Bluetooth pa se izrazi u aplikaciji ne križaju. Hrvatske aplikacije za razmjenu poruka također pišu „Povezani uređaji” |
| **Ograničenje broja uređaja** | Najveći broj povezanih uređaja po računu | „Dosegnuto je ograničenje broja uređaja” |
| **QR kôd** | Kôd za povezivanje uređaja | Kao u Androidu. Engl. „scan” je „skenirati”: „Skeniraj QR kôd” |
| **Brojčani kôd** | Kôd od samih znamenki za povezivanje uređaja | „Unesi brojčani kôd” |
| **Poslužitelj** | Računalo na kojem je račun | „na poslužitelju”, „naziv domene”. Kao u Androidu. Ne „server” |
| **Obavijesti** | Engl. „notifications” | Engl. „push notifications” su „push obavijesti” |
| **Pomoć** | Pomoć i podrška | Kao u Androidu |
| **Kontakt s timom Air** | Kontakt s timom za podršku | Engl. „Contact Air”. Imenička oznaka, kao „Pomoć” i „Licence” |
| **Licence** | Pravni podaci o komponentama otvorenog koda | |
| **Podaci o verziji** | Tehnički podaci o verziji aplikacije | „verzija”, kao u Androidu. Ne „inačica” |
| **Ažuriranje** | Novija verzija aplikacije | Gumb „Ažuriraj”, „Potrebno je ažuriranje softvera” |
| **Vratiti na zadano** | Engl. „reset” uređaja nakon brisanja računa | Kao u Androidu: „Ovaj je uređaj vraćen na zadano.” |
| **Uvjeti korištenja** | Engl. „Terms of Use” | Veliko slovo samo na prvoj riječi |
| **U redu** | Engl. gumb „Okay” | Kao u Androidu |

## Za prevoditelja

- **Air** se ne prevodi i ne sklanja. Padež preuzima opća imenica: „u aplikaciji Air”, „Air račun”, „tim Air”
- **Korisničko ime** služi za pronalaženje ljudi, **ime za prikaz** za njihovo prepoznavanje u razgovorima
- **Ukloniti** i **izbrisati** prate engleski glagol. „Remove” je uvijek „ukloniti”, „delete” je uvijek „izbrisati”
- **Kontakt** i **zahtjev za kontakt** odnose se na ljude, **povezati** i **prekinuti vezu** na uređaje, **uspostaviti vezu** na poslužitelj i mrežu, **poveznica** na web-adresu. Pojmove ne miješamo. Na zaslonu za povezivanje „Connecting...” je „Uspostavljanje veze...”, a „Linking...” je „Povezivanje...”. Rečenicu s oba pojma preoblikujte: „Odaberite poslužitelj preko kojeg želite povezati uređaj.”
- **Blokirati** i **deblokirati** jednaki su u svim tekstovima, i u dijalozima
- Gumbi su u imperativu jednine, upitni naslovi „Želite li …?”, svi ostali tekstovi obraćaju se s „vi”
- Prošlo vrijeme druge osobe ima kosu crtu („je dodao/la”), korisnikovo prošlo vrijeme množinu („izbrisali ste”)
- Padež preuzima opća imenica ispred rezerviranog mjesta: „korisnika {displayName}”. Ispred rezerviranog mjesta nikad ne stoji s, sa, k ni ka
- Enklitike stoje na drugom mjestu u rečenici. „je” dolazi iza zamjeničkih enklitika, ostali oblici glagola „biti” ispred njih: „{displayName} vam je poslao/la zahtjev za kontakt.”, „da ste je blokirali”
- Englesko „member(s)” i slični oblici prevode se samo množinom, kako preporučuje Microsoft: „Dodavanje članova nije uspjelo jer jedan od kontakata ima nekompatibilnu verziju aplikacije”
- Gdje popis imena ne može preuzeti padež, stavite ga iza dvotočke: „Grupa {groupName} je izrađena, ali ove osobe nije bilo moguće dodati: {memberNames}.”
- Tekst koji korisnik šalje drugima nikome se ne obraća: „Dopisujmo se u aplikaciji Air: https://air.ms/download. Kôd pozivnice: {code}.” Poruka timu Air obraća se s „vi”: „Evo nekoliko zapisnika koji će vam pomoći pronaći uzrok mog problema: {url}”
- Za uređaje i poslužitelj prijedlog je „na”, za aplikaciju „u”: „na uređaju”, „sa svih uređaja”, „na poslužitelju”, „u aplikaciji Air”
- Zahtjev se šalje osobi u dativu („korisniku {displayName}”), a na korisničko ime s prijedlogom „na”: „Poslali ste zahtjev za kontakt na korisničko ime {username}.”
- Ako se engleski tekst promijenio, prevedite ga ponovno umjesto da ispravljate stari prijevod

### Usporedba sa srpskim i bosanskim

Srpski, hrvatski i bosanski pregledava isti izvorni govornik. Struktura je zato ista gdje standardi to dopuštaju: obraćanje s „vi” malim slovom, gumbi u imperativu jednine, upitni naslovi „Želite li …?”, kosa crta za prošlo vrijeme druge osobe, opća imenica ispred rezerviranog mjesta, grane `one`, `few` i `other` bez `=1`, „U redu”, „Air račun” po uzoru na Androidov „Google račun”, „kontakt”, „zahtjev za kontakt”, „korisničko ime”, „ime za prikaz”, „Povezani uređaji”, „Ovaj uređaj”, „QR kôd”, „izbrisati” i „ukloniti”.

Ovo su namjerne razlike. Navedeni srpski i bosanski oblici dolaze iz Androida, Microsoftovih vodiča i aplikacija za razmjenu poruka.

| Tema | Hrvatski | Srpski ili bosanski izvor | Razlog |
|------|----------|---------------------------|--------|
| Navodnici | „…” | Srpski Microsoft i Android: „…“ | Microsoftov vodič za hrvatski propisuje „…” |
| Ponovno | „Pokušajte ponovno.” | Srpski „поново”, bosanski „ponovo” | Microsoftov vodič za hrvatski. Hrvatski Android miješa oba oblika |
| Dopuna glagola | Infinitiv: „Želite li izbrisati poruku?” | Srpski „да” i prezent | Hrvatska sintaksa |
| Futur | „bit će”, „izbrisat ćemo” | Srpski „биће”, „избрисаћемо” | Hrvatski pravopis |
| Račun | „račun” | Srpski „налог”, bosanski „račun” | Android |
| Postavke | „postavke” | Srpski „подешавања”, bosanski „postavke” | Android |
| Obavijesti | „obavijesti” | Srpski „обавештења”, bosanski „obavještenja” | Android |
| Poslužitelj | „poslužitelj” | „сервер”, „server” | Android |
| Spremiti | „Spremi” | „Сачувај”, „Sačuvaj” | Android |
| Međuspremnik | „međuspremnik” | Srpski „привремена меморија”, bosanski „međumemorija” | Android |
| Znamenka | „znamenka” | „цифра”, „cifra” | Android |
| Deblokirati | „Deblokiraj” | Srpski „Одблокирај”, bosanski „Deblokiraj” | Android |
| Datoteka | „datoteka” | Srpski Android „датотека” i „фајл”, bosanski „fajl” | Android |
| Pogreška | „pogreška” | „грешка”, „greška” | Android i Microsoft |
| Razgovor | „razgovor” | Srpski Android „конверзација”, bosanski Android „razgovor” | Android i hrvatske aplikacije za razmjenu poruka |
| Poveznica | „poveznica” | „линк”, „link” | Hrvatske aplikacije za razmjenu poruka. Hrvatski Android piše „veza”, a ta je riječ u aplikaciji Air zauzeta za mrežnu vezu |
| Privitak | „privitak” | Srpske i bosanske aplikacije za razmjenu poruka: „прилог”, „prilog” | Hrvatske aplikacije za razmjenu poruka |
