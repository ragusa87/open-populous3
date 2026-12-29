# Language files (original `language/langNN.dat`)

Every text the game shows (menus, debug options, level names, briefings, hints, messages), one file per
language. Parsed by `pop3_format::language` (`Language::load`, example `lang_info`). Read-only, never shipped.
Read from the install's `language/` dir (`pop3_format::install::subdir`, next to `data/`). Open work:
[todo/level-data.md](../todo/level-data.md) "Texts".

## The player's language [ours]
`language.rs`: English, French, German, Spanish, Swedish, Dutch or Polish (`PlayerLanguage`), by its ISO 639-1 code.
- **The setting**: Options > Game > Language, kept in `settings.json` (`language`, `"en"` by default). It goes round the
  languages with texts: English always, those whose `langNN.dat` is more than a placeholder, those one of our levels
  has an `.ftl` for. So with `--no-original` and levels in English only, it stays on English.
- **The flag**: `--language=fr` for one run, over the setting and not saved (changing the setting in the menu is).
- **What follows it**, at once when it changes: the original's texts (`original_texts`: the panel's tooltips, the
  encyclopaedia, the messages, level names and briefings), the menus' font and logo (rev/menus.md "Files and widget
  placement"), the intro (`movie::intro_file`), our levels' names, briefings and messages. What is missing in it is English:
  a whole `langNN.dat` or intro file, a key of our `.ftl`.
- **What does not**: our own interface (menus, HUD, dialogs) is written in English in the code ("Our texts and the
  fallback"). Japanese, Chinese and Russian files are placeholders in the installs seen, so they are not offered.
- **Accents**: Bevy's built-in font is a cut of Fira Mono without any accented letter; the whole font (`assets/fonts`,
  built into the game by `fonts.rs`) takes its place. In the original's fonts a character's glyph is its byte in the
  language's code page (`language::font_code`). Polish letters in the message dialog (`f00t3`, one font for all the
  languages) are a guess: nothing says it has them.

## Layout [files]
- No header: texts follow each other, each ending with a 0 unit. A text's number is its position, from 0.
- Units are 16-bit little endian, but none is above 255: each holds one byte of a Windows code page, not UTF-16.
  Western languages use 1252 (0x85 is an ellipsis, 0x99 a trademark sign), Polish 1250 (0xB3 is ł there, ³ read
  as Latin-1). The parser turns them into Rust strings (UTF-8).
- Every full file has the same 1 318 texts, so a number is the same text in every language.

| File | Language | Bytes |
|---|---|---|
| lang00 | English | 207 264 |
| lang01 | French | 235 608 |
| lang02 | German | 247 476 |
| lang04 | Spanish | 240 972 |
| lang05 | Swedish | 209 428 |
| lang06 | Dutch | 243 402 |
| lang07 | Polish | 229 432 |
| lang03, lang08-11 | placeholders: `20 0D 0A` (3 bytes), no text | 3 |

(French release checked here.)

## Contents [files]
This spec never quotes the original texts: it gives their numbers and what kind of text they are.
- From 0: key names, error messages, debug options.
- The campaign texts are grouped per level: its name, then its briefing, then its hints and messages, in level
  order. Level 3's name is text 647 and its briefing 648; level 4's name is 653, level 5's 660.
- The last text is an error message.

## Our texts and the fallback (design, only our levels' texts implemented)
In use for our own levels (`level_texts.rs`, keys in level-format.md "Making a level"), in the player's language; the rest is due when the game first shows translatable text of its own.
The original texts are never shipped, so the game needs its own for `--no-original` and for everything the
original has no text for (sandboxes, new UI). Chosen format: **Fluent** (`.ftl`, the `fluent` crates).
- Why not CSV: briefings span several lines and hold quotes and commas, and CSV has no place for plurals,
  variables or translator comments. Why not PO (gettext): the best translator tools (Poedit, Weblate), but its keys
  are usually the English sentence and its Rust support is thinner. Fluent has named keys, variables and plurals
  (`{ $count } braves`), multi-line texts and comments, maintained Rust crates, and Weblate supports it.
- One file per language: `assets/lang/en.ftl`, `fr.ftl`... Keys are ours and named (`level-3-name`,
  `brave-count`); game code only ever asks for a key, never for an original text number.
- A table maps keys to original text numbers (`level-3-name` -> 647). With the original files, a key that has
  a number reads `langNN.dat` (the player's language); without them, or for keys
  without a number, our `.ftl` file of that language, then English.
- Our texts are written here, never copied from the original files.

## Open
- Which text number names each level: the groups have different lengths, and no table in `POPTB.EXE` pairs 647
  with 653 (u16 or u32). The scripts' message numbers (`CREATE_MSG_NARRATIVE idx`) do not help: they go through
  a fixed table of message texts (rev/ui.md "Messages: icons and the message dialog"), not an offset.
  Maybe the level header holds one: to find.
