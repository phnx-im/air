# Lokalizācijas glosārijs (latviešu valoda)

Šis glosārijs nosaka Air saskarnes pamatterminus, lai tulkojumi būtu vienoti.

Veidne `app_en.arb` nosaka, ko teksts saka. Glosārijs nosaka, ar kādiem terminiem tas to saka. Ja veidne un glosārijs nesaskan, ziņojiet par pretrunu, nevis klusējot izvēlieties vienu variantu.

## Variants

Air lieto latviešu literāro valodu un spēkā esošās pareizrakstības normas. Tulkojuma kods ir `lv`, un valodu izvēlnē redzams nosaukums “Latviešu”.

Valodas variants saņem savus failus, savu ARB failu un savu glosāriju. To nejauc ar pamatvalodu.

## Uzruna

Air visos tekstos uzrunā lietotāju ar “jūs”, kā to dara Android un Microsoft. Uzruna nemainās no teksta uz tekstu.

Vietniekvārdus, kas attiecas uz lietotāju, teikuma vidū raksta ar mazo burtu: jūs, jūsu, jums. Tā raksta Android un Microsoft. Vietniekvārdu var izlaist, ja darbības vārda forma jau parāda personu: “Varat to jebkurā laikā atbloķēt.” Sistēmas ziņojumi, kas angliski sākas ar “You”, sākas ar “Jūs”: “Jūs izdzēsāt šo ziņojumu.”

Darbības vārdi ir 2. personas daudzskaitlī: “varat”, “vēlaties”, “Mēģiniet vēlreiz.” Nākotnē lieto galotni “-siet”, kā Android: “varēsiet”, “saņemsiet”, nevis “varēsit”. Microsoft lieto īso formu, bet Air seko Android.

Pogas un izvēlnes vienumi ir nenoteiksmē, kā Android: “Atcelt”, “Dzēst”, “Sūtīt”, “Mēģināt vēlreiz”.

Apstiprinājuma virsraksts jautājuma formā ir “Vai” un nenoteiksme ar jautājuma zīmi: “Vai dzēst ziņojumu?”, “Vai bloķēt lietotāju {displayName}?”. Virsraksts, kas angliski nav jautājums, arī ir nenoteiksmē: “Noņemt dalībnieku”, “Pamest grupu”.

Instrukcijas un kļūdu teksti ir pavēles izteiksmē: “Mēģiniet vēlreiz.”, “Ievadiet uzaicinājuma kodu”.

Katrs jautājums, uz kuru atbild ar “jā” vai “nē”, sākas ar “Vai”. Bez tā teikums ir gramatiski nepareizs: “Vai izmantojat jaunu tālruni?”

Pastāvīgie formulējumi:

- “Are you sure you want to…” ir “Vai tiešām vēlaties …?”: “Vai tiešām vēlaties aizvērt?”
- “Failed to…” un “Couldn't…” ir “Neizdevās …”: “Neizdevās nosūtīt ziņojumu. Mēģiniet vēlreiz.”
- “Can't…” ir “Nevar …”: “Nevar pievienot”.
- “Something went wrong” ir “Radās kļūda”.
- Notiekoša darbība ir “Notiek” un lietvārds: “Notiek sūtīšana…”, “Notiek saistīšana...”, “Notiek savienojuma izveide...”.
- “…, then …” ir “… un pēc tam …”, nevis “tad”: “Atsaistiet kādu ierīci un pēc tam mēģiniet vēlreiz.”
- Ja angļu tekstā nav “please”, tulkojums nepievieno “lūdzu”. Ja ir, “lūdzu” atdala ar komatiem: “Pašlaik uzaicinājumu vairs nav, lūdzu, mēģiniet vēlreiz vēlāk.”

Teksts, ko lietotājs sūta draugiem (starpliktuvē nokopēts uzaicinājums), neuzrunā ne ar “jūs”, ne ar “tu”. Tajā ir bezpersonas konstrukcija: “Tērzēsim lietotnē Air: https://air.ms/download. Uzaicinājuma kods: {code}.”

## Dzimte

Lietotne nezina lietotāja dzimumu, nedz arī to personu dzimumu, kuru vārdi nonāk vietturos. Latviešu valodā vienkāršajai pagātnei nav dzimtes, bet divdabjiem un īpašības vārdiem ir. Tāpēc:

- Citas personas darbība ir vienkāršajā pagātnē: “{displayName} pieņēma jūsu kontaktpieprasījumu.”, “{user1} pievienoja lietotāju {user2}”. Nelieto saliktās formas ar divdabi, piemēram, “ir pievienojis”, un nelieto “(-usi)”.
- Lietotāja darbība arī ir vienkāršajā pagātnē: “Jūs nosūtījāt kontaktpieprasījumu lietotājam {displayName}.”, “Jūs izdzēsāt šo ziņojumu.” Nelieto “esat nosūtījis”, ko piedāvā Microsoft vadlīnijas.
- Ciešamās kārtas divdabis saskaņojas ar lietu vai ar vispārīgo lietvārdu, nekad ar personu: “Šī ierīce tika saistīta ar jūsu kontu.”, “Lietotājs {user1} tika noņemts no sarunas”. Nav “{user1} tika noņemts no sarunas”.
- Bez īpašības vārdiem un divdabjiem par lietotāju: “Vai tiešām vēlaties aizvērt?”, nevis “Vai esat pārliecināts?”. “Ir sasniegts ierīču skaita ierobežojums”, nevis “Jūs esat sasniedzis ierobežojumu”. “Tos varat izlasīt tikai jūs”, nevis “jūs esat vienīgais”. “Nevarat nosūtīt kontaktpieprasījumu sev.”, nevis “pats sev”.
- Bez vīriešu dzimtes lietvārdiem par lietotāju: “Jūs vairs nepiedalāties šajā sarunā.”, nevis “Jūs vairs neesat šīs sarunas dalībnieks.”
- Atsevišķs statusa uzraksts zem personas vārda vai sarakstā ir viens vārds vīriešu dzimtē, jo tā ir vārda pamatforma: “Verificēts”, “Neverificēts”, “Bloķēts”. Tā raksta Android. Šie uzraksti stāv vienā rindā ar ikonu, un garāks teksts tajā neietilpst. Teikumā divdabis joprojām saskaņojas ar vispārīgo lietvārdu.
- Vietniekvārdi “viņš”, “viņa”, “viņam” un “viņai” parāda dzimti. Angļu “they” un “them” par vienu personu ir “šī persona” vai teikums bez vietniekvārda. Akuzatīvā der “to”, jo tas abās dzimtēs ir vienāds: “Jūs nesaņemsiet ziņojumus no lietotāja {displayName}, kamēr to neatbloķēsiet.” Pēc vārdiem “šī persona” vietniekvārds saskaņojas ar vārdu “persona”: “nosūtiet tai jaunu pieprasījumu”.
- Akuzatīvā vienskaitlī īpašības vārdi un divdabji abās dzimtēs ir vienādi. Tāpēc “Atzīmēt kā verificētu” un “Jūs atzīmējāt kontaktpersonu {displayName} kā verificētu.” der jebkurai personai.

## Locīšana un vietturi

Lietotne vārdus un nosaukumus vietturos nelocī. Tāpēc:

- Kā teikuma priekšmets vārds stāv nominatīvā bez papildinājumiem: “{senderName} izdzēsa šo ziņojumu.”
- Ja vārdam jābūt citā locījumā, locījumu uzņemas vispārīgais lietvārds pirms viettura, un vārds paliek nemainīgs: “Vai bloķēt lietotāju {displayName}?”
- Vispārīgais lietvārds pēc noklusējuma ir “lietotājs”. Ja angliski teikts “contact”, tas ir “kontaktpersona”: “Vai tiešām vēlaties dzēst Air kontaktpersonu {displayName}?” Pirms grupas nosaukuma stāv “grupa” vai “grupas saruna”, pirms sarunas nosaukuma “saruna”, pirms ierīces nosaukuma “ierīce” un pirms lietotājvārda “lietotājvārds”.
- Vietturim neko nepievieno, ne tieši, ne aiz apostrofa vai defises. Nav “{displayName}am”, “{displayName}'am” vai “{device}-ā”.
- Prievārds nestāv tieši pirms vārda vai nosaukuma. Starp tiem vienmēr ir vispārīgais lietvārds: “no lietotāja {displayName}”, nevis “no {displayName}”. Izņēmums ir skaitļi, datumi, laiki un emocijzīmes: “pēc {count} dienām”, “{date} plkst. {time}”, “reaģēja ar {emoji}”.
- Lietu nosaukumus, tas ir, grupu, sarunu un ierīču nosaukumus, aiz vispārīgā lietvārda liek pēdiņās. Tā raksta Android: `ierīci “%1$s”`, `tīklu “%1$s”`. Personu vārdus un lietotājvārdus pēdiņās neliek.
- Ja vietturī var būt gan personas vārds, gan grupas nosaukums, neviens vispārīgais lietvārds neder. Tad vietturi atdala ar kolu, kā to iesaka Microsoft: “Ziņojums: {chatTitle}”, “Kam: {first} un {second}”.
- Saitēm `{termsOfUseLink}` un `{settingsLink}` locījumu iekļauj pašā saites tekstā, ko nosaka atsevišķa atslēga. Teikums “Izveidojot kontu, jūs piekrītat mūsu {termsOfUseLink}.” prasa datīvu, tāpēc `introScreen_termsLinkText` ir “Lietošanas noteikumiem”.
- `{viewDevicesAction}` ir atsevišķs teikums. To liek teikuma beigās aiz atstarpes.

| Vietturis | Vispārīgais lietvārds | Piemēri |
|-----------|-----------------------|---------|
| `{displayName}`, `{user}`, `{user1}`, `{user2}`, `{senderName}` | lietotājs | Nom.: “{displayName} pieņēma jūsu kontaktpieprasījumu.” Ģen.: “Jūs nesaņemsiet ziņojumus no lietotāja {displayName}, kamēr to neatbloķēsiet.” Dat.: “Jūs nosūtījāt kontaktpieprasījumu lietotājam {displayName}.” Akuz.: “{user1} pievienoja lietotāju {user2}” |
| `{displayName}`, kur angliski ir “contact” | kontaktpersona | “Vai tiešām vēlaties dzēst Air kontaktpersonu {displayName}?”, “Jūs atzīmējāt kontaktpersonu {displayName} kā verificētu.” |
| `{memberNames}` | cilvēki un kols | `Grupa “{groupName}” tika izveidota, taču neizdevās pievienot šos cilvēkus: {memberNames}.` |
| `{groupName}`, `{groupTitle}` | grupa, grupas saruna | `{displayName} jums nosūtīja kontaktpieprasījumu, izmantojot grupas sarunu “{groupName}”.` `{displayName} no grupas sarunas “{groupTitle}” nav jūsu Air kontaktpersona.` |
| `{chatName}` | grupa, nosaukums | `Vai tiešām vēlaties pamest grupu “{chatName}”?` `Neizdevās izveidot jaunu grupas sarunu ar nosaukumu “{chatName}”` |
| `{old_name}`, `{new_name}` | nosaukums | `{user} nomainīja grupas nosaukumu no “{old_name}” uz “{new_name}”` |
| `{device}`, `{deviceName}` | ierīce | `Neizdevās pārdēvēt ierīci “{deviceName}”.` `Ierīces “{deviceName}” atsaistīšana neizdevās.` `Jūs atsaistījāt ierīci “{device}” no sava konta. {viewDevicesAction}` |
| `{username}` | lietotājvārds | “{displayName} jums nosūtīja kontaktpieprasījumu, izmantojot jūsu lietotājvārdu {username}.” “Neizdevās nosūtīt kontaktpieprasījumu uz lietotājvārdu {username}. Mēģiniet vēlreiz.” “Lietotājvārds {username} netika atrasts. Pārbaudiet to un mēģiniet vēlreiz.” |
| `{chatTitle}`, `{first}`, `{second}`, `{third}` | kols | “Ziņojums: {chatTitle}”, “Kam: {first}, {second} un {third}” |

## Lielie burti

Latviešu pareizrakstība, nevis angļu. Virsrakstos un pogās ar lielo burtu raksta tikai pirmo vārdu un īpašvārdus, arī ja angļu veidne katru vārdu raksta ar lielo burtu: “Uzaicinājuma kodi”, “Drošības kods”. Nedēļas dienu, mēnešu, valodu un tautību nosaukumus raksta ar mazo burtu: “Līdz nākamajai pirmdienai”, “latviešu valoda”. Valodu izvēlnē “Latviešu” ir ar lielo burtu, jo tas ir uzraksta sākums. Dokumentu nosaukumiem, piemēram, “Lietošanas noteikumi”, lielais burts ir tikai pirmajam vārdam, arī teikuma vidū.

Īss paskaidrojums iekavās sākas ar mazo burtu: “Uzaicinājuma kods (obligāts)”, “Lietotājvārds (neobligāts)”. Teksts, ko veidne raksta tikai ar lielajiem burtiem, tulkojumā arī ir ar lielajiem burtiem: “DOMĒNA NOSAUKUMS”. Īpašvārdi saglabā savus lielos burtus: Air, App Store, Google Play, Microsoft Store, Enter. Lietotāja vietniekvārdi teikuma vidū ir ar mazo burtu, kā aprakstīts sadaļā “Uzruna”.

## Pieturzīmes

Pēdiņas ir “…”, abas augšā, kā Android latviešu valodā. Atverošā ir U+201C, aizverošā U+201D. Angļu "..." un “...” tulkojumā kļūst par “...”. Izņēmums ir `deleteAccountScreen_confirmationInputLabel`. Tur vārds 'delete' paliek netulkots taisnos apostrofos, jo lietotne salīdzina tieši šo vārdu: “Lai apstiprinātu, ierakstiet 'delete'.”

Pogas, cilnes vai opcijas nosaukums teikumā stāv pēdiņās, arī ja veidnē pēdiņu nav. Locījumu uzņemas aprakstošais lietvārds pirms tā: `pieskarieties pogai “Saistīt ierīci”`, `noklikšķiniet uz pogas “Sūtīt”`, `izvēlieties opciju “Skenēt kvadrātkodu”`. Android lieto aprakstošo lietvārdu bez pēdiņām, Air pievieno pēdiņas.

Izvēlnes ceļš saglabā veidnes atdalītāju, piemēram, “>” vai bultiņu. Tas stāv bez pēdiņām aiz vārda “sadaļa”: `Atveriet lietotni Air vecajā ierīcē, pārejiet uz sadaļu Jūs > Ierīces un pēc tam pieskarieties pogai “Saistīt ierīci”.`

Komatus liek pēc latviešu gramatikas, arī ja angļu teikumā komata nav. Komats stāv pirms palīgteikuma ar “ka”, “lai”, “kas”, “kurš”, “ja”, “kad”, “kamēr” un “tiklīdz”. Ar komatiem atdala arī divdabja teicienu ar “-ot” un iespraudumus “lūdzu” un “iespējams”: “Pārbaudiet URL, lai pārliecinātos, ka vēlaties to atvērt:”, “{displayName} jums nosūtīja kontaktpieprasījumu, izmantojot jūsu lietotājvārdu {username}.”

Angļu domuzīmi teikuma vidū aizstāj ar komatu vai iekavām. Pirms pieturzīmēm atstarpi neliek.

Teksts beidzas ar to pašu zīmi, ar ko oriģināls: punktu, jautājuma zīmi, izsaukuma zīmi vai kolu. Ja oriģinālā zīmes nav, tās nav arī tulkojumā. Microsoft vadlīnijas kļūdu tekstiem vienmēr pievieno punktu, bet Air pārbaude prasa oriģināla zīmi. Daudzpunkte atkārto veidnes rakstību. Ja veidnē ir trīs punkti “...”, tie ir arī tulkojumā. Ja veidnē ir viena zīme “…”, tā ir arī tulkojumā.

## Skaitļi un mērvienības

Starp skaitli un mērvienību ir atstarpe: “5 MB”. Baitu mērvienības ir B, kB, MB, GB, TB, PB, EB, ZB un YB, ar mazo “k”. Decimālatdalītājs ir komats, to formatē lietotne.

Minūšu laikspiedols ir “{count} min” bez punkta, kā Android raksta “%d min”.

Pulksteņa laiku ievada “plkst.”: “Saistīta {date} plkst. {time}”, “Nosūtīts {date} plkst. {time}”.

Veidnes cipari tulkojumā paliek cipari: “Vismaz 5 rakstzīmes.” Microsoft skaitļus līdz deviņiem tekstā raksta vārdiem, Air ne.

## Daudzskaitlis

Latviešu valoda lieto CLDR kategorijas `zero`, `one` un `other`. Veseliem skaitļiem tās nozīmē:

- `zero` aptver 0, visus skaitļus, kas beidzas ar 0, un skaitļus, kuru pēdējie divi cipari ir no 11 līdz 19: 0, 10, 11, 15, 19, 20, 30, 100, 111.
- `one` aptver skaitļus, kas beidzas ar 1, izņemot tos, kas beidzas ar 11: 1, 21, 31, 101.
- `other` aptver pārējos: no 2 līdz 9, no 22 līdz 29, 102 un arī daļskaitļus.

Lamatas: `zero` nav tikai nulle. Zars `zero {Nav saistītu ierīču.}` rādītu šo tekstu arī tad, ja saistīto ierīču skaits ir 10 vai 15. Tāpēc `zero` zarā vienmēr ir skaitlis. Arī `one` zarā vienmēr ir skaitlis, jo tas aptver 21 un 31.

Latviešu tulkojumā nelieto zarus `=0` un `=1`. `flutter gen-l10n` zaru `=0` pārvērš par kategoriju `zero` un zaru `=1` par kategoriju `one`. Tāpēc `=0` teksts parādītos arī pie 10, 20 un 30, bet `=1` teksts arī pie 21 un 31. Turklāt `=0` un `zero` vienā tekstā nevar pastāvēt kopā, jo vēlākais zars klusējot aizstāj iepriekšējo. Ja veidnē ir `=0` vai `=1`, šo formulējumu pārvērš par `zero` vai `one` zaru ar skaitli. Angļu “No devices linked.” kļūst par “{count} saistītu ierīču.”, kas der gan 0, gan 10. Zars `=2` ir drošs, jo latviešu valodā nav kategorijas `two`.

Gramatika:

- `one`: lietvārds vienskaitlī: “21 cilvēks”, “pēc 21 minūtes”.
- `other`: lietvārds daudzskaitlī teikumam vajadzīgajā locījumā: “5 cilvēki”, “pēc 5 minūtēm”.
- `zero`: nominatīva un akuzatīva vietā lietvārds ir daudzskaitļa ģenitīvā, kā pēc nelokāmajiem skaitļa vārdiem “desmit”, “vienpadsmit” un “divdesmit”: “10 cilvēku”, “Neizdevās kopīgot 20 vienumu.” Tā raksta arī Android: “# failu”, “# minūšu”. Pēc prievārda `zero` ir tāds pats kā `other`, jo prievārdi daudzskaitlī prasa datīvu: “pēc 10 minūtēm”.

Ja skaitlis stāv kopā ar lietvārdu, rakstiet visus trīs zarus `zero`, `one` un `other`, arī ja divi no tiem sakrīt. Zars `other` ir obligāts, bez tā pārbaude neiziet.

Piemēri no `app_en.arb`:

Saistīto ierīču skaits, `linkedDevicesScreen_deviceCount`. Veidnes `=0` zars šeit kļūst par `zero` zaru ar skaitli. Skaitļi 0, 10, 11 un 20 dod “saistītu ierīču”, 1 un 21 dod “saistīta ierīce”, 3 dod “saistītas ierīces”. Tāpat `licensesScreen_packageCount` saņem `zero {{count} pakotņu}`:

```
{count, plural, zero {{count} saistītu ierīču.} one {{count} saistīta ierīce.} other {{count} saistītas ierīces.}}
```

Dalībnieku skaits, `groupDetails_memberCount`. Skaitlis 10 dod “10 cilvēku”, 21 dod “21 cilvēks”, 22 dod “22 cilvēki”:

```
{count, plural, zero {{count} cilvēku} one {{count} cilvēks} other {{count} cilvēki}}
```

Atpakaļskaitīšana minūtēs, `contactRequest_expiresInMinutes`. Šeit `zero` un `other` sakrīt, jo “pēc” daudzskaitlī prasa datīvu. Tas pats attiecas uz dienām un stundām: skaitļi 10, 20 un 30 ir `zero`, skaitlis 21 ir `one`:

```
{count, plural, zero {Beidzas pēc {count} minūtēm} one {Beidzas pēc {count} minūtes} other {Beidzas pēc {count} minūtēm}}
```

Ierīču ierobežojums, `linkingDevicesScreen_error_deviceLimit`. Serveris var noteikt ierobežojumu 10, un tad tiek lietots `zero` zars:

```
{maxDevices, plural, zero {Varat saistīt ne vairāk kā {maxDevices} ierīču. Atsaistiet kādu ierīci un pēc tam mēģiniet vēlreiz.} one {Varat saistīt ne vairāk kā {maxDevices} ierīci. Atsaistiet kādu ierīci un pēc tam mēģiniet vēlreiz.} other {Varat saistīt ne vairāk kā {maxDevices} ierīces. Atsaistiet kādu ierīci un pēc tam mēģiniet vēlreiz.}}
```

Ja tekstā ir divi skaitļi vai ja teikums neļauj skaitlim saskaņoties ar lietvārdu, lietvārdu liek pirms kola. Tad visas formas ir vienādas, un pietiek ar vienu `other` zaru: `{maxDevices, plural, other {Saistītās ierīces: {count} no {maxDevices}.}}`. Tas pats paņēmiens der tekstiem ar skaitli bez daudzskaitļa sintakses: “Rakstzīmes: {characters}/{remaining}”, “Pārāk daudz failu. Maksimālais failu skaits vienā reizē: {max}.”

`shareScreen_recipients` aptver tikai 1, 2 un 3 sarunas. Veidnes `=1` tur kļūst par `one`, `=2` paliek. Šajā tekstā `one` zarā skaitļa nav, jo vairāk par trim sarunām tas nekad nerāda, un `zero` nav vajadzīgs:

```
{count, plural, one {Kam: {first}} =2 {Kam: {first} un {second}} other {Kam: {first}, {second} un {third}}}
```

## Air

“Air” netulko un nelocī. Galotnes nepievieno, tātad nav “Aira”, “Airam” vai “Airā”. Ja vajadzīgs locījums, to uzņemas vispārīgais lietvārds “lietotne”: “lietotnē Air”, “lietotnei Air”, “lietotni Air”, “lietotnes Air versija”. Kā teikuma priekšmets nominatīvā Air var stāvēt viens: “Air nekad neredz sarunu saturu.” Tad izteicējs ir darbības vārds, nevis divdabis, jo divdabim vajadzīga dzimte.

Pirms lietvārda Air darbojas kā apzīmētājs: “Air konts”, “Air kontaktpersona”, “Air konti”. Ja Air nozīmē komandu, vispārīgais lietvārds ir “komanda”: “Sazināties ar Air komandu”, “Kopīgot žurnālus (tas palīdz Air komandai labot kļūdas)”.

“on Air” ir “lietotnē Air”, “Join Air” ir “Pievienoties lietotnei Air”, “Update Air” ir “Atjaunināt lietotni Air”, “Share to Air” ir “Kopīgot lietotnē Air”, bet “Contact Air” ir “Sazināties ar Air komandu”.

Air neliek pēdiņās, tāpat kā Android neliek pēdiņās lietotnes nosaukumu teicienā “Atvērt lietotni Ziņojumi”. Microsoft vārda “app” vietā lieto “programma”. Air seko Android un lieto “lietotne”.

## Pamattermini

| Termins | Nozīme | Konteksts |
|---------|--------|-----------|
| **Air** | Lietotnes nosaukums | Netulko un nelocī. Locījumu uzņemas “lietotne”: “lietotnē Air” |
| **Konts** | Lietotāja konts lietotnē Air | “Air konts” |
| **Lietotājvārds** | Unikāls nosaukums, ko kopīgo, lai citi varētu sazināties | Tikai kontakta izveidei. Daudzskaitlis “lietotājvārdi”. Nav “lietotāja vārds”, jo tas nozīmē personas vārdu |
| **Parādāmais vārds** | Vārds, ko citi redz sarunās | Angl. “display name”. Atšķiras no lietotājvārda. Nav “segvārds” vai “profila vārds” |
| **Saruna** | Divu vai vairāku cilvēku sarakste | Angl. “chat”, kā Android “Sarunas” un “Grupas saruna”. Daudzskaitlis “sarunas”. Darbības vārds “tērzēt”: “Tērzēsim lietotnē Air”. Nav “tērzēšana” vai “čats” |
| **Kontaktpersona** | Cits lietotājs, kuram varat rakstīt | Angl. “contact”, kā Android. “Air kontaktpersona”. Nav “kontakts” |
| **Dalībnieks** | Grupas sarunas dalībnieks | Grupās, par jebkuru personu. Nelieto par lietotāju |
| **Persona**, **cilvēki** | Angl. “person, people” | Vienskaitlī “šī persona”, arī “they” un “them” vietā. Daudzskaitlī un skaitot “cilvēki”: “Pievienot cilvēkus”, “{count} cilvēki” |
| **Lietotājs** | Ikviens, kas lieto lietotni Air | Noklusējuma vispārīgais lietvārds pirms viettura |
| **Lietotne** | Angl. “app” | Kā Android. Nav “programma” vai “aplikācija” |

## Ziņojumi

| Termins | Nozīme | Konteksts |
|---------|--------|-----------|
| **Ziņojums** | Sarunā nosūtīts teksts, attēls vai fails | Kā Android un Microsoft. Nav “ziņa” |
| **Dzēst man**, **Dzēst visiem** | Ziņojuma dzēšana tikai savās ierīcēs vai visiem sarunas dalībniekiem | |
| **Kam:** | Sarunas, uz kurām nosūta kopīgoto saturu | Angl. “To:” |
| **Melnraksts** | Uzrakstīts, bet nenosūtīts ziņojums | Sarunu sarakstā |
| **Pielikums** | Ar ziņojumu nosūtīts fails vai attēls | |
| **Rakstīt** | Jauna ziņojuma rakstīšana | Angl. “compose” un darbības vārds “message”: “Rakstīt e-pastu” |
| **Rediģēt** | Jau nosūtīta ziņojuma maiņa | Atzīme uz ziņojuma “Rediģēts”. Angl. “change” ir “mainīt”: “Mainīt grupas nosaukumu”. Pabeigtai darbībai pagātnē “nomainīja”. Angl. “rename” ir “pārdēvēt” |
| **Atbildēt** | Atbilde uz konkrētu ziņojumu | |
| **Reaģēt** | Emocijzīmes pievienošana ziņojumam | Pagātnē “reaģēja ar {emoji}”. Lietvārds “reakcija” |
| **Emocijzīme** | Attēlzīme | Kā Android. Nav “emodži” |
| **Grupa** | Saruna ar vairākiem dalībniekiem | Pati saruna ir “grupas saruna” |

## Darbības un saskarne

| Termins | Nozīme | Konteksts |
|---------|--------|-----------|
| **Kontaktpieprasījums** | Pieprasījums, ko nosūta, izmantojot lietotājvārdu vai grupu | Angl. “contact request”. Ja konteksts ir skaidrs, īsāk “pieprasījums”: “Atsaukt pieprasījumu” |
| **Sazināties** | Angl. “connect” par cilvēkiem | “ar ikvienu, ar ko vēlaties sazināties”. Nekad “savienot” vai “saistīt” |
| **Pievienot** | Kāda pievienošana grupai vai kontaktpersonām | |
| **Noņemt** | Angl. “remove” | Personas noņemšana no grupas, arī lietotājvārda, reakcijas un izmantoto kodu noņemšana |
| **Dzēst** | Angl. “delete” | Satura neatgriezeniska dzēšana: ziņojums, saruna, kontaktpersona, konts. Pabeigtai darbībai pagātnē “izdzēsa”. Nekad nav “remove” tulkojums |
| **Pamest** | Lietotājs pats iziet no grupas | “Pamest grupu”. Atšķiras no noņemšanas, kas attiecas uz citu personu |
| **Bloķēt** | Ziņojumu saņemšanas pārtraukšana no kādas personas | |
| **Atbloķēt** | Bloķēšanas atcelšana | Tas pats vārds pogās un dialoglodziņu tekstā |
| **Izslēgt skaņu** | Sarunas paziņojumu skaņas izslēgšana | Kā Android. “Vai izslēgt sarunas skaņu?” |
| **Ieslēgt skaņu** | Skaņas izslēgšanas atcelšana | Vienmēr šis izteiciens |
| **Saistīt** | Citai ierīcei piekļuves piešķiršana kontam | Tikai par ierīcēm. “Saistītās ierīces”, “saistīšana”, “Saistīt ar esošu kontu”. Android “Pievienotās ierīces” ir Bluetooth ierīces, tāpēc “pievienot” par ierīcēm nelieto. Arī angļu “add a device” ir “saistīt ierīci”: “iespēja saistīt un atsaistīt ierīces” |
| **Atsaistīt** | Piekļuves atņemšana saistītai ierīcei | Lietvārds “atsaistīšana”. Arī angļu “remove a device” ir “atsaistīt ierīci” |
| **Izveidot savienojumu** | Angl. “connect” ar tīklu vai serveri | “Notiek savienojuma izveide...”, “Pārbaudiet tīkla savienojumu” |
| **Pieņemt** | Kontaktpieprasījuma pieņemšana | |
| **Noraidīt** | Kontaktpieprasījuma noraidīšana | Sūtītājs par to netiek informēts |
| **Atsaukt** | Nosūtīta kontaktpieprasījuma atsaukšana | “Atsaukt pieprasījumu”, “Vai atsaukt kontaktpieprasījumu?” |
| **Ziņot par surogātpastu** | Ziņošana, ka kāds sūta nevēlamus ziņojumus | Moderācija. Apstiprinājums “Par surogātpastu ziņots” |
| **Pieskarties** | Angl. “tap” | Tālruņi un planšetdatori: “Pieskarieties, lai kopētu”. Paliek arī tekstā par citu ierīci |
| **Noklikšķināt** | Angl. “click” | Datorā, `_desktop` atslēgās: “Noklikšķiniet, lai kopētu”, `noklikšķiniet uz pogas “Sūtīt”` |
| **Saite** | Angl. “link” uz tīmekļa adresi | “Vai atvērt saiti?” Nejaukt ar “saistīt”, kas attiecas uz ierīcēm |
| **Poga** | Angl. “button” | Aprakstošais lietvārds pirms pogas nosaukuma: `pieskarieties pogai “Sūtīt”` |

## Faili un dati

| Termins | Nozīme | Konteksts |
|---------|--------|-----------|
| **Baitu mērvienības** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Atstarpe starp skaitli un mērvienību |
| **Augšupielādēt** | Faila nosūtīšana uz serveri | Angl. “upload”. Lietvārds “augšupielāde” |
| **Attēli** | Attēla atlasīšana no galerijas | “Kamera” jauna fotoattēla uzņemšanai, “Citi faili” citiem failiem |
| **Starpliktuve** | Angl. “clipboard” | “Nokopēts starpliktuvē” |

## Statuss un laiks

| Termins | Nozīme | Konteksts |
|---------|--------|-----------|
| **Tagad** | Šis brīdis | Ļoti jauna ziņojuma laikspiedols |
| **{count} min** | Pirms dažām minūtēm | Īsi, bez punkta |
| **Šodien**, **Vakar** | Šī un iepriekšējā diena | Datuma atdalītāji ziņojumu sarakstā |
| **Tiek sūtīts** | Ziņojums ir ceļā uz serveri | Ziņojuma statuss. Statusi saskaņojas ar vārdu “ziņojums” |
| **Neizdevās nosūtīt** | Ziņojumu neizdevās nosūtīt | Ziņojuma statuss |
| **Nosūtīts** | Ziņojums sasniedza serveri | Ziņojuma statuss |
| **Piegādāts** | Ziņojums sasniedza saņēmēja ierīci | Ziņojuma statuss |
| **Izlasīts** | Saņēmējs izlasīja ziņojumu | Ziņojuma statuss |
| **Rediģēts** | Ziņojums mainīts pēc nosūtīšanas | Atzīme blakus ziņojumam |
| **Lasīšanas apstiprinājumi** | Iestatījums, kas nosaka, vai lasīšanas statuss tiek kopīgots | |
| **Beidzas** | Kontaktpieprasījuma derīguma termiņa beigas | “Beidzas pēc {count} dienām”, “Beidzas pēc nepilnas minūtes”, “Kontaktpieprasījuma derīguma termiņš beidzās.” |

## Iestatījumi un palīdzība

| Termins | Nozīme | Konteksts |
|---------|--------|-----------|
| **Profils un iestatījumi** | Iestatījumu ekrāns | |
| **Sistēmas iestatījumi** | Tālruņa vai planšetdatora iestatījumi | Kā Android. Atšķiras no lietotnes iestatījumiem |
| **Jūs** | Angl. cilne “You” | Arī dalībnieku sarakstā, sarunu sarakstā un pie reakcijām |
| **Piezīmes sev** | Saruna piezīmēm starp savām ierīcēm | Angl. “Notes to self” |
| **Drošības kods** | Kods, ko divas kontaktpersonas salīdzina, lai pārliecinātos, ka neviens nenoklausās sarunu | |
| **Verificēt** | Kontaktpersonas atzīmēšana pēc drošības koda salīdzināšanas | Kā Android. “Atzīmēt kā verificētu”, statuss “Verificēts” |
| **Pilnīga šifrēšana** | Angl. “end-to-end encryption” | Īpašības vārds “pilnīgi šifrēts”: “Ziņojumi ir pilnīgi šifrēti visās ierīcēs.” |
| **Uzaicinājuma kods** | Kods, kas vajadzīgs, lai pievienotos lietotnei Air | Vienmēr “uzaicinājuma kods” |
| **Ierīces** | Angl. rinda “Devices” | |
| **Saistītās ierīces** | Pārējās ierīces, kurās izmanto to pašu kontu | Pašreizējā ierīce ir “Šī ierīce” |
| **Kvadrātkods** | Angl. “QR code” | Kā Android. “Skenēt kvadrātkodu” |
| **Ciparu kods** | Kods no cipariem ierīces saistīšanai | Angl. “numeric code”. “Ievadīt ciparu kodu” |
| **Serveris** | Dators, kurā atrodas konts | Izvēlas reģistrācijā un saistīšanā |
| **Paziņojumi** | Angl. “notifications” | Angl. “push notifications” ir “informatīvie paziņojumi” |
| **Žurnāli** | Diagnostikas žurnāli | Angl. “logs” |
| **Palīdzība** | Palīdzība un atbalsts | |
| **Sazināties ar Air komandu** | Saziņa ar atbalsta komandu | Angl. “Contact Air” |
| **Licences** | Atvērtā pirmkoda komponentu juridiskā informācija | |
| **Versijas informācija** | Lietotnes versijas tehniskā informācija | |
| **Labi** | Angl. poga “Okay” | Kā Android |

## Tulkotājam

- **Air** netulko un nelocī. Locījumu uzņemas “lietotne”: “lietotnē Air”
- **Lietotājvārds** palīdz atrast cilvēkus, **parādāmais vārds** palīdz tos atpazīt sarunās
- **Noņemt** un **dzēst** seko angļu darbības vārdam. “Remove” vienmēr ir “noņemt”, “delete” vienmēr ir “dzēst”
- **Sazināties** un **kontaktpieprasījums** attiecas uz cilvēkiem, **saistīt** attiecas uz ierīcēm, **izveidot savienojumu** attiecas uz tīklu un serveri. Šos jēdzienus nejauc
- **Bloķēt** un **atbloķēt** ir vienādi visos tekstos, arī dialoglodziņos
- `zero` nav tikai nulle. Tas aptver arī skaitļus no 10 līdz 20, 30, 40 un tā tālāk. `zero` zarā vienmēr ir skaitlis, un nominatīva vai akuzatīva vietā lietvārds ir ģenitīvā: “10 cilvēku”
- Latviešu tulkojumā nav `=0` un `=1` zaru, jo `gen-l10n` tos pārvērš par kategorijām `zero` un `one`, kas aptver arī 10, 20, 21 un 31
- Pagātne vienmēr ir vienkāršā: “pieņēma”, “nosūtījāt”. Nav “ir pieņēmis” vai “esat nosūtījis”
- Locījumu uzņemas vispārīgais lietvārds pirms viettura: “lietotājam {displayName}”
- Ja angļu teksts ir mainījies, tulkojiet to no jauna, nevis labojiet veco tulkojumu
