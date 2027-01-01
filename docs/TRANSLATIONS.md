# Game translations

Choose **Settings > Interface > Language**, click **OK**, then restart. Cancel discards a pending change.
The setting is local to this installation. The game reads it once before loading fonts, the menus and lobby text.

In the browser, reload the page after pressing **OK**. The language preference stays in local
storage for that site. Menu and lobby text, the random map form and regional fonts load on
demand. The language choice stays separate from multiplayer compatibility and saved games.

On desktop, you can also edit the top-level language setting in `config.yaml` while the game is closed.

```yaml
language: pt-BR
```

The shipped tags are `en`, `cs`, `de`, `es`, `fr`, `it`, `ko`, `pl`, `pt-BR`, `ru`, `zh-CN` and `zh-TW`.
All shipped packs supply every English game and lobby key. English is the default and supplies missing entries in partial packs.
An unavailable pack or unreadable translation table falls back to English. Keep the English pack installed.

## Editing a pack

The source files live in [data/lang](../data/lang). An installed game reads `Data/lang` under its data root.
The language folders are separate from the gameplay tables and are excluded from the network data checksum.
No build or resource compiler is needed. Restart after editing.
The lobby reads its labels and messages from `lobby.csv`. LAN Help opens the local
`Data/WONLobby Resources/Help/HelpRoot.html` directly. Legacy CFG files no longer control either.

1. Make a directory named for the language tag, using ASCII letters, digits and hyphens.
2. Create `language.yaml` with the native display name and decimal Windows LANGID. For example, German uses
   `name: Deutsch` and `langid: 1031` on separate lines. The LANGID selects existing font and locale behavior.
   Set `english_name` when the native name needs a font that only loads after switching languages.
3. Create UTF-8 `strings.csv` with the header `id,text`. Copy the numeric IDs you want to translate from English.
   Keep whitespace and printf placeholders in order. Quote fields containing commas, quotes or newlines and
   double any quotes inside them. Omit an untranslated row to inherit English.
4. Optionally add `lobby.csv` with the header `resource,key,text`. Keep the resource and key unchanged.
   Numbered placeholders such as `<s1>` can move within the text. Retain the same set of placeholders.
5. Run `python -I tools/lang_strings.py --check` for duplicate keys, invalid text, placeholder mismatches
   and fallback counts. The check requires every shipped pack to be complete. Run `cargo test -p ee_base util::strings` to check runtime loading and English parity.

Updating a standalone play folder replaces its language directory. Keep edits in the checkout or use
`tools/update_play_dir.py --no-lang` to retain local packs.

## Sources

The initial translations came from the community installer for Empire Earth v2.0.0.0 (setup v1.7.2).
Its Korean translation covered the base game, and its only Chinese lobby was Traditional Chinese.
The catalogs add the missing expansion text, settings and service messages. The Simplified Chinese lobby
was adapted from Traditional Chinese using OpenCC and manual terminology changes. The Czech pack is based on
the official Czech release of The Art of Conquest. The CSV files are now the editable source. No conversion
tools or original resource files are required to play.
