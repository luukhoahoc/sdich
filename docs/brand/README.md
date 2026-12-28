# sdich brand

The Vietnamese word is *dịch* (translate). Its dot below is an apricot blossom, *hoa mai*. The app
icon keeps the same pair: the letter **s** with the same blossom as its full stop.

| File | Use |
|---|---|
| `assets/sdich.svg` | App icon, 48 px and up |
| `assets/sdich-small.svg` | The same pair, centred and 12 % larger, 16 to 32 px. The popup and the window use it |
| `crates/app/windows/sdich.ico` | Windows program and tray icon, made from the small icon |
| `docs/brand/wordmark.svg`, `wordmark-dark.svg` | Wordmark for light and dark backgrounds |
| `docs/brand/source/wordmark.webp`, `icon.webp` | The approved Muse Image artwork that is traced |
| `docs/brand/source/build_logo.py` | Builds every file above: `uv run docs/brand/source/build_logo.py` |

| Colour | Hex |
|---|---|
| Ink | `#16182B` |
| Blossom | `#F6B81A` |
| Cream | `#FFF6E0` |

- Do not use the letter "ị" alone as an icon. On its own it is a Vietnamese nursery word for going
  to the toilet.
- At 16 px the hole in the blossom closes and the petals are hard to tell apart.
