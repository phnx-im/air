# Glosar lokalizacije (slovenščina)

Ta glosar določa osnovne izraze vmesnika aplikacije Air, da ostanejo prevodi dosledni.

Predloga `app_en.arb` določa, kaj posamezno besedilo pove. Glosar določa, s katerimi izrazi to pove. Če si predloga in glosar nasprotujeta, neskladje sporočite in ne izbirajte sami.

## Različica

Air uporablja knjižno slovenščino po Slovenskem pravopisu in Slovarju slovenskega knjižnega jezika. Koda prevoda je `sl`, izbirnik jezika pa prikaže »Slovenščina«.

Jezikovna različica dobi lastne datoteke, lastno datoteko ARB in lasten glosar. Z osnovnim jezikom se ne meša.

## Nagovarjanje uporabnika

Air uporabnika v vseh besedilih vika, tako kot Android in Microsoft. Nagovor se med besedili ne spreminja.

Zaimke za uporabnika sredi povedi pišemo z malo začetnico: vi, vas, vam, vaš, vaša, vaše. Svojilni zaimek izpustimo, kadar je jasno, čigava je stvar: »Odprite aplikacijo Air v stari napravi«, ne »v vaši stari napravi«. Kadar je svojilni zaimek potreben in se nanaša na osebek, je »svoj«: »Dotaknite se za ogled svojih naprav.« V deležniškem polstavku, kot »poslano prek …«, bi se »svoj« lahko nanašal na pošiljatelja, zato tam pišemo »vaš«: »Sprejeli ste prošnjo za stik od uporabnika {displayName}, poslano prek vašega uporabniškega imena {username}.«

Oblika je odvisna od vrste besedila:

- Gumbi, elementi menija, stikala in potrditvena polja, ki poimenujejo dejanje, so v velelniku 2. osebe ednine, kot v Androidu: »Prekliči«, »Izbriši«, »Odstrani«, »Poskusi znova«, »Pošlji s tipko Enter«.
- Navodila, namigi, opisi, sporočila o napakah in vsa druga besedila so v vikanju, torej v velelniku 2. osebe množine: »Poskusite znova.«, »Vnesite kodo povabila ...«, »Dotaknite se za kopiranje«.
- Naslov potrditvenega okna v obliki vprašanja je »Želite« z nedoločnikom, kot v Androidu: »Želite izbrisati sporočilo?«, »Želite blokirati uporabnika {displayName}?«.
- Naslov okna, podokna ali koraka, ki poimenuje dejanje in ni vprašanje, je glagolnik, kot v Androidu: »Odstranitev člana«, »Sprememba imena skupine«, »Prekinitev povezave z napravo«, »Dodajanje članov«, »Izbris stika Air«. Isto angleško besedilo je zato lahko v naslovu glagolnik in na gumbu velelnik: naslov »Odstranitev člana«, gumb »Odstrani člana«.
- Izjema je naslov zaslona, ki sprašuje po cilju in se konča s tropičjem, kot »Send to…«. Ta je v velelniku: »Pošlji v …«. Glagolnik »Pošiljanje v …« bi se bral kot stanje »Pošiljanje …«, ki pomeni, da se sporočilo že pošilja.

Pogosti gumbi so »Prekliči«, »V redu«, »Shrani«, »Zapri«, »Pošlji«, »Kopiraj«, »Deli«, »Potrdi«, »Ustvari«, »Dodaj«, »Naprej«, »Končano«, »Odpri«, »Preveri«, »Osveži«, »Posodobi« in »Pokaži vse«.

Stalne formulacije:

- »Are you sure you want to …« je »Ali res želite …?«: »Ali res želite zapreti?«
- »Failed to …« in »Couldn't …« sta »… ni bilo mogoče …«. Predmet stoji v rodilniku: »Sporočila ni bilo mogoče poslati. Poskusite znova.«, »Profila ni bilo mogoče posodobiti«.
- Naslov z glagolnikom, kot »Linking failed«, je »… ni uspelo«: »Povezovanje ni uspelo«, »Preimenovanje ni uspelo.« Status »Failed to send« je »Pošiljanje ni uspelo«.
- »Something went wrong« je »Prišlo je do napake«.
- »Try again« je na gumbu »Poskusi znova«, v navodilu pa »Poskusite znova.«
- »If turned on, …« je »Če je vklopljeno, …«.
- »… is not available« je »… ni na voljo.«
- »Copied to clipboard« je »Kopirano v odložišče«.
- »Learn more.« je »Več o tem.«
- Dejanje v teku je glagolnik s presledkom pred tropičjem: »Pošiljanje …«, »Vzpostavljanje povezave ...«, »Nalaganje {current} od {total} …«.
- Če angleško besedilo nima »please«, prevod ne doda »prosimo«. Kjer ga ima, ga smete izpustiti, ker je vikanje že vljudno.

Besedilo, ki ga uporabnik pošlje prijateljem (povabilo, kopirano v odložišče), nikogar ne vika in ne tika. Uporablja brezosebno zgradbo: »Klepetajmo v aplikaciji Air: https://air.ms/download. Koda povabila: {code}.«

## Spol

Aplikacija ne pozna spola uporabnika ne oseb, katerih imena so v ogradah. Zato:

- Preteklik druge osebe ima obliko z »(-a)«, kot jo uporablja Android (»je poslal(-a) sliko«): »{user1} je dodal(-a) uporabnika {user2}«, »{displayName} je sprejel(-a) vašo prošnjo za stik.«, »{senderName} je izbrisal(-a) to sporočilo.« Oblika z »(-a)« velja samo za osebe, nikoli za stvari.
- Uporabnikov preteklik je deležnik na -l v množini, ki je v knjižnem vikanju enak za oba spola: »To sporočilo ste izbrisali.«, »Poslali ste prošnjo za stik uporabniku {displayName}.« Enako velja za prihodnjik in pogojnik: »boste prejemali«, »bi lahko«. Polvikanje, kot »ste izbrisala«, ni dovoljeno.
- Trpnik o drugi osebi dobi za osebek obči samostalnik, deležnik pa se ujema z njim: »Uporabnik {user1} je bil dodan v klepet.«, »Uporabnik {user1} je bil odstranjen iz klepeta.« Ne »{user1} je bil(-a) dodan(-a)«.
- Pridevnik ali deležnik o imenovani osebi se ujema z občim samostalnikom pred imenom: »Uporabnika {displayName} ste označili kot preverjenega.« Stanje brez samostalnika je v srednjem spolu: »Preverjeno«, »Nepreverjeno«, »Blokirano«.
- Brez pridevnikov in trpnih deležnikov o uporabniku: »Ali res želite zapreti?«, ne »Ali ste prepričani?«.
- Brez samostalnikov moškega spola o uporabniku: »Ne sodelujete več v tem klepetu.«, ne »Niste več član tega klepeta.«
- Zaimki on, ona, ga in jo razkrivajo spol. Angleška »they« in »them« za eno osebo sta »ta oseba«. Nadaljnji zaimki se ujemajo s samostalnikom »oseba«: »dokler te osebe ne odblokirate«, »Ta oseba ne bo videla, da ste jo blokirali.«

## Sklanjanje in ograde

Aplikacija imen v ogradah ne sklanja. To velja za prikazna imena, imena skupin in klepetov, imena naprav in uporabniška imena. Zato:

- Kot osebek ime stoji v imenovalniku brez dodatkov: »{displayName} vam je poslal(-a) prošnjo za stik.«
- Kadar bi moralo ime stati v drugem sklonu, sklon prevzame obči samostalnik pred ogrado, ime pa ostane nespremenjeno: »uporabnika {displayName}«, »od uporabnika {displayName}«, »z uporabnikom {displayName}«, »v skupini {groupName}«, »prek skupinskega klepeta {groupName}«, »naprave {deviceName}«, »na uporabniško ime {username}«.
- Obči samostalnik je privzeto »uporabnik«. Kadar angleščina reče »contact«, je »stik«: »Ali res želite izbrisati stik Air {displayName}?« Pred imenom skupine stoji »skupina«, kadar angleščina reče »group chat«, pa »skupinski klepet«. Pred imenom klepeta stoji »klepet«, pred imenom naprave »naprava«, pred uporabniškim imenom »uporabniško ime«.
- Angleško »named« je »z imenom«: »Z računom ste povezali novo napravo z imenom {device}.«
- Ogradi ne dodajamo končnic, ne neposredno ne za opuščajem ali vezajem. Ne »{displayName}a«, ne »{displayName}'ju«, ne »{displayName}-ju«.
- Predlog ne stoji neposredno pred imenom. Med njima je vedno obči samostalnik. Izjema so števila, datumi in ure: »čez {count} dni«, »Povezano {date} ob {time}«.
- Predloga s in z ter k in h se ravnata po prvem glasu naslednje besede, tega pa aplikacija ne pozna. Zato jih ne postavljamo neposredno pred nobeno ogrado, tudi pred število ne: »z uporabnikom {displayName}«, »s skupino {groupName}«, »z emodžijem {emoji}«.
- Besedilo sporočila v ogradi {message} stoji v narekovajih in se ne sklanja. Nespremenljivi predlog »na« pred njim je zato dovoljen: *{user} se je odzval(-a) z emodžijem {emoji} na »{message}«*.
- Kadar sta v povedi dve imeni skupine, obe dobita obči samostalnik: »{user} je preimenoval(-a) skupino {old_name} v skupino {new_name}«.
- Ogradi {termsOfUseLink} in {settingsLink} nadomesti besedilo povezave iz lastnega ključa. To besedilo je v sklonu, ki ga zahteva poved, in se v povedi pojavi dobesedno. `introScreen_termsLinkText` je »Pogoje uporabe« (tožilnik) za poved »Z ustvarjanjem računa sprejemate naše {termsOfUseLink}.«. `invitationCodeScreen_notificationsLinkText` je »se dotaknite tukaj« za poved »Če želite dovoliti potisna obvestila, {settingsLink}.«. Naslonka »se« stoji takoj za odvisnim stavkom, pred glagolom.

## Velika začetnica

Velja slovenski pravopis, ne angleški. V naslovih in na gumbih ima veliko začetnico samo prva beseda in lastna imena, tudi kadar angleška predloga piše vsako besedo z veliko: »Kode povabila«, »Varnostna koda«. Imena dni, mesecev in jezikov pišemo z malo: »ponedeljek«, »januar«, »angleščina«. Izbirnik jezika pokaže »Slovenščina«, ker je to prva beseda oznake. Naslovi dokumentov, kot »Pogoji uporabe«, imajo veliko začetnico samo pri prvi besedi.

Kratko besedilo v oklepaju, ki ni poved, je z malo: »Uporabniško ime (obvezno)«, »Preberi kodo QR (ni na voljo)«. Besedilo, ki ga predloga piše z velikimi črkami, ostane tako: »IME DOMENE«. Vrstica, ki nadaljuje naslov, se začne z malo: »na uporabniško ime {username}«.

Zaimki vi, vas, vam in vaš so sredi povedi z malo. Zavihek »Vi« ima veliko začetnico, ker je to prva beseda oznake.

## Ločila

Narekovaji so »…«, notranji ›…‹. Angleške "..." in “...” v prevodu zamenjamo z »...«. Izjema je `deleteAccountScreen_confirmationInputLabel`, kjer beseda 'delete' ostane neprevedena v ravnih enojnih narekovajih, ker aplikacija primerja natanko to besedo: »Za potrditev vnesite 'delete'.«

Ime gumba, zavihka ali možnosti v povedi stoji v narekovajih, tudi kadar jih predloga nima: *dotaknite se gumba »Poveži napravo«*. V poti po meniju je vsak element v narekovajih, ločilo pa ostane kot v predlogi, na primer znak > ali puščica: *»Vi« > »Naprave«*. Imena tipk pišemo brez narekovajev, razen kjer jih ima predloga.

Vejica stoji pred odvisnim stavkom, torej pred vezniki in zaimki, kot so »da«, »ki«, »ko«, »če«, »ker«, »ali«, »kako« in »dokler«, tudi kadar angleška poved vejice nima: »Izberite, kako dolgo naj bo klepet utišan.«, »Dotaknite se naprave, da uredite njeno ime.« Pred »in« stoji vejica, kadar se pred njim konča odvisni stavek.

Besedilo se konča z istim znakom kot izvirnik. To je lahko pika, vprašaj, klicaj ali dvopičje. Če izvirnik nima končnega ločila, ga nima niti prevod. Klicaj ostane, kjer ga ima predloga, čeprav ga slovenščina sicer uporablja redkeje.

Tropičje sledi zapisu v predlogi. Če ima predloga tri pike »...«, jih ima tudi prevod. Če ima en znak »…«, ga ima tudi prevod. Pred tropičjem za celo besedo stoji presledek, kot pri Microsoftu in v Androidu: »Pošiljanje …«, »Dodajte ime ...«.

Angleški pomišljaj sredi povedi v prevodu nadomestimo z vejico ali oklepajem.

Kratice dobijo končnico z vezajem: »GIF-ov«, »URL-ja«. Za Air to ne velja.

## Števila in enote

Med številom in enoto stoji presledek: »5 MB«. Enote za bajte so B, kB, MB, GB, TB, PB, EB, ZB in YB, z malim k. Decimalno ločilo je vejica, oblikuje ga aplikacija.

Časovni žig za minute je »{count} min«, brez pike. Ura dobi predlog »ob«: »Poslano {date} ob {time}«.

## Ednina, dvojina in množina

Slovenščina uporablja kategorije CLDR `one`, `two`, `few` in `other`. Pri celih številih odločata zadnji dve števki:

- `one`: 1, 101, 201 (»1 naprava«)
- `two`: 2, 102, 202 (»2 napravi«). To je dvojina.
- `few`: 3, 4, 103, 104 in vsa decimalna števila (»3 naprave«)
- `other`: vse drugo, tudi 0, 5 do 100 in 105 (»5 naprav«)

Ker `one` zajema tudi 101, ima veja `one` vedno ogrado {count}, ne besede »ena«. Veja `other` je obvezna, brez nje preverjanje ne uspe. Vejo `=0` oblikujemo brez števila, kadar se tako bolje bere: »Ni povezanih naprav.«

Samostalnik in glagol se ravnata po veji:

| Veja | Imenovalnik | Tožilnik | Rodilnik | Glagol |
|------|-------------|----------|----------|--------|
| `one` | 1 naprava | 1 napravo | 1 naprave | je povezana |
| `two` | 2 napravi | 2 napravi | 2 naprav | sta povezani |
| `few` | 3 naprave | 3 naprave | 3 naprav | so povezane |
| `other` | 5 naprav | 5 naprav | 5 naprav | je povezanih |

Primeri:

- `linkedDevicesScreen_deviceCount`: `{count, plural, =0 {Ni povezanih naprav.} one {{count} povezana naprava.} two {{count} povezani napravi.} few {{count} povezane naprave.} other {{count} povezanih naprav.}}`
- `groupDetails_memberCount`: `{count, plural, one {{count} oseba} two {{count} osebi} few {{count} osebe} other {{count} oseb}}`
- `contactRequest_expiresInDays`: `{count, plural, one {Poteče čez {count} dan} two {Poteče čez {count} dneva} few {Poteče čez {count} dni} other {Poteče čez {count} dni}}`
- `composer_editsLeft`: `{count, plural, one {Še {count} urejanje} two {Še {count} urejanji} few {Še {count} urejanja} other {Še {count} urejanj}}`

Dvojina velja tudi zunaj množinskih vej. Kadar besedilo govori o natanko dveh stvareh, uporabite dvojino:

- `linkingDeviceScreen_instructions_3`: »Med povezovanjem imejte obe aplikaciji odprti.«
- `linkingDeviceScreen_error_codesExpired_title`: »Kodi sta potekli«. Zaslon vedno prikaže dve kodi, kodo QR in številsko kodo. Telo okna: »Če želite povezati to napravo, osvežite kodi in poskusite znova.«
- `safetyCodeScreen_safetyCodeExplanation` primerja vašo kodo in kodo stika: »Če se kodi ujemata, veste, da si sporočila, šifrirana od konca do konca, izmenjujete s pravo osebo.«

»Let's chat« je »Klepetajmo«, ne dvojinski »Klepetajva«, ker gre besedilo lahko več osebam.

Kadar se v istem besedilu samostalnik ravna po enem številu, glagol pa po drugem, uporabite dvopičje. `linkedDevicesScreen_deviceCountWithLimit` je »Povezane naprave: {count} od {maxDevices}.« in zadošča ena veja `other`.

Veji `=1` in `=2` v prevodu ne uporabljamo. Orodje `flutter gen-l10n` ju prevede v kategoriji `one` in `two`, ki v slovenščini zajemata tudi 101 in 102. Veja `=1` brez števila bi se zato prikazala tudi pri 101. Če stojita `=1` in `one` druga ob drugi, ena od njiju tiho prepiše drugo. Namesto njiju pišemo veji `one` in `two` z ogrado {count}, ki se pravilno bereta za 1 in 101 ter za 2 in 102. Veja `=0` je varna, ker slovenščina nima kategorije CLDR `zero`.

`shareScreen_recipients` ima v predlogi veji `=1` in `=2`. V prevodu sta to veji `one` in `two`. Ograda {count} tu ni potrebna, ker so klepeti tu največ trije in daljši seznam uporabi `shareScreen_recipientsMore`: `{count, plural, one {Za: {first}} two {Za: {first} in {second}} other {Za: {first}, {second} in {third}}}`.

`groupCreationDetails_membersNotAddedMessage` števila ne prikaže, pokaže le imena. Veja `one` je zato brez ograde {count} in govori o eni osebi: »vendar te osebe ni bilo mogoče dodati: {memberNames}.« Pri 101 osebi bi se brala v ednini. Da dodajanje ob ustvarjanju skupine ne uspe natanko pri 101 osebi, je nerealno, zato to sprejmemo.

Če je besedilo v vseh oblikah enako, zadošča ena veja `other`.

## Air

»Air« se ne prevaja in se ne sklanja. Nikoli ne dobi končnice, ne neposredno ne z vezajem: ne »Aira«, ne »Airu«, ne »Air-a«, ne »Airov«. Kadar je potreben sklon, ga prevzame obči samostalnik:

- »aplikacija Air«: »v aplikaciji Air«, »z aplikacijo Air«, »Odprite aplikacijo Air v stari napravi.«
- »račun Air«: »Izbriši račun Air«, »računi Air«
- »stik Air«: »Nov stik Air«, »vaši stiki Air«
- »ekipa Air«, kadar gre za ljudi, ki aplikacijo razvijajo: »Stik z ekipo Air«

Kot osebek v imenovalniku »Air« stoji sam: »Air je v fazi omejenega dostopa.«, »Air nikoli ne more videti vsebine klepetov.« Pridevnik ali deležnik se z golim »Air« ne ujema, ker spol ni določen. Takrat uporabite obči samostalnik: »Ekipa Air bo obveščena, da ta oseba morda pošilja neželena sporočila.«, ne »Air bo obveščen«.

Ustaljeni prevodi: »Air account« je »račun Air«, »Air contact« je »stik Air«, »on Air« je »v aplikaciji Air«, »Join Air« je »Pridruži se aplikaciji Air«, »Contact Air« je »Stik z ekipo Air«, »Share to Air« je »Deljenje z aplikacijo Air«.

Tudi imena trgovin dobijo obči samostalnik, kot priporoča Microsoft: »Odprite trgovino App Store in posodobite aplikacijo Air.« Enako »trgovino Google Play« in »trgovino Microsoft Store«.

## Osnovni izrazi

| Izraz | Pomen | Kontekst |
|-------|-------|----------|
| **Air** | Ime aplikacije | Se ne prevaja in ne sklanja. Sklon prevzame obči samostalnik: »v aplikaciji Air« |
| **Račun** | Uporabnikov račun Air | »račun Air«, »Ustvari račun«. Ne »konto« |
| **Uporabniško ime** | Enolično ime, ki ga uporabnik deli, da lahko drugi stopijo v stik z njim | Samo za stik z ljudmi. Množina »uporabniška imena«, rodilnik množine »uporabniških imen« |
| **Prikazno ime** | Ime, ki ga drugi vidijo v klepetih | Angl. »display name«. Ni isto kot uporabniško ime. Ne »vzdevek« ali »ime profila« |
| **Klepet** | Pogovor dveh ali več oseb | Angl. »chat«. Množina »klepeti«, glagol »klepetati«. Ne »pogovor« |
| **Stik** | Drug uporabnik, ki mu lahko pišete | Angl. »contact«. »stik Air«. Kot v Androidu. Ne »kontakt« |
| **Član** | Udeleženec skupinskega klepeta | V skupinah. Tudi za ženske. Ne v nagovoru uporabnika |
| **Oseba, osebe** | Angl. »person, people« | »Dodaj osebe«, »5 oseb«. Tudi za »they« in »them« o eni osebi |
| **Uporabnik** | Kdor koli, ki uporablja Air | Privzeti obči samostalnik pred ogrado. »Neznan uporabnik« |
| **Aplikacija** | Angl. »app« | Ne »program« ali »app« |
| **Profilna slika** | Slika, ki jo drugi vidijo ob prikaznem imenu | Pri skupini »slika skupine« |

## Sporočila

| Izraz | Pomen | Kontekst |
|-------|-------|----------|
| **Sporočilo** | Besedilo, slika ali datoteka, poslana v klepetu | »Nova sporočila«, »V tem klepetu ni sporočil« |
| **Izbriši zame**, **Izbriši za vse** | Izbris sporočila samo iz lastnih naprav ali pri vseh v klepetu | |
| **Osnutek** | Napisano, a neposlano sporočilo | Na seznamu klepetov |
| **Priloga** | Datoteka ali slika, poslana s sporočilom | »Priloga je shranjena« |
| **Napiši** | Angl. »compose« | »Napiši e-poštno sporočilo«, »gumb za pisanje« |
| **Uredi** | Sprememba že poslanega sporočila | Oznaka »Urejeno«, »Zgodovina urejanj«. Angl. »change« je »Spremeni«: »Spremeni ime skupine«. Angl. »rename« je »preimenuj« |
| **Odgovori** | Odgovor na določeno sporočilo | |
| **Odzovi se** | Dodajanje emodžija sporočilu | Samostalnik »odziv«. O drugi osebi »se je odzval(-a)«, o uporabniku »odzvali ste se« |
| **Emodži** | Slikovni znak | Moški spol: »emodžija«, »z emodžijem«, množina »emodžiji«. »Odtenek kože« za izbiro barve kože |
| **Skupina** | Klepet z več člani | Klepet sam je »skupinski klepet«. »skupni skupinski klepet« za »mutual group chat« |
| **Za:** | Klepeti, v katere gre deljena vsebina | Angl. »To:« |

## Dejanja in vmesnik

| Izraz | Pomen | Kontekst |
|-------|-------|----------|
| **Prošnja za stik** | Prošnja, poslana prek uporabniškega imena ali skupine | Angl. »contact request«. Kadar je jasno, samo »prošnja«: »Umakni prošnjo«. Angl. »connect« o ljudeh je »stopiti v stik« ali »biti v stiku«. Nikoli »povezati« |
| **Dodaj** | Dodajanje osebe v skupino ali med stike | |
| **Odstrani** | Angl. »remove« | Odstranitev osebe iz skupine, uporabniškega imena, odziva in uporabljenih kod. Ni prevod za »delete« |
| **Izbriši** | Angl. »delete« | Trajna odstranitev vsebine: sporočilo, klepet, stik, račun, prošnja za stik. Ni prevod za »remove« |
| **Zapusti** | Lasten odhod iz skupine | »Zapusti skupino«, naslov okna »Izhod iz skupine«. Drugače kot »odstrani«, ki velja za drugo osebo |
| **Blokiraj** | Prenehanje prejemanja sporočil od nekoga | Stanje »Blokirano« |
| **Odblokiraj** | Preklic blokiranja | Ista beseda na gumbih in v besedilu oken: »dokler te osebe ne odblokirate« |
| **Utišaj** | Izklop obvestil za klepet | »Želite utišati klepet?« |
| **Izklopi utišanje** | Preklic utišanja | Vedno ta izraz. Ne »Vklopi zvok« |
| **Poveži** | Drugi napravi omogočiti dostop do računa | Samo za naprave: »Poveži napravo«, »Poveži z obstoječim računom«, »povezovanje«. Ne za ljudi |
| **Prekini povezavo** | Povezani napravi odvzeti dostop | Angl. »unlink«. Naslov »Prekinitev povezave z napravo«, napaka »Prekinitev povezave ni uspela.« |
| **Vzpostavi povezavo** | Angl. »connect« za strežnik ali omrežje | »Vzpostavljanje povezave ...«, »omrežna povezava«. Ne za ljudi in ne za povezovanje naprav |
| **Povezava** | Angl. »link« do spletnega naslova | »Želite odpreti povezavo?«, »predogled povezave«. Kot v Androidu |
| **Sprejmi** | Sprejem prošnje za stik | O drugi osebi »je sprejel(-a)« |
| **Zavrni** | Zavrnitev prošnje za stik | Pošiljatelj o tem ne dobi obvestila |
| **Umakni** | Preklic poslane prošnje za stik | »Umakni prošnjo«. Ne »Prekliči«, ki zapre okno |
| **Prijavi neželena sporočila** | Označitev osebe, ki pošilja neželena sporočila | Angl. »report spam«. Moderiranje |
| **Prijavi se** | Angl. »sign in« | Povratni glagol: »Najprej se prijavite v aplikacijo Air.« Drugače kot »prijavi« pri neželenih sporočilih |
| **Pridruži se** | Angl. »join« | »Pridruži se aplikaciji Air« |
| **Dotaknite se** | Angl. »tap« | Z rodilnikom: »Dotaknite se naprave«. Telefoni in tablice, tudi v besedilu o drugi napravi. Ne »tapnite« ali »pritisnite« |
| **Kliknite** | Angl. »click« | Ključi `_desktop`. S tožilnikom in brez »na«, kot pri Microsoftu: »Kliknite napravo« |
| **Gumb** | Angl. »button« | *Dotaknite se gumba »Pošlji«, da pošljete prošnjo za stik.* |
| **Iskanje** | Angl. »search« v iskalnem polju | »Iskanje paketov«, »Iskanje emodžijev« |

## Datoteke in podatki

| Izraz | Pomen | Kontekst |
|-------|-------|----------|
| **Enote za bajte** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Presledek med številom in enoto |
| **Velikost priloge** | Velikost naložene vsebine | |
| **Naloži** | Pošiljanje datoteke v strežnik | Angl. »upload«. Samostalnik »nalaganje«. Drugače kot »prenesi« za »download« |
| **Slike** | Izbira slike iz galerije | »Fotoaparat« za novo fotografijo |
| **Fotoaparat** | Angl. »camera« | Kot v Androidu. Ne »kamera« |
| **Druge datoteke** | Izbira katere koli druge datoteke | |
| **Odložišče** | Angl. »clipboard« | »Kopirano v odložišče« |

## Stanje in čas

| Izraz | Pomen | Kontekst |
|-------|-------|----------|
| **Zdaj** | Ta trenutek | Časovni žig zelo novega sporočila |
| **{count} min** | Pred nekaj minutami | Kratko, brez pike |
| **Danes**, **Včeraj** | Današnji in včerajšnji dan | Ločili datumov na seznamu sporočil |
| **Pošiljanje** | Sporočilo je na poti v strežnik | Stanje sporočila |
| **Pošiljanje ni uspelo** | Sporočila ni bilo mogoče poslati | Stanje sporočila |
| **Poslano** | Sporočilo je prispelo v strežnik | Stanje sporočila. Stanja so v srednjem spolu |
| **Dostavljeno** | Sporočilo je prispelo v napravo prejemnika | Stanje sporočila |
| **Prebrano** | Prejemnik je sporočilo prebral | Stanje sporočila |
| **Potrdila o branju** | Nastavitev, ki določa, ali se stanje branja deli | |
| **Urejeno** | Sporočilo je bilo po pošiljanju spremenjeno | Oznaka ob sporočilu |
| **Poteče** | Potek prošnje za stik | »Poteče čez 3 dni«, »Poteče čez manj kot minuto«, »Prošnja za stik je potekla.« |
| **Preverjeno**, **Nepreverjeno** | Stanje osebe po primerjavi varnostne kode | Srednji spol, ker ni samostalnika. Stikalo »Označi kot preverjeno« |

## Nastavitve in pomoč

| Izraz | Pomen | Kontekst |
|-------|-------|----------|
| **Profil in nastavitve** | Zaslon z nastavitvami | |
| **Profil** | Podatki o uporabniku, ki jih vidijo drugi | |
| **Nastavitve** | Možnosti aplikacije | »sistemske nastavitve« so nastavitve telefona ali tablice |
| **Vi** | Angl. zavihek »You« | Tudi na seznamu članov, v predogledih klepetov in pri odzivih |
| **Zapiski zase** | Klepet z zapiski med lastnimi napravami | Angl. »Notes to self« |
| **Varnostna koda** | Koda, ki jo primerjata dva stika, da se prepričata, da klepeta nihče ne prestreza | |
| **Šifriranje od konca do konca** | Angl. »end-to-end encryption« | Pridevniško »šifrirano od konca do konca« |
| **Koda povabila** | Koda, ki jo potrebujete, da se pridružite aplikaciji Air | Vedno »koda povabila«. Množina »kode povabila« |
| **Naprave** | Angl. vrstica »Devices« | |
| **Povezane naprave** | Druge naprave, prijavljene v isti račun | Trenutna naprava je »Ta naprava«. Android isti izraz uporablja za stran z napravami Bluetooth. Air Bluetootha nima, zato se izraza v aplikaciji ne križata |
| **Omejitev števila naprav** | Največje število povezanih naprav na račun | »Dosežena je omejitev števila naprav« |
| **Koda QR** | Koda za povezovanje naprave | Kot v Androidu. Angl. »scan« je »prebrati«: »Preberi kodo QR« |
| **Številska koda** | Koda iz samih števk za povezovanje naprave | »Vnesi številsko kodo« |
| **Strežnik** | Računalnik, na katerem je račun | »v strežniku«, »ime domene« |
| **Odjemalec** | Angl. »client« | Samo v tehničnih besedilih. Drugače »različica aplikacije« |
| **Obvestila** | Angl. »notifications« | Angl. »push notifications« je »potisna obvestila« |
| **Dnevniki** | Diagnostični dnevniki | Angl. »logs« |
| **Pomoč** | Pomoč in podpora | |
| **Stik z ekipo Air** | Stik z ekipo za podporo | Po vzoru »Stik z nami« |
| **Licence** | Pravne informacije o odprtokodnih komponentah | |
| **Informacije o različici** | Tehnični podatki o različici aplikacije | |
| **Posodobitev** | Novejša različica aplikacije | Gumb »Posodobi«, »Potrebna je posodobitev« |
| **Pogoji uporabe** | Angl. »Terms of Use« | Velika začetnica samo pri prvi besedi |
| **V redu** | Angl. gumb »Okay« | |

## Za prevajalca

- **Air** se ne prevaja in ne sklanja. Sklon prevzame obči samostalnik: »v aplikaciji Air«, »račun Air«
- **Uporabniško ime** služi iskanju ljudi, **prikazno ime** njihovemu prepoznavanju v klepetih
- **Odstrani** in **izbriši** sledita angleškemu glagolu. »Remove« je vedno »odstrani«, »delete« vedno »izbriši«
- **Stik** in **prošnja za stik** veljata za ljudi, **poveži** za naprave, **vzpostavi povezavo** za strežnik in omrežje. Pojmov ne mešamo. Na zaslonu za povezovanje je »Connecting...« »Vzpostavljanje povezave ...«, »Linking...« pa »Povezovanje ...«. Poved z obema pojmoma preoblikujte: »Izberite strežnik, prek katerega želite povezati napravo.«
- **Blokiraj** in **odblokiraj** sta enaka v vseh besedilih, tudi v pogovornih oknih
- Gumbi so v velelniku ednine, vprašalni naslovi »Želite …?«, vsa druga besedila v vikanju
- Preteklik druge osebe ima »(-a)«, uporabnikov preteklik množinski deležnik: »ste izbrisali«
- Sklon prevzame obči samostalnik pred ogrado: »uporabnika {displayName}«. Pred ogrado nikoli ne stoji s, z, k ali h
- Zanikani glagol zahteva rodilnik: »Sporočila ni bilo mogoče poslati.«, »V tem klepetu ni sporočil«, »Teh oseb ni mogoče dodati v skupino.«
- Pomožnik »je« stoji za naslonskimi zaimki, drugi pomožniki pred njimi: »{displayName} vam je poslal(-a) prošnjo za stik.«, »da ste jo blokirali«
- Kjer seznam imen ne more prevzeti sklona, ga postavite za dvopičje: »Skupina {groupName} je ustvarjena, vendar teh oseb ni bilo mogoče dodati: {memberNames}.«
- Besedilo, ki ga uporabnik pošlje drugim, nikogar ne nagovarja: »Klepetajmo v aplikaciji Air: https://air.ms/download. Koda povabila: {code}.« Sporočilo ekipi Air je v vikanju: »Tukaj je nekaj dnevnikov, ki vam bodo pomagali odpraviti mojo težavo: {url}«
- Za naprave, strežnik in aplikacijo uporabite predlog »v«, kot Microsoft: »v napravi«, »v strežniku«, »v aplikaciji Air«
- Prošnjo pošljemo osebi v dajalniku (»uporabniku {displayName}«), na uporabniško ime pa s predlogom »na«: »Poslali ste prošnjo za stik na uporabniško ime {username}.«
- Če se je angleško besedilo spremenilo, ga prevedite znova, namesto da popravljate star prevod
