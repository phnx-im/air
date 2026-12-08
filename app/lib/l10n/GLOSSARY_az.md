# Lokallaşdırma lüğəti (azərbaycanca)

Bu lüğət tərcümələrin ardıcıl olması üçün Air interfeysinin əsas terminlərini müəyyən edir.

`app_en.arb` şablonu hər mətnin nə dediyini müəyyən edir. Bu lüğət isə həmin mətnin hansı terminlərlə deyildiyini müəyyən edir. Şablon ilə lüğət bir-birinə zidd olarsa, onlardan birini özünüz seçməyin, ziddiyyəti bildirin.

## Variant

Air Azərbaycan Respublikasının ədəbi dilindən (Şimali Azərbaycan dili) latın əlifbası ilə istifadə edir. Yazı qaydaları üçün "Azərbaycan dilinin orfoqrafiya lüğəti" (Bakı, 2004) və Microsoft-un azərbaycan dili üzrə üslub bələdçisi əsas götürülür. Tərcümənin kodu `az`, faylı `app_az.arb` olur. Dil seçicisində dilin adı "Azərbaycanca" kimi görünür.

Bir dil variantı öz ARB faylını və öz lüğətini alır. Əsas dillə qarışdırılmır.

Azərbaycan əlifbasının hərfləri tam yazılır: ə, ğ, ı, ö, ü, ş, ç. "Ə" hərfi "e" və ya "ä" ilə əvəz edilmir. Nöqtəli və nöqtəsiz i fərqli hərflərdir. "i" hərfinin böyüyü "İ", "ı" hərfinin böyüyü "I" olur: "İstifadəçi adı", "DOMEN ADI".

Türk dilinin sözləri və yazılışı götürülmür. Türk dilində "kişi" sözü "şəxs" deməkdir, Azərbaycan dilində isə yalnız kişi cinsindən olan insanı bildirir. Türkcə "sohbet", "güvenlik", "silinsin mi?" əvəzinə "söhbət", "təhlükəsizlik", "silinsin?" yazılır.

Üslub sadə və səmimi olur. Microsoft-un üslub bələdçisi də bunu tələb edir. Dəftərxana ifadələrindən ("həyata keçirilir", "nəzərinizə çatdırırıq") qaçının.

## Müraciət

Air istifadəçiyə bütün mətnlərdə "siz" deyə müraciət edir. Android və Microsoft da belə edir. Müraciət mətndən mətnə dəyişmir.

Cümlənin ortasında "siz" əvəzliyi və onun formaları kiçik hərflə yazılır: siz, sizin, sizə, sizi, sizdən, sizinlə. Feilin şəxs şəkilçisi və ya ismin mənsubiyyət şəkilçisi şəxsi göstərirsə, əvəzlik buraxılır: "Yenidən cəhd edin.", "Air hesabınız silindi.". "Sizin Air hesabınız" yazılmır. Əvəzlik yalnız qarşılaşdırma üçün qalır: "Bir cihaz əlaqələndirdiyiniz zaman mesajlarınız yenə şifrələnmiş qalır və onları yalnız siz oxuya bilərsiniz."

Forma mətnin növündən asılıdır:

- Hərəkəti adlandıran düymələr, menyu elementləri, açarlar və qeyd qutuları feil kökü ilə yazılır, Microsoft-un üslub bələdçisində və Azərbaycan dilindəki mesajlaşma tətbiqlərində olduğu kimi: "Sil", "Ləğv et", "Göndər", "Blokla", "Yenidən cəhd et", "Enter ilə göndər". Bu, interfeysdə yerləşmiş qaydadır və "siz" müraciəti ilə zidd deyil. Android və Flutter-in öz düymələri çox vaxt "-in" forması ilə yazılır ("Ləğv edin", "Kopyalayın"). Air feil kökünü saxlayır, feillər isə Flutter-dəki ilə eynidir.
- İstifadəçinin özü haqqında danışdığı qeyd qutusu birinci şəxsdə yazılır: "Bu cihazı əlaqələndirmək istəyirəm."
- Əlaqə formasındakı mövzu variantları əmr deyil, cümlə və ya isimdir. Seçilən variant Air komandasına gedən e-poçtun mövzusu olur, əmr isə komandaya göstəriş kimi oxunardı: "Nəsə işləmir", "Sualım var", "Funksiya təklifi", "Digər".
- Təlimatlar, ipucuları, izahlar, xəta mesajları və bütün digər mətnlər "-in" əmr forması ilə yazılır (-ın, -in, -un, -ün): "Yenidən cəhd edin.", "Dəvət kodunuzu daxil edin...", "Kopyalamaq üçün toxunun". "-ınız" forması ("ediniz", "daxil ediniz") işlədilmir, çünki rəsmi və soyuq oxunur.
- Sual şəklindəki təsdiq başlığı sual ədatı olmadan "-ılsın" məchul əmr forması ilə yazılır, Android və Azərbaycan dilindəki mesajlaşma tətbiqlərində olduğu kimi: "Mesaj silinsin?", "Söhbət silinsin?", "{displayName} bloklansın?", "Keçid açılsın?". "Silinsinmi?" yazılmır.
- Hərəkəti adlandıran və sual olmayan pəncərə başlığı düymə kimi feil kökü ilə yazılır: "Üzvü çıxar", "Qrup adını dəyişdir", "Qrupu tərk et", "Cihazla əlaqəni kəs", "Air kontaktını sil", "Hesabımı sil". Başlıq və düymə eyni ola bilər: "Üzvü çıxar".
- İstifadəçidən nəsə etməyi xahiş edən addım və ya kart başlığı "-in" forması ilə yazılır: "Dəvət kodunu daxil edin", "Profilinizi yaradın", "İstifadəçi adı əlavə edin", "Air tətbiqini yeniləyin". Ona görə də "Add username" pəncərə başlığı "İstifadəçi adı əlavə et", qeydiyyat addımındakı "Add a username" başlığı isə "İstifadəçi adı əlavə edin" olur.
- Bölmə başlıqları və ayar sətirləri isimdir: "Hesab", "Oxunma bildirişləri", "Dəvət kodları", "Cihazlar".
- Davam edən prosesi bildirən və üç nöqtəsi olmayan başlıq indiki zamanda cümlədir: "Deleting your account" "Hesabınız silinir" olur.
- Hədəf söhbəti soruşan "Send to…" başlığı düymə kimi feil kökü ilə yazılır: "Göndər…". "Göndərilir…" statusdur və məzmunun artıq göndərildiyini bildirir.

Tez-tez işlənən düymələr: "Ləğv et", "OK", "Yadda saxla", "Bağla", "Aç", "Göndər", "Kopyala", "Paylaş", "Təsdiq et", "Yarat", "Əlavə et", "Növbəti", "Hazırdır", "Yoxla", "Yenilə", "Yenidən yüklə", "Hamısına bax".

Sistem mesajları və hadisələr şühudi keçmiş zamanda yazılır: "{user1}, {user2} istifadəçisini əlavə etdi", "Bu mesajı sildiniz.", "{displayName} kontakt sorğunuzu qəbul etdi.". Vəziyyət bildirən işarələr və tarixli yazılar "-ıb" forması ilə yazılır: "Bloklanıb", "Doğrulanıb", "{date} {time} tarixində göndərilib".

Sabit ifadələr:

- "Are you sure you want to …" "… istədiyinizə əminsiniz?" olur: "Bağlamaq istədiyinizə əminsiniz?", "{chatName} qrupunu tərk etmək istədiyinizə əminsiniz?"
- "Failed to …" və "Couldn't …" məsdər və "mümkün olmadı" ilə yazılır. Tamamlıq təsirlik haldadır: "Mesajı göndərmək mümkün olmadı. Yenidən cəhd edin.", "Profili yeniləmək mümkün olmadı".
- Mübtədası olan "… couldn't be …" "-a bilmədi" olur: "Bəzi şəxslər əlavə edilə bilmədi", "Air hesabınız silinə bilmədi. Yenidən cəhd edə bilərsiniz."
- "Linking failed" kimi isimli başlıq "… uğursuz oldu" olur: "Əlaqələndirmə uğursuz oldu", "Adın dəyişdirilməsi uğursuz oldu.", "Əlaqənin kəsilməsi uğursuz oldu.". "Failed to send" statusu "Göndərilmədi" olur.
- "Something went wrong" "Xəta baş verdi" olur, Android-də olduğu kimi. "Something went wrong on our end." "Bizim tərəfdə xəta baş verdi." olur. "An unknown error occurred." "Naməlum xəta baş verdi." olur.
- "Try again" düymədə "Yenidən cəhd et", təlimatda "Yenidən cəhd edin." olur.
- "…, then try again." "-ıb" feili bağlaması ilə yazılır: "Kodunuzu yoxlayıb yenidən cəhd edin.", "Bir az gözləyib yenidən cəhd edin.", "Şəbəkə bağlantısını yoxlayıb yenidən cəhd edin."
- "If turned on, …" "Aktiv olduqda, …" olur: *Aktiv olduqda, klaviaturadakı "Enter" düyməsi mesajı göndərir.*
- "… is not available" "… əlçatan deyil" olur, Android-də olduğu kimi: "Kamera əlçatan deyil.", "Qoşma artıq əlçatan deyil."
- "Copied to clipboard" "Mübadilə buferinə kopyalandı" olur.
- "Learn more." "Ətraflı məlumat." olur.
- "Tap to …" "…-maq üçün toxunun" olur: "Kopyalamaq üçün toxunun". Kompüterdə "Kopyalamaq üçün klikləyin".
- Məqsəd bildirən "To …, …" "…-maq üçün …" olur: "QR kodunu skan etmək üçün sistem ayarlarında Air tətbiqinə kameradan istifadə etməyə icazə verin."
- "(required)" "(məcburi)", "(optional)" "(istəyə bağlı)", "(unavailable)" "(əlçatan deyil)" olur.
- Davam edən hərəkət indiki zamanda məchul və ya təsirsiz feil və üç nöqtə ilə yazılır: "Göndərilir…", "Qoşulur...", "Əlaqələndirilir...", "Yüklənir: {current}/{total}…". Şablonda üç nöqtə yoxdursa, tərcümədə də olmur: "Göndərilir".
- İngilis mətnində "please" yoxdursa, tərcüməyə "zəhmət olmasa" əlavə edilmir. Varsa, buraxıla bilər, çünki "-in" forması artıq nəzakətlidir: "Hazırda dəvət kodumuz qalmayıb, bir az sonra yenidən cəhd edin."
- "want" "istəmək", "can" "-a bilmək" olur: "Yenidən cəhd edə bilərsiniz."

Şablon belə edirsə, Air özü haqqında birinci şəxsin cəmində danışır: "Air tətbiqinin problemsiz işləməsi üçün qısa müddətdə yaradıla bilən hesabların sayını məhdudlaşdırırıq."

İstifadəçinin dostlarına göndərdiyi mətn (mübadilə buferinə kopyalanan dəvət) heç kimə müraciət etmir. Birinci şəxsin cəmi və şəxssiz quruluş işlədilir: "Air tətbiqində söhbət edək: https://air.ms/download. Dəvət kodu: {code}." və "Qoşulmaq üçün bu dəvət kodlarından biri lazımdır:". Air komandasına yazılan sətir "siz" ilə müraciət edir: "Problemimi araşdırmağınıza kömək edəcək jurnallar: {url}".

## Qrammatik cins

Azərbaycan dilində qrammatik cins yoxdur. Feil, sifət və əvəzlik insanın kişi və ya qadın olmasından asılı olaraq dəyişmir, ona görə də bu mövzuda əlavə qayda yoxdur. İngilis dilində bir şəxs üçün işlənən "they" və "them" "o", "onu", "ona", "ondan" olur. "O" əşyaya da aid edilə bilirsə, "bu şəxs" yazılır.

## Hallanma və yer tutucular

Azərbaycan dilində şəkilçilər adın son səsindən və saitindən asılıdır: Anarı, Leylanı, Gülü, Murada. Tətbiq yer tutucuya hansı adın düşəcəyini bilmir. Xarici adların, emojilərin və rəqəmlərin necə oxunduğunu yazılışından bilmək olmur. Bu, profil adlarına, qrup və söhbət adlarına, cihaz adlarına və istifadəçi adlarına aiddir. Ona görə də:

- Yer tutucuya heç bir şəkilçi artırılmır, nə birbaşa, nə defisdən, nə də apostrofdan sonra. Rəqəm yer tutucuları da buraya daxildir. "{displayName}-ı", "{displayName}'a", "{groupName}da", "{count}-dan" yazılmır.
- Şəkilçini yer tutucudan sonra gələn ümumi isim alır, ad isə dəyişmir: "{displayName} istifadəçisini", "{groupName} qrupunda", "{deviceName} cihazının", "{username} istifadəçi adına", "{date} {time} tarixində".
- Standart ümumi isim "istifadəçi" sözüdür. İngilis mətni "contact" deyirsə, "kontakt" işlədilir: "{displayName} adlı Air kontaktınızı". Qrup adından sonra "qrup", ingilis mətni "group chat" deyirsə, "qrup söhbəti" gəlir. Söhbət adından sonra "söhbət", cihaz adından sonra "cihaz", istifadəçi adından sonra "istifadəçi adı" gəlir.
- Qısa forma standartdır: "{displayName} istifadəçisini". İngilis mətni "named" deyirsə və ya ümumi isim bir sözdən uzundursa, "adlı" işlədilir: "{device} adlı yeni cihazı", "{displayName} adlı Air kontaktınızı", "{chatName} adlı yeni qrup söhbətini".
- Ad mübtədadırsa, şəkilçi almır və ümumi isimə ehtiyac yoxdur: "{displayName} kontakt sorğunuzu qəbul etdi.", "{senderName} bu mesajı sildi.", "{user1} söhbətə əlavə edildi".
- Mübtəda olan addan dərhal sonra başqa ad gəlirsə, mübtədadan sonra vergül qoyulur: "{user1}, {user2} istifadəçisini əlavə etdi". Mümkünsə, iki adın arasına başqa söz qoyulur: "{displayName} sizə {username} istifadəçi adınız vasitəsilə kontakt sorğusu göndərdi."
- Sual şəklindəki təsdiq başlıqlarında ad məchul feilin mübtədası olur: "{displayName} bloklansın?", "{displayName} blokdan çıxarılsın?". Bu quruluş yalnız təsdiq başlıqlarında işlədilir. Digər mətnlərdə cümlə ingilis mətnindəki quruluşu saxlayır.
- Ayrı yazılan köməkçi sözlər yer tutucudan sonra gələ bilər: "ilə", "üçün", "kimi", "qədər", "sonra", "olan", "olaraq". "İlə" yer tutucudan sonra həmişə ayrı yazılır, "-la/-lə" şəkilçisi kimi yox: "{emoji} ilə reaksiya verdi". Ümumi isimdən sonra da ayrı yazılır: "{displayName} istifadəçisi ilə".
- Formasını qonşu səsə görə dəyişən söz yer tutucudan dərhal sonra gəlmir. Azərbaycan dilində belə ayrı söz "da/də" ədatıdır. O, əvvəlki sözün saitinə uyğunlaşır. "Da/də" forması məlum olan sözdən sonra qoyulur: "{displayName} sizə {username} istifadəçi adınız vasitəsilə də kontakt sorğusu göndərdi." Sual ədatı "mı/mi/mu/mü" də dəyişir, lakin Air başlıqlarında işlədilmir. Başqa ayrı söz qonşu səsə görə dəyişmir. Yer tutucudan əvvəl gələn sözlər də dəyişmir.
- "-dır/-dir" xəbər şəkilçisi də yer tutucuya artırılmır. Cümlə başqa sözlə bitir və ya iki nöqtə işlədilir: "Qoşma çox böyükdür. İcazə verilən maksimum ölçü: {maxSize}. Qoşmanın ölçüsü: {actualSize}."
- Qrup adı dəyişəndə hər iki ad "olan" və "olaraq" sözləri ilə gəlir: "{user} qrupun {old_name} olan adını {new_name} olaraq dəyişdirdi".
- {message} mesaj mətni dırnaqda gəlir, ardınca "mesaj" ümumi ismi gəlir: *{user}, "{message}" mesajına {emoji} ilə reaksiya verdi*.
- Ad siyahısı ({memberNames}, {first}, {second}, {third}) mübtəda olur və ya iki nöqtədən sonra gəlir: "Kimə: {first} və {second}", "{groupName} qrupunuz yaradıldı, lakin {memberNames} əlavə edilə bilmədi."
- {termsOfUseLink} və {settingsLink} yer tutucuları öz açarlarındakı keçid mətni ilə doldurulur. Cümlənin tələb etdiyi şəkilçi bu keçid mətninə yazılır və mətn cümlədə hərfi-hərfinə görünür. `introScreen_termsLinkText` "İstifadə şərtlərimizi" (təsirlik hal) olur, cümlə isə "Hesab yaratmaqla {termsOfUseLink} qəbul edirsiniz." `invitationCodeScreen_notificationsLinkText` "bura toxunun" olur, cümlə isə "Push bildirişlərinə icazə vermək üçün {settingsLink}."
- {viewDevicesAction} ayrıca cümlədir və əvvəlki cümlədən sonra boşluqla gəlir: "Hesabınızla yeni cihaz əlaqələndirdiniz. {viewDevicesAction}"

| Yer tutucu | Ümumi isim | Hallanmış formalar | Nümunə |
|------------|------------|--------------------|--------|
| `{displayName}`, `{user}`, `{user1}`, `{user2}`, `{senderName}`, `{memberName}` | istifadəçi | istifadəçisini, istifadəçisinə, istifadəçisindən, istifadəçisinin, istifadəçisi ilə | `{displayName} istifadəçisini blokdan çıxarmasanız, ondan mesaj almayacaqsınız.` |
| İngilis mətni "contact" deyəndə `{displayName}` | kontakt | kontaktını, adlı Air kontaktınızı | `{displayName} adlı Air kontaktınızı silmək istədiyinizə əminsiniz?` |
| `{groupName}`, `{groupTitle}`, `{chatName}` (qrup) | qrup, qrup söhbəti | qrupunu, qrupunda, qrupundan, qrupunuz vasitəsilə, qrup söhbəti vasitəsilə, qrup söhbətindəki | `{displayName} sizə {groupName} qrup söhbəti vasitəsilə kontakt sorğusu göndərdi.` |
| `{chatTitle}` | söhbət | söhbətinə | `{chatTitle} söhbətinə mesaj yazın`. Başlıq şəxsin adı da ola bilər, bu formada da oxunur |
| `{device}`, `{deviceName}` | cihaz | cihazını, cihazının, cihazı ilə, adlı yeni cihazı | `{deviceName} cihazının adını dəyişdirmək mümkün olmadı.` |
| `{username}` | istifadəçi adı | istifadəçi adını, istifadəçi adına, istifadəçi adınız vasitəsilə | `{username} istifadəçi adına kontakt sorğusu göndərdiniz.` İngilis mətni "your username" deyirsə, mənsubiyyət şəkilçisi ümumi isimə artırılır: "istifadəçi adınız" |
| `{old_name}`, `{new_name}` | olan, olaraq | | `{user} qrupun {old_name} olan adını {new_name} olaraq dəyişdirdi` |
| `{message}` | mesaj, dırnaqda | mesajına | `"{message}" mesajına {emoji} ilə reaksiya verdiniz` |
| `{emoji}` | ayrı yazılan "ilə" | | `{user}, "{message}" mesajına {emoji} ilə reaksiya verdi` |
| `{date}`, `{time}` | tarix | tarixində | `{date} {time} tarixində əlaqələndirilib` |
| `{count}`, `{maxDevices}`, `{max}`, `{current}`, `{total}`, `{rest}` | saydan sonrakı isim | gün sonra, fayl, cihaz | `Bir dəfəyə ən çox {max} fayl paylaşa bilərsiniz.` |
| `{memberNames}`, `{first}`, `{second}`, `{third}` | mübtəda və ya iki nöqtə | | `Kimə: {first}, {second} və {third}` |
| `{code}`, `{codes}`, `{error}`, `{url}`, `{maxSize}`, `{actualSize}` | iki nöqtə | | `Dəvət kodunu yoxlamaq mümkün olmadı: {error}` |

## Böyük hərf

İngilis dilinin deyil, Azərbaycan dilinin yazı qaydaları keçərlidir. Başlıqlarda və düymələrdə yalnız birinci söz və xüsusi adlar böyük hərflə başlayır, ingilis şablonu hər sözü böyük hərflə yazsa belə: "Dəvət kodları", "Təhlükəsizlik kodu". Air, Enter kimi düymə adları, App Store, Google Play və Microsoft Store böyük hərfini saxlayır. "İstifadə şərtləri" kimi sənəd adlarında yalnız birinci söz böyük hərflə yazılır.

Həftənin günləri, aylar və dil adları kiçik hərflə yazılır: "Növbəti bazar ertəsinə qədər", "yanvar", "ingilis dili". Dil seçicisində "Azərbaycanca" böyük hərflə başlayır, çünki etiketin birinci sözüdür.

"siz" əvəzliyi cümlənin ortasında kiçik hərflə yazılır. "Siz" bölməsi böyük hərflə başlayır, çünki etiketin birinci sözüdür.

Mötərizədəki qısa qeyd cümlə deyilsə, kiçik hərflə yazılır: "İstifadəçi adı (istəyə bağlı)", "QR kodunu skan et (əlçatan deyil)".

Şablonda tamamilə böyük hərflə yazılan mətn tərcümədə də böyük hərflə yazılır: "DOMEN ADI". Tətbiq Azərbaycan dilinin böyük hərf qaydasını bilmir və "i" hərfini "I" edə bilər. Ona görə də böyük hərfli mətn fayla birbaşa böyük hərflə yazılır və "İ" ilə "I" fərqi saxlanılır.

Başlığı davam etdirən sətir kiçik hərflə başlayır. `sentContactRequest_toUsername` və `sentContactRequest_viaGroup` yer tutucu ilə başlayır: "{username} istifadəçi adına", "{groupName} qrupunuz vasitəsilə".

## Durğu işarələri

Dırnaq işarəsi düz "…" işarəsidir (U+0022). Microsoft-un üslub bələdçisi düz dırnağı üstün tutur, Android və Azərbaycan dilindəki mesajlaşma tətbiqləri də belə yazır. ARB faylında dırnaq `\"` kimi yazılır. İngiliscə "..." və “...” tərcümədə "..." olur. İstisna `deleteAccountScreen_confirmationInputLabel` mətnidir. Oradakı 'delete' sözü tərcümə edilmir və düz tək dırnaqda qalır, çünki tətbiq yazılan sözü məhz bununla müqayisə edir: "Təsdiqləmək üçün 'delete' yazın." Düymə "Təsdiq et" olur, cümlənin içində isə "təsdiqləmək" feili də işlədilə bilər.

Cümlədə düymə, bölmə və ya variant adı şablonda dırnaqsız olsa belə dırnaqda yazılır. Dırnaqdan sonra şəkilçi gəlmir. Şəkilçini ardınca gələn ümumi isim alır: düymə üçün "düyməsi", bölmə və sətir üçün "bölməsi", bir neçə etiket arasından seçim üçün "variantı":

- *{username} istifadəçi adı mövcuddur. Kontakt sorğusu göndərmək üçün "Göndər" düyməsinə toxunun.*
- *Kompüterdən və ya kamerası xarab olan cihazdan istifadə edirsinizsə, "Rəqəmli kodu daxil et" variantını seçin.*

Menyu yolunda hər element ayrıca dırnaqda yazılır, ayırıcı isə şablondakı kimi qalır, məsələn > işarəsi və ya ox işarəsi. Yoldan sonra "bölməsi" gəlir: *Köhnə cihazınızda Air tətbiqini açın, "Siz" > "Cihazlar" bölməsinə keçin, sonra "Cihaz əlaqələndir" düyməsinə toxunun.* Klaviatura düymələrinin adı dırnaqsız yazılır. Şablonda dırnaq varsa, qalır: *Aktiv olduqda, klaviaturadakı "Enter" düyməsi mesajı göndərir.*

Mətn mənbə ilə eyni işarə ilə bitir: nöqtə, sual, nida və ya iki nöqtə. Mənbədə son işarə yoxdursa, tərcümədə də olmur. Nida işarəsi şablonda varsa, qalır.

Üç nöqtə şablondakı kimi yazılır. Şablonda üç ayrı nöqtə "..." varsa, tərcümədə də var. Bir simvol "…" varsa, tərcümədə də o olur. Microsoft və Android-də olduğu kimi üç nöqtədən əvvəl boşluq qoyulmur: "Göndərilir…", "Ad əlavə edin...".

İki nöqtədən əvvəl boşluq qoyulmur, sonra bir boşluq qoyulur. İki nöqtədən sonra kiçik hərflə davam edilir. Xüsusi ad, yer tutucu və tam cümlə istisnadır.

Vergül qaydaları:

- Önə çəkilmiş şərt və zaman budaq cümləsindən sonra vergül qoyulur: "Aktiv olduqda, …", "Silsəniz, söhbət və onun mesaj tarixçəsi də silinəcək."
- "lakin", "amma" və "ki" bağlayıcılarından əvvəl vergül qoyulur: "{groupName} qrupunuz yaradıldı, lakin {memberName} əlavə edilə bilmədi."
- Mübtəda olan "o" şəxs əvəzliyindən sonra vergül qoyulur: "{displayName} istifadəçisindən mesaj almayacaqsınız və o, profilinizdəki dəyişiklikləri görə bilməyəcək."
- "üçün" ilə bitən məqsəd ifadəsindən sonra vergül qoyulmur: "Kopyalamaq üçün toxunun".
- Mübtədadan sonra vergül yalnız ardınca başqa ad gəlirsə qoyulur ("Hallanma və yer tutucular" bölməsinə baxın).

İngiliscə uzun tire cümlənin ortasında vergül və ya mötərizə ilə əvəz edilir. Nöqtəli vergül işlədilmir.

Abbreviaturalara şəkilçi defislə artırılır: "GIF-lər". Air üçün bu qayda keçərli deyil.

"Hamısı · {total}" mətnindəki orta nöqtə qalır.

## Rəqəmlər və ölçü vahidləri

Rəqəmlə ölçü vahidi arasında boşluq qoyulur: "5 MB". Bayt vahidləri Android-də olduğu kimi latın hərfləri və böyük K ilə yazılır: B, KB, MB, GB, TB, PB, EB, ZB, YB. Onluq ayırıcı vergüldür və onu tətbiq formatlaşdırır. `attachmentSize` mətnində sıra və boşluq şablondakı kimi qalır: "{size} {byteUnit}".

Dəqiqə üçün vaxt işarəsi "{count} dəq" olur, sonunda nöqtə yoxdur. Microsoft və Android "dəq." yazır, lakin mənbə mətndə son nöqtə yoxdur və yoxlama sonda ixtisar nöqtəsini qəbul etmir.

Şablondakı rəqəmlər rəqəm olaraq qalır: "Minimum 5 simvol", "ən çoxu 63 simvol", "10 dəfə", "24 saat ərzində", "1 saat", "8 saat".

Rəqəm yer tutucusuna şəkilçi artırılmır. Şəkilçini rəqəmdən sonra gələn isim alır: "Müddəti {count} gün sonra bitir", "Bir dəfəyə ən çox {max} fayl paylaşa bilərsiniz.", "{count}/{maxDevices} cihaz əlaqələndirilib.". "{count}-dan" və ya "{count}-cü" yazılmır.

Tarix və saat "tarixində" sözü ilə birləşir: "{date} {time} tarixində göndərilib". Tarixi və saatı tətbiq formatlaşdırır.

## Tək və cəm

Azərbaycan dili CLDR-də `one` və `other` kateqoriyalarından istifadə edir. `one` yalnız 1 rəqəmini əhatə edir. Saydan sonra isim tək qalır: "1 cihaz", "5 cihaz". Feil də tək qalır: "{count} element paylaşıla bilmədi." Ona görə də `one` və `other` qollarının mətni eynidirsə, yalnız `other` qolu yazılır. Mənbədə ayrıca ifadə edilən `=0`, `=1` və `=2` qolları saxlanılır. `other` qolu məcburidir, onsuz yoxlama uğursuz olur.

`=1` qolu təhlükəsizdir, çünki `one` yalnız 1 rəqəmini əhatə edir. `=0` qolu da təhlükəsizdir, çünki Azərbaycan dilində CLDR `zero` kateqoriyası yoxdur. `=0` qolu daha yaxşı oxunursa, rəqəmsiz yazılır: "Əlaqələndirilmiş cihaz yoxdur."

Nümunələr:

- `linkedDevicesScreen_deviceCount`: `{count, plural, =0 {Əlaqələndirilmiş cihaz yoxdur.} other {{count} cihaz əlaqələndirilib.}}`
- `linkedDevicesScreen_deviceCountWithLimit`: `{maxDevices, plural, other {{count}/{maxDevices} cihaz əlaqələndirilib.}}`
- `groupDetails_memberCount`: `{count, plural, other {{count} nəfər}}`
- `contactRequest_expiresInDays`: `{count, plural, other {Müddəti {count} gün sonra bitir}}`
- `composer_editsLeft`: `{count, plural, other {{count} redaktə qalıb}}`
- `licensesScreen_packageCount`: `{count, plural, =0 {Paket yoxdur} other {{count} paket}}`
- `shareScreen_droppedItems`: `{count, plural, other {{count} element paylaşıla bilmədi.}}`
- `shareScreen_tooManyAttachments`: `{max, plural, other {Həddən çox fayl. Bir dəfəyə ən çox {max} fayl paylaşa bilərsiniz.}}`
- `groupCreationDetails_membersNotAddedOthers`: `{memberNames} və {count, plural, other {daha {count} nəfər}}`

`shareScreen_recipients` şablonda `=1` və `=2` qollarına malikdir. Tərcümədə onlar qalır. `flutter gen-l10n` onları `one` və `two` arqumentlərinə çevirir. Azərbaycan dilində `one` yalnız 1 rəqəmini əhatə edir, `two` kateqoriyası isə yoxdur. Ona görə də bu qollar yalnız 1 və 2 söhbət üçün göstərilir: `{count, plural, =1 {Kimə: {first}} =2 {Kimə: {first} və {second}} other {Kimə: {first}, {second} və {third}}}`. Üçdən çox söhbət olduqda `shareScreen_recipientsMore` işlədilir: `{rest, plural, other {Kimə: {first}, {second} və daha {rest} söhbət}}`.

"Let's chat" "söhbət edək" olur.

## Air

"Air" tərcümə edilmir və heç vaxt şəkilçi qəbul etmir, nə birbaşa, nə defisdən, nə də apostrofdan sonra. "Airə", "Air'ə", "Air-da", "Air-ın", "Airlə" yazılmır. Bu, Microsoft və Android-in təcrübəsindən fərqlidir. Onlar məhsul adlarına şəkilçini defislə artırır: "Microsoft-un", "Android-ə".

Air sözü yalnız mübtəda kimi və birləşmənin birinci tərəfi kimi tək durur: "Air məhdud giriş mərhələsindədir.", "Air heç vaxt heç bir söhbətin məzmununu görə bilməz.", "Air hesabı". Digər hallarda Air sözündən sonra ümumi isim gəlir və şəkilçini o alır:

- Tətbiq üçün "Air tətbiqi": "Air tətbiqini", "Air tətbiqinə", "Air tətbiqində", "Air tətbiqindən", "Air tətbiqinin", "Air tətbiqi ilə", "Air tətbiqi üçün". Nümunə: *Davam etmək üçün Air tətbiqini yeniləyin.* və *Mövcud cihazınızda Air tətbiqini açın, sonra "Siz" > "Cihazlar" bölməsinə keçin.*
- Tətbiqi hazırlayan insanlar üçün "Air komandası": "Air komandası ilə əlaqə", "Air komandasına bu şəxsin spam göndərə biləcəyi barədə məlumat veriləcək.", "Jurnalları paylaş (bu, Air komandasına xətaları düzəltməyə kömək edir)".
- "Air hesabı" və "Air kontaktı" birləşmələrində şəkilçini ikinci söz alır: "Air hesabınız", "Air hesabını sil", "Air kontaktlarınız", "Yeni Air kontaktı". Bu birləşmə Android-in "Google Hesabı" nümunəsinə uyğundur. "hesabı" kiçik hərflə yazılır, çünki "Air hesabı" məhsul adı deyil.

"İlə" və "üçün" kimi köməkçi sözlər də Air sözündən sonra deyil, ümumi isimdən sonra gəlir: "Air tətbiqi ilə paylaş", "Air tətbiqi üçün push bildirişlərinə icazə verməmisinizsə, bu ekranı görməyinizin səbəbi bu da ola bilər." "Da/də" ədatı Air sözündən dərhal sonra gəlmir: "Bu o deməkdir ki, sizdən başqa heç kim, hətta Air komandası da onları oxuya bilməz."

Sabit tərcümələr: "Air account" "Air hesabı", "Air contact" "Air kontaktı", "on Air" "Air tətbiqində", "Join Air" "Air tətbiqinə qoşul", "Contact Air" "Air komandası ilə əlaqə", "Share to Air" "Air tətbiqi ilə paylaş", "Update Air" başlıqda "Air tətbiqini yeniləyin" olur.

Mağaza adları da ümumi isim alır: "App Store mağazasını açın və Air tətbiqini yeniləyin.", "Google Play mağazasını", "Microsoft Store mağazasını".

## Əsas terminlər

| Termin | Mənası | Kontekst |
|--------|--------|----------|
| **Air** | Tətbiqin adı | Tərcümə edilmir və şəkilçi qəbul etmir. Şəkilçini ümumi isim alır: "Air tətbiqində", "Air hesabı" |
| **Hesab** | İstifadəçinin Air hesabı | "Air hesabı", "Air hesabınız", "Hesab yarat". Android-in "Google Hesabı" nümunəsinə uyğundur. "Profil" deyil |
| **İstifadəçi adı** | Başqalarının sizinlə əlaqə saxlamaq üçün istifadə etdiyi unikal ad | Yalnız şəxsləri tapmaq üçün. Cəmi "istifadəçi adları", təsirlik hal "istifadəçi adını" |
| **Profil adı** | Söhbətlərdə başqalarının gördüyü ad | İngiliscə "display name". İstifadəçi adından fərqlidir. Cümlənin ortasında kiçik hərflə: "profil adınız". "Görünən ad", "ekran adı" və ya "ləqəb" deyil |
| **Söhbət** | İki və ya daha çox şəxs arasındakı yazışma | İngiliscə "chat". Cəmi "Söhbətlər", feil "söhbət etmək". Android-də olduğu kimi. "Çat" və ya "danışıq" deyil |
| **Kontakt** | Mesaj yaza biləcəyiniz başqa istifadəçi | İngiliscə "contact". "Air kontaktı", "Air kontaktlarınız". Android-də olduğu kimi. "Əlaqə" deyil, çünki "əlaqə" şəxslərlə əlaqə saxlamaq üçündür |
| **Üzv** | Qrup söhbətinin iştirakçısı | "Üzv əlavə et", "Qrup üzvləri". "Member(s)" cəm ilə tərcümə edilir: "üzvləri" |
| **Şəxs**, **insanlar**, **nəfər** | İngiliscə "person, people" | Müəyyən şəxs üçün "şəxs": "bu şəxs", "Bəzi şəxslər əlavə edilə bilmədi". Ümumən insanlar üçün "insanlar": "Air tətbiqində insanlar istifadəçi adları vasitəsilə əlaqə saxlayır.". Saydan sonra "{count} nəfər". "Add people" "Şəxs əlavə et" olur. "Kişi" deyil |
| **İstifadəçi** | Air tətbiqindən istifadə edən hər kəs | Yer tutucudan sonra gələn standart ümumi isim. "Naməlum istifadəçi" |
| **Tətbiq** | İngiliscə "app" | "Air tətbiqi", "tətbiq versiyası". Android-də olduğu kimi. "Proqram" deyil |
| **Tətbiq versiyası** | İngiliscə "client" | Texniki "klient" sözü əvəzinə: "Kontaktlardan biri uyğun olmayan tətbiq versiyasından istifadə etdiyi üçün üzvləri əlavə etmək mümkün olmadı" |
| **Profil şəkli** | Profil adının yanında başqalarının gördüyü şəkil | Qrup üçün "qrup şəkli" |

## Mesajlar

| Termin | Mənası | Kontekst |
|--------|--------|----------|
| **Mesaj** | Söhbətdə göndərilən mətn, şəkil və ya fayl | "Yeni mesajlar", "Bu söhbətdə mesaj yoxdur". "İsmarıc" deyil |
| **Mənim üçün sil**, **Hər kəs üçün sil** | Mesajı yalnız öz cihazlarınızdan və ya söhbətdəki hər kəsdən silmək | |
| **Qaralama** | Yazılmış, amma göndərilməmiş mesaj | Söhbət siyahısında |
| **Qoşma** | Mesajla göndərilən fayl və ya şəkil | "Qoşma yadda saxlanıldı", "Qoşma çox böyükdür.". "Əlavə" deyil, çünki "əlavə et" "add" deməkdir |
| **Yazmaq** | İngiliscə "compose" | "E-poçt yaz", "yazma düyməsi" |
| **Redaktə etmək** | Göndərilmiş mesajı dəyişmək | Düymə "Redaktə et", işarə "Redaktə edildi", "Redaktə tarixçəsi", "Son redaktə". İngiliscə "change" "dəyişdirmək" olur: "Qrup adını dəyişdir". "Rename" "adını dəyişdirmək" olur |
| **Cavablamaq** | Müəyyən mesaja cavab vermək | Düymə "Cavabla" |
| **Reaksiya vermək** | Mesaja emoji əlavə etmək | Düymə "Reaksiya ver", isim "reaksiya", keçmiş zaman "reaksiya verdi". Emojidən sonra ayrı yazılan "ilə" gəlir: "{emoji} ilə reaksiya verdiniz" |
| **Emoji** | Şəkilli simvol | Cəmi "emojilər". "Emoji axtar", "Emoji tapılmadı". Dəri rənginin seçimi "dəri rəngi" |
| **Qrup** | Bir neçə üzvü olan söhbət | Söhbətin özü qrup söhbəti adlanır: "Yeni qrup söhbəti". "Mutual group chat" "ortaq qrup söhbəti" olur. "Qrup adı", "Qrup üzvləri", "Qrup detalları" |
| **Kimə:** | Paylaşılan məzmunun göndəriləcəyi söhbətlər | İngiliscə "To:". Adlar iki nöqtədən sonra şəkilçisiz gəlir |
| **Məlumat**, **detallar** | İngiliscə "Info" və "details" | Mesaj menyusundakı "Məlumat" elementi "Mesaj detalları" pəncərəsini açır. "Version info" "Versiya məlumatı" olur |

## Əməliyyatlar və interfeys

| Termin | Mənası | Kontekst |
|--------|--------|----------|
| **Kontakt sorğusu** | İstifadəçi adı və ya ortaq qrup vasitəsilə göndərilən sorğu | İngiliscə "contact request". Cəmi "kontakt sorğuları". Kontekst aydındırsa, qısaca "sorğu": "Sorğunu geri götür" |
| **Əlaqə saxlamaq** | İngiliscə "connect", şəxslər üçün | "Əlaqə saxlamaq istədiyiniz hər kəslə istifadəçi adlarını paylaşın." Vəziyyət "əlaqədə olmaq", əlaqənin yarandığı an "əlaqə qurulduqdan sonra". Şəxslər üçün heç vaxt "əlaqələndirmək" və ya "qoşulmaq" deyil |
| **Əlavə etmək** | Şəxsi qrupa və ya kontaktlara əlavə etmək | Düymə "Əlavə et" |
| **Çıxarmaq** | İngiliscə "remove" | Üzvü qrupdan, istifadəçi adını, reaksiyanı, istifadə edilmiş kodları və xəbərdarlıqdakı cihazları çıxarmaq. Düymə "Çıxar", sual "İstifadəçi adı çıxarılsın?". "Delete" tərcüməsi deyil |
| **Silmək** | İngiliscə "delete" | Məzmunu birdəfəlik silmək: mesaj, söhbət, kontakt, hesab, kontakt sorğusu. "Remove" tərcüməsi deyil |
| **Tərk etmək** | Qrupdan öz istəyinizlə çıxmaq | Düymə "Tərk et", başlıq "Qrupu tərk et". Başqasını çıxarmaqdan fərqlidir. "Qrupdan çıx" yazılmır, çünki "çıxar" ilə qarışır |
| **Bloklamaq** | Kiminsə mesajlarını almağı dayandırmaq | Düymə "Blokla", status "Bloklanıb" |
| **Blokdan çıxarmaq** | Bloklamanı geri almaq | Düymədə və pəncərə mətnində eyni ifadə: "blokdan çıxarmasanız", "İstənilən vaxt onu blokdan çıxara bilərsiniz." |
| **Səssiz etmək** | Söhbətin bildirişlərini dayandırmaq | Düymə "Səssiz et", sual "Söhbət səssiz edilsin?" |
| **Səsi açmaq** | Səssiz etməni geri almaq | Həmişə "Səsi aç" |
| **Əlaqələndirmək** | Başqa cihaza hesaba giriş vermək | Yalnız cihazlar üçün: "Cihaz əlaqələndir", "Mövcud hesabla əlaqələndir", "Əlaqələndirilmiş cihazlar", isim "əlaqələndirmə". "Bağlamaq" deyil, çünki "Bağla" "Close" düyməsidir. "Qoşmaq" deyil, çünki "qoşulmaq" serverə qoşulmaqdır |
| **Əlaqəni kəsmək** | Əlaqələndirilmiş cihazın girişini geri almaq | İngiliscə "unlink". Düymə "Əlaqəni kəs", başlıq "Cihazla əlaqəni kəs", xəta "Əlaqənin kəsilməsi uğursuz oldu.". Həmişə cihazla birlikdə: "{device} cihazının hesabınızla əlaqəsini kəsdiniz." |
| **Qoşulmaq** | İngiliscə "connect" serverə və şəbəkəyə, həmçinin "join" | "Qoşulur...", "Air tətbiqinə qoşul", "Qoşulmaq istəyən hər kəsə dəvət kodu lazımdır.". Şəxslər və cihaz əlaqələndirmə üçün deyil. Şəbəkə əlaqəsi "şəbəkə bağlantısı" adlanır |
| **Keçid** | Veb ünvana aparan İngiliscə "link" | "Keçid açılsın?", "keçid önizləmələri". Android-də olduğu kimi. Feil kimi işlədilmir, ona görə də "əlaqələndirmək" ilə qarışmır |
| **Qəbul etmək** | Kontakt sorğusunu qəbul etmək | Düymə "Qəbul et" |
| **Rədd etmək** | Kontakt sorğusunu rədd etmək | Düymə "Rədd et". Göndərənə bildirilmir |
| **Geri götürmək** | Göndərdiyiniz kontakt sorğusunu geri almaq | "Sorğunu geri götür", sual "Kontakt sorğusu geri götürülsün?". Pəncərəni bağlayan "Ləğv et" deyil |
| **Spam şikayəti etmək** | Şəxsi spam göndərən kimi işarələmək | İngiliscə "report spam". Düymə "Spam şikayəti et", sual "Spam şikayəti edilsin?", təsdiq "Spam şikayəti edildi" |
| **Daxil olmaq** | İngiliscə "sign in" | "Məzmunu paylaşmaq üçün əvvəlcə Air tətbiqinə daxil olun." |
| **Daxil etmək**, **yazmaq** | İngiliscə "enter" və "type" | "Dəvət kodunuzu daxil edin...", "İstifadəçi adı yazın..." |
| **Seçmək** | İngiliscə "choose", "select" | "Mesajlaşmağa başlamaq üçün söhbət seçin" |
| **Toxunmaq** | İngiliscə "tap" | Telefon və planşet. Yönlük hal ilə: "Adını redaktə etmək üçün cihaza toxunun." Başqa cihazı təsvir edən mətndə də "toxunun" qalır |
| **Klikləmək** | İngiliscə "click" | Masaüstü, `_desktop` açarları. Android-də olduğu kimi yönlük hal ilə: "Adını redaktə etmək üçün cihaza klikləyin." "Basın" deyil |
| **Düymə** | İngiliscə "button" | *"Göndər" düyməsinə toxunun.* Klaviatura düyməsi də "düymə" adlanır: "Enter" düyməsi |
| **Axtarmaq** | Axtarış sahəsi | Sahədə "Axtar", "Paket axtar", "Emoji axtar" |
| **Defis**, **rəqəm** | İstifadəçi adındakı "-" işarəsi və rəqəm | İngiliscə "dash", "digit": "Hərflərdən, rəqəmlərdən və ya defislərdən istifadə edin. Minimum 5 simvol." |
| **Simvol** | İngiliscə "character" | "Kod 8 simvoldan ibarət olmalıdır". Flutter-də olduğu kimi |

## Fayllar və məlumatlar

| Termin | Mənası | Kontekst |
|--------|--------|----------|
| **Bayt vahidləri** | B, KB, MB, GB, TB, PB, EB, ZB, YB | Rəqəmlə vahid arasında boşluq |
| **Qoşmanın ölçüsü** | Yüklənən məzmunun fayl ölçüsü | "İcazə verilən maksimum ölçü: {maxSize}." |
| **Yükləmək** | Faylı serverə göndərmək | İngiliscə "upload". İsim "yükləmə": "Qoşmanı yükləmək mümkün olmadı. Yenidən cəhd edin.". "Download" "endirmək" olur, heç bir mətn onu işlətmir |
| **Yadda saxlamaq** | Qoşmanı cihazda saxlamaq | Düymə "Yadda saxla", "Qoşma yadda saxlanıldı". Android və Flutter-də olduğu kimi |
| **Paylaşmaq** | Məzmunu başqa tətbiqə və ya söhbətə ötürmək | Düymə "Paylaş" |
| **Kopyalamaq** | İngiliscə "copy" | "Kopyala", "Hamısını kopyala". Flutter-in "Kopyalayın" düyməsi ilə eyni feil. "Köçürmək" deyil |
| **Mübadilə buferi** | İngiliscə "clipboard" | "Mübadilə buferinə kopyalandı". Microsoft və Android-də olduğu kimi. "Pano" və ya "lövhə" deyil |
| **Şəkillər** | Qalereyadan şəkil seçmək | Yeni foto üçün "Kamera", qalan fayllar üçün "Digər fayllar" |
| **Kamera** | İngiliscə "camera" | Android-də olduğu kimi |
| **Fayl** | İngiliscə "file" | "Həddən çox fayl." |
| **Element** | İngiliscə "item" | "{count} element paylaşıla bilmədi." |
| **GIF** | Animasiyalı şəkil | Şəkilçi defislə: "GIF-lər", "GIF-lərin avtomatik oxudulmasını məhdudlaşdır" |
| **Jurnallar** | Diaqnostika jurnalları | İngiliscə "logs". "Jurnalları yükləmək mümkün olmadı". "Qeydlər" deyil, çünki "qeydlər" "Özüm üçün qeydlər" söhbətinin adındadır |

## Status və vaxt

| Termin | Mənası | Kontekst |
|--------|--------|----------|
| **İndi** | Bu an | Çox yeni mesajın vaxt işarəsi |
| **{count} dəq** | Bir neçə dəqiqə əvvəl | Qısa, nöqtəsiz |
| **Bu gün**, **Dünən** | Bugünkü və dünənki gün | Mesaj siyahısında tarix ayırıcıları. "Bu gün" ayrı yazılır |
| **Göndərilir** | Mesaj serverə gedir | Mesaj statusu |
| **Göndərilmədi** | Mesajı göndərmək mümkün olmadı | Mesaj statusu |
| **Göndərildi** | Mesaj serverə çatdı | Mesaj statusu |
| **Çatdırıldı** | Mesaj alıcının cihazına çatdı | Mesaj statusu |
| **Oxundu** | Alıcı mesajı oxudu | Mesaj statusu |
| **Oxunma bildirişləri** | Oxunma statusunun paylaşılıb-paylaşılmadığını idarə edən ayar | |
| **Redaktə edildi** | Mesaj göndərildikdən sonra dəyişdirilib | Mesajın yanındakı işarə. "{date} {time} tarixində redaktə edilib" |
| **Bloklanıb** | Söhbət siyahısındakı işarə | |
| **Müddəti bitir** | Kontakt sorğusunun müddətinin bitməsi | "Müddəti {count} gün sonra bitir", "Müddətinin bitməsinə bir dəqiqədən az qalıb", "Kontakt sorğusunun müddəti bitdi.", "müddəti bitmiş kontakt sorğuları" |
| **Doğrulanıb**, **Doğrulanmayıb** | Təhlükəsizlik kodu müqayisə edildikdən sonra şəxsin statusu | Ayar sətri "Doğrulanmış olaraq işarələ". Sistem mesajı "{displayName} istifadəçisini doğrulanmış olaraq işarələdiniz.". "Təsdiq et" düyməsi ilə qarışmır |
| **Səssiz etmə müddətləri** | Səssiz etmə menyusundakı variantlar | "1 saat", "8 saat", "Gecə yarısına qədər", "Növbəti bazar ertəsinə qədər", "Həmişə" |

## Ayarlar və yardım

| Termin | Mənası | Kontekst |
|--------|--------|----------|
| **Profil və ayarlar** | Ayarlar ekranı | |
| **Profil** | Başqalarının gördüyü profil adı və profil şəkli | "Hesab" deyil |
| **Ayarlar** | Tətbiqin parametrləri | Android-də olduğu kimi. "Sistem ayarları" telefon və ya planşetin ayarlarıdır |
| **Tərcihlər**, **Tərtibatçı**, **Hesab** | "Siz" bölməsindəki bölmələr | Android-də olduğu kimi |
| **Siz** | İngiliscə "You" bölməsi | Üzv siyahısında, söhbət önizləmələrində və reaksiyalarda da |
| **Özüm üçün qeydlər** | Öz cihazlarınız arasındakı qeyd söhbəti | İngiliscə "Notes to self" |
| **Təhlükəsizlik kodu** | İki kontaktın söhbətin dinlənmədiyinə əmin olmaq üçün müqayisə etdiyi kod | "Güvənlik kodu" deyil |
| **Ucdan-uca şifrələmə** | İngiliscə "end-to-end encryption" | Sifət kimi "ucdan-uca şifrələnmiş": "Mesajlar bütün cihazlarda ucdan-uca şifrələnib.". "Şifrələmə" Android-in sözüdür, "şifrləmə" və ya "kriptləmə" yazılmır |
| **Dəvət kodu** | Air tətbiqinə qoşulmaq üçün lazım olan kod | Həmişə "dəvət kodu", cəmi "dəvət kodları". "Invites" "dəvətlər" olur |
| **Cihazlar** | İngiliscə "Devices" sətri | |
| **Əlaqələndirilmiş cihazlar** | Eyni hesaba daxil olmuş digər cihazlar | Cari cihaz "Bu cihaz" adlanır. Android Bluetooth cihazları üçün "Qoşulmuş cihazlar" yazır, Air bu ifadəni işlətmir |
| **Cihaz limiti** | Bir hesaba əlaqələndirilə bilən cihazların maksimum sayı | "Cihaz limitinə çatılıb" |
| **QR kodu** | Cihaz əlaqələndirmək üçün kod | Android-də olduğu kimi. "Scan" "skan etmək" olur: "QR kodunu skan et" |
| **Rəqəmli kod** | Yalnız rəqəmlərdən ibarət kod | "Rəqəmli kodu daxil et" |
| **Server** | Hesabın yerləşdiyi kompüter | "serverdə", sahədə "DOMEN ADI" |
| **Bildirişlər** | İngiliscə "notifications" | "Push notifications" "push bildirişləri" olur |
| **Yardım** | Yardım və dəstək | Android-də olduğu kimi |
| **Air komandası ilə əlaqə** | Dəstək komandası ilə əlaqə | İngiliscə "Contact Air" |
| **Lisenziyalar** | Açıq mənbəli komponentlərin hüquqi məlumatları | Flutter-in "Lisenziyalar" başlığı ilə eyni |
| **Versiya məlumatı** | Tətbiq versiyasının texniki detalları | |
| **Yeniləmə** | Tətbiqin daha yeni versiyası | Düymə "Yenilə", "Yeniləmə tələb olunur", "Proqram təminatının yenilənməsi tələb olunur". Kodlar üçün "Reload" "Yenidən yüklə" olur |
| **Sıfırlamaq** | Hesab silindikdən sonra cihazı ilkin vəziyyətə qaytarmaq | "Bu cihaz sıfırlandı." |
| **İstifadə şərtləri** | İngiliscə "Terms of Use" | Yalnız birinci söz böyük hərflə |
| **OK** | İngiliscə "Okay" düyməsi | Android və Flutter-in "OK" düyməsi ilə eyni |

## Tərcüməçi üçün

- **Air** tərcümə edilmir və şəkilçi qəbul etmir. Şəkilçini ümumi isim alır: "Air tətbiqində", "Air hesabı", "Air komandası ilə"
- **İstifadəçi adı** şəxsləri tapmaq, **profil adı** isə onları söhbətlərdə tanımaq üçündür
- **Çıxarmaq** və **silmək** ingilis feilini izləyir. "Remove" həmişə "çıxarmaq", "delete" həmişə "silmək" olur
- **Əlaqə saxlamaq** və **kontakt sorğusu** şəxslər üçün, **əlaqələndirmək** və **əlaqəni kəsmək** cihazlar üçün, **qoşulmaq** server, şəbəkə və Air tətbiqinə qoşulmaq üçün, **keçid** veb ünvanlar üçündür. Anlayışlar qarışdırılmır. Əlaqələndirmə ekranında "Connecting..." "Qoşulur...", "Linking..." isə "Əlaqələndirilir..." olur
- **Blokla** və **blokdan çıxar** bütün mətnlərdə eynidir, pəncərə mətnlərində də
- Düymələr feil kökü ilə, sual başlıqları "-ılsın?" ilə, digər mətnlər "-in" əmr forması ilə yazılır
- Yer tutucuya şəkilçi artırılmır. Şəkilçini ümumi isim alır: "{displayName} istifadəçisini". "Da/də" ədatı yer tutucudan və Air sözündən dərhal sonra gəlmir
- "Toxunmaq" və "klikləmək" yönlük hal tələb edir: "cihaza toxunun", "düyməsinə klikləyin". "İstifadə etmək" çıxışlıq hal tələb edir: "Bu söhbətdən şəxsi qeyd dəftəri kimi istifadə edin."
- İngilis cümləsi sözbəsöz tərcümə edilmir. Söz sırası mübtəda, tamamlıq, xəbərdir. Uzun cümlələri bölün. Ardıcıl hərəkətləri "-ıb" feili bağlaması ilə birləşdirin: "Bir cihazla əlaqəni kəsib yenidən cəhd edin."
- İstifadəçinin başqalarına göndərdiyi mətn heç kimə müraciət etmir: "Air tətbiqində söhbət edək: https://air.ms/download. Dəvət kodu: {code}." Air komandasına yazılan sətir "siz" ilə müraciət edir: "Problemimi araşdırmağınıza kömək edəcək jurnallar: {url}"
- Flutter-in öz pəncərələrindəki düymələr "-in" forması ilə yazılır ("Ləğv edin", "Kopyalayın"). Air eyni feilləri feil kökü ilə yazır: "Ləğv et", "Kopyala". "OK" hər ikisində eynidir
- İngilis mətni dəyişibsə, köhnə tərcüməni düzəltməyin, cari mətndən yenidən tərcümə edin
