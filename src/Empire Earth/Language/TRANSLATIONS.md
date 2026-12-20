# Translations

The game is English only today. This folder holds the texts a future language project starts from. The build
reads none of the files listed here; it reads only `Language.rc`, through `tools/lang_strings.py` and
`tools/units.py`.

## Game strings: `Language.<lang>.rc`

`Language.rc` is the English string and dialog table. Each `Language.<lang>.rc` beside it is one translation, in the
same format:
- the same dialogs and STRINGTABLE blocks, in the same order;
- each id's translated text;
- its own `LANGUAGE` statement;
- `#pragma code_page(65001)`, since the files are UTF-8.

An id the translation lacks is left out, so diffing a file against `Language.rc` shows what is missing.
`tools/lang_strings.py`'s `parse_rc` reads every one of them, and `rc.exe` compiles them.

The source is the Art of Conquest `Language.dll` of each language in the community installer (Empire Earth
v2.0.0.0, setup v1.7.2).

| File | Language | Strings | English ids missing | Notes |
|---|---|---|---|---|
| `Language.de.rc` | German | 3,708 | 70 | |
| `Language.es.rc` | Spanish | 3,708 | 70 | |
| `Language.fr.rc` | French | 3,708 | 70 | |
| `Language.it.rc` | Italian | 3,708 | 70 | |
| `Language.ko.rc` | Korean | 3,399 | 425 | The installer's Art of Conquest DLL for Korean is the original game's. It lacks the Art of Conquest strings and has 46 ids of its own, in a block before the port's. |
| `Language.pl.rc` | Polish | 3,708 | 70 | |
| `Language.pt-BR.rc` | Portuguese (Brazil) | 3,708 | 70 | |
| `Language.ru.rc` | Russian | 3,708 | 70 | |
| `Language.zh-CN.rc` | Chinese (Simplified) | 3,603 | 176 | String 32835 is corrupt in the source DLL (control characters and NULs), and rc.exe cuts it at the first NUL. |
| `Language.zh-TW.rc` | Chinese (Traditional) | 3,708 | 70 | |

The 70 ids every translation lacks are the strings this project added since: the graphics, sound and AI settings
and the lobby's computer players (33100 onwards). One string this project added is translated in every file, in a
last block of its own: 33180 "Fastest", the fifth game speed (gameoptions.yaml speeds `fastest`), our wording
beside each file's own Slow / Fast / Very Fast.

## Lobby texts: `WONLobby/<lang>/`

These are the lobby's three resource files in each language: `_LobbyResource.cfg`, `_GameResource.cfg` and
`_WONStatus.cfg`. They come from the same installer, the community's reworked lobby files. `en` is byte for byte the
English text the game reads today (`Data/WONLobby Resources`, from the media release).

The game reads these files as UTF-16; they are stored here as UTF-8. Converting one back to UTF-16 LE with a BOM
gives the installer's file exactly. There is no Simplified Chinese lobby: the installer's one Chinese lobby is
Traditional (`zh-TW`).
