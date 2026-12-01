# Lokalizavimo žodynas (lietuvių kalba)

Šis žodynas nustato pagrindinius „Air“ sąsajos terminus, kad vertimai būtų nuoseklūs.

Šablonas `app_en.arb` nustato, ką sako eilutė. Žodynas nustato, kokiais terminais tai pasakoma. Jei šablonas ir žodynas vienas kitam prieštarauja, praneškite apie neatitikimą ir nesirinkite tyliai vieno iš jų.

## Variantas

„Air“ vartoja bendrinę lietuvių kalbą ir laikosi Valstybinės lietuvių kalbos komisijos (VLKK) normų bei Terminų banko. Vertimo kodas yra `lt`, o kalbos parinkiklyje rodoma „Lietuvių“.

Kalbos variantas gauna savo failus, savo ARB failą ir savo žodyną. Jis nemaišomas su pagrindine kalba.

## Kreipimasis į naudotoją

„Air“ visose eilutėse kreipiasi į naudotoją „jūs“, kaip „Android“ ir „Microsoft“. Kreipinys tarp eilučių nesikeičia.

Įvardį rašome mažąja raide ir sakinio viduryje: jūs, jūsų, jums, jus, jumis. Pats „jūs“ dažniausiai nereikalingas, nes asmenį rodo veiksmažodžio forma. Savybinį įvardį „jūsų“ rašome tik tada, kai be jo neaišku, kieno tai: „Įveskite pakvietimo kodą...“, ne „Įveskite savo pakvietimo kodą...“.

Instrukcijos ir klaidų pranešimai rašomi daugiskaitos 2 asmens liepiamąja nuosaka: „Bandykite dar kartą.“, „Pasirinkite temą“.

Mygtukai ir meniu punktai rašomi bendratimi, kaip „Android“: „Atšaukti“, „Ištrinti“, „Siųsti“, „Bandyti dar kartą“. „Android“ turi tris pastovias išimtis, kurias perimame: „Gerai“ (OK), „Kitas“ (Next) ir „Atlikta“ (Done).

Patvirtinimo lango pavadinimas klausimo forma yra bendratis su klaustuku, kaip „Android“ rašo „Pamiršti įrenginį?“ ir „Ištrinti visus duomenis?“: „Ištrinti žinutę?“, „Blokuoti naudotoją {displayName}?“. Pavadinimas be klaustuko taip pat rašomas bendratimi: „Pašalinti narį“, „Išeiti iš grupės“.

Pastovios formuluotės:

- „Are you sure you want to…“ yra „Ar tikrai norite …?“: „Ar tikrai norite uždaryti?“
- „Failed to…“ ir „Couldn't…“ yra „Nepavyko …“ sakinio pradžioje, kaip „Android“: „Nepavyko išsiųsti žinutės. Bandykite dar kartą.“ Po „nepavyko“ ir bendraties daiktavardis stovi kilmininku.
- „Something went wrong“ yra „Kažkas nepavyko“, kaip „Android“.
- „Try again.“ yra „Bandykite dar kartą.“, mygtukas „Try again“ yra „Bandyti dar kartą“.
- „Wait a moment, then try again.“ yra „Šiek tiek palaukite ir bandykite dar kartą.“
- „Tap to …“ yra „Palieskite, kad …“, kaip „Android“: „Palieskite, kad nukopijuotumėte“.
- „Tap to reveal …“ yra „Palieskite, kad pamatytumėte …“: „Palieskite, kad pamatytumėte šio asmens nuotrauką“. Ne „parodytumėte“, nes „parodyti“ reiškia rodyti kitam.
- „To …, do …“ yra „Kad …, …“: „Kad susietumėte šį įrenginį, iš naujo įkelkite kodus ir bandykite dar kartą.“ Ne „Norėdami …“, nes pusdalyvis turi giminę.
- „If turned on, …“ yra „Įjungus …“: „Įjungus nebegaliojančios kontakto užklausos ištrinamos automatiškai.“
- Vykstantis veiksmas rašomas bevardės giminės neveikiamuoju dalyviu, kaip „Android“: „Siunčiama…“, „Įkeliama {current} iš {total}…“, „Susiejama...“. Jungimasis prie serverio yra „Prisijungiama...“.
- „(required)“ yra „(būtina)“, „(optional)“ yra „(neprivaloma)“, visiems laukams ta pati forma: „Rodomas vardas (būtina)“.
- Jei angliškame tekste nėra „please“, vertime nerašome „prašome“.

Tekstas, kurį naudotojas siunčia draugams (į iškarpinę nukopijuotas kvietimas), nesikreipia nei „jūs“, nei „tu“. Jame vartojama beasmenė konstrukcija: „Bendraukime „Air“ programoje: https://air.ms/download. Pakvietimo kodas: {code}.“

## Gramatinė giminė

Programa nežino nei naudotojo, nei žmonių, kurių vardai patenka į vietaženklius, lyties. Būtasis kartinis, esamasis ir būsimasis laikai giminės neturi. Dalyviai, pusdalyviai ir būdvardžiai ją turi. Todėl:

- Apie kito žmogaus veiksmą rašome būtuoju kartiniu laiku: „{user1} pridėjo naudotoją {user2}“, „{displayName} priėmė jūsų kontakto užklausą.“ Nerašome sudurtinių laikų su dalyviu, pvz., „yra pridėjęs“.
- Apie naudotojo veiksmą taip pat rašome būtuoju kartiniu laiku: „Ištrynėte šią žinutę.“, „Išsiuntėte kontakto užklausą naudotojui {displayName}.“
- Apie naudotoją nerašome būdvardžių ir dalyvių: „Ar tikrai norite uždaryti?“, ne „Ar esate tikri?“. „Nebedalyvaujate šiame pokalbyje.“, ne „Nebesate šio pokalbio narys.“
- Apie naudotoją nerašome pusdalyvių („norėdami“, „kurdami“). Tikslą reiškiame sakiniu su „kad“, sąlygą sakiniu su „jei“: „Jei sukursite paskyrą, sutiksite su mūsų {termsOfUseLink}.“ Padalyvis giminės neturi ir tinka beasmeniam sakiniui: „Įjungus …“.
- Neveikiamosios rūšies sakinys be veikėjo derina dalyvį su bendriniu daiktavardžiu, ne su vardu: „Naudotojas {user1} pridėtas prie pokalbio“. Daiktavardžiai „naudotojas“, „kontaktas“, „narys“, „gavėjas“ ir „asmuo“ yra vyriškosios giminės, bet vartojami kalbant apie visus, kaip rekomenduoja „Microsoft“ lietuvių kalbos stiliaus vadovas. Kur įmanoma, renkamės veikiamąją rūšį.
- Būsena be daiktavardžio rašoma bevarde gimine: „Išsiųsta“, „Užblokuota“, „Patvirtinta“, „Redaguota“.
- Įvardžiai „jis“, „ji“, „jį“, „ją“ atskleidžia lytį. Angliški „they“ ir „them“ apie vieną žmogų verčiami „šis asmuo“ (šio asmens, šiam asmeniui, šį asmenį) arba pakartojamas bendrinis daiktavardis su vardu: „Negausite žinučių iš naudotojo {displayName}, nebent atblokuosite šį asmenį.“ Įvardžiai apie daiktus lieka: „pokalbis ir jo žinučių istorija“.

## Linksniavimas ir vietaženkliai

Programa nelinksniuoja vardų ir pavadinimų vietaženkliuose. Tai taikoma rodomiems vardams, grupių ir pokalbių pavadinimams, įrenginių pavadinimams ir naudotojo vardams. Todėl:

- Veiksnio vietoje vardas stovi vardininku be priedų: „{displayName} atsiuntė jums kontakto užklausą.“
- Kai reikia kito linksnio, jį perima prieš vietaženklį stovintis bendrinis daiktavardis, o vardas nesikeičia: „naudotoją {displayName}“, „naudotojo {displayName}“, „naudotojui {displayName}“, „su naudotoju {displayName}“, „iš grupės {chatName}“, „per grupės pokalbį {groupName}“, „įrenginį {deviceName}“, „per jūsų naudotojo vardą {username}“.
- Bendrinis daiktavardis paprastai yra „naudotojas“. Kai angliškas tekstas sako „contact“, juo tampa „kontaktas“: „Ar tikrai norite ištrinti „Air“ kontaktą {displayName}?“. Prieš grupės pavadinimą stovi „grupė“ arba „grupės pokalbis“, prieš pokalbio pavadinimą „pokalbis“, prieš įrenginio pavadinimą „įrenginys“, o prieš naudotojo vardą „naudotojo vardas“.
- Savininką rodo bendrinis daiktavardis kilmininku: „naudotojo {displayName} kontakto užklausa“.
- Prie vietaženklio nieko neprirašome, nei tiesiogiai, nei po apostrofo ar brūkšnelio. Ne „{displayName}ui“, „{displayName}'ui“ ar „{displayName}-ui“.
- Prielinksnis nestovi tiesiai prieš vardą ar pavadinimą. Tarp jų visada yra bendrinis daiktavardis: „su naudotoju {displayName}“, ne „su {displayName}“. Išimtis yra skaičiai, datos ir laikas: „po {count} dienų“, „iki {maxDevices} įrenginių“.
- Du pavadinimai viename sakinyje taip pat gauna po bendrinį daiktavardį: „{user} pakeitė grupės pavadinimą {old_name} pavadinimu {new_name}“.
- Vardų sąrašas `{memberNames}` ir gavėjai `{first}`, `{second}`, `{third}` stovi po dvitaškio vardininku: „Jūsų grupė {groupName} sukurta, bet nepavyko pridėti: {memberNames}.“, „Kam: {first}, {second} ir {third}“.
- Vietaženkliai `{termsOfUseLink}` ir `{settingsLink}` pakeičiami nuorodos tekstu iš atskiro rakto. To rakto tekstas rašomas tuo linksniu, kurio reikia sakiniui. Jei `introScreen_termsText` yra „Jei sukursite paskyrą, sutiksite su mūsų {termsOfUseLink}.“, tai `introScreen_termsLinkText` yra „Naudojimo sąlygomis“.

## Didžiosios raidės

Galioja lietuvių, ne anglų rašyba. Antraštėse ir mygtukuose didžiąja raide rašomas tik pirmasis žodis ir tikriniai vardai, net jei angliškas šablonas kiekvieną žodį rašo didžiąja: „Pakvietimo kodai“, „Saugos kodas“.

Savaičių dienų, mėnesių ir kalbų pavadinimai rašomi mažąja raide: „pirmadienis“, „gruodis“, „anglų kalba“. Kalbos parinkiklio įrašas „Lietuvių“ yra atskiras užrašas, todėl prasideda didžiąja. Dokumento pavadinime, pvz., „Naudojimo sąlygos“, didžioji raidė rašoma tik pirmajame žodyje.

Po dvitaškio sakinys tęsiamas mažąja raide. Skliaustuose esantis tekstas, kuris nėra visas sakinys, rašomas mažąja raide: „Pakvietimo kodas (būtina)“. Įvardis „jūs“ rašomas mažąja raide. Šablono tekstas vien didžiosiomis raidėmis verčiamas taip pat: „DOMENO VARDAS“.

## Skyryba

Kabutės yra „…“: apatinė atidaromoji U+201E ir viršutinė uždaromoji U+201C, kaip „Android“. Angliškas "..." ir “...” vertime keičiame į „...“. Išimtis yra `deleteAccountScreen_confirmationInputLabel`, kur žodis 'delete' lieka neišverstas tiesiuose viengubuose apostrofuose, nes programa lygina būtent šį žodį: „Kad patvirtintumėte, įveskite 'delete'.“

Mygtuko, skirtuko ar parinkties pavadinimas sakinyje rašomas kabutėse, net jei šablone jų nėra: palieskite „Susieti įrenginį“. Taip daro ir „Android“, pvz., skiltyje „Nustatymai“. „Microsoft“ vadovas siūlo sąsajos parinkčių kabutėmis nežymėti, bet „Air“ laikosi „Android“ praktikos. Pavadinimas cituojamas taip, kaip rodomas sąsajoje. Linksnį perima bendrinis daiktavardis: eikite į skiltį „Jūs“ > „Įrenginiai“.

Klavišų pavadinimai lieka angliški, rašomi kabutėse ir su bendriniu daiktavardžiu, kaip „Android“: klavišas „Enter“.

Kablelis skiria šalutinį sakinį ir stovi prieš jungtukus „kad“, „kuris“, „jei“, „kai“, „nes“, „kol“, „bet“, net jei angliškame sakinyje kablelio nėra: „Palieskite, kad nukopijuotumėte“. Sakinio pradžioje rašome „Tačiau“, sakinio viduryje po kablelio rašome „bet“.

Eilutė baigiasi tuo pačiu ženklu kaip originalas. Tai gali būti taškas, klaustukas, šauktukas arba dvitaškis. Jei originale ženklo nėra, jo nėra ir vertime. Ši taisyklė svarbesnė už „Microsoft“ taisyklę, kad klaidų pranešimai visada baigiasi tašku, nes `just check-l10n` tikrina šablono ženklą. Daugtaškis atitinka šablono rašybą. Jei šablone yra trys taškai „...“, jie yra ir vertime. Jei šablone yra vienas ženklas „…“, jis yra ir vertime. Prieš daugtaškį tarpo nėra.

Angliško ilgojo brūkšnio lietuvių kalba nevartoja. Jį keičiame kableliu arba skliaustais.

Meniu kelio skirtukas lieka toks pat kaip šablone, pvz., „>“ arba šablone esanti rodyklė.

## Skaičiai ir vienetai

Tarp skaičiaus ir vieneto rašomas tarpas: „5 MB“. Baitų vienetai yra B, kB, MB, GB, TB, PB, EB, ZB ir YB, su mažąja „k“. Dešimtainis skyriklis yra kablelis, jį formatuoja programa.

Minučių laiko žymė yra „{count} min“ be taško. „Android“ rašo santrumpą „min.“, bet šablono „{count}m“ pabaigoje ženklo nėra, o `just check-l10n` to reikalauja. „min“ čia yra matavimo vieneto simbolis, o vienetų simboliai rašomi be taško. Forma visiems skaičiams ta pati.

Data ir laikas jungiami be prielinksnio: „Susieta {date} {time}“, „Išsiųsta {date} {time}“, „Redaguota {date} {time}“.

Nutildymo trukmė rašoma galininku, nes atsako į klausimą „kiek laiko“: „1 valandą“, „8 valandas“. Kitos parinktys yra „Iki vidurnakčio“, „Iki kito pirmadienio“ ir „Visada“.

## Daugiskaita

Lietuvių kalba vartoja CLDR kategorijas `one`, `few`, `many` ir `other`:

- `one` apima skaičius, kurie baigiasi 1, išskyrus 11: 1, 21, 31, 101. Daiktavardis stovi vienaskaitos vardininku: „21 įrenginys“.
- `few` apima skaičius, kurie baigiasi skaitmenimis nuo 2 iki 9, išskyrus skaičius nuo 12 iki 19: 2, 9, 22, 29. Daiktavardis stovi daugiskaitos vardininku: „3 įrenginiai“.
- `many` apima tik trupmenas, pvz., 0,5 ir 1,5. Daiktavardis stovi vienaskaitos kilmininku, o veiksmažodis ar dalyvis bevarde gimine: „Susieta 1,5 įrenginio“. Programa perduoda sveikuosius skaičius, todėl ši šaka praktiškai nepasiekiama. Ją vis tiek rašome, kad būtų visos formos.
- `other` apima 0, skaičius nuo 10 iki 20, 30, 40, 100 ir t. t. Daiktavardis stovi daugiskaitos kilmininku, dalyvis bevarde gimine: „Susieta 10 įrenginių“. Ši šaka privaloma, be jos tikrinimas nepraeina.

Pavyzdys:

```
{count, plural, =0 {Susietų įrenginių nėra.} one {Susietas {count} įrenginys.} few {Susieti {count} įrenginiai.} many {Susieta {count} įrenginio.} other {Susieta {count} įrenginių.}}
```

Šaka `one` visada rodo `{count}`, nes apima ir 21, 31. Nerašome „Vienas įrenginys“.

`flutter gen-l10n` šaką `=1` deda į tą pačią vietą kaip `one`, ir vėlesnė tyliai laimi. Lietuvių kalboje `one` apima ir 21, 31, todėl šaka `=1` be skaičiaus būtų rodoma ir esant 21. Šakos `=1` nerašome, išskyrus `shareScreen_recipients`, kur pokalbių niekada nebūna daugiau nei trys, todėl ten paliekame šablono šakas. „Android“ eilutėse matomas derinys `=1{Vienas elementas}one{# elementas}` čia neveikia.

Šaką `=0` rašome be skaičiaus, jei taip skamba geriau: „Paketų nėra“.

Po prielinksnių, kurie valdo kilmininką („po“, „iki“, „iš“), lieka dvi formos. Šakos `one` ir `many` turi vienaskaitos kilmininką, šakos `few` ir `other` daugiskaitos kilmininką:

```
{count, plural, one {Nebegalios po {count} dienos} few {Nebegalios po {count} dienų} many {Nebegalios po {count} dienos} other {Nebegalios po {count} dienų}}
```

Jei tekstas visose formose vienodas, užtenka vienos šakos `other`. Linksnio dažnai galima išvengti skaičių pateikiant po dvitaškio arba su „dar“: „{memberNames} ir dar {count}“. Jei šablone skaičius neturi daugiskaitos sintaksės, kaip `{max}` tekste `shareScreen_tooManyAttachments`, daiktavardis stovi prieš dvitaškį, o skaičius po jo: „Per daug failų. Didžiausias vienu metu bendrinamų failų skaičius: {max}.“

## „Air“

„Air“ neverčiamas ir nelinksniuojamas. Tekste jis visada rašomas lietuviškose kabutėse, kaip „Android“ rašo visus prekių ženklus, pvz., „Google“, „Wi-Fi“, „Bluetooth“. Galūnių neprirašome: ne „Airo“, „Aire“ ar „Air'e“.

Ką rodo „Android“ eilutės ir kaip tai taikome:

- **Sudurtiniai junginiai.** Lietuvių kalba nedaro brūkšnelinių junginių su prekių ženklais. Pavadinimas kabutėse stovi kaip nekaitomas pažyminys prieš daiktavardį, o linksniuojamas daiktavardis, kaip `„Google“ paskyra`, `„Android“ versija`, `prie „Wi-Fi“ tinklo`. Todėl „Air“ paskyra, „Air“ paskyrą, „Air“ paskyroje. Ne „Air-paskyra“ ir ne Air be kabučių.
- **Sakinio pradžia.** Kabutės atidaro sakinį, o pavadinimas išlaiko didžiąją raidę, kaip `„Android TV“ parinktys`. Todėl sakinys gali prasidėti „Air“ kabutėse be jokio priedo.
- **Šalia kitų kabučių.** Kiekvienas cituojamas elementas turi savo kabutes, kaip `„Bluetooth“ įrenginys „%s“`. Jei pavadinimas yra cituojamo užrašo viduje, jis išlaiko savo kabutes, kaip `„Priverstinai įdiegti visus skaidinius „Android“ ROM vidinėje atmintyje“`.
- **Prielinksniai.** „Android“ kartais rašo prielinksnį tiesiai prieš pavadinimą, pvz., `su „TalkBack“`. „Air“ taip nedaro. Kai reikia ne vardininko, linksnį perima bendrinis daiktavardis po „Air“.

Bendriniai daiktavardžiai:

- „programa“ yra numatytasis: „Air“ programa, „Air“ programoje, „Air“ programai.
- „komanda“ vartojama, kai „Air“ reiškia žmones, kurie gauna pranešimus apie šlamštą, žurnalus ir laiškus: „Air“ komanda.
- „paskyra“ vartojama paskyrai ir prisijungimui: „Air“ paskyra.

Veiksnio vietoje vardininku „Air“ stovi be bendrinio daiktavardžio, jei tarinys yra asmenuojamas veiksmažodis. Jei tarinys yra būdvardis ar dalyvis, veiksniu imame „Air“ programa (moteriškoji giminė) arba sakinį perrašome.

Išimtis yra `appTitle`. Lango antraštė lieka Air be kabučių, nes tai atskirai stovintis produkto pavadinimas, ir „Microsoft“ vadovas tokio pavadinimo kabutėmis nežymi.

Kiti prekių ženklai laikosi tos pačios taisyklės: „App Store“ parduotuvė, „Google Play“ parduotuvė, „Microsoft Store“ parduotuvė.

| Angliškai | Lietuviškai |
|-----------|-------------|
| Air account | „Air“ paskyra |
| Delete Air account | Ištrinti „Air“ paskyrą |
| Air contact | „Air“ kontaktas |
| New Air contact | Naujas „Air“ kontaktas |
| on Air | „Air“ programoje |
| Let's chat on Air | Bendraukime „Air“ programoje |
| On Air, your messages … | „Air“ programoje jūsų žinutės … |
| Join Air | Prisijungti prie „Air“ programos |
| Contact Air | Susisiekti su „Air“ komanda |
| Share to Air | Bendrinti „Air“ programoje |
| Update Air | Atnaujinti „Air“ programą |
| Open Air on your old device | Atidarykite „Air“ programą senajame įrenginyje |
| allow Air to use the camera | leiskite „Air“ programai naudoti fotoaparatą |
| Sign in to Air first | Pirmiausia prisijunkite prie „Air“ paskyros |
| Air will be notified that … | „Air“ komandai bus pranešta, kad … |
| this helps Air fix bugs | tai padeda „Air“ komandai taisyti klaidas |
| Air is never able to see … | „Air“ niekada negali matyti … |
| nobody else, even Air, can read them | niekas kitas, net „Air“, negali jų perskaityti |
| Air is in a limited access phase. | „Air“ šiuo metu veikia ribotos prieigos režimu. |

## Pagrindiniai terminai

| Terminas | Reikšmė | Kontekstas |
|----------|---------|------------|
| **„Air“** | Programos pavadinimas | Neverčiamas ir nelinksniuojamas, visada kabutėse. Žr. skyrių „Air“ |
| **Paskyra** | Naudotojo paskyra „Air“ programoje | „Air“ paskyra. Ne „sąskaita“ ir ne „abonementas“ |
| **Naudotojo vardas** | Unikalus vardas, kurį žmogus bendrina, kad kiti galėtų su juo susisiekti | Ang. „username“. Tik susisiekimui. Daugiskaita „naudotojo vardai“. Niekada ne vienas žodis „vardas“ |
| **Rodomas vardas** | Vardas, kurį kiti mato pokalbiuose | Ang. „display name“. Skiriasi nuo naudotojo vardo. Ne „slapyvardis“ ir ne „profilio vardas“ |
| **Pokalbis** | Dviejų ar daugiau žmonių susirašinėjimas | Ang. „chat“. Daugiskaita „pokalbiai“, kaip „Android“. Ne „susirašinėjimas“ ir ne „čatas“ |
| **Kontaktas** | Kitas naudotojas, kuriam galite rašyti | „Air“ kontaktas |
| **Narys** | Grupės pokalbio dalyvis | Grupėse. Ir apie moteris. Ne kreipiantis į naudotoją |
| **Žmogus, žmonės, asmuo** | Ang. „person, people“ | Skaičiuojant „žmogus“: „5 žmonės“, „10 žmonių“. Mygtukas „Pridėti žmonių“. „They“ ir „them“ apie vieną žmogų yra „šis asmuo“ |
| **Naudotojas** | Bet kuris „Air“ programos naudotojas | Numatytasis bendrinis daiktavardis prieš vietaženklį. Ne „vartotojas“ |
| **Programa** | Ang. „app“ | Kaip „Android“. Ne „programėlė“ ir ne „aplikacija“ |
| **Programos versija** | Ang. „client“, programa kito žmogaus įrenginyje | „Vieno iš kontaktų programos versija nesuderinama“. Ne „klientas“ |

## Žinutės

| Terminas | Reikšmė | Kontekstas |
|----------|---------|------------|
| **Žinutė** | Pokalbyje išsiųstas tekstas, vaizdas ar failas | Ang. „message“. Ne „pranešimas“, nes „pranešimai“ yra „notifications“ |
| **Ištrinti man**, **Ištrinti visiems** | Žinutės ištrynimas tik savo įrenginiuose arba visiems pokalbio dalyviams | |
| **Kam:** | Pokalbiai, į kuriuos keliauja bendrinamas turinys | Ang. „To:“ |
| **Juodraštis** | Parašyta, bet neišsiųsta žinutė | Pokalbių sąraše |
| **Priedas** | Su žinute išsiųstas failas ar vaizdas | „Priedas išsaugotas“ |
| **Rašyti** | Naujos žinutės ar laiško rašymas | Ang. „compose“. „Rašyti el. laišką“, „rašymo mygtukas“ |
| **Redaguoti** | Jau išsiųstos žinutės keitimas | Žymė ant žinutės „Redaguota“. Ang. „change“ yra „keisti“: „Keisti grupės pavadinimą“ |
| **Atsakyti** | Atsakymas į konkrečią žinutę | |
| **Reaguoti**, **reakcija** | Jaustuko pridėjimas prie žinutės | Mygtukas „Reaguoti“. Apie kitą žmogų `{user} sureagavo {emoji} į „{message}“` |
| **Jaustukas** | Paveikslėlio simbolis | Ang. „emoji“. Daugiskaita „jaustukai“: „Ieškoti jaustukų“ |
| **Grupė** | Pokalbis su keliais nariais | Pats pokalbis yra „grupės pokalbis“, kaip „Android“ |
| **Žinutės informacija** | Žinutės ir jos versijų langas | Meniu punktas „Informacija“ |
| **Naujos žinutės** | Neperskaitytų žinučių pradžios skirtukas | |

## Veiksmai ir sąsaja

| Terminas | Reikšmė | Kontekstas |
|----------|---------|------------|
| **Kontakto užklausa** | Užklausa, siunčiama per naudotojo vardą arba per grupę | Ang. „contact request“. Daugiskaita „kontakto užklausos“. Prašymas yra „užklausa“, kaip „Android“. Ne „prašymas“ ir ne „kvietimas“ |
| **Susisiekti** | Ang. „connect“ apie žmones | „su kuriais norite susisiekti“. Būsena „būti kontaktais“, „tapti kontaktais“. Niekada ne „susieti“, „prijungti“ ar „prisijungti“ |
| **Pridėti** | Žmogaus įtraukimas į grupę ar kontaktus | „Pridėti narių“, „Pridėti „Air“ kontaktą“ |
| **Pašalinti** | Ang. „remove“ | Žmogus iš grupės, naudotojo vardas, reakcija, panaudoti kodai. Ne „ištrinti“ |
| **Ištrinti** | Ang. „delete“ | Turinys visam laikui: žinutė, pokalbis, kontaktas, paskyra. Ne „pašalinti“ ir ne „naikinti“ |
| **Išeiti** | Savanoriškas išėjimas iš grupės | „Išeiti iš grupės“. Skiriasi nuo pašalinimo, kuris taikomas kitam žmogui |
| **Blokuoti** | Žinučių iš kažkieno nebegavimas | Mygtukas „Blokuoti“. Rezultatas „užblokavote“, žymė „Užblokuota“ |
| **Atblokuoti** | Blokavimo atšaukimas | Tas pats žodis mygtukuose ir dialogo tekste |
| **Nutildyti** | Pokalbio pranešimų sustabdymas | „Nutildyti pokalbį?“ |
| **Įjungti garsą** | Nutildymo atšaukimas | Kaip „Android“. Visada šis junginys |
| **Susieti** | Kito įrenginio prieigos prie paskyros suteikimas | Tik įrenginiams. Veiksmas „susiejimas“. „Susieti įrenginį“, „Susieti su esama paskyra“. Ne „prijungti“ |
| **Atsieti** | Susieto įrenginio prieigos atėmimas | „Atsieti įrenginį“, „Nepavyko atsieti.“ |
| **Priimti** | Kontakto užklausos priėmimas | |
| **Atmesti** | Kontakto užklausos atmetimas | Siuntėjui apie tai nepranešama |
| **Atsiimti** | Išsiųstos kontakto užklausos atšaukimas | „Atsiimti užklausą“. Ne „atšaukti“, nes „Atšaukti“ yra mygtukas „Cancel“ tame pačiame lange |
| **Pranešti apie šlamštą** | Žmogaus pažymėjimas kaip nepageidaujamų žinučių siuntėjo | Ang. „report spam“. Moderavimas. „Apie šlamštą pranešta“ |
| **Palieskite** | Ang. „tap“ | Telefonai ir planšetės, kaip „Android“. Ir tekste apie kitą įrenginį |
| **Spustelėkite** | Ang. „click“ | Kompiuteris, raktai `_desktop` |
| **Mygtukas** | Ang. „button“ | „rašymo mygtukas“ |
| **Nuoroda** | Ang. „link“ į interneto adresą | „Atidaryti nuorodą?“, „nuorodų peržiūros“. Nesusijusi su „susieti“ |
| **Kopijuoti** | Ang. „copy“ | „Nukopijuota į iškarpinę“ |
| **Bendrinti** | Ang. „share“ | Kaip „Android“ |
| **Išsaugoti** | Ang. „save“ | Kaip „Android“. Ne „įrašyti“ |
| **Ieškoti** | Ang. „search“ | Paieškos lauko užrašas |
| **Patvirtinti** | Ang. „confirm“ | Mygtukas. Kontakto žymė „verified“ yra „patvirtintas“: „Pažymėti kaip patvirtintą“, būsena „Patvirtinta“, „Nepatvirtinta“ |
| **Atšaukti**, **Gerai** | Ang. „Cancel“, „Okay“ | Kaip „Android“ |

## Failai ir duomenys

| Terminas | Reikšmė | Kontekstas |
|----------|---------|------------|
| **Baitų vienetai** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Tarpas tarp skaičiaus ir vieneto |
| **Priedo dydis** | Įkelto turinio failo dydis | |
| **Įkelti** | Failo siuntimas į serverį | Ang. „upload“. Veiksmas „įkėlimas“, vyksmas „Įkeliama…“. Taip pat ang. „load“ ir „reload“, kai programa gauna duomenis: „Nepavyko įkelti žinutės informacijos.“, „iš naujo įkelkite kodus“ |
| **Vaizdai** | Vaizdo pasirinkimas iš galerijos | „Fotoaparatas“ naujai nuotraukai, kaip „Android“. Ne „kamera“ |
| **Kiti failai** | Bet kokio kito failo pasirinkimas | |

## Būsena ir laikas

| Terminas | Reikšmė | Kontekstas |
|----------|---------|------------|
| **Dabar** | Šią akimirką | Labai naujos žinutės laiko žymė |
| **{count} min** | Prieš kelias minutes | Trumpai, be taško |
| **Šiandien**, **Vakar** | Šiandiena ir vakar | Datų skirtukai žinučių sąraše |
| **Siunčiama** | Žinutė keliauja į serverį | Žinutės būsena |
| **Nepavyko išsiųsti** | Žinutės išsiųsti nepavyko | Žinutės būsena |
| **Išsiųsta** | Žinutė pasiekė serverį | Žinutės būsena. Būsenos rašomos bevarde gimine |
| **Pristatyta** | Žinutė pasiekė gavėjo įrenginį | Žinutės būsena |
| **Perskaityta** | Gavėjas pamatė žinutę | Žinutės būsena |
| **Perskaitymo patvirtinimai** | Nustatymas, ar bendrinama perskaitymo būsena | Ne „pranešimai apie perskaitymą“ |
| **Redaguota** | Žinutė pakeista po išsiuntimo | Žymė prie žinutės |
| **Nebegalioti** | Kontakto užklausos galiojimo pabaiga | „Nebegalios po {count} dienų“, „Nebegalios greičiau nei po minutės“, „Kontakto užklausa nebegalioja.“, „nebegaliojančios kontakto užklausos“ |

## Nustatymai ir pagalba

| Terminas | Reikšmė | Kontekstas |
|----------|---------|------------|
| **Profilis ir nustatymai** | Nustatymų ekranas | |
| **Profilis** | Asmeninė informacija | „profilio nuotrauka“ |
| **Nuostatos** | Programos nuostatų skiltis | Ang. „Preferences“ |
| **Jūs** | Ang. skirtukas „You“ | Taip pat narių sąraše, pokalbių sąraše ir prie reakcijų |
| **Užrašai sau** | Pokalbis užrašams tarp savo įrenginių | Ang. „Notes to self“ |
| **Saugos kodas** | Kodas, kurį palygina du kontaktai, kad įsitikintų, jog niekas nesiklauso pokalbio | |
| **Visapusis šifravimas** | Ang. „end-to-end encryption“ | Prieveiksmis „visapusiškai šifruojamos žinutės“ |
| **Pakvietimo kodas** | Kodas, kurio reikia norint prisijungti prie „Air“ programos | Visada „pakvietimo kodas“. Ne „kvietimo kodas“ |
| **Įrenginiai** | Ang. eilutė „Devices“ | |
| **Susieti įrenginiai** | Kiti įrenginiai, prisijungę prie tos pačios paskyros | Ne „Prijungti įrenginiai“, nes taip „Android“ vadina „Bluetooth“ įrenginius. Dabartinis įrenginys yra „Šis įrenginys“ |
| **QR kodas** | Kodas įrenginiui susieti | „Nuskaityti QR kodą“ |
| **Skaitinis kodas** | Iš skaitmenų sudarytas kodas įrenginiui susieti | Ne „skaitmeninis kodas“ |
| **Serveris** | Kompiuteris, kuriame yra paskyra | Jungimasis prie serverio yra „prisijungti“ |
| **Pranešimai** | Ang. „notifications“ | „Push notifications“ yra „tiesioginiai pranešimai“ |
| **Žurnalai** | Diagnostikos žurnalai | Ang. „logs“ |
| **Pagalba** | Pagalba ir palaikymas | |
| **Susisiekti su „Air“ komanda** | Susisiekimas su palaikymo komanda | Ang. „Contact Air“ |
| **Licencijos** | Atvirojo kodo komponentų teisinė informacija | „Ieškoti paketų“, „paketas“ |
| **Versijos informacija** | Programos versijos techniniai duomenys | |
| **Gerai** | Ang. mygtukas „Okay“ | |
| **Kūrėjams** | Ang. skiltis „Developer“ | |

## Vertėjui

- **„Air“** neverčiamas, nelinksniuojamas ir visada rašomas kabutėse. Linksnį perima bendrinis daiktavardis: „Air“ programoje, „Air“ paskyrą
- **Naudotojo vardas** padeda rasti žmones, **rodomas vardas** padeda juos atpažinti pokalbiuose
- **Žinutė** yra „message“, **pranešimas** yra „notification“. Šių žodžių nemaišome
- **Pašalinti** ir **ištrinti** atitinka angliško šablono veiksmažodį. „Remove“ visada yra „pašalinti“, „delete“ visada yra „ištrinti“
- **Susisiekti** ir **kontakto užklausa** skirti žmonėms, **susieti** skirtas įrenginiams. Šių sąvokų nemaišome
- **Blokuoti** ir **atblokuoti** visose eilutėse vienodi, ir dialogo lango tekste
- Apie naudotoją ir kitus žmones nerašome giminės turinčių būdvardžių, dalyvių ir pusdalyvių. Renkamės būtąjį kartinį laiką, „Ar tikrai norite …?“ ir sakinius su „kad“
- Kai vardas ne vardininko vietoje, linksnį perima bendrinis daiktavardis prieš vietaženklį: „naudotoją {displayName}“
- Priemonės nereiškiame prielinksniu „su“: „Prisijungti galima naudojant vieną iš šių pakvietimo kodų“, ne „su vienu iš šių pakvietimo kodų“
- Daugiskaitos šaka `one` visada rodo `{count}`. Šakos `=1` nerašome, išskyrus `shareScreen_recipients`
- Jei angliškas tekstas pasikeitė, išverskite jį iš naujo, o ne taisykite seną vertimą
