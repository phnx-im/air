# Fjalorth i lokalizimit (shqip)

Ky fjalorth përcakton termat bazë të ndërfaqes së aplikacionit Air, që përkthimet të mbeten të njëtrajtshme.

Shablloni `app_en.arb` përcakton se çfarë thotë çdo tekst. Fjalorthi përcakton me cilët terma e thotë. Nëse shablloni dhe fjalorthi nuk përputhen, njoftoni mospërputhjen dhe mos zgjidhni vetë njërin prej tyre.

## Varianti

Air përdor shqipen standarde sipas “Drejtshkrimi i gjuhës shqipe” dhe “Fjalori drejtshkrimor i gjuhës shqipe”. Të njëjtët skedarë vlejnë për Shqipërinë, Kosovën dhe për të gjithë folësit e shqipes. Kodi i përkthimit është `sq` dhe zgjedhësi i gjuhës shfaq “Shqip”.

Shmangni format dialektore dhe krahinore. Shkruani gjithmonë ë dhe ç, jo e dhe c.

Disa përkthime formale të aplikacioneve me burim të hapur përdorin fjalë të veçanta, si “fjalosje”, “kartelë”, “figurë”, “Pasuesi” ose “s’u … dot”. Air nuk i përdor. Prej tyre merr vetëm mënyrën e drejtimit me “ju”.

Një variant gjuhësor merr skedarët e vet, skedarin e vet ARB dhe fjalorthin e vet. Nuk përzihet me gjuhën bazë.

## Drejtimi ndaj përdoruesit

Air i drejtohet përdoruesit me “ju” në të gjitha tekstet. Android dhe Microsoft në shqip përdorin “ti”. Prej tyre Air merr terminologjinë, jo mënyrën e drejtimit. Drejtimi nuk ndryshon nga një tekst te tjetri.

Përemrat për përdoruesin shkruhen me shkronjë të vogël në mes të fjalisë: ju, juaj, tuaj, tuaja. Lëreni jashtë përemrin vetor kur forma e foljes e tregon vetën: “Provoni sërish.”, jo “Ju provoni sërish.”. Përdoreni përemrin pronor vetëm kur nevojitet: “Hapni aplikacionin Air në pajisjen e vjetër”, jo “në pajisjen tuaj të vjetër”.

Forma varet nga lloji i tekstit:

- Butonat, elementet e menysë, çelësat dhe kutitë e zgjedhjes që emërtojnë një veprim janë në urdhëroren e vetës së dytë njëjës, si në Android: “Anulo”, “Fshi”, “Hiq”, “Provo sërish”, “Dërgo me Enter”.
- Folja e butonit nuk merr trajtën e shkurtër të përemrit: “Fshi”, jo “Fshije”, dhe “Anulo”, jo “Anuloje”. Kjo formë mbetet edhe kur butoni e emërton kundrinën: “Fshi mesazhin”, “Hiq anëtarin”. Kështu shkruajnë Android dhe Microsoft. Disa përkthime formale shkruajnë “Fshije”, por Air nuk i ndjek.
- Titulli i dialogut ose i panelit që emërton një veprim dhe nuk është pyetje merr urdhëroren e butonit, si në Android (“Shto llogari”). Titulli dhe butoni janë të dy “Hiq anëtarin”.
- Titulli i dialogut të konfirmimit në formë pyetjeje fillon me “Të” dhe e ka foljen në formë joveprore, si në Android: “Të fshihet mesazhi?”, “Të hiqet emri i përdoruesit?”, “Të bllokohet {displayName}?”.
- Udhëzimet, sugjerimet në fusha, përshkrimet, mesazhet e gabimit, titujt e hapave të regjistrimit dhe të gjitha tekstet e tjera janë me “ju”, pra në urdhëroren e vetës së dytë shumës: “Provoni sërish.”, “Futni kodin e ftesës”, “Krijoni profilin tuaj”, “Shtoni një emër...”. Përjashtim është fusha e kërkimit, që emërton veprimin si buton, si në Android: “Kërko”, “Kërko paketa”, “Kërko emoji”.
- Etiketat, titujt e seksioneve dhe titujt që janë emra e kanë emrin në trajtën e shquar, si në Android dhe te Microsoft: “Llogaria”, “Ndihma”, “Pajisjet e lidhura”, “Kodi i sigurisë”.

Butonat e zakonshëm janë “Anulo”, “Në rregull”, “Ruaj”, “Mbyll”, “Dërgo”, “Kopjo”, “Ndaj”, “Konfirmo”, “Krijo”, “Shto”, “Para”, “U krye”, “Hap”, “Kontrollo”, “Ringarko” dhe “Përditëso”. “Para” për “Next” dhe “U krye” për “Done” janë si në Android.

Formulimet e qëndrueshme:

- “Are you sure you want to …” është “Doni vërtet të …?”. Kur ka kundrinë të shquar, “të” bashkohet me trajtën e shkurtër: “Doni vërtet ta mbyllni?”, “Doni vërtet ta hiqni përdoruesin {displayName} nga grupi?”. Jo “Jeni i sigurt …?”.
- “Failed to …” dhe “Couldn't …” janë “… nuk u …”. Kryefjala është sendi, folja është në kohën e kryer të thjeshtë në formë joveprore: “Mesazhi nuk u dërgua. Provoni sërish.”, “Profili nuk u përditësua”, “Pajisja {deviceName} nuk u riemërtua.”. Jo “Dështoi të …” dhe jo “S’u … dot”.
- Titulli me emër veprimi, si “Linking failed”, është “… dështoi”: “Lidhja e pajisjes dështoi”, “Riemërtimi dështoi.”. Gjendja “Failed to send” është “Nuk u dërgua”.
- “Something went wrong” është “Ndodhi një gabim”, si në Android.
- “Try again” në buton është “Provo sërish”, në udhëzim “Provoni sërish.”.
- “…, then try again” është “…, pastaj provoni sërish.”, “… and try again” është “… dhe provoni sërish.”.
- “at least” është “të paktën”, “at most” është “jo më shumë se”. Jo “të shumtën”.
- “actual” nuk është “aktual”, që do të thotë “current”. Emërtoni sendin: “madhësia e bashkëngjitjes”.
- “If turned on, …” është “Nëse aktivizohet, …”.
- “… is not available” është “… nuk ofrohet.”, si në Android. “… is no longer available” është “… nuk ofrohet më.”.
- “Copied to clipboard” është “U kopjua në kujtesën e fragmenteve”.
- “Learn more.” është “Mësoni më shumë.”.
- “Tap to …” është “Trokitni për të …”: “Trokitni për të kopjuar”. Në kompjuter: “Klikoni për të kopjuar”.
- “To …, …” është “Për të …, …”: “Për të lidhur këtë pajisje, ringarkoni kodet dhe provoni sërish.”.
- Veprimi në vazhdim është “Po” me foljen në formë joveprore, si në Android: “Po dërgohet…”, “Po vendoset lidhja...”, “Po ngarkohet {current} nga {total}…”. Jo “Duke dërguar…”.
- “(required)” është “(i detyrueshëm)” dhe “(optional)” është “(opsional)”. Mbiemri përshtatet me emrin e fushës: “Emri i shfaqur (i detyrueshëm)”, “Emri i përdoruesit (opsional)”.
- Shkruani “nuk” të plotë, pa shkurtimin “s’”. Trajtat “t'i”, “t'ju” dhe “t'u” janë drejtshkrimore dhe mbeten.
- Nëse teksti anglisht nuk ka “please”, përkthimi nuk shton “ju lutemi”. Kur e ka, mund ta lini jashtë, sepse drejtimi me “ju” është tashmë i sjellshëm.

Teksti që përdoruesi u dërgon miqve (ftesa e kopjuar në kujtesën e fragmenteve) nuk i drejtohet askujt, as me “ju”, as me “ti”. Përdor vetën e parë shumës ose një ndërtim të pavetor: “Le të bisedojmë në aplikacionin Air: https://air.ms/download. Kodi i ftesës: {code}.” dhe “Për t'u bashkuar, mjafton një nga këto kode ftese:”.

## Gjinia

Aplikacioni nuk e di gjininë e përdoruesit, as të personave që emrat e tyre dalin në vendmbajtës. Në shqip gjininë e shfaqin mbiemrat me nyje, përemrat e vetës së tretë dhe disa emra. Kohët e foljes nuk e shfaqin. Prandaj:

- Për një person tjetër përdorni kohën e kryer të thjeshtë, që nuk ka gjini: “{user1} shtoi përdoruesin {user2}”, “{displayName} e pranoi kërkesën tuaj për kontakt.”, “{senderName} e fshiu këtë mesazh.”. Nuk nevojitet asnjë formë me vijë të pjerrët.
- Edhe forma joveprore në kohën e kryer të thjeshtë nuk ka gjini: “{user1} u shtua në bisedë”, “{user1} u hoq nga biseda”.
- Për veprimet e kaluara të përdoruesit përdorni kohën e kryer të thjeshtë ose të kryerën, në vetën e dytë shumës. Asnjëra nuk ka gjini: “E fshitë këtë mesazh.”, “I dërguat përdoruesit {displayName} një kërkesë për kontakt.”, “Keni arritur kufirin e sotëm të kërkesave për kontakt.”. As e ardhmja nuk ka gjini: “Nuk do të merrni mesazhe”.
- Asnjë mbiemër ose pjesore me nyje për përdoruesin. Me “ju” mbiemri del në njëjës dhe e shfaq gjininë (“Jeni i sigurt”, “Jeni e sigurt”). Prandaj: “Doni vërtet ta mbyllni?”, jo “Jeni i sigurt?”. Pjesorja pa nyje në kohët e përbëra nuk ka gjini dhe lejohet: “Keni arritur”, “jeni identifikuar”.
- Asnjë emër me gjini për përdoruesin: “Nuk merrni më pjesë në këtë bisedë.”, jo “Nuk jeni më anëtar i kësaj bisede.”.
- Mbiemri ose pjesorja për një person të emërtuar përshtatet me emrin e përgjithshëm para emrit të personit: “E shënuat përdoruesin {displayName} si të verifikuar.”. Gjendja pa emër është pjesore pa nyje, që nuk ka gjini: “Verifikuar”, “Pa verifikuar”, “Bllokuar”.
- Përemrat “ai”, “ajo”, “atë”, “asaj”, “i tij” dhe “i saj” e shfaqin gjininë. Trajtat e shkurtra “e”, “i”, “ia” dhe “ta” nuk e shfaqin dhe përdoren lirisht: “derisa ta zhbllokoni”, “Mund ta zhbllokoni në çdo kohë.”.
- Anglishtja “they” dhe “them” për një person është “ky person”. Përemrat e mëtejshëm përshtaten me emrin “person”: “Ky person nuk do ta shohë që e bllokuat.”, “Për të biseduar me këtë person, dërgoni një kërkesë për kontakt.”. Anglishtja “their picture” është vetëm “fotografinë”: “Trokitni për të parë fotografinë”.
- Për disa persona të panjohur përdoret shumësi mashkullor, si te Microsoft: “të tjerët”, “Shiko të gjithë”.
- Rregulli vlen vetëm për njerëzit. Për sendet përemrat përdoren normalisht: “Trokitni te një pajisje për të redaktuar emrin e saj.”.

## Lakimi dhe vendmbajtësit

Aplikacioni nuk i lakon emrat në vendmbajtës dhe nuk u shton nyje të shquar. Kjo vlen për emrat e shfaqur, emrat e grupeve dhe të bisedave, emrat e pajisjeve dhe emrat e përdoruesit. Prandaj:

- Si kryefjalë, emri qëndron vetëm dhe pa shtesa: “{displayName} ju dërgoi një kërkesë për kontakt përmes emrit tuaj të përdoruesit {username}.”, “Të bllokohet {displayName}?”.
- Kur emri duhet të ishte në një rasë tjetër, rasën dhe nyjen i merr një emër i përgjithshëm para vendmbajtësit. Emri i personit mbetet i pandryshuar: “përdoruesin {displayName}”, “nga përdoruesi {displayName}”, “në grupin {groupName}”, “përmes grupit tuaj {groupName}”, “pajisjen {deviceName}”, “te emri i përdoruesit {username}”.
- Emri i përgjithshëm është zakonisht “përdorues”. Kur anglishtja thotë “contact”, është “kontakt”: “Doni vërtet ta fshini kontaktin tuaj të Air {displayName}?”. Para emrit të grupit qëndron “grup”, para emrit të bisedës “bisedë”, para emrit të pajisjes “pajisje” dhe para emrit të përdoruesit “emër përdoruesi”. Anglishtja “group chat” është “bisedë në grup”: “përmes bisedës në grupin {groupName}”.

| Emri i përgjithshëm | Emërore | Kallëzore | Gjinore, dhanore, rrjedhore |
|---------------------|---------|-----------|-----------------------------|
| përdorues | përdoruesi {displayName} | përdoruesin {displayName} | përdoruesit {displayName} |
| kontakt | kontakti {displayName} | kontaktin {displayName} | kontaktit {displayName} |
| grup | grupi {groupName} | grupin {groupName} | grupit {groupName} |
| bisedë | biseda {chatTitle} | bisedën {chatTitle} | bisedës {chatTitle} |
| pajisje | pajisja {deviceName} | pajisjen {deviceName} | pajisjes {deviceName} |
| emër përdoruesi | emri i përdoruesit {username} | emrin e përdoruesit {username} | emrit të përdoruesit {username} |

- Nyja e përparme (i, e, të, së) përshtatet me emrin e përgjithshëm, kurrë me personin: “emri i përdoruesit {username}”, “përmes emrit tuaj të përdoruesit {username}”.
- Anglishtja “named” është “me emrin”: “Lidhët me llogarinë tuaj një pajisje të re me emrin {device}.”.
- Vendmbajtësit nuk i ngjitet asgjë, as drejtpërdrejt, as pas apostrofit ose vizës. Jo “{displayName}-i”, jo “{displayName}'n”, jo “{groupName}-it”.
- Asnjë parafjalë nuk qëndron drejtpërdrejt para emrit në vendmbajtës. Midis tyre qëndron gjithmonë emri i përgjithshëm. Parafjalët “në”, “me” dhe “për” kërkojnë kallëzoren, “nga” dhe “te” emëroren me nyje, “përmes” rrjedhoren. Emri i palakuar nuk e tregon asnjërën. Për më tepër, “te” dhe “tek” zgjidhen sipas fjalës që vjen pas, ndaj asnjëra nuk qëndron para vendmbajtësit.
- Përjashtim janë numrat, datat dhe orët, emoji-t dhe teksti i mesazhit në thonjëza, që në shkrim nuk marrin mbaresë: “pas {count} ditësh”, “Lidhur më {date} në {time}”, “deri në {max} skedarë”, *{user} reagoi me {emoji} ndaj “{message}”*.
- Kur në fjali ka dy emra grupi, të dy marrin emër të përgjithshëm: “{user} ndryshoi emrin e grupit {old_name} në emrin {new_name}”.
- Një listë emrash nuk mund ta marrë rasën. Vendoseni pas dy pikave: “Grupi juaj {groupName} u krijua, por këta persona nuk u shtuan: {memberNames}.”. Marrësit e ndarjes i paraprin “Për:”: “Për: {first} dhe {second}”.
- Folja “i dërgoj” e kërkon marrësin në dhanore: “I dërguat përdoruesit {displayName} një kërkesë për kontakt.”. Kërkesa drejt një emri përdoruesi merr “te”: “Dërguat një kërkesë për kontakt te emri i përdoruesit {username}.”.
- Vendmbajtësit {termsOfUseLink} dhe {settingsLink} zëvendësohen me tekstin e lidhjes nga çelësi i vet. Ky tekst del fjalë për fjalë në fjali, në rasën që kërkon fjalia. `introScreen_termsLinkText` është “Kushtet e përdorimit” (kallëzore, e njëjtë me emëroren) për fjalinë “Duke krijuar një llogari, pranoni {termsOfUseLink}.”. Përemri “our” mbetet jashtë, si këshillon Microsoft për përemrat pronorë. `invitationCodeScreen_notificationsLinkText` është “trokitni këtu” për fjalinë “Për të lejuar njoftimet push, {settingsLink}.”.

## Shkronjat e mëdha

Vlen drejtshkrimi shqip, jo ai anglisht. Në tituj dhe në butona shkronjë të madhe kanë vetëm fjala e parë dhe emrat e përveçëm, edhe kur shablloni anglisht e shkruan çdo fjalë me shkronjë të madhe: “Kodet e ftesës”, “Kodi i sigurisë”. Ditët, muajt dhe emrat e gjuhëve shkruhen me shkronjë të vogël: “e hënë”, “janar”, “shqip”, “Deri të hënën e ardhshme”. Zgjedhësi i gjuhës shfaq “Shqip”, sepse është fjala e parë e etiketës. Titujt e dokumenteve, si “Kushtet e përdorimit”, kanë shkronjë të madhe vetëm në fjalën e parë.

Teksti i shkurtër në kllapa që nuk është fjali shkruhet me shkronjë të vogël: “Emri i përdoruesit (opsional)”, “Skano kodin QR (nuk ofrohet)”. Teksti që shablloni e shkruan me shkronja të mëdha mbetet i tillë: “EMRI I DOMENIT”. Rreshti që vazhdon një titull fillon me shkronjë të vogël: “te emri i përdoruesit {username}”.

Përemrat ju, juaj dhe tuaj shkruhen me shkronjë të vogël në mes të fjalisë. Skeda “Ju” ka shkronjë të madhe, sepse është fjala e parë e etiketës.

## Pikësimi

Thonjëzat janë “…” (U+201C dhe U+201D), si te Microsoft dhe në përkthimet formale shqip. Thonjëzat brenda thonjëzave janë ‘…’. Android në shqip i shkruan emrat e elementeve në thonjëza të drejta "...", por Air nuk i përdor ato. Thonjëzat anglisht "..." dhe “...” në përkthim bëhen “...”. Përjashtim është `deleteAccountScreen_confirmationInputLabel`, ku fjala 'delete' mbetet e papërkthyer në thonjëza të drejta njëshe, sepse aplikacioni e krahason pikërisht këtë fjalë: “Shkruani 'delete' për ta konfirmuar.”

Apostrofi në “t'i”, “t'ju” dhe “t'u” është apostrofi i drejtë ', si në Android.

Emri i butonit, i skedës ose i opsionit në fjali qëndron në thonjëza, edhe kur shablloni nuk i ka. Në shtegun e menysë çdo element ka thonjëzat e veta dhe ndarësi mbetet si në shabllon, për shembull shenja > ose shigjeta: *Hapni aplikacionin Air në pajisjen e vjetër, shkoni te “Ju” > “Pajisjet”, pastaj trokitni te “Lidh një pajisje”.* Emrat e tasteve shkruhen pa thonjëza, përveç kur i ka shablloni. Shenja e pikësimit pas thonjëzave mbyllëse qëndron jashtë tyre, si te Microsoft.

Presja qëndron pas fjalisë së varur që vjen në krye: “Nëse aktivizohet, …”, “Për të lidhur këtë pajisje, …”. Para “por” qëndron presje. Para “dhe” dhe “ose” në fund të një liste nuk qëndron presje, edhe kur anglishtja e ka: “Përdorni shkronja, numra ose viza.”

Teksti mbaron me të njëjtën shenjë si origjinali: pikë, pikëpyetje, pikëçuditëse ose dy pika. Nëse origjinali nuk ka shenjë në fund, nuk ka as përkthimi, as pikë shkurtimi: “{count} min”. Pikëçuditja mbetet aty ku e ka shablloni.

Tri pikat ndjekin shkrimin e shabllonit. Nëse shablloni ka tri pika të veçanta “...”, i ka edhe përkthimi. Nëse ka shenjën e vetme “…”, e ka edhe përkthimi. Para tri pikave nuk ka hapësirë: “Po dërgohet…”, “Shtoni një emër...”.

Vizën e gjatë anglisht në mes të fjalisë e zëvendësojmë me presje ose me kllapa.

Shkurtimet e huaja marrin një emër të përgjithshëm para tyre, si te Microsoft (“kodi PIN”): “kodi QR”, “adresa URL”, “animacionet GIF”.

## Numrat dhe njësitë

Midis numrit dhe njësisë ka hapësirë: “5 MB”. Njësitë e bajtit janë B, kB, MB, GB, TB, PB, EB, ZB dhe YB, me k të vogël. Presjen dhjetore e formaton aplikacioni.

Vula kohore për minutat është “{count} min”, pa pikë. Data dhe ora lidhen si në Android: “Dërguar më {date} në {time}”.

Shifrat e shabllonit mbeten shifra: “Mund të keni deri në 5 emra përdoruesi.”, “8 orë”.

## Njëjësi dhe shumësi

Shqipja përdor kategoritë CLDR `one` dhe `other`. `one` përfshin vetëm numrin 1. Dega `other` është e detyrueshme, pa të kontrolli nuk kalon. Degën `=0` e formulojmë pa numër, kur lexohet më mirë: “Nuk ka pajisje të lidhura.”. Shqipja nuk ka kategorinë CLDR `zero`, prandaj `=0` është e sigurt.

Pas numrave më të mëdhenj se 1 emri del në shumës të pashquar. Mbiemri, pjesorja dhe folja ndjekin degën. Pas “pas” emri është në rrjedhore:

| Dega | Emërore | Rrjedhore pas “pas” | Me mbiemër | Folja |
|------|---------|---------------------|------------|-------|
| `one` | 1 pajisje, 1 ditë, 1 minutë | pas 1 dite, pas 1 ore, pas 1 minute | 1 pajisje e lidhur | nuk u nda |
| `other` | 5 pajisje, 5 ditë, 5 minuta | pas 5 ditësh, pas 5 orësh, pas 5 minutash | 5 pajisje të lidhura | nuk u ndanë |

Shembuj:

- `linkedDevicesScreen_deviceCount`: `{count, plural, =0 {Nuk ka pajisje të lidhura.} one {{count} pajisje e lidhur.} other {{count} pajisje të lidhura.}}`
- `groupDetails_memberCount`: `{count, plural, one {{count} person} other {{count} persona}}`
- `contactRequest_expiresInDays`: `{count, plural, one {Skadon pas {count} dite} other {Skadon pas {count} ditësh}}`
- `composer_editsLeft`: `{count, plural, one {Mbetet {count} redaktim} other {Mbeten {count} redaktime}}`
- `shareScreen_droppedItems`: `{count, plural, one {{count} element nuk u nda.} other {{count} elemente nuk u ndanë.}}`
- `groupCreationDetails_membersNotAddedOthers`: `{memberNames} dhe {count, plural, one {{count} person tjetër} other {{count} persona të tjerë}}`

Disa emra, si “pajisje”, “ditë” dhe “orë”, kanë të njëjtën formë në njëjës dhe në shumës. Nëse i gjithë teksti është i njëjtë në të dyja format, mjafton dega `other`: `{maxDevices, plural, other {Mund të lidhni deri në {maxDevices} pajisje. Shkëputni një pajisje, pastaj provoni sërish.}}`.

Kur emri do të përshtatej me një numër dhe folja me një tjetër, përdorni dy pikat. `linkedDevicesScreen_deviceCountWithLimit` është “Pajisje të lidhura: {count} nga {maxDevices}.” dhe mjafton një degë `other`.

Degët `=1` dhe `=2` mbeten si në shabllon. `flutter gen-l10n` i kthen në argumentet `one` dhe `two` të intl. Në shqip `one` përfshin vetëm 1 dhe kategoria `two` nuk ekziston, prandaj intl i përdor vetëm për 1 dhe për 2. Degët `=1` dhe `one` nuk shkruhen bashkë, sepse njëra e mbishkruan tjetrën pa paralajmërim.

`shareScreen_recipients`: `{count, plural, =1 {Për: {first}} =2 {Për: {first} dhe {second}} other {Për: {first}, {second} dhe {third}}}`. Te `shareScreen_recipientsMore` numri është gjithmonë 2 ose më shumë dhe mjafton dega `other`: `{rest, plural, other {Për: {first}, {second} dhe {rest} të tjera}}`. “të tjera” përshtatet me “biseda”.

## Air

“Air” nuk përkthehet dhe nuk lakohet. Nuk merr kurrë mbaresë ose nyje, as drejtpërdrejt, as pas vizës ose apostrofit: jo “Air-i”, jo “Air-in”, jo “Air-it”, jo “Airit”, jo “Air'it”. Kur nevojitet rasa ose nyja, e merr një emër i përgjithshëm dhe Air vjen pas tij i pandryshuar.

Për vetë aplikacionin emri i përgjithshëm është “aplikacioni”: “në aplikacionin Air”, “Hapni aplikacionin Air në pajisjen e vjetër.”, “ky version i aplikacionit Air”, “Përditëso aplikacionin Air”.

Për gjërat që i përkasin shërbimit Air, Air vjen pas nyjës së përparme, si në Android (“Llogaria e Google”) dhe te Microsoft (“Fjalëkalimi i Windows”). Nyja përshtatet me emrin e përgjithshëm, kurrë me emrin Air:

| Emri | Emërore | Kallëzore | Gjinore, dhanore, rrjedhore |
|------|---------|-----------|-----------------------------|
| llogari | llogaria e Air | llogarinë e Air | llogarisë së Air |
| kontakt | kontakti i Air | kontaktin e Air | kontaktit të Air |
| ekip | ekipi i Air | ekipin e Air | ekipit të Air |

Pas përemrit pronor dhe pas emrit të pashquar në kallëzore nyja është “të”: “llogarinë tuaj të Air”, “kontaktet tuaja të Air”, “Shto kontakt të Air”. Në emëroren e pashquar: “Kontakt i ri i Air”, “nuk është kontakt i Air”. Shumësi: “Llogaritë e Air nuk kalojnë automatikisht në pajisje të reja.”.

Si kryefjalë në emërore “Air” qëndron vetëm: “Air është në një fazë me qasje të kufizuar.”, “Air nuk mund ta shohë kurrë përmbajtjen e bisedave.”, “Air do të njoftohet …”. Mbiemri me nyje nuk mund të përshtatet me emrin Air, sepse gjinia nuk dihet. Atëherë kryefjala është emri i përgjithshëm: “Aplikacioni Air është i …”, jo “Air është i …”.

Përkthimet e ngulitura: “Air account” është “llogaria e Air”, “Air contact” është “kontakti i Air”, “on Air” është “në aplikacionin Air”, “Join Air” është “Bashkohu me aplikacionin Air”, “Contact Air” është “Kontakto ekipin e Air”, “Update Air” është “Përditëso aplikacionin Air” dhe “Share to Air” është “Ndaj me aplikacionin Air”.

Edhe emrat e dyqaneve marrin emrin e përgjithshëm, si te Microsoft: “Hapni dyqanin App Store dhe përditësoni aplikacionin Air.”. Njësoj “dyqanin Google Play” dhe “dyqanin Microsoft Store”.

## Termat bazë

| Termi | Kuptimi | Konteksti |
|-------|---------|-----------|
| **Air** | Emri i aplikacionit | Nuk përkthehet dhe nuk lakohet. Rasën e merr “aplikacioni”, “llogaria”, “kontakti” ose “ekipi” |
| **Llogari** | Llogaria e përdoruesit në aplikacionin Air | “llogaria e Air”, “Krijo llogari”, “Fshi llogarinë e Air” |
| **Emër përdoruesi** | Emri unik që përdoruesi ua jep të tjerëve, që të hyjnë në kontakt me të | Vetëm për hyrjen në kontakt. Trajta e shquar “emri i përdoruesit”, shumësi “emrat e përdoruesit”, i pashquar “emra përdoruesi”. Si në Android |
| **Emri i shfaqur** | Emri që të tjerët shohin në biseda | Anglisht “display name”. Nuk është emri i përdoruesit. Trajta e pashquar: “Shtoni një emër të shfaqur”. Jo “nofkë”, “pseudonim” ose “emri i profilit” |
| **Bisedë** | Shkëmbimi i mesazheve midis dy ose më shumë personave | Anglisht “chat”. Shumësi “biseda”, folja “bisedoj”, butoni “Bisedo”. Si në Android. Jo “fjalosje” ose “chat” |
| **Kontakt** | Një përdorues tjetër, të cilit mund t'i shkruani | Anglisht “contact”. “kontakti i Air”, “kontaktet tuaja të Air”. Si në Android |
| **Anëtar** | Pjesëmarrës në një bisedë në grup | Në grupe. Vlen edhe për gratë. Jo në fjali për përdoruesin |
| **Person, persona** | Anglisht “person, people” | “Shto persona”, “5 persona”. Edhe për “they” dhe “them” për një person: “ky person” |
| **Përdorues** | Kushdo që përdor aplikacionin Air | Emri i përgjithshëm i zakonshëm para vendmbajtësit. “Përdorues i panjohur” |
| **Aplikacion** | Anglisht “app” | “aplikacioni Air”. Jo “app” |
| **Fotografia e profilit** | Fotografia që të tjerët shohin pranë emrit të shfaqur | Për grupin “fotografia e grupit”. Si në Android |

## Mesazhet

| Termi | Kuptimi | Konteksti |
|-------|---------|-----------|
| **Mesazh** | Tekst, imazh ose skedar i dërguar në një bisedë | “Mesazhe të reja”, “Nuk ka mesazhe në këtë bisedë” |
| **Fshi për mua**, **Fshi për të gjithë** | Fshirja e mesazhit vetëm nga pajisjet tuaja ose për të gjithë në bisedë | |
| **Draft** | Mesazh i shkruar, por i padërguar | Në listën e bisedave. Jo “skicë” |
| **Bashkëngjitje** | Skedar ose imazh i dërguar me një mesazh | “Bashkëngjitja u ruajt”, “Bashkëngjitja nuk ofrohet më.” |
| **Shkruaj** | Anglisht “compose” | “Shkruaj një email”, “butoni për të shkruar”. Jo “Harto” |
| **Redakto** | Ndryshimi i një mesazhi të dërguar | Si në Android. Emri “redaktim”, shenja “Redaktuar”, “Historiku i redaktimeve”. Anglisht “change” është “Ndrysho”: “Ndrysho emrin e grupit”. Anglisht “rename” është “riemërto”. Jo “Përpuno” |
| **Përgjigju** | Përgjigjja ndaj një mesazhi të caktuar | Si në Android |
| **Reago** | Shtimi i një emoji në mesazh | Emri “reagim”, shumësi “reagime”. Për një person tjetër “reagoi”, për përdoruesin “reaguat” |
| **Emoji** | Shenjë me figurë | Nuk lakohet: “Kërko emoji”, “Nuk u gjet asnjë emoji”. “Ngjyra e lëkurës” për zgjedhjen e ngjyrës. Jo “emoxhi” |
| **Grup** | Bisedë me disa anëtarë | Vetë biseda është “bisedë në grup”: “Bisedë e re në grup”, “përmes një bisede të përbashkët në grup” |
| **Për:** | Bisedat ku shkon përmbajtja e ndarë | Anglisht “To:” |

## Veprimet dhe ndërfaqja

| Termi | Kuptimi | Konteksti |
|-------|---------|-----------|
| **Kërkesë për kontakt** | Kërkesa e dërguar përmes emrit të përdoruesit ose përmes një grupi | Anglisht “contact request”. Trajta e shquar “kërkesa për kontakt”, shumësi “kërkesat për kontakt”. Kur është e qartë, vetëm “kërkesë”: “Tërhiq kërkesën”. Jo “kërkesë kontakti” |
| **Hyj në kontakt** | Anglisht “connect” për njerëzit | “me këdo me të cilin doni të hyni në kontakt”, “pasi të jeni në kontakt”. Kurrë “lidh” ose “lidhem” |
| **Shto** | Shtimi i dikujt në grup ose te kontaktet | |
| **Hiq** | Anglisht “remove” | Heqja e një personi nga grupi, e emrit të përdoruesit, e reagimit dhe e kodeve të përdorura. Si në Android. Nuk është përkthimi i “delete” |
| **Fshi** | Anglisht “delete” | Fshirja e përhershme e përmbajtjes: mesazh, bisedë, kontakt, llogari, kërkesë për kontakt. Si në Android. Nuk është përkthimi i “remove” |
| **Largohu** | Largimi vetjak nga një grup | “Largohu nga grupi”. Për një person tjetër “u largua”. Ndryshe nga “hiq”, që vlen për një person tjetër |
| **Blloko** | Ndalimi i mesazheve nga dikush | Gjendja “Bllokuar” |
| **Zhblloko** | Anulimi i bllokimit | E njëjta fjalë në butona dhe në tekstin e dialogëve: “derisa ta zhbllokoni” |
| **Hiqi zërin** | Çaktivizimi i njoftimeve për një bisedë | Si në Android. “Hiqi zërin bisedës”, titulli “T'i hiqet zëri bisedës?”. Jo “Heshto” |
| **Ktheji zërin** | Anulimi i “Hiqi zërin” | Gjithmonë kjo shprehje |
| **Lidh** | Dhënia e qasjes në llogari një pajisjeje tjetër | Vetëm për pajisjet: “Lidh një pajisje”, “Lidh me një llogari ekzistuese”, “Pajisjet e lidhura”, “lidhja e pajisjes”. Kurrë për njerëzit |
| **Shkëput** | Heqja e qasjes së një pajisjeje të lidhur | Anglisht “unlink”. Si në Android (“Të shkëputet pajisja?”). Emri “shkëputja”: “Shkëputja dështoi.” |
| **Lidhje** (rrjeti) | Anglisht “connect” dhe “connection” për serverin dhe rrjetin | “Po vendoset lidhja...”, “Kontrolloni lidhjen me rrjetin”. Anglisht “online” është “në linjë”. Jo për njerëzit dhe jo për lidhjen e pajisjeve |
| **Lidhje** (adresa) | Anglisht “link” drejt një adrese interneti | “Të hapet lidhja?”, “pamje paraprake të lidhjeve”. Si në Android |
| **Prano** | Pranimi i kërkesës për kontakt | Për një person tjetër “e pranoi” |
| **Refuzo** | Refuzimi i kërkesës për kontakt | Dërguesi nuk njoftohet |
| **Tërhiq** | Anulimi i një kërkese për kontakt që keni dërguar | “Tërhiq kërkesën”, “Të tërhiqet kërkesa për kontakt?”. Jo “Anulo”, që mbyll dialogun |
| **Raporto mesazhe të padëshiruara** | Raportimi i një personi që dërgon mesazhe të padëshiruara | Anglisht “report spam”. Titulli “Të raportohen mesazhet e padëshiruara?”, konfirmimi “Mesazhet e padëshiruara u raportuan”. Jo “si i padëshiruar”, sepse mbiemri do ta shfaqte gjininë e personit |
| **Identifikohu** | Anglisht “sign in” | Si në Android: “Identifikohuni fillimisht në aplikacionin Air për të ndarë përmbajtje.”. Anglisht “sign up” është “regjistrohu” |
| **Bashkohu** | Anglisht “join” | “Bashkohu me aplikacionin Air” |
| **Trokitni** | Anglisht “tap” | Si në Android, me “te”: “Trokitni te një pajisje”, “Trokitni për të kopjuar”. Telefona dhe tableta, edhe në tekst për një pajisje tjetër. Jo “Prekni” |
| **Klikoni** | Anglisht “click” | Çelësat `_desktop`, me të njëjtin ndërtim: “Klikoni te një pajisje”, “Klikoni për të kopjuar” |
| **Buton** | Anglisht “button” | *{username} ekziston. Trokitni te “Dërgo” për të dërguar një kërkesë për kontakt.* |
| **Kërko** | Anglisht “search” në fushën e kërkimit | “Kërko paketa”, “Kërko emoji” |
| **Para**, **U krye** | Anglisht “Next” dhe “Done” | Si në Android. Jo “Tjetër”, “Pasuesi” ose “Mbaruar” |

## Skedarët dhe të dhënat

| Termi | Kuptimi | Konteksti |
|-------|---------|-----------|
| **Njësitë e bajtit** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Hapësirë midis numrit dhe njësisë |
| **Madhësia e bashkëngjitjes** | Madhësia e përmbajtjes që ngarkohet | “Madhësia maksimale është {maxSize}” |
| **Ngarko** | Dërgimi i një skedari në server | Anglisht “upload”. Emri “ngarkim”. Ndryshe nga “shkarko” për “download” |
| **Skedar** | Anglisht “file” | Shumësi “skedarë”. Si në Android. Jo “kartelë” |
| **Imazhet** | Zgjedhja e imazheve nga galeria | “Kamera” për një fotografi të re, “Skedarët e tjerë” për çdo skedar tjetër |
| **Kamera** | Anglisht “camera” | Si në Android, edhe në tekstin e lejes |
| **Kujtesa e fragmenteve** | Anglisht “clipboard” | Si në Android: “U kopjua në kujtesën e fragmenteve” |
| **Ruaj** | Ruajtja e bashkëngjitjes në pajisje | “Bashkëngjitja u ruajt” |
| **Ndaj** | Dërgimi i përmbajtjes në një aplikacion tjetër ose në një bisedë | Si në Android: “Ndaj me aplikacionin Air” |

## Gjendja dhe koha

| Termi | Kuptimi | Konteksti |
|-------|---------|-----------|
| **Tani** | Ky çast | Vula kohore e një mesazhi shumë të ri |
| **{count} min** | Para disa minutash | E shkurtër, pa pikë |
| **Sot**, **Dje** | Dita e sotme dhe ajo e djeshme | Ndarësit e datave në listën e mesazheve |
| **Po dërgohet** | Mesazhi është rrugës drejt serverit | Gjendja e mesazhit |
| **Nuk u dërgua** | Mesazhi nuk mund të dërgohej | Gjendja e mesazhit |
| **Dërguar** | Mesazhi arriti në server | Gjendja e mesazhit. Gjendjet janë pjesore pa nyje, që nuk kanë gjini |
| **Dorëzuar** | Mesazhi arriti në pajisjen e marrësit | Gjendja e mesazhit |
| **Lexuar** | Marrësi e lexoi mesazhin | Gjendja e mesazhit |
| **Konfirmimet e leximit** | Cilësimi që përcakton nëse ndahet gjendja e leximit | |
| **Redaktuar** | Mesazhi u ndryshua pas dërgimit | Shenja pranë mesazhit. “Redaktuar më {date} në {time}” |
| **Skadon** | Skadimi i kërkesës për kontakt | “Skadon pas 3 ditësh”, “Skadon për më pak se një minutë”, “Kërkesa për kontakt skadoi.”, “kërkesat e skaduara për kontakt” |
| **Verifikuar**, **Pa verifikuar** | Gjendja e një personi pas krahasimit të kodit të sigurisë | Pjesore pa nyje, pa gjini. Çelësi “Shëno si të verifikuar” |

## Cilësimet dhe ndihma

| Termi | Kuptimi | Konteksti |
|-------|---------|-----------|
| **Profili dhe cilësimet** | Ekrani i cilësimeve | |
| **Profili** | Të dhënat e përdoruesit që shohin të tjerët | |
| **Cilësimet** | Opsionet e aplikacionit | “cilësimet e sistemit” janë cilësimet e telefonit ose të tabletit |
| **Preferencat**, **Për zhvilluesit**, **Llogaria** | Seksionet në skedën “Ju” | |
| **Ju** | Skeda anglisht “You” | Edhe në listën e anëtarëve, në pamjet paraprake të bisedave dhe te reagimet |
| **Shënime për veten** | Bisedë me shënime midis pajisjeve tuaja | Anglisht “Notes to self” |
| **Kodi i sigurisë** | Kodi që krahasojnë dy kontakte për t'u siguruar që askush nuk e përgjon bisedën | Trajta e pashquar “kod sigurie” |
| **Enkriptim nga skaji në skaj** | Anglisht “end-to-end encryption” | Mbiemri përshtatet me sendin: “Mesazhet janë të enkriptuara nga skaji në skaj në të gjitha pajisjet.”. “Enkriptim” si në Android, jo “shifrim” ose “fshehtëzim” |
| **Kodi i ftesës** | Kodi që nevojitet për t'u bashkuar me aplikacionin Air | Gjithmonë kjo shprehje. Shumësi “kodet e ftesës”, i pashquar “kod ftese”, “kode ftese” |
| **Pajisjet** | Rreshti anglisht “Devices” | |
| **Pajisjet e lidhura** | Pajisjet e tjera të identifikuara në të njëjtën llogari | Pajisja aktuale është “Kjo pajisje”. Android e përdor të njëjtën shprehje për pajisjet Bluetooth. Air nuk ka Bluetooth, prandaj shprehjet nuk përplasen në aplikacion |
| **Kufiri i pajisjeve** | Numri maksimal i pajisjeve të lidhura për një llogari | “U arrit kufiri i pajisjeve” |
| **Kodi QR** | Kodi për lidhjen e pajisjes | Si në Android. Anglisht “scan” është “skano”: “Skano kodin QR” |
| **Kodi numerik** | Kod vetëm me shifra për lidhjen e pajisjes | “Fut kodin numerik” |
| **Serveri** | Kompjuteri ku ndodhet llogaria | “në server”, “EMRI I DOMENIT” |
| **Klienti** | Anglisht “client” | Vetëm në tekste teknike. Përndryshe “versioni i aplikacionit” |
| **Njoftimet** | Anglisht “notifications” | Anglisht “push notifications” është “njoftimet push” |
| **Regjistrat** | Regjistrat diagnostikues | Anglisht “logs”: “Ndaj regjistrat (kjo e ndihmon ekipin e Air të rregullojë defektet)” |
| **Ndihma** | Ndihma dhe mbështetja | Si në Android |
| **Kontakto ekipin e Air** | Kontakti me ekipin e mbështetjes | Anglisht “Contact Air” |
| **Licencat** | Informacioni ligjor për përbërësit me burim të hapur | Si në Android |
| **Informacioni i versionit** | Të dhënat teknike për versionin e aplikacionit | |
| **Përditëso**, **përditësim** | Instalimi i një versioni më të ri | “Përditëso aplikacionin Air”, “Kërkohet përditësim i softuerit” |
| **Rivendos** | Kthimi i pajisjes në gjendjen fillestare pas fshirjes së llogarisë | Si në Android: “Kjo pajisje u rivendos.” |
| **Kushtet e përdorimit** | Anglisht “Terms of Use” | Shkronjë e madhe vetëm në fjalën e parë |
| **Në rregull** | Butoni anglisht “Okay” | Si në Android |

## Për përkthyesin

- **Air** nuk përkthehet dhe nuk lakohet. Rasën e merr “aplikacioni” (“në aplikacionin Air”). Llogaria, kontakti dhe ekipi marrin nyjen e përparme: “llogaria e Air”, “kontakti i Air”, “ekipi i Air”
- **Emri i përdoruesit** shërben për gjetjen e njerëzve, **emri i shfaqur** për njohjen e tyre në biseda
- **Hiq** dhe **fshi** ndjekin foljen anglisht. “Remove” është gjithmonë “hiq”, “delete” është gjithmonë “fshi”
- **Kontakti** dhe **kërkesa për kontakt** vlejnë për njerëzit, **lidh** dhe **shkëput** për pajisjet, **lidhja** për rrjetin, serverin dhe adresat e internetit. Kuptimet nuk përzihen. Në ekranin e lidhjes, “Connecting...” është “Po vendoset lidhja...” dhe “Linking...” është “Po lidhen pajisjet...”. Fjalinë me të dyja kuptimet riformulojeni: “Zgjidhni serverin përmes të cilit doni ta lidhni pajisjen.”
- **Blloko** dhe **zhblloko** janë të njëjta në të gjitha tekstet, edhe në dialogë
- Butonat janë në urdhëroren njëjës pa trajtë të shkurtër (“Fshi”), pyetjet në tituj kanë formën “Të …het …?”, të gjitha tekstet e tjera janë me “ju”
- Për veprimet e kaluara përdoret koha e kryer e thjeshtë ose e kryera, që nuk kanë gjini: “{user1} shtoi përdoruesin {user2}”, “E fshitë këtë mesazh.”. Asnjë mbiemër me nyje për përdoruesin
- Rasën e merr emri i përgjithshëm para vendmbajtësit: “përdoruesin {displayName}”. Asnjë parafjalë dhe asnjë mbaresë drejtpërdrejt te vendmbajtësi
- Trajta e shkurtër e përemrit është e detyrueshme me kundrinën e zhdrejtë (“I dërguat përdoruesit {displayName} …”, “{displayName} ju dërgoi …”) dhe kur kundrina e drejtë është e njohur nga konteksti, pra ka përemër dëftor ose pronor ose është vetë sendi për të cilin flet teksti: “E fshitë këtë mesazh.”, “{displayName} e pranoi kërkesën tuaj për kontakt.”, “Doni vërtet ta hiqni përdoruesin {displayName} nga grupi?”. Njoftimet e grupit në listën e mesazheve (çelësat systemMessage_user…), që lajmërojnë një ngjarje të re, nuk e marrin: “{user1} shtoi përdoruesin {user2}”, “{user} krijoi grupin”, “{user} ndryshoi fotografinë e grupit”, “{user} fshiu bisedën”. Butonat nuk e marrin kurrë: “Fshi mesazhin”.
- Me foljet joveprore, “nga” tregon kryerësin. Për “{displayName}'s contact request” përdorni foljen veprore, që “nga” të lexohet si prejardhje: “Do ta refuzoni kërkesën për kontakt nga përdoruesi {displayName} dhe nuk do të merrni më kërkesa për kontakt ose mesazhe nga ky person.”
- Teksti që përdoruesi u dërgon të tjerëve nuk i drejtohet askujt: “Le të bisedojmë në aplikacionin Air: https://air.ms/download. Kodi i ftesës: {code}.”. Mesazhi për ekipin e Air është me “ju”: “Ja disa regjistra që do t'ju ndihmojnë të zgjidhni problemin tim: {url}”
- Për pajisjet, serverin dhe aplikacionin përdorni parafjalën “në”, si Microsoft: “në pajisje”, “në server”, “në aplikacionin Air”
- “See all” për anëtarët është “Shiko të gjithë”, sepse liston njerëz. Android shkruan “Shiko të gjitha” për sendet
- Nëse teksti anglisht ka ndryshuar, përktheni sërish tekstin aktual dhe mos e ndreqni përkthimin e vjetër
