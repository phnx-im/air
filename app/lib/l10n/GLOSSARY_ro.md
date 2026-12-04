# Glosar de localizare (română)

Acest glosar stabilește termenii de bază din interfața aplicației Air, pentru ca traducerile să rămână consecvente.

Șablonul `app_en.arb` stabilește ce spune fiecare text. Glosarul stabilește prin ce termeni o spune. Dacă șablonul și glosarul nu concordă, semnalați neconcordanța în loc să alegeți o variantă pe cont propriu.

## Varianta

Air folosește limba română standard, după DOOM3 (Dicționarul ortografic, ortoepic și morfologic al limbii române, ediția a III-a) și după gramatica Academiei Române (GALR). Codul traducerii este `ro`, iar selectorul de limbă afișează „Română”.

O variantă de limbă primește fișiere proprii, un fișier ARB propriu și un glosar propriu. Nu se amestecă cu limba de bază.

Literele ș și ț se scriu cu virgulă dedesubt (U+0219 și U+021B, majusculele U+0218 și U+021A). Variantele cu sedilă (U+015F și U+0163) nu se folosesc niciodată. „â” și „î” urmează regulile DOOM3: „î” la începutul și la sfârșitul cuvântului, „â” în interior, „sunt”, „suntem”.

## Adresarea către utilizator

Air se adresează utilizatorului cu „dumneavoastră” în toate textele. Registrul nu se schimbă de la un text la altul. Android folosește în română adresarea cu „tu”. De aceea, Air preia din Android doar terminologia, nu și formulările. Formele politicoase urmează ghidul de stil Microsoft pentru limba română.

Pronumele urmează aceste reguli:

- Pronumele se omite oriunde forma verbului arată persoana: „Ați șters acest mesaj.”, nu „Dvs. ați șters acest mesaj.”
- Formele neaccentuate sunt „vă”, „v-” și „vi”: „{displayName} v-a trimis o cerere de contact.”
- Forma accentuată se scrie „dvs.”, cu literă mică și cu punct, ca la Microsoft: „numai dvs. le puteți citi”.
- Posesivul este tot „dvs.”, așezat imediat după substantiv: „cererea dvs. de contact”, „toate dispozitivele dvs.”. Ca la Microsoft, posesivul se omite când este clar al cui este obiectul: „Introduceți codul de invitație...”, nu „Introduceți codul dvs. de invitație...”. „Your Air account” este „contul Air”.
- Când „dvs.” încheie o propoziție, punctul abrevierii ține loc și de punct final. Nu se scriu două puncte. Regula este aceeași în interiorul unui text: „Ați disociat un dispozitiv de contul dvs. Atingeți pentru a vedea dispozitivele.”
- „Dumneavoastră” se scrie întreg doar într-o etichetă formată numai din pronume, cum sunt lista de membri, previzualizările conversațiilor și lista reacțiilor. Validatorul nu acceptă punctul din „Dvs.” la sfârșitul unui text care în engleză nu are punct final.

Forma depinde de tipul textului:

- Butoanele, elementele de meniu, comutatoarele și casetele de selectare care numesc o acțiune sunt la imperativ plural, cum cere ghidul Microsoft: „Anulați”, „Ștergeți”, „Eliminați”, „Încercați din nou”, „Trimiteți cu Enter”. Nu folosim infinitivul lung („Ștergere”) și nici imperativul singular din Android („Șterge”).
- Ghidul Microsoft face o excepție când utilizatorul este cel care vorbește și își exprimă direct decizia. Atunci textul este la persoana I singular. Butoanele unei cereri de contact primite nu folosesc excepția, pentru că stau lângă „Blocați”: „Accept” este „Acceptați”, iar „Decline” este „Refuzați”. Caseta „I want to link this device.” este „Doresc să asociez acest dispozitiv.”. Subiectele din formularul de contact sunt tot la persoana I: „Am o întrebare”, „Ceva nu funcționează”, „Propun o funcție nouă”, „Altceva”.
- Dacă imperativul sună forțat, Microsoft recomandă o formulare cu „Doresc să”.
- Instrucțiunile, indicațiile, descrierile, mesajele de eroare și toate celelalte texte sunt la persoana a II-a plural: „Încercați din nou.”, „Introduceți codul de invitație...”, „Atingeți pentru a copia”.
- Titlul unei confirmări formulat ca întrebare este verbul la indicativ prezent, persoana a II-a plural, urmat de complement: „Ștergeți mesajul?”, „Blocați utilizatorul {displayName}?”, „Dezactivați sunetul conversației?”. Android face la fel la persoana a II-a singular („Ștergi modelul facial?”).
- Titlul unei casete sau al unui pas care numește o acțiune și nu este întrebare este la imperativ plural, ca un buton. Android folosește și el imperativul în titluri („Redenumește stocarea”). Exemple: „Eliminați membrul”, „Schimbați numele grupului”, „Disociați dispozitivul”, „Ștergeți contactul Air”, „Părăsiți grupul”, „Confirmați asocierea”. Titlul și butonul pot avea același text, ca în engleză.
- Un titlu care descrie o operație în desfășurare are forma reflexivă impersonală, ca la Microsoft: „Se șterge contul” pentru „Deleting your account”. Antetul de deasupra câmpului de scriere în timpul editării este un substantiv: „Editarea mesajului”.

Butoane frecvente: „Anulați”, „OK”, „Salvați”, „Închideți”, „Trimiteți”, „Copiați”, „Distribuiți”, „Confirmați”, „Creați”, „Adăugați”, „Deschideți”, „Verificați”, „Reîncărcați”, „Actualizați”, „Copiați tot” și „Afișați tot”. „Next” este „Înainte”, iar butonul „Done” este „Terminat”, ca în Android. Aceste două forme nu au persoană. Confirmarea `shareScreen_done`, care nu este buton, este „Gata”.

Formulări fixe:

- „Are you sure you want to …” este „Sigur doriți să …?”: „Sigur doriți să închideți?”, „Sigur doriți să eliminați utilizatorul {displayName} din grup?”. Microsoft recomandă „Sigur” tocmai pentru că nu are gen. Niciodată „Sunteți sigur?”.
- „Failed to …” este substantivul acțiunii urmat de „nu a reușit”, cum cere Microsoft: „Trimiterea mesajului nu a reușit. Încercați din nou.”, „Actualizarea profilului nu a reușit”. Titlurile „Linking failed” și „Renaming failed.” sunt „Asocierea nu a reușit” și „Redenumirea nu a reușit.”. Niciodată „a eșuat” sau „eșuat”. Adjectivul este „nereușit”.
- „Couldn't …” și „Can't …” sunt „Nu s-a putut …”, cu forma reflexivă impersonală din Android: „Nu s-a putut redenumi dispozitivul {deviceName}.”. Verbul se acordă cu subiectul gramatical, care este un lucru: „Nu s-au putut încărca jurnalele”.
- Niciodată „imposibil de” cu supinul („Imposibil de trimis”). Microsoft interzice această construcție.
- Starea „Failed to send” de sub mesaj este „Nu s-a trimis”.
- „Something went wrong” este „A apărut o eroare”, ca în Android.
- „Try again” este „Încercați din nou” pe buton și „Încercați din nou.” în instrucțiuni.
- „If turned on, …” este „Dacă opțiunea este activată, …”.
- „… is not available” este „… nu este disponibil.”, cu acord după subiect: „Camera foto nu este disponibilă.”
- „invalid” este „nevalid”, ca la Microsoft și în Android: „Cod de invitație nevalid.”
- „Copied to clipboard” este „S-a copiat în clipboard”.
- „Learn more.” este „Aflați mai multe.”
- „Go to” este „accesați”, cum recomandă Microsoft pentru file și pagini.
- O operație în desfășurare are forma reflexivă impersonală, ca la Microsoft și în Android: „Se trimite…”, „Se conectează...”, „Se asociază...”, „Se încarcă {current} din {total}…”.
- „you can” este „puteți” sau dispare, nu „aveți posibilitatea să”. „choose” este „alegeți”, iar „select” este „selectați”. Cele două nu se schimbă între ele.
- Microsoft evită și „revoca” (folosiți „anula”), „localiza” (folosiți „găsi”), „efectuați” sau „realizați” (folosiți „faceți”), „adiționale” (folosiți „suplimentare”) și „poștă electronică” (folosiți „e-mail”).
- Evitați cacofoniile: „drept carnet de notițe”, nu „ca carnet de notițe”. Când după „ca” urmează un cuvânt care începe cu „ca”, „că”, „câ”, „co” sau „cu”, „ca” se înlocuiește cu „drept” sau propoziția se reformulează. Când aceleași silabe urmează după „că”, propoziția se reformulează.
- Dacă textul englez nu are „please”, traducerea nu adaugă „vă rugăm”. Unde îl are, îl puteți omite. Microsoft păstrează „vă rugăm” doar când utilizatorul trebuie să aștepte sau să facă ceva incomod.

Textul pe care utilizatorul îl trimite prietenilor (invitația copiată în clipboard) nu se adresează nimănui, nici cu „dumneavoastră”, nici cu „tu”. Folosește persoana I plural și construcții impersonale: „Să discutăm în aplicația Air: https://air.ms/download. Cod de invitație: {code}.” și „Pentru înscriere se poate folosi unul dintre aceste coduri de invitație:”. Mesajul către echipa Air se adresează politicos: „Iată câteva jurnale care vă pot ajuta să depanați problema mea: {url}”.

## Genul

Aplicația nu cunoaște genul utilizatorului și nici genul persoanelor ale căror nume apar în substituenți. De aceea:

- Trecutul altei persoane este perfectul compus, care nu are gen: „{user1} a adăugat utilizatorul {user2}”, „{displayName} a acceptat cererea dvs. de contact.”, „{senderName} a șters acest mesaj.”. Nu folosim forme cu bară sau cu paranteză.
- Trecutul utilizatorului este tot perfectul compus: „Ați șters acest mesaj.”, „Ați trimis o cerere de contact utilizatorului {displayName}.”. Viitorul și condiționalul-optativ nu au gen: „veți primi”, „ar putea”.
- Cu „dumneavoastră”, adjectivul și participiul stau la singular și au gen („sunteți sigur” sau „sunteți sigură”). De aceea, niciun adjectiv și niciun participiu nu se referă la utilizator: „Sigur doriți să închideți?”, nu „Sunteți sigur că doriți să închideți?”. „Numai dvs. le puteți citi.”, nu „Sunteți singurul care le poate citi.”. Forma cu paranteză, de exemplu „conectat(ă)”, este interzisă și de Microsoft.
- Diateza pasivă despre utilizator dispare din același motiv. Folosim un verb activ sau reflexiv: „V-ați conectat”, nu „Sunteți conectat”.
- Nici substantivele cu gen nu se referă la utilizator: „Nu mai participați la această conversație.”, nu „Nu mai sunteți membru al acestei conversații.”. „grupurile din care faceți parte” înlocuiește „grupurile în care sunteți membru”.
- Pasivul despre o altă persoană primește ca subiect un substantiv generic, iar participiul se acordă cu acesta: „Utilizatorul {user1} a fost adăugat în conversație”, „Utilizatorul {user1} a fost eliminat din conversație”. Nu „{user1} a fost adăugat(ă)”.
- Un adjectiv sau un participiu despre o persoană numită se acordă cu substantivul generic din fața numelui: „Ați marcat contactul {displayName} ca verificat.”. O stare fără substantiv stă la masculin-neutru singular, forma pe care Microsoft o recomandă când genul nu se cunoaște: „Verificat”, „Neverificat”, „Blocat”.
- Pronumele „el”, „ea”, „îl”, „o”, „lui” și „ei” arată genul unei persoane. Englezescul „they” și „them” despre o singură persoană devine „această persoană”, cum recomandă Microsoft. Pronumele care urmează se acordă cu substantivul feminin „persoană”: „Nu veți primi mesaje de la {displayName} până când nu deblocați această persoană.”, „Această persoană nu va putea vedea că ați blocat-o.”, „O puteți debloca oricând.”.
- Substantivele de rol, ca „utilizator”, „membru” sau „destinatar”, sunt masculine generice pentru orice persoană, ca la Microsoft. Nu le folosim însă despre utilizator.
- Regula privește doar oamenii. Participiile despre lucruri se acordă normal: „Atașamentul a fost salvat”, „Cererea de contact a expirat.”.

## Declinarea și substituenții

Aplicația nu declină numele din substituenți. Regula privește numele afișate, numele grupurilor și ale conversațiilor, numele dispozitivelor și numele de utilizator. De aceea:

- Ca subiect, numele stă singur, în forma de bază: „{displayName} v-a trimis o cerere de contact prin numele dvs. de utilizator {username}.”
- Când propoziția cere articol hotărât, genitiv sau dativ, acestea trec pe un substantiv generic din fața substituentului, iar numele rămâne neschimbat: „utilizatorului {displayName}” (dativ), „cererea de contact a utilizatorului {displayName}” (genitiv), „Blocați utilizatorul {displayName}?” (acuzativ cu articol), „prin conversația de grup {groupName}”, „dispozitivul {deviceName}”, „către numele de utilizator {username}”.
- Articolul genitival („al”, „a”, „ai”, „ale”) se acordă cu obiectul posedat, nu cu numele: „cererea de contact a utilizatorului {displayName}”.
- Substantivul generic este implicit „utilizator”. Când englezescul spune „contact”, este „contact”: „Sigur doriți să ștergeți contactul Air {displayName}?”. În fața numelui unui grup stă „grupul”, iar când englezescul spune „group chat”, stă „conversația de grup”. În fața numelui unei conversații stă „conversația”, în fața numelui unui dispozitiv „dispozitivul”, iar în fața unui nume de utilizator „numele de utilizator”.
- Englezescul „named” este „cu numele” sau „numit”: „Crearea conversației de grup cu numele {chatName} nu a reușit”, „Ați asociat cu contul dvs. un dispozitiv nou numit {device}.”.
- Complementul direct care este o persoană nu primește „pe” și nici pronume de reluare, pentru că pronumele „l-” și „o” ar arăta genul. Substantivul generic cu articol hotărât stă direct după verb: „{user1} a eliminat utilizatorul {user2}”, nu „l-a eliminat pe {user2}”.
- Nu se atașează nimic la un substituent, nici direct, nici după cratimă sau apostrof. Nu „{displayName}-ul”, „{displayName}-ului”, „{groupName}ul”. Nici „lui {displayName}”, pentru că numele feminine au alte forme de genitiv și dativ.
- Prepozițiile românești nu își schimbă forma după sunetul următor. Prepozițiile care cer acuzativul, ca „de la”, „cu”, „pentru”, „către”, „la”, „în”, „din” și „prin”, pot sta direct înaintea unui nume, pentru că numele rămâne după ele în forma de bază: „Nu veți primi mesaje de la {displayName}”, „Mesaj către {chatTitle}”. Ele pot sta și înaintea numerelor, datelor și orelor: „peste {count} zile”, „pe {date}, la {time}”, „{current} din {total}”.
- „pe” nu stă înaintea unui nume în rol de complement direct, pentru că ar cere un pronume de reluare cu gen. Prepozițiile care cer genitivul sau dativul, ca „împotriva” sau „datorită”, cer întotdeauna un substantiv generic.
- Textul mesajului din {message} stă între ghilimele și nu se declină. Prepoziția „la” dinaintea lui este permisă: *{user} a reacționat cu {emoji} la „{message}”*.
- Când o propoziție conține două nume de grup, ambele pot sta după prepoziții cu acuzativul: „{user} a schimbat numele grupului din {old_name} în {new_name}”.
- O listă de nume nu poate primi caz. De aceea, stă după două puncte: „Grupul {groupName} a fost creat, dar nu s-au putut adăuga următoarele persoane: {memberNames}.”, „Către: {first} și {second}”.
- Substituenții {termsOfUseLink} și {settingsLink} sunt înlocuiți cu textul linkului din cheia proprie. Acel text are forma cerută de propoziție și apare identic în ea. `introScreen_termsLinkText` este „Condițiile de utilizare”, cu articol, pentru propoziția „Prin crearea unui cont, sunteți de acord cu {termsOfUseLink}.”. `invitationCodeScreen_notificationsLinkText` este „atingeți aici” pentru propoziția „Pentru a permite notificările push, {settingsLink}.”.
- Microsoft recomandă evitarea genitivelor în lanț. „Blocarea expeditorului cererii de contact nu a reușit” devine „Blocarea persoanei care a trimis cererea de contact nu a reușit”.

## Majusculele

Se aplică ortografia românească, nu cea engleză. Titlurile și butoanele au majusculă doar la primul cuvânt și la numele proprii, chiar dacă șablonul englez scrie fiecare cuvânt cu majusculă: „Coduri de invitație”, „Cod de siguranță”. Zilele, lunile, limbile, „internet” și „web” se scriu cu literă mică: „Până lunea viitoare”, „ianuarie”, „română”. Selectorul de limbă afișează „Română”, pentru că este primul cuvânt al etichetei. Titlurile de documente, de exemplu „Condițiile de utilizare”, au majusculă doar la primul cuvânt.

Textul scurt din paranteză, care nu este propoziție, se scrie cu literă mică: „Nume de utilizator (opțional)”, „Scanați codul QR (indisponibil)”. Textul scris de șablon cu majuscule rămâne așa: „NUME DE DOMENIU”. Rândul care continuă un titlu începe cu literă mică: „către numele de utilizator {username}”.

Pronumele „dvs.” și „vă” se scriu cu literă mică în interiorul propoziției, ca la Microsoft. Eticheta „Dumneavoastră” are majusculă, pentru că este primul cuvânt al etichetei. Numele de produse și de taste își păstrează majusculele: App Store, Google Play, Microsoft Store, Enter.

## Punctuația

Ghilimelele sunt „…”, cu ghilimeaua de deschidere jos (U+201E) și cea de închidere sus (U+201D), ca în Android și la Microsoft. Ghilimelele din interiorul unui citat sunt «…», ca la Microsoft. Ghilimelele englezești "..." și “...” devin „...” în traducere. Excepție face `deleteAccountScreen_confirmationInputLabel`, unde cuvântul 'delete' rămâne netradus, între apostrofuri drepte, pentru că aplicația compară exact acest cuvânt: „Tastați 'delete' pentru confirmare.”

Numele unui buton, al unei file sau al unei opțiuni dintr-o propoziție stă între ghilimele, chiar dacă șablonul nu le are: *atingeți „Asociați un dispozitiv”*. Într-o cale prin meniu, fiecare element stă între ghilimele, iar separatorul rămâne cel din șablon, adică semnul > sau săgeata: *accesați „Profil” > „Dispozitive”*. Numele tastelor se scriu fără ghilimele, cu excepția locurilor unde șablonul le are.

Virgula nu stă înaintea unei subordonate completive sau a unei relative restrictive așezate după regentă: „Alegeți cât timp să fie dezactivat sunetul conversației.”, „Alegeți un nume pe care îl vor vedea ceilalți.”. Virgula stă după o subordonată sau o construcție circumstanțială de la începutul propoziției: „Dacă opțiunea este activată, …”, „Pentru a asocia acest dispozitiv, reîncărcați codurile și încercați din nou.”. Virgula stă și înaintea lui „dar”, „iar”, „însă” și „ci”. Virgula engleză dinaintea ultimului „and” sau „or” dintr-o enumerare dispare: „Folosiți litere, cifre sau cratime.”

Pronumele relativ „care” cu rol de complement direct primește „pe”, cum cere Microsoft: „un nume pe care îl vor vedea ceilalți”.

Textul se termină cu același semn ca originalul. Semnul poate fi punct, semnul întrebării, semnul exclamării sau două puncte. Dacă originalul nu are semn final, nici traducerea nu are. Regula privește și abrevierile: „{count} min” fără punct și „Dumneavoastră” în loc de „Dvs.”. Semnul exclamării rămâne acolo unde îl are șablonul.

Punctele de suspensie urmează scrierea din șablon. Dacă șablonul are trei puncte „...”, le are și traducerea. Dacă are caracterul unic „…”, îl are și traducerea. În română, punctele de suspensie stau lipite de cuvânt, fără spațiu: „Se trimite…”, „Adăugați un nume...”.

Linia de pauză lungă din engleză se înlocuiește cu virgulă sau cu paranteză.

Siglele primesc articolul și desinențele după cratimă, ca la Microsoft („PC-ul”): „GIF-urile”, „URL-ul”. Pentru Air și pentru substituenți această regulă nu se aplică. Cratima din formele verbale se scrie normal: „v-ați”, „s-a”, „ați blocat-o”.

## Numere și unități

Între număr și unitate stă un spațiu: „5 MB”. Unitățile pentru octeți sunt B, kB, MB, GB, TB, PB, EB, ZB și YB, cu „k” mic. Unitățile nu primesc „de”: „20 MB”. Separatorul zecimal este virgula și îl formatează aplicația.

Marcajul de timp pentru minute este „{count} min”, fără punct, cum scrie Microsoft unitățile de timp. Data se leagă de oră cu „pe” și „la”: „Trimis pe {date}, la {time}”, „Asociat pe {date}, la {time}”.

Cifrele din șablon rămân cifre: „Puteți avea până la 5 nume de utilizator.”, „8 ore”. Numerele scrise în șablon primesc „de” după aceeași regulă ca ramurile de plural: „în 24 de ore”, „cel mult 63 de caractere”, „de 10 ori”.

## Singular și plural

Româna folosește categoriile CLDR `one`, `few` și `other`:

- `one`: doar 1 („1 dispozitiv”)
- `few`: 0, de la 2 la 19, de la 101 la 119 (la fel în fiecare sută următoare) și numerele zecimale („3 dispozitive”, „101 dispozitive”)
- `other`: de la 20 la 100, de la 120 la 200 și așa mai departe. Substantivul primește „de”: „20 de dispozitive”, „100 de dispozitive”.

Engleza are doar `one` și `other`. Traducerea adaugă întotdeauna ramura `few`, pentru că „de” lipsește acolo. Ramura `other` este obligatorie. Fără ea, verificarea nu trece.

Substantivul, adjectivul și verbul se acordă după ramură:

| Ramura | Subiect | Verb |
|--------|---------|------|
| `one` | 1 dispozitiv asociat | nu a putut fi distribuit |
| `few` | 3 dispozitive asociate | nu au putut fi distribuite |
| `other` | 20 de dispozitive asociate | nu au putut fi distribuite |

Exemple:

- `linkedDevicesScreen_deviceCount`: `{count, plural, =0 {Niciun dispozitiv asociat.} one {{count} dispozitiv asociat.} few {{count} dispozitive asociate.} other {{count} de dispozitive asociate.}}`
- `groupDetails_memberCount`: `{count, plural, one {{count} persoană} few {{count} persoane} other {{count} de persoane}}`
- `contactRequest_expiresInDays`: `{count, plural, one {Expiră peste {count} zi} few {Expiră peste {count} zile} other {Expiră peste {count} de zile}}`
- `composer_editsLeft`: `{count, plural, one {Mai rămâne {count} editare} few {Mai rămân {count} editări} other {Mai rămân {count} de editări}}`
- `shareScreen_droppedItems`: `{count, plural, one {{count} element nu a putut fi distribuit.} few {{count} elemente nu au putut fi distribuite.} other {{count} de elemente nu au putut fi distribuite.}}`

`flutter gen-l10n` transformă `=1` în categoria `one`, care în română cuprinde doar 1. De aceea, `=1` este sigur. Unde șablonul are `one`, scrieți `one`. Nu scrieți `=1` și `one` în același mesaj, pentru că una dintre ramuri o înlocuiește pe cealaltă fără avertisment. Ramura `=0` este sigură, pentru că româna nu are categoria CLDR `zero`. O formulăm fără număr când sună mai bine: „Niciun dispozitiv asociat.”. „Niciun” și „nicio” se scriu într-un cuvânt.

`shareScreen_recipients` are în șablon ramurile `=1` și `=2`. În traducere le păstrăm. `=1` devine `one`, care cuprinde doar 1. `=2` devine `two`, o categorie pe care româna nu o are, așa că se aplică doar la 2. Substituentul {count} nu este necesar aici, pentru că sunt cel mult trei conversații, iar o listă mai lungă folosește `shareScreen_recipientsMore`: `{count, plural, =1 {Către: {first}} =2 {Către: {first} și {second}} other {Către: {first}, {second} și {third}}}`.

Unde nu urmează niciun substantiv, nu este nevoie de „de”. `shareScreen_recipientsMore` are o singură ramură `other`: `{rest, plural, other {Către: {first}, {second} și încă {rest}}}`.

Când un număr ar trebui să acorde un substantiv în afara unui mesaj de plural, sau când substantivul se acordă cu alt număr decât verbul, folosiți două puncte. `linkedDevicesScreen_deviceCountWithLimit` este „Dispozitive asociate: {count} din {maxDevices}.” și îi ajunge o singură ramură `other`. `editDialog_characters_remaining` este „Caractere: {characters}/{remaining}”.

Dacă textul este identic în toate formele, ajunge o singură ramură `other`.

## Air

„Air” nu se traduce și nu se declină. Nu primește niciodată articol sau desinență, nici direct, nici după cratimă: nu „Airul”, „Air-ul”, „Air-ului”, „lui Air”. Când propoziția cere articol, genitiv sau dativ, acestea trec pe un substantiv generic:

- „aplicația Air”: „în aplicația Air”, „Alăturați-vă aplicației Air”, „Deschideți aplicația Air pe dispozitivul vechi”, „această versiune a aplicației Air”
- „contul Air”: „Ștergeți contul Air”, „Conturile Air nu se mută automat pe dispozitive noi.”
- „contactul Air”: „Contact Air nou”, „contactele Air”
- „echipa Air”, când este vorba de oamenii care dezvoltă aplicația: „Contactați echipa Air”, „ajută echipa Air să remedieze erorile”

Ca subiect, „Air” stă singur: „Air se află într-o fază de acces limitat.”, „Air nu poate vedea niciodată conținutul conversațiilor.”. Un adjectiv sau un participiu nu se acordă cu „Air” singur, pentru că genul lui nu este stabilit. Atunci subiectul devine substantivul generic: „Echipa Air va fi notificată că această persoană ar putea trimite spam.”, nu „Air va fi notificat”.

Compusul pentru cont urmează modelul Android „Cont Google”, cu substantivul înaintea mărcii: „contul Air”. Spre deosebire de Android, „cont” se scrie cu literă mică, pentru că „Air account” nu este numele unui produs.

Traduceri fixe: „Air account” este „contul Air”, „Air contact” este „contact Air”, „on Air” este „în aplicația Air”, „Join Air” este „Alăturați-vă aplicației Air”, „Contact Air” este „Contactați echipa Air”, „Update Air” este „Actualizați aplicația Air”, „Share to Air” este „Distribuiți în aplicația Air”.

Numele magazinelor primesc și ele un substantiv generic. Microsoft tratează numele de produse netraduse ca nume proprii fără articol („fișierul Excel”): „Deschideți magazinul App Store și actualizați aplicația Air.”. La fel „magazinul Google Play” și „magazinul Microsoft Store”.

## Termeni de bază

| Termen | Sens | Context |
|--------|------|---------|
| **Air** | Numele aplicației | Nu se traduce și nu se declină. Articolul și cazul trec pe „aplicația”, „contul”, „contactul” sau „echipa” |
| **Cont** | Contul Air al utilizatorului | „contul Air”, „Creați un cont”. Neutru: „contul”, „conturile”. După modelul Android „Cont Google” |
| **Nume de utilizator** | Nume unic prin care alte persoane pot intra în contact cu utilizatorul | Doar pentru intrarea în contact. Ca în Android. Neutru, invariabil: „numele de utilizator” la singular și la plural |
| **Nume afișat** | Numele pe care ceilalți îl văd în conversații | Engl. „display name”. Nu este numele de utilizator. Nu „pseudonim” și nici „nume de profil” |
| **Conversație** | Schimb de mesaje între două sau mai multe persoane | Engl. „chat”. Ca în Android („Conversație de grup”). Feminin: „conversația”, „conversații”, „conversației”. Nu „chat”. Verbul „chat” este „a discuta”: „Să discutăm în aplicația Air” |
| **Contact** | Alt utilizator căruia îi puteți scrie | „contact Air”. Neutru: „contactul”, „contactele”, „contactului”. Nu „persoană de contact”, care în Android înseamnă agenda telefonului |
| **Membru** | Participant la o conversație de grup | În grupuri. Masculin generic, și pentru femei. Nu se folosește despre utilizator |
| **Persoană, persoane** | Engl. „person, people” | „Adăugați persoane”, „5 persoane”, „20 de persoane”. Și pentru „they” și „them” despre o singură persoană. „oameni” doar pentru oameni în general: „Prin numele de utilizator, oamenii intră în contact în aplicația Air.” |
| **Utilizator** | Oricine folosește Air | Substantivul generic implicit înaintea unui substituent. „Utilizator necunoscut” |
| **Aplicație** | Engl. „app” | „aplicația Air”. Nu „app” și nici „program” |
| **Fotografie de profil** | Imaginea pe care ceilalți o văd lângă numele afișat | Pentru grup „fotografia grupului”. Nu „poză” |

## Mesaje

| Termen | Sens | Context |
|--------|------|---------|
| **Mesaj** | Text, imagine sau fișier trimis într-o conversație | Neutru: „mesajul”, „mesaje”. „Mesaje noi”, „Nu există mesaje în această conversație” |
| **Ștergeți pentru mine**, **Ștergeți pentru toată lumea** | Ștergerea unui mesaj doar de pe propriile dispozitive sau pentru toți cei din conversație | „toată lumea” evită masculinul „toți” |
| **Ciornă** | Mesaj scris, dar netrimis | În lista de conversații |
| **Atașament** | Fișier sau imagine trimise împreună cu un mesaj | Neutru: „atașamentul”, „atașamente”. „Atașamentul a fost salvat” |
| **Scrieți** | Engl. „compose” | „Scrieți un e-mail”, „butonul de scriere” |
| **Editați** | Modificarea unui mesaj deja trimis | Eticheta „Editat”, „Istoricul editărilor”, „Ultima editare”, antetul „Editarea mesajului”. Engl. „change” este „Schimbați”: „Schimbați numele grupului”, „Schimbați numele afișat”. Engl. „rename” este „redenumiți” |
| **Răspundeți** | Răspunsul la un anumit mesaj | |
| **Reacționați** | Adăugarea unui emoji la un mesaj | Substantiv „reacție”. „{user} a reacționat cu {emoji}”, „Ați reacționat cu {emoji}” |
| **Emoji** | Caracter pictografic | Neutru, invariabil: „un emoji”, „Căutați emoji”, „Nu s-a găsit niciun emoji”. Nu „emoticon”. Engl. „skin tone” este „nuanța pielii” |
| **Grup** | Conversație cu mai mulți membri | Neutru: „grupul”, „grupuri”. Conversația însăși este „conversație de grup”, ca în Android. „mutual group chat” este „conversație de grup comună” |
| **Detalii** | Engl. „Info” în meniul unui mesaj | Scurt, ca sursa. Titlul ferestrei este „Detaliile mesajului” |
| **Către:** | Conversațiile în care merge conținutul distribuit | Engl. „To:” |

## Acțiuni și interfață

| Termen | Sens | Context |
|--------|------|---------|
| **Cerere de contact** | Cerere trimisă prin numele de utilizator sau printr-un grup | Engl. „contact request”. Feminin: „cererea”, „cereri”, „cererii”. Când este clar, doar „cerere”: „Retrageți cererea”. Nu „solicitare” |
| **A intra în contact** | Engl. „connect” despre oameni | „Alegeți un nume de utilizator prin care alte persoane pot intra în contact cu dvs.”, „persoanele cu care intrați în contact”. Starea este „a fi în contact”. Niciodată „conectați” sau „asociați” |
| **Adăugați** | Adăugarea unei persoane în grup sau în contacte | |
| **Eliminați** | Engl. „remove” | O persoană din grup, un nume de utilizator, o reacție, codurile folosite. Ca în Android („Elimină”). Nu traduce „delete” |
| **Ștergeți** | Engl. „delete” | Ștergerea definitivă a conținutului: mesaj, conversație, contact, cont, cerere de contact. Ca în Android („Șterge”). Nu traduce „remove” |
| **Părăsiți** | Ieșirea proprie dintr-un grup | „Părăsiți grupul”. Despre altă persoană „{user} a părăsit grupul”. Diferit de „eliminați”, care privește pe altcineva |
| **Blocați** | Oprirea mesajelor de la cineva | Starea „Blocat” |
| **Deblocați** | Anularea blocării | Același cuvânt pe butoane și în textul casetelor: „O puteți debloca oricând.” |
| **Dezactivați sunetul** | Oprirea notificărilor unei conversații | Ca în Android („Dezactivează sunetul”). Întrebarea „Dezactivați sunetul conversației?” privește conversația, nu notificările |
| **Activați sunetul** | Anularea dezactivării sunetului | Întotdeauna această expresie |
| **Asociați** | Accesul la cont pentru un alt dispozitiv | Doar pentru dispozitive: „Asociați un dispozitiv”, „Asociați cu un cont existent”, „asocierea”, „Dispozitive asociate”. Nu „conectați”, pe care Android îl folosește pentru „Dispozitive conectate” prin Bluetooth și care aici numește conexiunea la rețea. Android folosește „asociază” și pentru împerecherea Bluetooth. Air nu are Bluetooth, așa că termenii nu se ciocnesc în aplicație |
| **Disociați** | Retragerea accesului unui dispozitiv asociat | Engl. „unlink”. „Disociați dispozitivul”, „Disocierea nu a reușit.”. Nu „Eliminați” și nici „Deconectați” |
| **Conectați-vă** | Engl. „connect” la server sau la rețea și engl. „sign in” | „Se conectează...”, „conexiunea la rețea”, „Mai întâi conectați-vă la aplicația Air”. Ca în Android („Conectează-te”) și la Microsoft. Nu pentru oameni și nici pentru dispozitive |
| **Link** | Engl. „link” către o adresă web | Neutru: „linkul”, „linkuri”. „Deschideți linkul?”, „previzualizări ale linkurilor”. Ca la Microsoft. Nu se confundă cu „asociați” |
| **Acceptați** | Acceptarea unei cereri de contact | Imperativ plural, ca „Blocați” de pe aceeași cerere. Despre altă persoană „a acceptat”. Substantiv „acceptarea” |
| **Refuzați** | Refuzarea unei cereri de contact | Imperativ plural, ca „Acceptați”. Expeditorul nu este anunțat. În text „Cererea de contact va fi refuzată”, substantiv „refuzarea” |
| **Retrageți** | Anularea unei cereri de contact trimise | „Retrageți cererea”. Nu „Anulați”, care închide caseta |
| **Raportați spam** | Semnalarea unei persoane care trimite mesaje nedorite | Ca în Android („Raportează”). Confirmarea „Spam raportat” |
| **Alăturați-vă** | Engl. „join” | „Alăturați-vă aplicației Air” |
| **Atingeți** | Engl. „tap” | Ca în Android („Atinge”). Cu complement direct, fără „pe”: „Atingeți un dispozitiv pentru a-i edita numele.”. Telefoane și tablete, și în textul despre alt dispozitiv. Nu „apăsați” |
| **Faceți clic** | Engl. „click” | Cheile `_desktop`, ca la Microsoft: „Faceți clic pentru a copia”, „Faceți clic pe un dispozitiv pentru a-i edita numele.”. Nu „click” |
| **Buton** | Engl. „button” | „butonul de scriere” |
| **Căutați** | Engl. „search” în câmpul de căutare | Ca în Android („Caută”). „Căutați pachete”, „Căutați emoji” |
| **Introduceți**, **Tastați** | Engl. „enter” și „type” într-un câmp | „Introduceți codul numeric”, „Tastați un nume de utilizator...” |
| **Cratimă** | Caracterul „-” dintr-un nume de utilizator | Engl. „dash”. „Folosiți litere, cifre sau cratime.”. Nu „liniuță” |

## Fișiere și date

| Termen | Sens | Context |
|--------|------|---------|
| **Unități pentru octeți** | B, kB, MB, GB, TB, PB, EB, ZB, YB | Spațiu între număr și unitate, fără „de” |
| **Dimensiunea atașamentului** | Dimensiunea conținutului încărcat | „Dimensiunea maximă este {maxSize}” |
| **Încărcați** | Trimiterea unui fișier către server | Engl. „upload”. Substantiv „încărcarea”: „Încărcarea atașamentului nu a reușit.”. Diferit de „descărcați” pentru „download” |
| **Salvați** | Salvarea unui atașament pe dispozitiv | „Atașamentul a fost salvat” |
| **Distribuiți** | Trimiterea conținutului către altă aplicație sau într-o conversație | Ca în Android („Distribuie”). Jurnalele trimise echipei Air sunt „Trimiteți jurnalele”, ca în Android pentru rapoartele de eroare |
| **Copiați** | Copierea în clipboard | „S-a copiat în clipboard”, „Copiați tot” |
| **Clipboard** | Engl. „clipboard” | Ca în Android. Neutru: „în clipboard” |
| **Imagini** | Alegerea unei imagini din galerie | Ca în Android. „Cameră foto” pentru o fotografie nouă, „Alte fișiere” pentru restul |
| **Cameră foto** | Engl. „camera” | Ca în Android. Feminin: „camera foto” |
| **Bibliotecă foto** | Engl. „photo library” | Ca în iOS („Bibliotecă foto”, „Accesul la biblioteca foto”). Feminin: „biblioteca foto”. Doar în textele de permisiune iOS. Fotografiile rămân „fotografii”, nu „poze” ca în iOS |
| **GIF** | Imagine animată | Plural cu cratimă: „GIF-uri”, „GIF-urile”. „Limitați redarea automată a GIF-urilor” |

## Stare și timp

| Termen | Sens | Context |
|--------|------|---------|
| **Acum** | Momentul de față | Marcajul de timp al unui mesaj foarte nou |
| **{count} min** | Acum câteva minute | Scurt, fără punct |
| **Astăzi**, **Ieri** | Ziua de azi și ziua de ieri | Separatoare de dată în lista de mesaje |
| **Se trimite** | Mesajul este pe drum spre server | Starea mesajului, formă reflexivă impersonală |
| **Nu s-a trimis** | Mesajul nu a putut fi trimis | Starea mesajului |
| **Trimis** | Mesajul a ajuns pe server | Starea mesajului. Stările se acordă cu „mesaj”, neutru singular |
| **Livrat** | Mesajul a ajuns pe dispozitivul destinatarului | Starea mesajului |
| **Citit** | Destinatarul a citit mesajul | Starea mesajului |
| **Confirmări de citire** | Setarea care stabilește dacă starea de citire se partajează | |
| **Editat** | Mesajul a fost modificat după trimitere | Eticheta de lângă mesaj. „Editat pe {date}, la {time}” |
| **Expiră** | Expirarea unei cereri de contact | Ca în Android („Expiră pe”). „Expiră peste 3 zile”, „Expiră în mai puțin de un minut”, „Cererea de contact a expirat.”, „cererile de contact expirate” |
| **Verificat**, **Neverificat** | Starea unui contact după compararea codului de siguranță | Masculin-neutru singular, acord cu „contact”. Comutatorul este „Marcați contactul ca verificat”, deoarece „ca verificat” singur nu s-ar acorda cu niciun cuvânt |

## Setări și ajutor

| Termen | Sens | Context |
|--------|------|---------|
| **Profil și setări** | Ecranul cu setări | |
| **Profil** | Datele utilizatorului pe care le văd ceilalți | Neutru: „profilul” |
| **Setări** | Opțiunile aplicației | Ca în Android. Setările telefonului sau ale tabletei sunt „setările de sistem”, ca în Android („Setări de sistem”) |
| **Preferințe**, **Pentru dezvoltatori**, **Cont** | Secțiunile filei „Profil” | |
| **Profil** | Engl. fila „You” (`homeTab_profile`) | „Dumneavoastră” ar fi prea lung în bara de jos |
| **Dumneavoastră** | Engl. „You” despre utilizator | În lista de membri, în previzualizările conversațiilor și la reacții. Scris întreg, pentru că validatorul nu acceptă punctul din „Dvs.” |
| **Note personale** | Conversația cu note între propriile dispozitive | Engl. „Notes to self” |
| **Cod de siguranță** | Codul pe care două contacte îl compară pentru a confirma că nimeni nu interceptează conversația | Neutru: „codul de siguranță”, „Dacă codurile coincid, …” |
| **Criptare end-to-end** | Engl. „end-to-end encryption” | Adjectiv „criptat end-to-end”: „Mesajele sunt criptate end-to-end pe toate dispozitivele.”. Nu „criptare integrală”, care se poate citi „criptare completă” |
| **Cod de invitație** | Codul necesar pentru a vă alătura aplicației Air | Întotdeauna „cod de invitație”. Plural „coduri de invitație” |
| **Dispozitive** | Engl. rândul „Devices” | Ca în Android. Neutru: „dispozitivul”, „dispozitive” |
| **Dispozitive asociate** | Celelalte dispozitive care au acces la același cont | Dispozitivul curent este „Acest dispozitiv”, ca în Android |
| **Limita de dispozitive** | Numărul maxim de dispozitive asociate cu un cont | „S-a atins limita de dispozitive”, după modelul Android „S-a atins limita de date mobile” |
| **Cod QR** | Cod pentru asocierea unui dispozitiv | Ca în Android. Engl. „scan” este „scanați”: „Scanați codul QR” |
| **Cod numeric** | Cod format doar din cifre pentru asocierea unui dispozitiv | „Introduceți codul numeric” |
| **Server** | Computerul pe care se află contul | Neutru: „serverul”, „servere”. Cu „pe”: „pe server”. Câmpul serverului afișează „NUME DE DOMENIU” |
| **Client** | Engl. „client” | Doar în textele tehnice. În rest „versiunea aplicației” |
| **Notificări** | Engl. „notifications” | Ca în Android. Engl. „push notifications” este „notificări push” |
| **Jurnale** | Jurnale de diagnosticare | Engl. „logs”. Ca în Android („Jurnale de apeluri”). Nu „loguri” |
| **Ajutor** | Ajutor și asistență | Ca în Android |
| **Contactați echipa Air** | Contactarea echipei de asistență | |
| **Licențe** | Informații juridice despre componentele open source | Ca în Android |
| **Informații despre versiune** | Detalii tehnice despre versiunea aplicației | |
| **Actualizați**, **actualizare** | Instalarea unei versiuni noi a aplicației | Ca în Android. „Actualizați aplicația Air”, „Este necesară o actualizare” |
| **Resetați** | Readucerea dispozitivului la starea inițială după ștergerea contului | „Acest dispozitiv a fost resetat.” |
| **Condițiile de utilizare** | Engl. „Terms of Use” | Majusculă doar la primul cuvânt |
| **OK** | Engl. butonul „Okay” | Ca în Android |

## Pentru traducător

- **Air** nu se traduce și nu se declină. Articolul și cazul trec pe „aplicația”, „contul”, „contactul” sau „echipa”: „în aplicația Air”, „contul Air”
- **Numele de utilizator** servește la găsirea oamenilor, **numele afișat** la recunoașterea lor în conversații
- **Eliminați** și **ștergeți** urmează verbul englez. „Remove” este întotdeauna „eliminați”, „delete” este întotdeauna „ștergeți”
- **A intra în contact** și **cererea de contact** privesc oamenii, **asociați** și **disociați** privesc dispozitivele, **conectați-vă** privește serverul, rețeaua și autentificarea, iar **link** privește adresele web. Termenii nu se amestecă. Pe ecranul de asociere, „Connecting...” este „Se conectează...”, iar „Linking...” este „Se asociază...”. O propoziție cu ambele idei se reformulează: „Alegeți serverul prin care doriți să asociați dispozitivul.”
- **Blocați** și **deblocați** sunt aceleași în toate textele, inclusiv în casete
- Butoanele sunt la imperativ plural („Ștergeți”, „Acceptați”, „Refuzați”). Titlurile formulate ca întrebare sunt la indicativ prezent („Ștergeți mesajul?”). Toate celelalte texte se adresează cu „dumneavoastră”
- Niciun adjectiv, participiu sau substantiv cu gen despre utilizator: „Sigur doriți să …?”, „Ați șters”, „Nu mai participați”
- Trecutul altei persoane este perfectul compus („a adăugat”), care nu are gen. Pasivul despre o persoană primește substantivul generic: „Utilizatorul {user1} a fost adăugat în conversație”
- Articolul, genitivul și dativul trec pe substantivul generic din fața substituentului: „utilizatorului {displayName}”. Nimic nu se lipește de un substituent sau de Air
- Ramura `other` (de la 20 la 100 și așa mai departe) cere „de”: „20 de mesaje”, dar „3 mesaje”. Ramura `few` lipsește din engleză și trebuie adăugată
- Literele ș și ț au virgulă dedesubt, niciodată sedilă
- Dispozitivul și serverul primesc „pe”, aplicația primește „în”: „pe dispozitivul vechi”, „pe server”, „în aplicația Air”
- Cererea se trimite unei persoane la dativ („utilizatorului {displayName}”), iar unui nume de utilizator cu „către”: „Ați trimis o cerere de contact către numele de utilizator {username}.”
- Cuvântul 'delete' din `deleteAccountScreen_confirmationInputLabel` rămâne netradus, între apostrofuri drepte
- Dacă textul englez s-a schimbat, traduceți-l din nou în loc să corectați traducerea veche
