# 56 more languages on Edge (3 Dec 2026)

Before: 14 languages had a voice and captions (`latin-languages.md`, `languages-cjk.md`). The OpenCreator row claims 120 languages for translate. Edge TTS is free and has 75 languages on its live list; this adds every one that speaks and that the captions can write right. Own design; no code of another tool was read.

Count now: **70 languages** with a voice and captions (14 before, 56 new). Under 100, so the scorecard row stays partial.

## What a user or an agent does

Nothing new. `make`, `dub --lang` and `voices --preview` take the language code or its name (`dutch`, `nederlands`, `ελληνικά`, `فارسی`, `தமிழ்`). Many scripts are found with no `lang` (table below). The first video in a script that the bundled fonts lack downloads its font (27 KB to 375 KB); `scriptvox setup fonts` gets every caption font now.

## The 56 languages

Ids from the live list of 3 Dec 2026 (`edge_tts.list_voices`). Each voice spoke a plain text of 13 to 30 words with word events that day. One male (the default, first row) and one female voice per language.

| Code | Language | Voices | Script, font | Found with no `lang` |
|---|---|---|---|---|
| af | Afrikaans | af-ZA-WillemNeural, af-ZA-AdriNeural | Latin, bundled | no |
| am | Amharic | am-ET-AmehaNeural, am-ET-MekdesNeural | Ethiopic, `font-ethi` | yes |
| az | Azerbaijani | az-AZ-BabekNeural, az-AZ-BanuNeural | Latin, bundled | no |
| bg | Bulgarian | bg-BG-BorislavNeural, bg-BG-KalinaNeural | Cyrillic, bundled | 2 or more `ъ` and no `ы э ё` |
| bn | Bengali | bn-BD-PradeepNeural, bn-BD-NabanitaNeural | Bengali, `font-beng` | yes |
| bs | Bosnian | bs-BA-GoranNeural, bs-BA-VesnaNeural | Latin, bundled | no |
| ca | Catalan | ca-ES-EnricNeural, ca-ES-JoanaNeural | Latin, bundled | no |
| cs | Czech | cs-CZ-AntoninNeural, cs-CZ-VlastaNeural | Latin, bundled | no |
| cy | Welsh | cy-GB-AledNeural, cy-GB-NiaNeural | Latin, bundled | no |
| da | Danish | da-DK-JeppeNeural only | Latin, bundled | no |
| el | Greek | el-GR-NestorasNeural only | Greek, bundled | yes |
| et | Estonian | et-EE-KertNeural, et-EE-AnuNeural | Latin, bundled | no |
| fa | Persian | fa-IR-FaridNeural, fa-IR-DilaraNeural | Arabic, bundled | more `ی ک` than `ي ك` |
| fi | Finnish | fi-FI-HarriNeural, fi-FI-NooraNeural | Latin, bundled | no |
| fil | Filipino | fil-PH-AngeloNeural, fil-PH-BlessicaNeural | Latin, bundled | no |
| ga | Irish | ga-IE-ColmNeural, ga-IE-OrlaNeural | Latin, bundled | no |
| gl | Galician | gl-ES-RoiNeural, gl-ES-SabelaNeural | Latin, bundled | no |
| gu | Gujarati | gu-IN-NiranjanNeural, gu-IN-DhwaniNeural | Gujarati, `font-gujr` | yes |
| he | Hebrew | he-IL-AvriNeural, he-IL-HilaNeural | Hebrew, `font-hebr` | yes |
| hr | Croatian | hr-HR-SreckoNeural, hr-HR-GabrijelaNeural | Latin, bundled | no |
| hu | Hungarian | hu-HU-TamasNeural, hu-HU-NoemiNeural | Latin, bundled | no |
| is | Icelandic | is-IS-GunnarNeural, is-IS-GudrunNeural | Latin, bundled | no |
| jv | Javanese | jv-ID-DimasNeural, jv-ID-SitiNeural | Latin, bundled | no |
| ka | Georgian | ka-GE-GiorgiNeural, ka-GE-EkaNeural | Georgian, `font-geor` | yes |
| kk | Kazakh | kk-KZ-DauletNeural, kk-KZ-AigulNeural | Cyrillic, bundled | `ә ғ қ ң ұ һ` |
| kn | Kannada | kn-IN-GaganNeural, kn-IN-SapnaNeural | Kannada, `font-knda` | yes |
| lt | Lithuanian | lt-LT-LeonasNeural, lt-LT-OnaNeural | Latin, bundled | no |
| lv | Latvian | lv-LV-NilsNeural, lv-LV-EveritaNeural | Latin, bundled | no |
| mk | Macedonian | mk-MK-AleksandarNeural, mk-MK-MarijaNeural | Cyrillic, bundled | `ѓ ќ ѕ` |
| ml | Malayalam | ml-IN-MidhunNeural, ml-IN-SobhanaNeural | Malayalam, `font-mlym` | yes |
| mn | Mongolian | mn-MN-BataaNeural, mn-MN-YesuiNeural | Cyrillic, bundled | `ө ү` |
| mr | Marathi | mr-IN-ManoharNeural, mr-IN-AarohiNeural | Devanagari, `font-deva` | no (taken as Hindi) |
| ms | Malay | ms-MY-OsmanNeural, ms-MY-YasminNeural | Latin, bundled | no (can be taken as Indonesian) |
| mt | Maltese | mt-MT-JosephNeural, mt-MT-GraceNeural | Latin, bundled | no |
| nb | Norwegian | nb-NO-FinnNeural, nb-NO-PernilleNeural | Latin, bundled | no |
| ne | Nepali | ne-NP-SagarNeural, ne-NP-HemkalaNeural | Devanagari, `font-deva` | no (taken as Hindi) |
| nl | Dutch | nl-NL-MaartenNeural, nl-NL-FennaNeural | Latin, bundled | no |
| pl | Polish | pl-PL-MarekNeural, pl-PL-ZofiaNeural | Latin, bundled | no |
| ps | Pashto | ps-AF-GulNawazNeural, ps-AF-LatifaNeural | Arabic, bundled | `ټ ډ ړ ږ ښ ځ څ ڼ` |
| ro | Romanian | ro-RO-EmilNeural, ro-RO-AlinaNeural | Latin, bundled | no |
| si | Sinhala | si-LK-SameeraNeural, si-LK-ThiliniNeural | Sinhala, `font-sinh` | yes |
| sk | Slovak | sk-SK-LukasNeural, sk-SK-ViktoriaNeural | Latin, bundled | no |
| sl | Slovenian | sl-SI-RokNeural, sl-SI-PetraNeural | Latin, bundled | no |
| so | Somali | so-SO-MuuseNeural, so-SO-UbaxNeural | Latin, bundled | no |
| sq | Albanian | sq-AL-IlirNeural, sq-AL-AnilaNeural | Latin, bundled | no |
| sr | Serbian | sr-RS-NicholasNeural, sr-RS-SophieNeural | Cyrillic, bundled | `ђ ћ ј љ њ џ` |
| su | Sundanese | su-ID-JajangNeural, su-ID-TutiNeural | Latin, bundled | no |
| sv | Swedish | sv-SE-MattiasNeural, sv-SE-SofieNeural | Latin, bundled | no |
| sw | Swahili | sw-KE-RafikiNeural, sw-KE-ZuriNeural | Latin, bundled | no |
| ta | Tamil | ta-IN-ValluvarNeural, ta-IN-PallaviNeural | Tamil, `font-taml` | yes |
| te | Telugu | te-IN-MohanNeural, te-IN-ShrutiNeural | Telugu, `font-telu` | yes |
| uk | Ukrainian | uk-UA-OstapNeural, uk-UA-PolinaNeural | Cyrillic, bundled | `ї є ґ і` |
| ur | Urdu | ur-PK-AsadNeural, ur-PK-UzmaNeural | Arabic, bundled | `ٹ ڈ ڑ ں ے ۓ` |
| uz | Uzbek | uz-UZ-SardorNeural, uz-UZ-MadinaNeural | Latin, bundled | no |
| vi | Vietnamese | vi-VN-NamMinhNeural, vi-VN-HoaiMyNeural | Latin, bundled | `ơ ư` and the stacked tone marks |
| zu | Zulu | zu-ZA-ThembaNeural, zu-ZA-ThandoNeural | Latin, bundled | no |

`tts: none` takes all 56 (its own row). "no" in the last column: give `lang`; such a text can be read by another voice (a Dutch line with `de` and `en` can look Spanish to the word lists of `latin-languages.md`).

## What changed in the code

| Part | What |
|---|---|
| Voices | `registry/voices.toml`, 110 Edge rows and a `none` row |
| Names | `voices::lang_code`: English and own names of the 56 (`MORE_LANGS`) |
| Detection | `make::detect_lang`: Greek, Hebrew, Bengali, Gujarati, Tamil, Telugu, Kannada, Malayalam, Sinhala, Georgian and Ethiopic by script (over 30 percent of the letters); inside Cyrillic and Arabic script by the letters in the table. Arabic and Russian lines stay as they were: all 69,421 lines of 5 words or more in the repo were run; the only lines that changed language are the new test lines and one table of code page letters |
| Rate for `fit` | `fit::more_words_per_s`, measured, below |
| Fonts | `template::SCRIPT_FONTS`: 10 new pins (below); Marathi and Nepali use `font-deva`. Persian, Urdu and Pashto take Noto Sans Arabic (`captions::arabic_script_lang`) |
| Fallback | `filterpath::fontconfig`: each script font falls back to Noto Sans. The first Bengali render drew `2026` and `AI` at about a third of the size (fontconfig took Noto Sans Math); after the fix they are full size |
| Right to left | `captions::rtl_mark` and the page direction take Hebrew as they take Arabic; transitions run right to left in Arabic, Persian, Urdu, Pashto and Hebrew (`captions::rtl_lang`) |
| Sentence ends | `captions::ends_sentence` and the Edge chunker take `।` `॥` (Devanagari, Bengali) and `።` `፧` (Ethiopic) |
| Bengali danda | The Bengali font has `।`: a Bengali video does not fetch the Devanagari font for it |
| Preview | `voices --preview <id>` with no text says the rate text's first sentence (`voices::MORE_SAMPLES`) |
| Lint | `SVX_FONT_COVERAGE` takes the letters of the new scripts as covered |

## Font pins

All from `notofonts/notofonts.github.io` at 4272183 (the commit of `font-deva`), `fonts/NotoSans<Script>/hinted/ttf/NotoSans<Script>-Bold.ttf`. Licence: SIL OFL 1.1. Read: the `OFL.txt` of each notofonts script repository (bengali, gujarati, tamil, telugu, kannada, malayalam, sinhala, hebrew, ethiopic, georgian), and the licence entry in each file. Proven by `scriptvox setup fonts` itself (download and sha256 check), 3 Dec 2026.

| Pin | File | Size | sha256 |
|---|---|---|---|
| `font-beng` | NotoSansBengali-Bold.ttf | 144,828 | 923c6a4c2eb618a57ed83f4bca855b4f5287b87906a4d9df40a2ffa8ebd8c2e8 |
| `font-gujr` | NotoSansGujarati-Bold.ttf | 201,032 | 7c1da9cad53f83804a330bad413b015987f4b6520da54263b0e39b7b8736525b |
| `font-taml` | NotoSansTamil-Bold.ttf | 77,176 | 683682d585698b8b44da066d4903762d8aaa471bdffb919ac869753689ba3950 |
| `font-telu` | NotoSansTelugu-Bold.ttf | 243,412 | ec98c4f82abfe52ebe00be298d39c469deb86cf027929987759ba1eab361fbb4 |
| `font-knda` | NotoSansKannada-Bold.ttf | 187,208 | 3db1507b3f856185fc7c00dc0addfd4797a8ea6955b86d1d21fa659cc9d5e849 |
| `font-mlym` | NotoSansMalayalam-Bold.ttf | 118,480 | d5c52d4fdf019feb21cdb748573308fa5fdd94a81d5bc71c603c076207039590 |
| `font-sinh` | NotoSansSinhala-Bold.ttf | 192,976 | e1f8867effb18940b02173a120641e526e5aaa8efc176870e62b2d49b1e6fd3f |
| `font-hebr` | NotoSansHebrew-Bold.ttf | 26,860 | da9226e886c245a7e11673c24dec82bded64d8574c1e1f03983bf89297d2aaa8 |
| `font-ethi` | NotoSansEthiopic-Bold.ttf | 375,172 | b45f16db963a94ccb6590b65d3b0e48f55cde011f7c0d4f3c00531e6b8500d6f |
| `font-geor` | NotoSansGeorgian-Bold.ttf | 54,748 | a7f6bc365b7c33372e9ff0b0422f35dad52df501a8fcd4e8766cefa430508693 |

Latin (with Vietnamese, Azerbaijani, Maltese, Welsh), Greek and Cyrillic (with Kazakh and Mongolian) are in the bundled Noto Sans; Persian, Urdu and Pashto in the bundled Noto Sans Arabic. Checked: every character of the rate texts of these languages has a glyph (test below).

## Measured rate, 3 Dec 2026

Words a second, speech time from the first to the last word event of Edge, one plain text of 13 to 30 words (6 to 11 s) on both voices of each language. Twelve languages had a second text (nl, pl, uk, el, vi, he, bn, ta, fa, sw, fi, am): the value is the mean of both. The two texts differed by up to 20 percent (Dutch 2.55 and 3.08), so a value may be off by that much; the fitter measures the voice after it speaks and corrects. No language uses a default of its script class: all 56 are measured.

| Rate | Languages |
|---|---|
| 1.5 to 1.7 | ta 1.5, ml 1.6, kn 1.65, mr 1.65, zu 1.65 |
| 1.75 to 2.1 | te 1.75, fi 1.9, gu 1.95, he 2.0, ka 2.05, lt 2.1 |
| 2.15 to 2.45 | az 2.15, lv 2.15, ne 2.15, am 2.25, et 2.3, su 2.3, sv 2.3, uz 2.3, kk 2.35, sk 2.35, uk 2.35, cs 2.4, hr 2.4, hu 2.4, sl 2.4, sw 2.4, mn 2.45 |
| 2.5 to 2.9 | bs 2.5, ms 2.55, mt 2.55, bg 2.6, ca 2.6, ga 2.6, jv 2.6, pl 2.6, sr 2.6, bn 2.65, da 2.7, fa 2.7, so 2.7, is 2.75, nl 2.8, ro 2.8, mk 2.85, si 2.85, fil 2.9, nb 2.9 |
| 3.0 and more | af 3.05, cy 3.05, gl 3.05, ps 3.15, el 3.2, ur 3.25, sq 3.55, vi 3.9 |

## Real videos, 3 Dec 2026

The worktree build, `tts: edge`, the fonts from `setup fonts`. Each script has a year (`2026`), a Latin word (`AI`) and a full stop. In `make` the `words` gate was "not checked": the network speech row of this machine did not resolve. 11 gates pass in each. The language was found from the text in every video but Tamil (given `lang: ta`).

| Language | Size | Voice picked | Length | `check --hear`, small local model |
|---|---|---|---|---|
| Bengali, with a hook | 9:16 | bn-BD-PradeepNeural | 9.5 s | 9 percent |
| Tamil | 16:9 | ta-IN-ValluvarNeural | 11.8 s | 32 percent |
| Hebrew, with a hook | 9:16 | he-IL-AvriNeural | 11.0 s | 45 percent |
| Amharic | 16:9 | am-ET-AmehaNeural | 9.2 s | 0 percent |
| Georgian | 9:16 | ka-GE-GiorgiNeural | 9.6 s | 0 percent |
| Persian, with a hook | 16:9 | fa-IR-FaridNeural | 10.3 s | 48 percent |
| Vietnamese | 9:16 | vi-VN-NamMinhNeural | 10.4 s | 89 percent |
| Greek | 16:9 | el-GR-NestorasNeural | 9.2 s | 88 percent |
| Malayalam | 9:16 | ml-IN-MidhunNeural | 9.2 s | not run |
| Georgian again, `make` with only the local model | 9:16 | ka-GE-GiorgiNeural | 9.6 s | `words` fail, exit 3; after the fix below, warn, exit 0 |

The low numbers are the small speech model (whisper small), not the voice: for the Georgian video it wrote English, "The city of Kalakshitswimiskali is one of the most beautiful cities in Kalakshitswimiskali", where "Kalakshi tswimis kali" is the sound of the first three Georgian words of the script (ქალაქში წვიმის წყალი). The voice said them; the model did not know the language.

The same Georgian brief through `make` with only the small local model (empty config folder) first failed the `words` gate (0 of 19) and exited 3, though the video was right. Fixed at the root (below): the gate now warns there, and the same make exits 0.

## Gate `words` and the languages a speech row reads

A gate must not fail a right video because the checker cannot read its language. Each speech row carries `reads_well`, the languages it hears well enough to fail a video (data on the row, not in the gate):

| Row | `reads_well` | Source |
|---|---|---|
| `whisper-small-local` | en, ar, es, fr, de, pt, id, zh, ja, ko, vi, el | measured here: `words` 85 percent or more on real Edge videos, English and Arabic from many runs |
| `whisper-large-v3-turbo-local`, `whisper-large-v3-self`, `scribe-fal` | the 12 above and it, ru, tr, hi, nl, pl, sv, ca, ms, uk, cs, ro, hu, fi, da, nb, he, fa, gl, hr, sk, sl, bg, mk, sr, bs, af | the Whisper large-v3 FLEURS error rates, not measured here (`generators::LARGE_READS_WELL`) |

`gates::words_heard_by` (used by `make` and `check --hear`): a fail in a language outside the row's list becomes a warn with the detail "the speech row <name> does not read <lang> well; check by ear, or `scriptvox setup speech-large`" and the fix `scriptvox setup speech-large`; `make` exits 0. In a language on the list the fail stays a fail (exit 3). A row with no list fails as before. The transcript of `analyze::transcribe` now names its row and the row's list.

Real, 3 Dec 2026: the Georgian brief again through `make` with only the small local model: `words` warn ("the speech row whisper-small-local does not read ka well; ... heard 1 of 19 script words"), exit 0.

Tests: `gates::tests::words_gate_warns_where_the_speech_row_cannot_read_the_language`, `generators::tests::speech_rows_know_the_languages_they_read_well`, and `tests/words_gate.rs`: a stub of the local speech plugin answers English words; `check --hear` on a Georgian script warns and exits 0, on an English script fails and exits 3. `make` calls the same function; its exit 0 is shown by the real run, not by a stub test.

Seen in the frames (`snapshot`, and full-size crops, read by eye): Bengali `শহরের বৃষ্টির পানি দ্রুত সরে যেতে হবে।` and the hook `শহরের বৃষ্টির পানি কোথায় যায়?` with joined letters; Tamil `நகரத்தில் மழைநீர் விரைவாக வடிந்து செல்ல வேண்டும்.`; Hebrew right to left, `2026` at the right end of its line and the comma at the left; Amharic `በከተማው ውስጥ ያለው የዝናብ ውሃ በፍጥነት መፍሰስ አለበት።`; Georgian `ქალაქში წვიმის წყალი სწრაფად უნდა ჩაედინოს.`; Persian in the Arabic font, joined, right to left, `می‌رود` with its zero-width non-joiner; Vietnamese `Nước mưa`, `phố`, `thoát`, `thật`, `lắp mười` with stacked marks; Greek `βροχής`, `γρήγορα`; Malayalam `ഒഴുകിപ്പോകണം`. No box for a missing letter, every caption inside the frame. Before the fallback fix, `2026` and `AI` in the Bengali video were a third of the size; after it, full size.

Also real: `voices --preview` with no text for `nl-NL-MaartenNeural` (3.7 s) and `sw-KE-ZuriNeural` (3.9 s); `dub <video> --lines <Dutch sheet> --lang dutch --plan` picks `nl-NL-MaartenNeural`.

## Left out

- **Thai, Lao, Khmer, Myanmar.** These write no space between words, and their vowel and tone marks join the letter before. One word a character (the Chinese way) would cut marks from their letters, and a line can only break at a word, which needs a dictionary. Edge splits Thai into words in its events, but Lao and Khmer came back as one event for the whole sentence. No rows, no fonts. The Thai female voice also sent no audio.
- **Inuktitut.** edge-tts 7.3.1 refuses its ids (`iu-Latn-CA-…`, `iu-Cans-CA-…`, "Invalid voice"), and the syllabics have no font here.
- **da-DK-ChristelNeural, el-GR-AthinaNeural.** No audio on 3 Dec, three tries each, twice. Danish and Greek have their male voice only.
- **Other locales of the same language**: bn-IN, ta-LK, ta-MY, ta-SG, ur-IN, sw-TZ, nl-BE, nl-NL-ColetteNeural, zh-HK (Cantonese, would need a Traditional Chinese font), zh-TW. One locale per language is enough for a first row.

## Limits

- Rates are from one or two short texts per language (above).
- The caption measurer measures a line with the font of the language. These script fonts have no Latin letters and most no digits, so `2026` or `AI` inside a Bengali line is measured with the missing-glyph width, though libass draws it with Noto Sans. The 9 renders passed `text_bounds`; a line with many Latin words may be measured a little wrong.
- `3,5` is a decimal only in the languages of `latin-languages.md`: in Dutch or Polish `fit` reads it as two numbers.
- Symbols (`≤`, `×`) are said in English in these languages.
- Detection: Marathi and Nepali are taken as Hindi; Serbian, Macedonian and Mongolian need one of their own letters, else they are Russian; Macedonian with `ј` but none of `ѓ ќ ѕ` is Serbian; a Russian line with two `ъ` and none of `ы э ё` is Bulgarian; the Latin languages need `lang`.
- The Georgian file names its family "Noto Sans Georgian Bold" and its typographic family "Noto Sans Georgian". The frames show its letters; whether libass took it by that name or by fallback was not checked.
- No open voice (`selfhost`) or local voice rows for these languages.
- With only the small local speech model, the `words` gate in a language it does not read well is a warn: nothing checks the words there. `speech-large` was not tried; its list is from published rates, not measured here.
- Cards (title, table, diagram and the others) were not rendered in Persian, Urdu, Pashto or Hebrew; the card code still lays out right to left for `ar` only. Urdu and Pashto were not rendered at all.
- The rate texts, and so the `voices --preview` sentences, were written by the agent from English, not by a speaker of each language. They are plain sentences about rain water; a native speaker may find a wrong word.
- Nobody listened to the videos; the proof is the frames and the gates.

Tests: `captions::tests::more_languages_have_their_letters_and_are_found` (every rate text: its glyphs, its script pin, its detection; with the fonts here, two pages at 9:16 and 16:9 pass `text_bounds`; without them that part prints SKIPPED), `fit::tests::every_voiced_language_has_its_rate`, `make::tests::a_video_names_the_script_fonts_it_needs` (all 14 pins), `filterpath::tests::fontconfig_escapes_xml` (the Bengali fallback), and in Python `test_chunks_split_at_the_danda_and_the_ethiopic_full_stop`.
