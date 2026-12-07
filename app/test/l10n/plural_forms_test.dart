// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/l10n/app_localizations.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('Ukrainian picks the one, few and many forms by the last digits', () {
    final loc = lookupAppLocalizations(const Locale('uk'));
    expect(loc.groupDetails_memberCount(1), '1 людина');
    expect(loc.groupDetails_memberCount(4), '4 людини');
    expect(loc.groupDetails_memberCount(12), '12 людей');
    expect(loc.groupDetails_memberCount(31), '31 людина');
    expect(loc.groupDetails_memberCount(34), '34 людини');
    expect(
      loc.shareScreen_tooManyAttachments(10),
      'Забагато файлів. За один раз можна поділитися не більше ніж 10 файлами.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(21),
      'Забагато файлів. За один раз можна поділитися не більше ніж 21 файлом.',
    );
  });

  test('Russian picks the one, few and many forms by the last digits', () {
    final loc = lookupAppLocalizations(const Locale('ru'));
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'Нет привязанных устройств.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), 'Привязано 1 устройство.');
    expect(loc.linkedDevicesScreen_deviceCount(3), 'Привязано 3 устройства.');
    expect(loc.linkedDevicesScreen_deviceCount(5), 'Привязано 5 устройств.');
    expect(loc.linkedDevicesScreen_deviceCount(11), 'Привязано 11 устройств.');
    expect(loc.linkedDevicesScreen_deviceCount(21), 'Привязано 21 устройство.');
    expect(loc.linkedDevicesScreen_deviceCount(22), 'Привязано 22 устройства.');
    expect(
      loc.shareScreen_tooManyAttachments(10),
      'Слишком много файлов. За один раз можно поделиться не более чем 10 файлами.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(21),
      'Слишком много файлов. За один раз можно поделиться не более чем 21 файлом.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(22),
      'Слишком много файлов. За один раз можно поделиться не более чем 22 файлами.',
    );
  });

  test('Estonian uses the singular only for exactly one', () {
    final loc = lookupAppLocalizations(const Locale('et'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Lingitud seadmeid ei ole.');
    expect(loc.linkedDevicesScreen_deviceCount(1), 'Lingitud on 1 seade.');
    expect(loc.linkedDevicesScreen_deviceCount(5), 'Lingitud on 5 seadet.');
    expect(loc.linkedDevicesScreen_deviceCount(21), 'Lingitud on 21 seadet.');
  });

  test('Estonian agrees the device limit count with the linked count', () {
    final loc = lookupAppLocalizations(const Locale('et'));
    expect(
      loc.linkedDevicesScreen_deviceCountWithLimit(1, 5),
      'Lingitud on 1 seade 5-st.',
    );
    expect(
      loc.linkedDevicesScreen_deviceCountWithLimit(5, 5),
      'Lingitud on 5 seadet 5-st.',
    );
  });

  test('Greek uses the singular only for exactly one', () {
    final loc = lookupAppLocalizations(const Locale('el'));
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'Καμία συνδεδεμένη συσκευή.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 συνδεδεμένη συσκευή.');
    expect(
      loc.linkedDevicesScreen_deviceCount(21),
      '21 συνδεδεμένες συσκευές.',
    );
  });

  test('Greek counts that need no plural form render through other', () {
    final loc = lookupAppLocalizations(const Locale('el'));
    expect(
      loc.linkedDevicesScreen_deviceCountWithLimit(1, 5),
      'Συνδεδεμένες συσκευές: 1 από 5.',
    );
    expect(
      loc.groupCreationDetails_membersNotAddedOthers('Άννα, Νίκος', 1),
      'Άννα, Νίκος και 1 ακόμη',
    );
  });

  test('Turkish keeps the noun singular after every number', () {
    final loc = lookupAppLocalizations(const Locale('tr'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Bağlı cihaz yok.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 cihaz bağlı.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 cihaz bağlı.');
    expect(
      loc.groupCreationDetails_membersNotAddedOthers('Ayşe, Mehmet', 1),
      'Ayşe, Mehmet ve 1 kişi daha',
    );
  });

  test('Catalan uses the singular only for exactly one', () {
    final loc = lookupAppLocalizations(const Locale('ca'));
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'No hi ha cap dispositiu enllaçat.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 dispositiu enllaçat.');
    expect(
      loc.linkedDevicesScreen_deviceCount(21),
      '21 dispositius enllaçats.',
    );
  });

  test('Catalan whole millions fall back to the other form', () {
    final loc = lookupAppLocalizations(const Locale('ca'));
    // spellchecker:ignore-next-line
    expect(loc.groupDetails_memberCount(1000000), '1000000 persones');
    expect(
      loc.groupCreationDetails_membersNotAddedOthers('Anna, Pere', 1),
      'Anna, Pere i 1 persona més',
    );
    expect(
      loc.linkedDevicesScreen_deviceCountWithLimit(1, 5),
      'Dispositius enllaçats: 1/5.',
    );
  });

  test('Danish uses the singular only for exactly one', () {
    final loc = lookupAppLocalizations(const Locale('da'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Ingen forbundne enheder.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 forbundet enhed.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 forbundne enheder.');
  });

  test('Finnish keeps one wording where the count stays apart', () {
    final loc = lookupAppLocalizations(const Locale('fi'));
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 linkitetty laite.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 linkitettyä laitetta.');
    expect(
      loc.linkedDevicesScreen_deviceCountWithLimit(1, 5),
      'Linkitettyjä laitteita 1/5.',
    );
    expect(
      loc.linkedDevicesScreen_deviceCountWithLimit(5, 1),
      'Linkitettyjä laitteita 5/1.',
    );
  });

  test('Italian whole millions fall back to the other form', () {
    final loc = lookupAppLocalizations(const Locale('it'));
    expect(loc.groupDetails_memberCount(1), '1 persona');
    expect(loc.groupDetails_memberCount(1000000), '1000000 persone');
  });

  test('Norwegian uses the singular only for exactly one', () {
    final loc = lookupAppLocalizations(const Locale('nb'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Ingen tilkoblede enheter.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 tilkoblet enhet.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 tilkoblede enheter.');
  });

  test('Dutch uses the singular only for exactly one', () {
    final loc = lookupAppLocalizations(const Locale('nl'));
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'Geen gekoppelde apparaten.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 apparaat gekoppeld.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 apparaten gekoppeld.');
  });

  test('Polish picks the one, few and many forms by the last digits', () {
    final loc = lookupAppLocalizations(const Locale('pl'));
    expect(loc.groupDetails_memberCount(1), '1 osoba');
    expect(loc.groupDetails_memberCount(2), '2 osoby');
    expect(loc.groupDetails_memberCount(5), '5 osób');
    expect(loc.groupDetails_memberCount(12), '12 osób');
    expect(loc.groupDetails_memberCount(21), '21 osób');
    expect(loc.groupDetails_memberCount(22), '22 osoby');
    expect(loc.groupDetails_memberCount(25), '25 osób');
    expect(
      loc.shareScreen_tooManyAttachments(1),
      'Za dużo plików. Naraz możesz udostępnić maksymalnie 1 plik.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(10),
      'Za dużo plików. Naraz możesz udostępnić maksymalnie 10 plików.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(22),
      'Za dużo plików. Naraz możesz udostępnić maksymalnie 22 pliki.',
    );
  });

  test('Czech uses the few form only for two to four', () {
    final loc = lookupAppLocalizations(const Locale('cs'));
    expect(loc.groupDetails_memberCount(1), '1 osoba');
    expect(loc.groupDetails_memberCount(2), '2 osoby');
    expect(loc.groupDetails_memberCount(5), '5 osob');
    expect(loc.groupDetails_memberCount(21), '21 osob');
    expect(loc.groupDetails_memberCount(22), '22 osob');
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'Není propojeno žádné zařízení.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 propojené zařízení.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 propojená zařízení.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 propojených zařízení.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 propojených zařízení.');
    expect(loc.linkedDevicesScreen_deviceCount(22), '22 propojených zařízení.');
  });

  test('Slovak uses the few form only for 2 to 4, not by the last digits', () {
    final loc = lookupAppLocalizations(const Locale('sk'));
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'Nie je prepojené žiadne zariadenie.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 prepojené zariadenie.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 prepojené zariadenia.');
    expect(loc.linkedDevicesScreen_deviceCount(4), '4 prepojené zariadenia.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 prepojených zariadení.');
    expect(
      loc.linkedDevicesScreen_deviceCount(21),
      '21 prepojených zariadení.',
    );
    expect(
      loc.linkedDevicesScreen_deviceCount(22),
      '22 prepojených zariadení.',
    );
    expect(loc.groupDetails_memberCount(1), '1 osoba');
    expect(loc.groupDetails_memberCount(2), '2 osoby');
    expect(loc.groupDetails_memberCount(5), '5 osôb');
    expect(loc.groupDetails_memberCount(22), '22 osôb');
  });

  test('Slovenian picks one, two, few and other by the last two digits', () {
    final loc = lookupAppLocalizations(const Locale('sl'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Ni povezanih naprav.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 povezana naprava.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 povezani napravi.');
    expect(loc.linkedDevicesScreen_deviceCount(3), '3 povezane naprave.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 povezanih naprav.');
    expect(loc.linkedDevicesScreen_deviceCount(101), '101 povezana naprava.');
    expect(loc.linkedDevicesScreen_deviceCount(102), '102 povezani napravi.');
    expect(loc.linkedDevicesScreen_deviceCount(105), '105 povezanih naprav.');
    expect(loc.shareScreen_recipients(1, 'Maja', '', ''), 'Za: Maja');
    expect(
      loc.shareScreen_recipients(2, 'Maja', 'Jure', ''),
      'Za: Maja in Jure',
    );
    expect(
      loc.shareScreen_recipients(3, 'Maja', 'Jure', 'Nika'),
      'Za: Maja, Jure in Nika',
    );
  });

  test('Hungarian keeps the noun singular after every number', () {
    final loc = lookupAppLocalizations(const Locale('hu'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Nincs társított eszköz.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 eszköz társítva.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 eszköz társítva.');
    expect(loc.groupDetails_memberCount(1), '1 személy');
    expect(loc.groupDetails_memberCount(5), '5 személy');
  });

  test('Lithuanian picks the one, few and other forms by the last digits', () {
    final loc = lookupAppLocalizations(const Locale('lt'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Susietų įrenginių nėra.');
    expect(loc.linkedDevicesScreen_deviceCount(1), 'Susietas 1 įrenginys.');
    expect(loc.linkedDevicesScreen_deviceCount(2), 'Susieti 2 įrenginiai.');
    expect(loc.linkedDevicesScreen_deviceCount(9), 'Susieti 9 įrenginiai.');
    expect(loc.linkedDevicesScreen_deviceCount(10), 'Susieta 10 įrenginių.');
    expect(loc.linkedDevicesScreen_deviceCount(11), 'Susieta 11 įrenginių.');
    expect(loc.linkedDevicesScreen_deviceCount(21), 'Susietas 21 įrenginys.');
    expect(loc.linkedDevicesScreen_deviceCount(22), 'Susieti 22 įrenginiai.');
    expect(loc.contactRequest_expiresInDays(1), 'Nebegalios po 1 dienos');
    expect(loc.contactRequest_expiresInDays(11), 'Nebegalios po 11 dienų');
    expect(loc.contactRequest_expiresInDays(21), 'Nebegalios po 21 dienos');
    expect(loc.contactRequest_expiresInDays(22), 'Nebegalios po 22 dienų');
    expect(
      loc.shareScreen_tooManyAttachments(2),
      'Per daug failų. Vienu metu galite bendrinti iki 2 failų.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(10),
      'Per daug failų. Vienu metu galite bendrinti iki 10 failų.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(21),
      'Per daug failų. Vienu metu galite bendrinti iki 21 failo.',
    );
  });

  test('Latvian uses zero for 0 and 10 to 20, one for 1 and 21', () {
    final loc = lookupAppLocalizations(const Locale('lv'));
    expect(loc.linkedDevicesScreen_deviceCount(0), '0 saistītu ierīču.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 saistīta ierīce.');
    expect(loc.linkedDevicesScreen_deviceCount(3), '3 saistītas ierīces.');
    expect(loc.linkedDevicesScreen_deviceCount(10), '10 saistītu ierīču.');
    expect(loc.linkedDevicesScreen_deviceCount(11), '11 saistītu ierīču.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 saistīta ierīce.');
    expect(loc.groupDetails_memberCount(10), '10 cilvēku');
    expect(loc.groupDetails_memberCount(21), '21 cilvēks');
    expect(loc.groupDetails_memberCount(22), '22 cilvēki');
    expect(
      loc.shareScreen_tooManyAttachments(10),
      'Pārāk daudz failu. Vienā reizē varat kopīgot ne vairāk kā 10 failu.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(3),
      'Pārāk daudz failu. Vienā reizē varat kopīgot ne vairāk kā 3 failus.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(21),
      'Pārāk daudz failu. Vienā reizē varat kopīgot ne vairāk kā 21 failu.',
    );
  });

  test('Bulgarian uses the singular only for exactly one', () {
    final loc = lookupAppLocalizations(const Locale('bg'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Няма свързани устройства.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 свързано устройство.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 свързани устройства.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 свързани устройства.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 свързани устройства.');
    expect(loc.groupDetails_memberCount(0), '0 души');
    expect(loc.groupDetails_memberCount(1), '1 човек');
    expect(loc.groupDetails_memberCount(2), '2 души');
    expect(loc.groupDetails_memberCount(5), '5 души');
  });

  test('Bosnian picks one, few and other by the last two digits', () {
    final loc = lookupAppLocalizations(const Locale('bs'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Nema povezanih uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 povezan uređaj.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 povezana uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 povezanih uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(11), '11 povezanih uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(12), '12 povezanih uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 povezan uređaj.');
    expect(loc.linkedDevicesScreen_deviceCount(22), '22 povezana uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(25), '25 povezanih uređaja.');
    expect(loc.groupDetails_memberCount(1), '1 osoba');
    expect(loc.groupDetails_memberCount(2), '2 osobe');
    expect(loc.groupDetails_memberCount(5), '5 osoba');
    expect(loc.groupDetails_memberCount(11), '11 osoba');
    expect(loc.groupDetails_memberCount(12), '12 osoba');
    expect(loc.groupDetails_memberCount(21), '21 osoba');
    expect(loc.groupDetails_memberCount(22), '22 osobe');
    expect(loc.groupDetails_memberCount(25), '25 osoba');
  });

  test('Croatian picks one, few and other by the last two digits', () {
    final loc = lookupAppLocalizations(const Locale('hr'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Nema povezanih uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(1), 'Povezan je 1 uređaj.');
    expect(loc.linkedDevicesScreen_deviceCount(2), 'Povezana su 2 uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(5), 'Povezano je 5 uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(11), 'Povezano je 11 uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(12), 'Povezano je 12 uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(21), 'Povezan je 21 uređaj.');
    expect(loc.linkedDevicesScreen_deviceCount(22), 'Povezana su 22 uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(25), 'Povezano je 25 uređaja.');
    expect(loc.shareScreen_recipients(1, 'Ivana', '', ''), 'Za: Ivana');
    expect(
      loc.shareScreen_recipients(2, 'Ivana', 'Tomislav', ''),
      'Za: Ivana i Tomislav',
    );
    expect(
      loc.shareScreen_recipients(3, 'Ivana', 'Tomislav', 'Lucija'),
      'Za: Ivana, Tomislav i Lucija',
    );
  });

  test('Macedonian uses the one form for 1 and 21 but not for 11', () {
    final loc = lookupAppLocalizations(const Locale('mk'));
    expect(loc.groupDetails_memberCount(1), '1 лице');
    expect(loc.groupDetails_memberCount(2), '2 лица');
    expect(loc.groupDetails_memberCount(11), '11 лица');
    expect(loc.groupDetails_memberCount(21), '21 лице');
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Нема поврзани уреди.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 поврзан уред.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 поврзани уреди.');
    expect(loc.linkedDevicesScreen_deviceCount(11), '11 поврзани уреди.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 поврзан уред.');
  });

  test('Romanian uses few for 0, 2 to 19 and 101 to 119, other adds de', () {
    final loc = lookupAppLocalizations(const Locale('ro'));
    expect(loc.groupDetails_memberCount(0), '0 persoane');
    expect(loc.groupDetails_memberCount(1), '1 persoană');
    expect(loc.groupDetails_memberCount(2), '2 persoane');
    expect(loc.groupDetails_memberCount(19), '19 persoane');
    expect(loc.groupDetails_memberCount(20), '20 de persoane');
    expect(loc.groupDetails_memberCount(101), '101 persoane');
    expect(loc.groupDetails_memberCount(120), '120 de persoane');
    expect(
      loc.shareScreen_tooManyAttachments(10),
      'Prea multe fișiere. Puteți distribui până la 10 fișiere simultan.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(20),
      'Prea multe fișiere. Puteți distribui până la 20 de fișiere simultan.',
    );
  });

  test('Albanian uses the singular only for exactly one', () {
    final loc = lookupAppLocalizations(const Locale('sq'));
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'Nuk ka pajisje të lidhura.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 pajisje e lidhur.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 pajisje të lidhura.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 pajisje të lidhura.');
    expect(loc.contactRequest_expiresInDays(0), 'Skadon pas 0 ditësh');
    expect(loc.contactRequest_expiresInDays(1), 'Skadon pas 1 dite');
    expect(loc.contactRequest_expiresInDays(2), 'Skadon pas 2 ditësh');
    expect(loc.contactRequest_expiresInDays(5), 'Skadon pas 5 ditësh');
  });

  test('Serbian picks the one, few and other forms by the last two digits', () {
    final loc = lookupAppLocalizations(const Locale('sr'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Нема повезаних уређаја.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 повезан уређај.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 повезана уређаја.');
    expect(loc.linkedDevicesScreen_deviceCount(5), '5 повезаних уређаја.');
    expect(loc.linkedDevicesScreen_deviceCount(11), '11 повезаних уређаја.');
    expect(loc.linkedDevicesScreen_deviceCount(12), '12 повезаних уређаја.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 повезан уређај.');
    expect(loc.linkedDevicesScreen_deviceCount(22), '22 повезана уређаја.');
    expect(loc.linkedDevicesScreen_deviceCount(25), '25 повезаних уређаја.');
    expect(
      loc.shareScreen_tooManyAttachments(2),
      'Превише датотека. Одједном можете да поделите највише 2 датотеке.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(10),
      'Превише датотека. Одједном можете да поделите највише 10 датотека.',
    );
    expect(
      loc.shareScreen_tooManyAttachments(21),
      'Превише датотека. Одједном можете да поделите највише 21 датотеку.',
    );
  });

  test('Serbian Latin keeps the Serbian plural forms in Latin letters', () {
    final loc = lookupAppLocalizations(
      const Locale.fromSubtags(languageCode: 'sr', scriptCode: 'Latn'),
    );
    expect(loc.languageName, 'Srpski');
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Nema povezanih uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 povezan uređaj.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 povezana uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(11), '11 povezanih uređaja.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 povezan uređaj.');
    expect(loc.linkedDevicesScreen_deviceCount(22), '22 povezana uređaja.');
  });

  test('Belarusian picks one, few and many by the last two digits', () {
    final loc = lookupAppLocalizations(const Locale('be'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Няма прывязаных прылад.');
    expect(loc.linkedDevicesScreen_deviceCount(1), 'Прывязана 1 прылада.');
    expect(loc.linkedDevicesScreen_deviceCount(2), 'Прывязаны 2 прылады.');
    expect(loc.linkedDevicesScreen_deviceCount(5), 'Прывязана 5 прылад.');
    expect(loc.linkedDevicesScreen_deviceCount(11), 'Прывязана 11 прылад.');
    expect(loc.linkedDevicesScreen_deviceCount(12), 'Прывязана 12 прылад.');
    expect(loc.linkedDevicesScreen_deviceCount(21), 'Прывязана 21 прылада.');
    expect(loc.linkedDevicesScreen_deviceCount(22), 'Прывязаны 22 прылады.');
    expect(loc.linkedDevicesScreen_deviceCount(25), 'Прывязана 25 прылад.');
    expect(loc.contactRequest_expiresInDays(0), 'Заканчваецца праз 0 дзён');
    expect(loc.contactRequest_expiresInDays(1), 'Заканчваецца праз 1 дзень');
    expect(loc.contactRequest_expiresInDays(11), 'Заканчваецца праз 11 дзён');
    expect(loc.contactRequest_expiresInDays(21), 'Заканчваецца праз 21 дзень');
    expect(loc.contactRequest_expiresInDays(22), 'Заканчваецца праз 22 дні');
  });

  test('Armenian keeps the noun singular and lets =0 win over one for 0', () {
    final loc = lookupAppLocalizations(const Locale('hy'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Կապված սարքեր չկան։');
    expect(loc.linkedDevicesScreen_deviceCount(1), 'Կապված սարքեր՝ 1։');
    expect(loc.linkedDevicesScreen_deviceCount(2), 'Կապված սարքեր՝ 2։');
    expect(loc.linkedDevicesScreen_deviceCount(5), 'Կապված սարքեր՝ 5։');
    expect(loc.groupDetails_memberCount(0), '0 մարդ');
    expect(loc.groupDetails_memberCount(1), '1 մարդ');
    expect(loc.groupDetails_memberCount(2), '2 մարդ');
    expect(loc.groupDetails_memberCount(5), '5 մարդ');
    expect(loc.shareScreen_recipients(1, 'Անի', '', ''), 'Ում՝ Անի');
    expect(loc.shareScreen_recipients(2, 'Անի', 'Արամ', ''), 'Ում՝ Անի և Արամ');
    expect(
      loc.shareScreen_recipients(3, 'Անի', 'Արամ', 'Նարե'),
      'Ում՝ Անի, Արամ և Նարե',
    );
  });

  test('Georgian keeps the noun singular and picks =1 and =2 exactly', () {
    final loc = lookupAppLocalizations(const Locale('ka'));
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'მიბმული მოწყობილობები არ არის.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), 'მიბმულია 1 მოწყობილობა.');
    expect(loc.linkedDevicesScreen_deviceCount(2), 'მიბმულია 2 მოწყობილობა.');
    expect(loc.linkedDevicesScreen_deviceCount(21), 'მიბმულია 21 მოწყობილობა.');
    expect(loc.shareScreen_recipients(1, 'ნინო', '', ''), 'ვის: ნინო');
    expect(
      loc.shareScreen_recipients(2, 'ნინო', 'ლევანი', ''),
      'ვის: ნინო და ლევანი',
    );
    expect(
      loc.shareScreen_recipients(3, 'ნინო', 'ლევანი', 'თამარი'),
      'ვის: ნინო, ლევანი და თამარი',
    );
  });

  test('Azerbaijani keeps the noun singular after every number', () {
    final loc = lookupAppLocalizations(const Locale('az'));
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'Əlaqələndirilmiş cihaz yoxdur.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 cihaz əlaqələndirilib.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 cihaz əlaqələndirilib.');
    expect(loc.groupDetails_memberCount(0), '0 nəfər');
    expect(loc.groupDetails_memberCount(1), '1 nəfər');
    expect(loc.groupDetails_memberCount(2), '2 nəfər');
    expect(
      loc.groupCreationDetails_membersNotAddedOthers('Leyla, Rəşad', 1),
      'Leyla, Rəşad və daha 1 nəfər',
    );
    expect(
      loc.groupCreationDetails_membersNotAddedOthers('Leyla, Rəşad', 2),
      'Leyla, Rəşad və daha 2 nəfər',
    );
  });

  test('Irish lenites the noun for 2 to 6 and eclipses it for 7 to 10', () {
    final loc = lookupAppLocalizations(const Locale('ga'));
    expect(loc.groupDetails_memberCount(0), '0 duine');
    expect(loc.groupDetails_memberCount(1), '1 duine');
    expect(loc.groupDetails_memberCount(2), '2 dhuine');
    expect(loc.groupDetails_memberCount(3), '3 dhuine');
    expect(loc.groupDetails_memberCount(6), '6 dhuine');
    expect(loc.groupDetails_memberCount(7), '7 nduine');
    expect(loc.groupDetails_memberCount(10), '10 nduine');
    expect(loc.groupDetails_memberCount(11), '11 duine');
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Níl aon ghléas nasctha.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 gléas nasctha.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 ghléas nasctha.');
    expect(loc.linkedDevicesScreen_deviceCount(3), '3 ghléas nasctha.');
    expect(loc.linkedDevicesScreen_deviceCount(6), '6 ghléas nasctha.');
    expect(loc.linkedDevicesScreen_deviceCount(7), '7 ngléas nasctha.');
    expect(loc.linkedDevicesScreen_deviceCount(10), '10 ngléas nasctha.');
    expect(loc.linkedDevicesScreen_deviceCount(11), '11 gléas nasctha.');
  });

  test('Luxembourgish uses the singular only for exactly one', () {
    final loc = lookupAppLocalizations(const Locale('lb'));
    expect(loc.linkedDevicesScreen_deviceCount(0), 'Keng Geräter verknëppt.');
    expect(loc.linkedDevicesScreen_deviceCount(1), '1 Gerät verknëppt.');
    expect(loc.linkedDevicesScreen_deviceCount(2), '2 Geräter verknëppt.');
    expect(loc.linkedDevicesScreen_deviceCount(21), '21 Geräter verknëppt.');
    expect(loc.groupDetails_memberCount(0), '0 Persounen');
    expect(loc.groupDetails_memberCount(1), '1 Persoun');
    expect(loc.groupDetails_memberCount(2), '2 Persounen');
  });

  test('Swahili changes the noun class prefix between one and other', () {
    final loc = lookupAppLocalizations(const Locale('sw'));
    expect(
      loc.linkedDevicesScreen_deviceCount(0),
      'Hakuna kifaa kilichounganishwa.',
    );
    expect(loc.linkedDevicesScreen_deviceCount(1), 'Kifaa 1 kimeunganishwa.');
    expect(loc.linkedDevicesScreen_deviceCount(2), 'Vifaa 2 vimeunganishwa.');
    expect(loc.linkedDevicesScreen_deviceCount(21), 'Vifaa 21 vimeunganishwa.');
    expect(loc.groupDetails_memberCount(0), 'Watu 0');
    expect(loc.groupDetails_memberCount(1), 'Mtu 1');
    expect(loc.groupDetails_memberCount(2), 'Watu 2');
    expect(loc.groupDetails_memberCount(21), 'Watu 21');
  });
}
