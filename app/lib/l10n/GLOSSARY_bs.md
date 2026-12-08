# Glosar lokalizacije (bosanski)

Ovaj glosar određuje osnovne pojmove korisničkog interfejsa aplikacije Air da bi prijevodi ostali dosljedni.

Šablon `app_en.arb` određuje šta pojedini tekst kaže. Glosar određuje kojim pojmovima to kaže. Ako se šablon i glosar ne slažu, prijavite neslaganje i ne birajte sami.

## Varijanta

Air koristi standardni bosanski jezik, ijekavski izgovor i latinicu, prema Pravopisu bosanskoga jezika (2018), Gramatici bosanskoga jezika i Rječniku bosanskog jezika. Kôd prijevoda je `bs`, a birač jezika prikazuje „Bosanski“.

Jezička varijanta dobija vlastite fajlove, vlastiti ARB fajl i vlastiti glosar. Ne miješa se s hrvatskim ni sa srpskim prijevodom.

Gdje se bosanski standard razlikuje od hrvatskog i srpskog, odlučuje Microsoftov stilski vodič za bosanski jezik. Android na bosanskom služi samo kao dodatna potvrda, jer nije dosljedan. Na nekim dugmadima ima formalni imperativ („Izbrišite“, „Podijelite“), za „OK“ piše „Uredu“, a za „Something went wrong“ piše „Nešto nije uredu“. Air piše „U redu“ i „Nešto nije u redu“, odvojeno, kako propisuje pravopis.

Hrvatski, srpski i bosanski prijevod pregleda isti izvorni govornik. Zato struktura i izbor pojmova prate hrvatski i srpski glosar gdje god standardi to dopuštaju. Svako namjerno odstupanje navedeno je u ovom glosaru i sabrano u odjeljku „Za prevodioca“.

Riječi koje Air koristi tamo gdje standardi imaju različite oblike:

| Koristimo | Ne koristimo | Napomena |
|-----------|--------------|----------|
| račun | nalog | Kao Android na bosanskom: „Google račun“ |
| postavke | podešavanja | Kao Microsoft i Android na bosanskom |
| obavještenje | obavijest, obaveštenje | Kao Microsoft i Android na bosanskom |
| fajl | datoteka | Kao Microsoft i Android na bosanskom |
| ekran | zaslon | |
| dugme, množina dugmad | gumb | Microsoft: „Pristup dugmetu Start“ |
| tastatura, tipka | tipkovnica, taster | Microsoft: „tipka za razmak“ |
| historija | povijest, istorija | |
| sačuvati | spremiti, pohraniti | Dugme „Sačuvaj“, kao Android na bosanskom |
| otkazati | odustati | Dugme „Otkaži“, kao Microsoft i Android na bosanskom |
| kreirati | izraditi, stvoriti | Kao Android na bosanskom |
| odabrati | izabrati | |
| greška | pogreška | |
| tačno, tačan | točno, točan | |
| dozvoliti | dopustiti | |
| sinhronizirati, šifrirati, reagirati | sinkronizirati, sinhronizovati, šifrovati, reagovati | Glagoli na -irati, kao Android na bosanskom |
| učestvovati | sudjelovati | |
| server | poslužitelj | |
| međuspremnik | privremena memorija, spremnik, međumemorija | Kao Microsoft |
| otpremiti | prenijeti, učitati | Engl. „upload“, kao Android na bosanskom |
| deblokirati | odblokirati | Kao Android na bosanskom |
| pošiljalac, primalac | pošiljatelj, primatelj | |
| niko, neko | nitko, netko | |
| također | takođe | |
| jučer | juče | |
| u toku | u tijeku | |
| trgovina | prodavnica | Za App Store, Google Play i Microsoft Store, kao Android na bosanskom |
| uslovi korištenja | uvjeti korištenja, uslovi korišćenja | |
| cifra | znamenka | |
| verzija, funkcija | inačica, značajka | |

Gramatika slijedi Microsoftov vodič:

- Iza modalnih glagola (htjeti, željeti, moći, trebati) stoji infinitiv, ne „da“ s prezentom: „Želite li izbrisati poruku?“, „Možete pokušati ponovo.“, „Prvo trebate ažurirati aplikaciju Air.“ Ne „Želite li da izbrišete poruku?“. Ovo je namjerna razlika prema srpskom.
- Futur I pišemo odvojeno. Infinitiv na -ti gubi završno i ispred pomoćnog glagola: „bit će izbrisan“, „kreirat će se“, „Odbit ćete zahtjev“. Ne „biće“. Infinitiv na -ći ostaje cijeli: „Nećete moći vratiti račun.“
- Zavisno pitanje uvodi „da li“, kao kod Microsofta: „Provjerite da li je kôd tačan.“ Naslov u obliku pitanja ima „li“ iza glagola: „Želite li …?“

Imenica „kôd“ ima znak dužine u nominativu i akuzativu jednine, da se ne bi čitala kao prijedlog „kod“: „QR kôd“, „Unesite kôd pozivnice“. Ostali oblici su bez znaka: „koda“, „kodom“, „kodovi“, „kodove“, „kodova“. Tako piše Android na bosanskom.

## Obraćanje korisniku

Air se korisniku u svim tekstovima obraća sa „vi“, kao Android i Microsoft. Obraćanje se ne mijenja od teksta do teksta.

Zamjenice za korisnika usred rečenice pišemo malim slovom: vi, vas, vam, vaš, vaša, vaše. Microsoft „Vaš“ s velikim slovom izričito označava kao grešku. Ličnu zamjenicu izostavljamo gdje glagol pokazuje lice: „Nemate pristup ovoj poruci.“, ne „Vi nemate pristup …“. Prisvojnu zamjenicu izostavljamo kad je jasno čija je stvar: „Otvorite aplikaciju Air na starom uređaju“, ne „na vašem starom uređaju“. Kad je prisvojna zamjenica potrebna, a korisnik je subjekat, pišemo „svoj“: „Odaberite server na kojem želite kreirati svoj račun.“, „Dodirnite za prikaz svojih uređaja.“ Kad je subjekat neko drugi, pišemo „vaš“: „{displayName} vam je poslao/la zahtjev za kontakt putem vašeg korisničkog imena {username}.“ U participskoj konstrukciji kao „poslan putem …“ „svoj“ bi se mogao odnositi na pošiljaoca, pa i tu pišemo „vaš“: „Prihvatili ste zahtjev za kontakt od korisnika {displayName} poslan putem vašeg korisničkog imena {username}.“

Oblik zavisi od vrste teksta:

- Dugmad, stavke menija, prekidači i polja za potvrdu koji imenuju radnju su u imperativu 2. lica jednine, kao na hrvatskom i srpskom: „Otkaži“, „Izbriši“, „Ukloni“, „Pokušaj ponovo“, „Pošalji“. Formalni imperativ koji Android na bosanskom ima na nekim dugmadima Air na dugmadima ne koristi.
- Prekidač koji opisuje radnju koja se ponavlja ima nesvršeni glagol: „Šalji tipkom Enter“, „Briši istekle zahtjeve za kontakt“. Prekidač koji jednom postavlja stanje ima svršeni glagol: „Ograniči automatsku reprodukciju GIF-ova“, „Označi kao potvrđeno“. Glagol „generirati“ je dvovidan: „Generiraj preglede linkova“.
- Opcije za predmet u obrascu „Kontakt s Air timom“ postaju predmet e-poruke Air timu. Zato nisu u imperativu, nego su izjava ili imenica: „Nešto ne radi“, „Imam pitanje“, „Zahtjev za novu funkciju“, „Drugo“.
- Upute, savjeti, opisi, poruke o greškama i svi ostali tekstovi su u imperativu 2. lica množine: „Pokušajte ponovo.“, „Unesite kôd pozivnice...“, „Dodirnite za kopiranje“.
- Naslov dijaloga za potvrdu u obliku pitanja je „Želite li“ s infinitivom: „Želite li izbrisati poruku?“, „Želite li blokirati korisnika {displayName}?“. Tako piše Microsoft („Želite li nastaviti?“), i tako je paralelno s hrvatskim. Android na bosanskom češće piše goli infinitiv („Izbrisati poruku?“). Air ga ne koristi.
- Naslov dijaloga, okna ili koraka koji imenuje radnju, a nije pitanje, je glagolska imenica: „Uklanjanje člana“, „Promjena naziva grupe“, „Prekid veze s uređajem“, „Dodavanje članova“, „Brisanje Air kontakta“, „Napuštanje grupe“, „Potvrda povezivanja“, „Unos koda pozivnice“. Isti engleski tekst zato može biti glagolska imenica u naslovu i imperativ na dugmetu: naslov „Uklanjanje člana“, dugme „Ukloni člana“.
- Izuzetak je naslov ekrana koji pita za odredište i završava se trotačkom, kao „Send to…“. On je u imperativu: „Pošalji u…“. Glagolska imenica „Slanje u…“ čitala bi se kao status, kao da se poruka već šalje.
- Naslov kartice ili ekrana koji od korisnika traži da nešto uradi je uputa u imperativu množine: „Ažurirajte aplikaciju Air“ (`updateReminder_title`), „Ažurirajte da biste nastavili koristiti aplikaciju Air“ (`appOutdatedScreen_message`).

Česta dugmad su „Otkaži“, „U redu“, „Sačuvaj“, „Zatvori“, „Pošalji“, „Kopiraj“, „Podijeli“, „Potvrdi“, „Kreiraj“, „Dodaj“, „Dalje“, „Gotovo“, „Otvori“, „Provjeri“, „Osvježi“, „Ažuriraj“ i „Prikaži sve“. „Dalje“ je isto kao na hrvatskom i srpskom. Android na bosanskom piše „Naprijed“, Air ne.

Ustaljene formulacije:

- „Are you sure you want to …“ je „Želite li stvarno …?“: „Želite li stvarno zatvoriti?“, „Želite li stvarno ukloniti korisnika {displayName} iz grupe?“. Ne „Jeste li sigurni …?“, iako je to najčešći oblik u Androidu na bosanskom, jer je pridjev o korisniku.
- „Failed to …“ je glagolska imenica s „nije uspjelo“, „nije uspjela“ ili „nije uspio“, prema rodu imenice, kao kod Microsofta („Povezivanje nije uspjelo“): „Slanje poruke nije uspjelo. Pokušajte ponovo.“, „Ažuriranje profila nije uspjelo“, „Brisanje Air kontakta nije uspjelo. Pokušajte ponovo.“ Status „Failed to send“ je „Slanje nije uspjelo“.
- Naslov s glagolskom imenicom, kao „Linking failed“, ima isti oblik: „Povezivanje nije uspjelo“, „Promjena naziva nije uspjela.“, „Prekid veze nije uspio.“
- „Couldn't …“ i „… couldn't be …“ su „Nije bilo moguće …“ s infinitivom. Za trajnu nemogućnost pišemo „Nije moguće …“, kao Microsoft za „Cannot …“. Objekat je u akuzativu: „Nije bilo moguće promijeniti naziv uređaja {deviceName}.“, „Neke osobe nije bilo moguće dodati“, „Nije moguće dodati“.
- „Something went wrong“ je „Nešto nije u redu“, kao Microsoft. Ne „Nešto nije uredu“ ni „Došlo je do greške“.
- „Try again“ je na dugmetu „Pokušaj ponovo“, a u uputi „Pokušajte ponovo.“ Uvijek „ponovo“, ne „ponovno“.
- „Wait a moment, then try again.“ je „Sačekajte trenutak, a zatim pokušajte ponovo.“
- „If turned on, …“ je „Ako je uključeno, …“.
- „… is not available“ je „… nije dostupan“, „… nije dostupna“ ili „… nije dostupno“, prema rodu: „Kamera nije dostupna.“, „Prilog više nije dostupan.“
- „Copied to clipboard“ je „Kopirano u međuspremnik“.
- „Learn more.“ je „Saznajte više.“
- „(required)“ je „(obavezno)“, a „(optional)“ je „(neobavezno)“. To je ustaljena oznaka u srednjem rodu i ne slaže se s imenicom: „Naziv grupe (obavezno)“.
- Namjera „To …, …“, kad radnju vrši korisnik, je „Da biste …, …“: „Da biste povezali ovaj uređaj, osvježite kodove i pokušajte ponovo.“
- „Tap to …“ je „Dodirnite za …“ s glagolskom imenicom: „Dodirnite za kopiranje“, „Dodirnite za prikaz slike profila“. Na računaru „Kliknite za kopiranje“.
- Radnja u toku je glagolska imenica s trotačkom bez razmaka, kao kod Microsofta: „Slanje…“, „Uspostavljanje veze...“, „Otpremanje {current} od {total}…“.
- Ako engleski tekst nema „please“, prijevod ne dodaje „molimo“. Gdje ga ima, smijete ga izostaviti, jer je obraćanje sa „vi“ već uljudno, a Microsoft savjetuje da se formule uljudnosti izostavljaju: „Trenutno nema slobodnih pozivnica. Pokušajte ponovo kasnije.“

Tekst koji korisnik šalje prijateljima (pozivnica kopirana u međuspremnik) nikome se ne obraća ni sa „vi“ ni sa „ti“. Koristi 1. lice množine ili bezličnu konstrukciju: „Dopisujmo se u aplikaciji Air: https://air.ms/download. Kôd pozivnice: {code}.“ i „Za pridruživanje je dovoljan jedan od ovih kodova pozivnica:“.

## Rod

Aplikacija ne zna rod korisnika ni osoba čija imena stoje u čuvarima mjesta. Zato:

- Prošlo vrijeme druge osobe ima oblik s kosom crtom, kao u aplikacijama za razmjenu poruka na bosanskom: „{user1} je dodao/la korisnika {user2}“, „{displayName} je prihvatio/la vaš zahtjev za kontakt.“, „{senderName} je izbrisao/la ovu poruku.“ Oblik s kosom crtom vrijedi samo za osobe, nikada za stvari.
- Zapis je glagolski pridjev radni muškog roda, kosa crta i „la“ umjesto završnog „o“: dodao/la, uklonio/la, poslao/la, kreirao/la, izbrisao/la, prihvatio/la, promijenio/la, napustio/la, reagirao/la. Bez razmaka oko kose crte.
- Ako ženski oblik mijenja osnovu (otišao, otišla, mogao, mogla, rekao, rekla, došao, došla, našao, našla), iza kose crte pišemo cijeli ženski oblik: „otišao/otišla“. Ne „otišao/la“. Gdje je moguće, odaberite glagol s pravilnim oblikom: „napustio/la grupu“, ne „otišao/otišla iz grupe“.
- Prošlo vrijeme korisnika je glagolski pridjev radni u množini, koji u formalnom obraćanju ne pokazuje rod: „Izbrisali ste ovu poruku.“, „Poslali ste zahtjev za kontakt korisniku {displayName}.“ Isto vrijedi za kondicional i futur: „da biste povezali“, „moći ćete“. Miješani oblici, kao „ste izbrisao“, nisu dozvoljeni.
- Pasiv o drugoj osobi dobija opću imenicu kao subjekat, a glagolski pridjev trpni se slaže s njom: „Korisnik {user1} je dodan u razgovor“, „Korisnik {user1} je uklonjen iz razgovora“. Ne „{user1} je dodan/a“.
- Pridjev ili glagolski pridjev o imenovanoj osobi slaže se s općom imenicom ispred imena: „Označili ste korisnika {displayName} kao potvrđenog.“ Stanje bez imenice je u srednjem rodu: „Potvrđeno“, „Nepotvrđeno“, „Blokirano“.
- Formalni pridjev u množini („sigurni“) gramatički je ispravan, ali ga o korisniku ipak ne koristimo. Prednost ima glagol: „Želite li stvarno zatvoriti?“, ne „Jeste li sigurni da želite zatvoriti?“. Isto vrijedi za „jedini“: „samo ih vi možete pročitati“.
- Bez imenica muškog roda o korisniku: „Više ne učestvujete u ovom razgovoru.“, ne „Više niste član ovog razgovora.“
- Zamjenice on, ona, ga, je, mu, joj, njegov i njen otkrivaju rod kad se odnose na osobu. Engleski „they“ i „them“ za jednu osobu je „ta osoba“. Daljnje zamjenice se slažu s imenicom „osoba“: „dok tu osobu ne deblokirate“, „Ta osoba neće moći vidjeti da ste je blokirali.“, „pošaljite joj novi zahtjev“.
- Pravilo vrijedi samo za ljude. Za stvari, kao korisničko ime, kôd, uređaj ili aplikaciju, zamjenice koristimo normalno: „Korisničko ime {username} nije pronađeno. Provjerite ga i pokušajte ponovo.“
- Muški rod imenice „korisnik“ je uključivi oblik za sve, kako navodi Microsoft. Oblici kao „korisnik/ca“ nisu dozvoljeni.

## Padeži i čuvari mjesta

Aplikacija ne mijenja imena u čuvarima mjesta (placeholder, npr. `{displayName}`). To vrijedi za imena za prikaz, nazive grupa i razgovora, nazive uređaja i korisnička imena. Zato:

- Kao subjekat ime stoji u nominativu, bez dodataka: „{displayName} vam je poslao/la zahtjev za kontakt.“
- Kad bi ime moralo stajati u drugom padežu, padež preuzima opća imenica ispred čuvara mjesta, a ime ostaje nepromijenjeno: „korisnika {displayName}“, „od korisnika {displayName}“, „korisniku {displayName}“, „s korisnikom {displayName}“, „u grupi {groupName}“, „iz grupe {groupName}“, „putem grupnog razgovora {groupName}“, „u razgovoru {chatTitle}“, „uređaja {deviceName}“, „na korisničko ime {username}“. Microsoft isto propisuje za nazive proizvoda: „Fajlovi pomoći programa Microsoft Excel“.
- Opća imenica je zadano „korisnik“. Kad engleski kaže „contact“, opća imenica je „kontakt“: „Želite li stvarno izbrisati Air kontakt {displayName}?“ Ispred naziva grupe stoji „grupa“, a kad engleski kaže „group chat“, „grupni razgovor“. Ispred naziva razgovora stoji „razgovor“, ispred naziva uređaja „uređaj“, a ispred korisničkog imena „korisničko ime“.
- Opća imenica daje rod i glagolskom pridjevu: „Korisničko ime {username} nije pronađeno.“
- Engleski „named“ je „pod nazivom“: „Povezali ste novi uređaj pod nazivom {device} sa svojim računom.“
- Čuvaru mjesta ništa ne dodajemo, ni direktno ni iza apostrofa ili crtice. Ne „{displayName}a“, „{displayName}'u“ ni „{displayName}-om“.
- Prijedlog ne stoji direktno ispred imena, naziva ni korisničkog imena. Između njih uvijek stoji opća imenica. Izuzetak su brojevi, datumi i vrijeme, jer se cifre ne mijenjaju po padežima: „za {count} dana“, „Povezano {date} u {time}“, „{current} od {total}“.
- Prijedlozi „s“ i „sa“ te „k“ i „ka“ zavise od prvog glasa sljedeće riječi, a aplikacija taj glas ne zna. Zato nikada ne stoje direktno ispred čuvara mjesta, ni ispred broja. Opća imenica stoji između, a ona određuje oblik prijedloga. Air piše „sa“ ispred s, š, z, ž i ispred „mnom“, a „s“ u svim ostalim slučajevima: „s korisnikom {displayName}“, „s grupom {groupName}“, „sa svojim računom“. Za emoji koristimo instrumental bez prijedloga: „emojijem {emoji}“.
- Tekst poruke u čuvaru mjesta {message} stoji u navodnicima i ne mijenja se. Prijedlog „na“ ispred njega je zato dozvoljen: *{user} je reagirao/la emojijem {emoji} na „{message}“*.
- Kad su u rečenici dva naziva grupe, oba dobijaju opću imenicu: „{user} je promijenio/la naziv grupe {old_name} u naziv {new_name}“.
- Lista imena stoji iza dvotačke u nominativu: „Grupa {groupName} je kreirana, ali sljedeće osobe nije bilo moguće dodati: {memberNames}.“, „Za: {first} i {second}“.
- Tehnički tekst u čuvarima mjesta {error} i {url} stoji iza dvotačke: „Provjera koda pozivnice nije uspjela: {error}“.
- Čuvare mjesta {termsOfUseLink} i {settingsLink} zamjenjuje tekst linka iz vlastitog ključa. Taj tekst je u padežu koji rečenica traži i u rečenici se pojavljuje doslovno. `introScreen_termsLinkText` je „Uslove korištenja“ (akuzativ) za rečenicu „Kreiranjem računa prihvatate naše {termsOfUseLink}.“ `invitationCodeScreen_notificationsLinkText` je „dodirnite ovdje“ za rečenicu „Da biste dozvolili push obavještenja, {settingsLink}.“
- Enklitike stoje na drugom mjestu u rečenici. Upitna riječca „li“ ide prva, pomoćni glagol „je“ ide iza zamjeničkih enklitika, a ostali pomoćni glagoli ispred njih: „Želite li …“, „{displayName} vam je poslao/la zahtjev za kontakt.“, „da ste je blokirali“, „Moći ćete se dopisivati“.

## Velika slova

Vrijedi bosanski pravopis, ne engleski. U naslovima i na dugmadima veliko slovo imaju samo prva riječ i vlastita imena, kako navodi i Microsoft, čak i kad engleski šablon piše svaku riječ velikim slovom: „Kodovi pozivnica“, „Sigurnosni kôd“. Dane, mjesece i jezike pišemo malim slovom: „ponedjeljak“, „januar“, „engleski“. Birač jezika prikazuje „Bosanski“, jer je to prva riječ oznake. Nazivi dokumenata, kao „Uslovi korištenja“, imaju veliko slovo samo na prvoj riječi, i usred rečenice: „prihvatate naše Uslove korištenja“.

Kratak tekst u zagradi koji nije rečenica piše se malim slovom: „Korisničko ime (obavezno)“, „Skeniraj QR kôd (nije dostupno)“. Tekst koji šablon piše velikim slovima ostaje takav: „NAZIV DOMENE“. Red koji nastavlja naslov počinje malim slovom: „na korisničko ime {username}“, „putem svoje grupe {groupName}“.

Zamjenice vi, vas, vam i vaš usred rečenice pišemo malim slovom. Kartica „Vi“ ima veliko slovo jer je to prva riječ oznake.

Riječ „internet“ pišemo malim slovom, kao Microsoft. Nazivi proizvoda i tipki zadržavaju velika slova: App Store, Google Play, Microsoft Store, Enter.

## Interpunkcija

Navodnici su „…“ (U+201E i U+201C), a unutrašnji navodnici ‚…‘ (U+201A i U+2018), prema Pravopisu bosanskoga jezika. Android na bosanskom i druge aplikacije na bosanskom navode rijetko, i tada uglavnom engleskim “…”. Microsoftovi primjeri miješaju "…" i “…”. Air slijedi pravopis i ostaje paralelan sa srpskim i hrvatskim. Engleske "..." i “...” u prijevodu zamjenjujemo sa „...“. Izuzetak je `deleteAccountScreen_confirmationInputLabel`, gdje riječ 'delete' ostaje neprevedena u ravnim jednostrukim navodnicima, jer aplikacija upoređuje upravo tu riječ: „Unesite 'delete' za potvrdu.“

Naziv dugmeta, kartice ili opcije u rečenici stoji u navodnicima, i kad ih šablon nema: *dodirnite „Poveži uređaj“*. U putanji kroz meni svaka stavka ima vlastite navodnike, a znak razdvajanja ostaje kao u šablonu, npr. znak > ili strelica: *„Vi“ > „Uređaji“*. Nazive tipki pišemo bez navodnika, osim gdje ih šablon ima: *Ako je uključeno, tipka „Enter“ na tastaturi šalje poruku.* Tačka stoji iza zatvorenih navodnika, kao kod Microsofta.

Zarez slijedi pravilo iz Microsoftovog vodiča. Kad zavisna rečenica stoji ispred glavne, zarez je obavezan: „Ako je uključeno, …“, „Da biste povezali ovaj uređaj, osvježite kodove …“. Kad glavna rečenica stoji ispred zavisne, zareza nema, ni ispred „da“, „da biste“, „ako“, „kada“, „jer“ i „da li“: „Odaberite koliko dugo razgovor treba biti utišan.“, „Dodirnite uređaj da biste uredili njegov naziv.“ Ispred „ali“, „a“ i „nego“ zarez uvijek stoji: „Grupa {groupName} je kreirana, ali …“, „Sačekajte trenutak, a zatim pokušajte ponovo.“ Odnosna rečenica s „koji“ nema zarez kad određuje imenicu („ime koje će drugi vidjeti“), a ima ga kad samo dodaje podatak. Ispred „i“ i „ili“ na kraju nabrajanja zareza nema, i kad ga engleski ima: „Koristite slova, brojeve ili crtice.“

Tekst se završava istim znakom kao izvornik. To može biti tačka, upitnik, uzvičnik ili dvotačka. Ako izvornik na kraju nema znak, nema ga ni prijevod. Uzvičnik ostaje gdje ga šablon ima.

Trotačka prati zapis u šablonu. Ako šablon ima tri tačke „...“, ima ih i prijevod. Ako ima jedan znak „…“, ima ga i prijevod. Ispred trotačke nema razmaka, kako propisuje Microsoft i kako piše Android na bosanskom: „Slanje…“, „Dodajte ime...“.

Bosanski ne koristi dugu crtu. Dugu crtu iz šablona zamijenite zarezom, zagradom ili novom rečenicom.

Skraćenice dobijaju padežne nastavke iza crtice, kao kod Microsofta („SAD-a“): „GIF-ova“, „URL-a“. Za Air to ne vrijedi.

Razmaci su obični. Neprelomive razmake ne unosimo u ARB fajlove.

## Brojevi i jedinice

Između broja i jedinice stoji razmak: „5 MB“. Jedinice za bajtove su B, kB, MB, GB, TB, PB, EB, ZB i YB, s malim k, kao u Androidu na bosanskom („16 kB“). Decimalni zarez i tačku za hiljade oblikuje aplikacija.

Vremenska oznaka za minute je „{count} min“, bez tačke. Vrijeme dobija prijedlog „u“: „Poslano {date} u {time}“.

Cifre iz šablona ostaju cifre: „Možete imati najviše 5 korisničkih imena.“, „8 sati“. Imenica iza fiksnog broja slaže se kao u granama množine: „1 sat“, „8 sati“, „24 sata“, „3 puta“, „10 puta“, „5 znakova“, „63 znaka“.

## Jednina i množina

Bosanski koristi CLDR kategorije `one`, `few` i `other`. Za cijele brojeve odlučuju posljednje dvije cifre:

- `one`: završava na 1, ali ne na 11: 1, 21, 31, 101 („1 uređaj“, „21 uređaj“)
- `few`: završava na 2, 3 ili 4, ali ne na 12, 13 ili 14: 2, 3, 4, 22, 23, 24 („3 uređaja“)
- `other`: sve ostalo, i 0, 5 do 20, 25 do 30 i 100 („5 uređaja“, „12 uređaja“)

Pošto `one` obuhvata i 21, 31 i 101, grana `one` uvijek ima {count}, nikada riječ „jedan“. Grana `other` je obavezna, bez nje provjera ne prolazi. Granu `=0` pišemo bez broja kad se tako bolje čita: „Nema povezanih uređaja.“

Imenica, pridjev i glagol prate granu:

| Grana | uređaj (m. r.) | osoba (ž. r.) | iza „za“ (akuzativ) | Slaganje |
|-------|----------------|---------------|---------------------|----------|
| `one` | {count} uređaj | {count} osoba | za {count} minutu | {count} uređaj je povezan |
| `few` | {count} uređaja | {count} osobe | za {count} minute | {count} uređaja su povezana |
| `other` | {count} uređaja | {count} osoba | za {count} minuta | {count} uređaja je povezano |

Primjeri:

- `linkedDevicesScreen_deviceCount`: `{count, plural, =0 {Nema povezanih uređaja.} one {{count} povezan uređaj.} few {{count} povezana uređaja.} other {{count} povezanih uređaja.}}`
- `groupDetails_memberCount`: `{count, plural, one {{count} osoba} few {{count} osobe} other {{count} osoba}}`
- `contactRequest_expiresInDays`: `{count, plural, one {Ističe za {count} dan} few {Ističe za {count} dana} other {Ističe za {count} dana}}`
- `contactRequest_expiresInHours`: `{count, plural, one {Ističe za {count} sat} few {Ističe za {count} sata} other {Ističe za {count} sati}}`
- `contactRequest_expiresInMinutes`: `{count, plural, one {Ističe za {count} minutu} few {Ističe za {count} minute} other {Ističe za {count} minuta}}`
- `composer_editsLeft`: `{count, plural, one {Još {count} uređivanje} few {Još {count} uređivanja} other {Još {count} uređivanja}}`
- `shareScreen_tooManyAttachments`: `{max, plural, one {Previše fajlova. Odjednom možete podijeliti najviše {max} fajl.} few {Previše fajlova. Odjednom možete podijeliti najviše {max} fajla.} other {Previše fajlova. Odjednom možete podijeliti najviše {max} fajlova.}}`

Kad se imenica slaže s jednim brojem, a rečenica s drugim, koristite dvotačku. `linkedDevicesScreen_deviceCountWithLimit` je „Povezani uređaji: {count} od {maxDevices}.“ i dovoljna je jedna grana `other`. Isto rješenje treba `editDialog_characters_remaining`, koji nema grane množine, a broj je promjenljiv: „Znakovi: {characters}/{remaining}“.

Grana `=1` je u prijevodu zabranjena. Alat `flutter gen-l10n` pretvara je u argument `one`, a intl taj argument koristi za cijelu kategoriju `one`, dakle i za 21, 31 i 101. Grana `=1` bez broja zato bi se prikazala i za 21. Ako `=1` i `one` stoje jedna pored druge, jedna tiho prepisuje drugu. Android na bosanskom piše obje grane jednu pored druge („=1{…}one{…}“). To ne prepisujte. Umjesto `=1` pišemo granu `one` s {count}. Grana `=0` je sigurna, jer bosanski nema CLDR kategoriju `zero`.

`shareScreen_recipients` u šablonu ima grane `=1` i `=2`. Bosanski nema kategoriju `two`, a 2 i 3 su obje u kategoriji `few`, pa preslikavanje u `one` i `two` iz slovenskog glosara ovdje ne radi u potpunosti. Grana `=1` postaje `one`. Broj {count} tu nije potreban, jer razgovora ima najviše tri, a duža lista koristi `shareScreen_recipientsMore`. Grana `=2` ostaje `=2`. Alat je pretvara u argument `two`, koji bosanski dobija samo za tačno 2. Za 3 pravila daju `few`, a bez grane `few` vrijedi `other`. Zato ovdje ne pišite granu `few`:

`{count, plural, one {Za: {first}} =2 {Za: {first} i {second}} other {Za: {first}, {second} i {third}}}`

`shareScreen_recipientsMore` ne treba slaganje, pa je dovoljna jedna grana: `{rest, plural, other {Za: {first}, {second} i još {rest}}}`.

Ako je tekst u svim oblicima isti, dovoljna je jedna grana `other`.

## Air

„Air“ se ne prevodi i ne mijenja. Nikada ne dobija nastavak, ni direktno ni iza crtice ili apostrofa: ne „Aira“, „Airu“, „Airom“, „Air-a“, „Air-u“ ni „Airov“. Kad je potreban padež, preuzima ga imenica uz Air.

Air stoji iza opće imenice kad je Air naziv same te stvari:

- „aplikacija Air“: „u aplikaciji Air“, „Otvorite aplikaciju Air na starom uređaju.“, „Pridruži se aplikaciji Air“
- nazivi trgovina, kako Microsoft propisuje za nazive proizvoda: „Otvorite trgovinu App Store i ažurirajte aplikaciju Air.“ Isto „trgovinu Google Play“ i „trgovinu Microsoft Store“.

Air stoji ispred imenice kad nešto pripada aplikaciji Air. To je obrazac koji Android na bosanskom koristi za „Google račun“. Air se ne mijenja, a padež nosi imenica:

- „Air račun“: „Izbriši Air račun“, „Air računi se ne prenose automatski na nove uređaje.“
- „Air kontakt“: „Novi Air kontakt“, „vaši Air kontakti“, „Brisanje Air kontakta“
- „Air tim“ za ljude koji razvijaju aplikaciju: „Kontakt s Air timom“, „to pomaže Air timu da ispravi greške“

Kao subjekat u nominativu „Air“ stoji sam: „Air je u fazi ograničenog pristupa.“, „Air nikada ne može vidjeti sadržaj razgovora.“ Glagolski pridjev, pridjev ili kondicional se s golim „Air“ ne slažu, jer rod nije određen. Tada koristite imenicu: „Air tim će biti obaviješten da ta osoba možda šalje neželjene poruke.“, ne „Air će biti obaviješten“. „Da bi aplikacija Air radila bez problema, …“, ne „Da bi Air radio …“.

Ustaljeni prijevodi: „Air account“ je „Air račun“, „Air contact“ je „Air kontakt“, „on Air“ je „u aplikaciji Air“, „Join Air“ je „Pridruži se aplikaciji Air“, „Contact Air“ je „Kontakt s Air timom“, „Share to Air“ je „Dijeljenje u aplikaciju Air“, „Update Air“ je „Ažurirajte aplikaciju Air“.

## Osnovni pojmovi

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Air** | Naziv aplikacije | Ne prevodi se i ne mijenja. Padež nosi imenica: „u aplikaciji Air“, „Air računa“ |
| **Račun** | Korisnikov Air račun | „Air račun“, „Kreiraj račun“. Ne „nalog“ |
| **Korisničko ime** | Jedinstveno ime koje korisnik dijeli da bi drugi s njim stupili u kontakt | Samo za uspostavljanje kontakta. Množina „korisnička imena“, genitiv množine „korisničkih imena“. Ime koje ima neko drugi je „zauzeto“: „Korisničko ime je već zauzeto“, „može ga zauzeti neko drugi“. Ne „preuzeti“, to je glagol za „download“ |
| **Ime za prikaz** | Ime koje drugi vide u razgovorima | Engl. „display name“. Nije isto što i korisničko ime. Ne „nadimak“, „ime profila“ ni „prikazno ime“ |
| **Razgovor** | Razmjena poruka između dvije ili više osoba | Engl. „chat“. Kartica „Razgovori“, „Novi grupni razgovor“. Kao Android na bosanskom za „conversation“. Ne „chat“, „čet“ ni „konverzacija“. Glagol „chat“ je „dopisivati se“: „Dopisujmo se u aplikaciji Air“ |
| **Kontakt** | Drugi korisnik kojem možete pisati | „Air kontakt“, „Novi Air kontakt“ |
| **Član** | Učesnik grupnog razgovora | U grupama, i za žene. Ne u rečenicama o korisniku |
| **Osoba, osobe** | Engl. „person, people“ | „Dodaj osobe“, „5 osoba“. I za „they“ i „them“ o jednoj osobi: „ta osoba“. Za ljude općenito piše se „ljudi“: „Putem korisničkih imena ljudi stupaju u kontakt“ |
| **Korisnik** | Bilo ko ko koristi Air | Zadana opća imenica ispred čuvara mjesta. „Nepoznati korisnik“, „Blokirani korisnik“. Oznaka koja stoji umjesto imena ima određeni oblik pridjeva: „Nepoznati razgovor“, „Nepoznati uređaj“ |
| **Aplikacija** | Engl. „app“ | „aplikacija Air“. Ne „program“ ni „app“ |
| **Klijent** | Engl. „client“ | Samo u tehničkom tekstu. Inače „verzija aplikacije“: „ima zastarjelu verziju aplikacije“ |
| **Slika profila** | Slika koju drugi vide pored imena za prikaz | Kod grupe „slika grupe“ |

## Poruke

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Poruka** | Tekst, slika ili fajl poslan u razgovoru | „Nove poruke“, „U ovom razgovoru nema poruka“, „historija poruka“ |
| **Izbriši za mene**, **Izbriši za sve** | Brisanje poruke samo s vlastitih uređaja ili kod svih u razgovoru | |
| **Skica** | Napisana, ali neposlana poruka | Na listi razgovora. Ne „nacrt“ |
| **Prilog** | Fajl ili slika poslana uz poruku | „Prilog je sačuvan“, „Prilog više nije dostupan.“ |
| **Napiši** | Engl. „compose“ | „Napiši e-poruku“, „dugme za pisanje“ |
| **Uredi** | Izmjena već poslane poruke | Oznaka „Uređeno“, zaglavlje „Uređivanje poruke“, „Historija uređivanja“. Engl. „edit“ je uvijek „urediti“. Engl. „change“ je „promijeniti“: „Promijeni naziv grupe“. Engl. „rename“ je „promijeniti naziv“ |
| **Odgovori** | Odgovor na određenu poruku | |
| **Detalji** | Engl. „Info“ i „details“ | Stavka menija „Detalji“, naslov „Detalji poruke“, „Detalji grupe“. Ne „Info“ |
| **Reagiraj** | Dodavanje emojija poruci | Imenica „reakcija“. O drugoj osobi „je reagirao/la“, o korisniku „reagirali ste“. Emoji stoji u instrumentalu bez prijedloga: „reagirao/la je emojijem {emoji}“ |
| **Emoji** | Slikovni znak | Muški rod: „emojija“, „emojijem“, množina „emojiji“. „Pretraži emojije“. „Nijansa kože“ za boju kože. Ne „emotikon“ ni „smajli“ |
| **Grupa** | Razgovor s više članova | Sam razgovor je „grupni razgovor“. „Naziv grupe“, „slika grupe“, „zajednički grupni razgovor“ za „mutual group chat“ |
| **Za:** | Razgovori u koje ide podijeljeni sadržaj | Engl. „To:“ |

## Radnje i interfejs

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Zahtjev za kontakt** | Zahtjev poslan putem korisničkog imena ili grupe | Engl. „contact request“. Množina „zahtjevi za kontakt“. Kad je jasno, samo „zahtjev“: „Povuci zahtjev“ |
| **Stupiti u kontakt**, **biti u kontaktu** | Engl. „connect“ o ljudima | „osobe s kojima ste u kontaktu“, „sa svima s kojima želite stupiti u kontakt“. Nikada „povezati“ |
| **Dodaj** | Dodavanje osobe u grupu ili među kontakte | |
| **Ukloni** | Engl. „remove“ | Uklanjanje osobe iz grupe, korisničkog imena, reakcije i iskorištenih kodova. Kao Android na bosanskom. Nije prijevod za „delete“ |
| **Izbriši** | Engl. „delete“ | Trajno brisanje sadržaja: poruke, razgovora, kontakta, računa, zahtjeva za kontakt. Nesvršeni oblik „brisati“. Nije prijevod za „remove“. Ne „obriši“, Android to koristi za „clear“ |
| **Napusti** | Vlastiti izlazak iz grupe | „Napusti grupu“, naslov „Napuštanje grupe“. Drukčije od „ukloni“, koje vrijedi za drugu osobu |
| **Blokiraj** | Prestanak primanja poruka od nekoga | Stanje „Blokirano“ |
| **Deblokiraj** | Poništenje blokiranja | Ista riječ na dugmadima i u tekstu dijaloga: „dok tu osobu ne deblokirate“. Ne „odblokiraj“ |
| **Utišaj** | Isključivanje obavještenja za razgovor | „Želite li utišati razgovor?“. Ne „Isključi zvuk“, Android to koristi za zvuk uređaja |
| **Isključi utišavanje** | Poništenje utišavanja | Uvijek taj izraz. Ne „Uključi zvuk“ |
| **Poveži** | Drugom uređaju dati pristup računu | Samo za uređaje: „Poveži uređaj“, „Poveži s postojećim računom“, „povezivanje“, „Povezani uređaji“. Ne za ljude. Ne „upari“, to je Bluetooth |
| **Prekini vezu** | Povezanom uređaju oduzeti pristup | Engl. „unlink“. Naslov „Prekid veze s uređajem“, greška „Prekid veze nije uspio.“, „Prekinuli ste vezu svog računa s uređajem {device}.“ |
| **Uspostavi vezu** | Engl. „connect“ za server ili mrežu | „Uspostavljanje veze...“, „mrežna veza“. Ne za ljude i ne za povezivanje uređaja |
| **Link** | Engl. „link“ na web-adresu | „Želite li otvoriti link?“, „pregledi linkova“. Kao Android na bosanskom. Ne miješati s „povezati“, koje vrijedi za uređaje |
| **Prihvati** | Prihvatanje zahtjeva za kontakt | O drugoj osobi „je prihvatio/la“ |
| **Odbij** | Odbijanje zahtjeva za kontakt | Pošiljalac ne dobija obavještenje o tome |
| **Povuci** | Opoziv poslanog zahtjeva za kontakt | „Povuci zahtjev“, „Ako povučete zahtjev za kontakt, …“. Ne „Otkaži“, to je dugme koje zatvara dijalog |
| **Prijavi neželjene poruke** | Engl. „report spam“ | Moderacija. „Neželjene poruke su prijavljene“. Ne „spam“ ni „neželjena pošta“ |
| **Prijavi se** | Engl. „sign in“ | Povratni glagol: „Prvo se prijavite u aplikaciju Air.“ Drukčije od „Prijavi“ kod neželjenih poruka |
| **Pridruži se** | Engl. „join“ | „Pridruži se aplikaciji Air“ |
| **Dodirnite** | Engl. „tap“ | S akuzativom i bez „na“, kao Android: „Dodirnite uređaj“, *Dodirnite „Pošalji“*. Telefoni i tableti, i u tekstu o drugom uređaju. Ne „tapnite“ ni „pritisnite“ |
| **Kliknite na** | Engl. „click“ | Ključevi `_desktop`. S „na“ i akuzativom, kao Microsoft: „Kliknite na uređaj“, *Kliknite na „Pošalji“*. Uz „za“ bez „na“: „Kliknite za kopiranje“ |
| **Dugme** | Engl. „button“ | Množina „dugmad“. *Dodirnite „Pošalji“ da biste poslali zahtjev za kontakt.* Ne „gumb“ |
| **Pretraži** | Engl. „search“ u polju za pretraživanje | „Pretraži“, „Pretraži pakete“, „Pretraži emojije“ |
| **Otkaži**, **Gotovo**, **Dalje**, **Zatvori**, **Potvrdi** | Engl. „Cancel“, „Done“, „Next“, „Close“, „Confirm“ | „Otkaži“ kao Microsoft i Android na bosanskom. „Dalje“ kao na hrvatskom i srpskom |

## Fajlovi i podaci

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Jedinice za bajtove** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Razmak između broja i jedinice |
| **Veličina priloga** | Veličina sadržaja koji se otprema | „Prilog je prevelik. Najveća dozvoljena veličina je {maxSize}, a stvarna veličina je {actualSize}.“ |
| **Otpremi** | Slanje fajla na server | Engl. „upload“. Imenica „otpremanje“. Kao Android na bosanskom. Drukčije od „preuzmi“ za „download“, koji nijedan tekst ne koristi |
| **Sačuvaj** | Čuvanje priloga na uređaju | „Prilog je sačuvan“, „Čuvanje priloga nije uspjelo“ |
| **Podijeli** | Slanje sadržaja drugoj aplikaciji ili u razgovor | Svršeni glagol na dugmetu. „Dijeljenje u aplikaciju Air“ |
| **Kopiraj** | Kopiranje u međuspremnik | „Kopiraj sve“, „Kopirano u međuspremnik“ |
| **Fajl** | Engl. „file“ | „Drugi fajlovi“, „Previše fajlova“. Ne „datoteka“ |
| **Slike** | Izbor slike iz galerije | „Kamera“ za novu fotografiju, „Drugi fajlovi“ za ostalo |
| **Kamera** | Engl. „camera“ | Kao naziv dozvole u Androidu na bosanskom. I u tekstu o dozvoli: „Kamera nije dostupna.“ Ne „fotoaparat“ |
| **Međuspremnik** | Engl. „clipboard“ | „Kopirano u međuspremnik“ |
| **GIF** | Animirana slika | Nastavci iza crtice: „GIF-ovi“, „Ograniči automatsku reprodukciju GIF-ova“ |

## Status i vrijeme

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Sada** | Ovaj trenutak | Vremenska oznaka vrlo nove poruke, kao Android na bosanskom |
| **{count} min** | Prije nekoliko minuta | Kratko, bez tačke |
| **Danas**, **Jučer** | Današnji i jučerašnji dan | Razdjelnici datuma na listi poruka. Ne „Juče“ |
| **Slanje** | Poruka je na putu do servera | Status poruke |
| **Slanje nije uspjelo** | Poruku nije bilo moguće poslati | Status poruke |
| **Poslano** | Poruka je stigla na server | Status poruke. Statusi su u srednjem rodu. Ne „Poslato“ |
| **Isporučeno** | Poruka je stigla na uređaj primaoca | Status poruke. Ne „Dostavljeno“ |
| **Pročitano** | Primalac je pročitao poruku | Status poruke |
| **Potvrde o čitanju** | Postavka koja određuje da li se dijeli status čitanja | |
| **Uređeno** | Poruka je izmijenjena nakon slanja | Oznaka uz poruku. „Uređeno {date} u {time}“ |
| **Ističe** | Istek zahtjeva za kontakt | „Ističe za 3 dana“, „Ističe za manje od minute“, „Zahtjev za kontakt je istekao.“, „istekli zahtjevi za kontakt“ |
| **Potvrđeno**, **Nepotvrđeno** | Stanje osobe nakon poređenja sigurnosnog koda | Srednji rod, jer nema imenice. Prekidač „Označi kao potvrđeno“, kao „Označi kao pročitano“ u Androidu. Kao Android na bosanskom za „verified“. Ne „verificirano“ ni „provjereno“, jer je „Provjeri“ dugme za korisničko ime |

## Postavke i pomoć

| Pojam | Značenje | Kontekst |
|-------|----------|----------|
| **Profil i postavke** | Ekran s postavkama | |
| **Profil** | Podaci o korisniku koje drugi vide | Ime za prikaz i slika profila |
| **Postavke** | Engl. „settings“ | „sistemske postavke“ su postavke telefona ili tableta. Ne „podešavanja“ |
| **Postavke aplikacije** | Engl. „Preferences“, sekcija | Android na bosanskom za „preferences“ piše „postavke“. Samo „Postavke“ ponovilo bi naslov ekrana. Ne „preference“ |
| **Za programere** | Engl. „Developer“, sekcija | Kao „opcije za programere“ u Androidu na bosanskom |
| **Račun** | Engl. „Account“, sekcija | |
| **Vi** | Engl. kartica „You“ | I na listi članova, u pregledima razgovora i kod reakcija |
| **Bilješke za sebe** | Razgovor s bilješkama među vlastitim uređajima | Engl. „Notes to self“ |
| **Sigurnosni kôd** | Kôd koji dva kontakta uporede da bi se uvjerila da niko ne presreće razgovor | „Uporedite sigurnosni kôd koji vidite s kodom koji vidi korisnik {displayName}.“ |
| **Sveobuhvatno šifriranje** | Engl. „end-to-end encryption“ | Pridjevski „sveobuhvatno šifriran“: „Poruke su sveobuhvatno šifrirane na svim uređajima.“ Kao u bosanskim i hrvatskim aplikacijama za razmjenu poruka. Ne „end-to-end šifriranje“, ne „šifrovanje“ |
| **Kôd pozivnice** | Kôd potreban za pridruživanje aplikaciji Air | Uvijek „kôd pozivnice“. Množina „kodovi pozivnica“. Engl. „invites“ su „pozivnice“. Ne „pozivni kôd“, koji podsjeća na pozivni broj |
| **Uređaji** | Engl. red „Devices“ | |
| **Povezani uređaji** | Drugi uređaji prijavljeni na isti račun | Trenutni uređaj je „Ovaj uređaj“. Android isti izraz koristi za Bluetooth uređaje („Connected devices“). Air nema Bluetooth, a izraz se pojavljuje samo unutar aplikacije, pa do sukoba ne dolazi |
| **Ograničenje broja uređaja** | Najveći broj povezanih uređaja po računu | „Dostignuto je ograničenje broja uređaja“ |
| **QR kôd** | Kôd za povezivanje uređaja | Kao Android. Engl. „scan“ je „skenirati“: „Skeniraj QR kôd“ |
| **Brojčani kôd** | Kôd od samih cifara za povezivanje uređaja | „Unesi brojčani kôd“ |
| **Server** | Računar na kojem je račun | „na serveru“, „naziv domene“, „NAZIV DOMENE“ |
| **Obavještenja** | Engl. „notifications“ | Engl. „push notifications“ su „push obavještenja“. Ne „obavijesti“ ni „notifikacije“ |
| **Zapisnici** | Dijagnostički zapisnici | Engl. „logs“. „Podijeli zapisnike“, kao „zapisnik o greškama“ u Androidu. Ne „logovi“ ni „dnevnici“ |
| **Pomoć** | Pomoć i podrška | |
| **Kontakt s Air timom** | Kontakt s timom za podršku | Red u pomoći i naslov obrasca |
| **Licence** | Pravne informacije o komponentama otvorenog koda | |
| **Informacije o verziji** | Tehnički podaci o verziji aplikacije | |
| **Ažuriraj**, **ažuriranje** | Instaliranje novije verzije aplikacije | „Ažurirajte aplikaciju Air“, „Potrebno je ažuriranje“, „Potrebno je ažuriranje softvera“ |
| **Vrati na početno stanje** | Engl. „reset“ uređaja nakon brisanja računa | „Ovaj uređaj je vraćen na početno stanje.“ Ne „resetirati“ |
| **Uslovi korištenja** | Engl. „Terms of Use“ | Veliko slovo samo na prvoj riječi |
| **U redu** | Engl. dugme „Okay“ | Odvojeno. Ne „Uredu“ |

## Za prevodioca

- **Air** se ne prevodi i ne mijenja. Padež nosi imenica: „u aplikaciji Air“, „Air račun“, „Air tim“
- **Korisničko ime** služi za pronalaženje ljudi, **ime za prikaz** za njihovo prepoznavanje u razgovorima
- **Ukloni** i **izbriši** prate engleski glagol. „Remove“ je uvijek „ukloni“, „delete“ uvijek „izbriši“
- **Kontakt**, **zahtjev za kontakt** i **stupiti u kontakt** vrijede za ljude, **povezati** i **prekinuti vezu** za uređaje, **uspostaviti vezu** za server i mrežu, a **link** za web-adrese. Pojmove ne miješamo. Na ekranu za povezivanje „Connecting...“ je „Uspostavljanje veze...“, a „Linking...“ je „Povezivanje...“. Rečenicu s oba pojma preoblikujte: „Odaberite server preko kojeg želite povezati uređaj.“
- **Blokiraj** i **deblokiraj** su isti u svim tekstovima, i u dijalozima
- Dugmad su u imperativu jednine, pitanja u naslovu „Želite li …?“, naslovi koji imenuju radnju su glagolske imenice, a svi ostali tekstovi su u formalnom obraćanju
- Prošlo vrijeme druge osobe ima kosu crtu („je izbrisao/la“), prošlo vrijeme korisnika glagolski pridjev u množini („izbrisali ste“)
- Padež nosi opća imenica ispred čuvara mjesta: „korisnika {displayName}“. Ispred čuvara mjesta nikada ne stoji prijedlog, a „s“, „sa“, „k“ i „ka“ ne stoje ni ispred broja
- Zahtjev šaljemo osobi u dativu („korisniku {displayName}“), a na korisničko ime s prijedlogom „na“: „Poslali ste zahtjev za kontakt na korisničko ime {username}.“
- Za uređaje i server pišemo „na“, za aplikaciju „u“: „na uređaju“, „na serveru“, „u aplikaciji Air“
- Iza modalnih glagola stoji infinitiv: „Želite li izbrisati“, „Možete povezati“
- Gdje lista imena ne može preuzeti padež, stavite je iza dvotačke: „Grupa {groupName} je kreirana, ali sljedeće osobe nije bilo moguće dodati: {memberNames}.“
- Tekst koji korisnik šalje drugima nikome se ne obraća: „Dopisujmo se u aplikaciji Air: https://air.ms/download. Kôd pozivnice: {code}.“ Poruka Air timu je u formalnom obraćanju: „Evo zapisnika koji će vam pomoći da otklonite moj problem: {url}“
- Namjerne razlike prema hrvatskom standardu: „Otkaži“ (ne „Odustani“), „Sačuvaj“ (ne „Spremi“), „fajl“, „obavještenje“, „ekran“, „dugme“, „historija“, „kreirati“, „server“, „sinhronizirati“, „učestvovati“, „uslovi“, „tačno“, „greška“, „otpremiti“, „pošiljalac“ i „primalac“, „niko“, „u toku“, zavisno pitanje s „da li“
- Namjerne razlike prema srpskom standardu: latinica i ijekavica, „račun“ (ne „налог“), „postavke“ (ne „подешавања“), infinitiv iza modalnih glagola (ne „да“ s prezentom), futur „bit će“ (ne „биће“), „deblokirati“, „reagirati“, „šifrirati“, „sinhronizirati“, „međuspremnik“, „trgovina“, „korištenje“, „dodan“ i „poslan“, „također“, „jučer“, „Nešto nije u redu“
- Ako se engleski tekst promijenio, prevedite ga ponovo umjesto da ispravljate stari prijevod
