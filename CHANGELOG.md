# Changelog

## 0.2.0-beta.4

- **Fixed on KDE Plasma and Hyprland:** the icons beside a selection now close at the first click outside. Some apps keep the text selected after a click, and there the icons stayed for 4 seconds. The click still reaches the app below, a pinned popup stays open, and a replacement that is under way goes on.
- **New logo:** the letter s beside an apricot blossom, in the app, the tray and the Windows installer.

Still for trying out, on both systems:

- **Windows 11:** tested on GitHub's Windows machines, not yet on a real PC, with a second monitor or with a scaled screen. Reading text in a part of the screen is missing, and sdich cannot read or paste in programs that run as administrator. When you click or press a key that can copy while an app is very slow to copy, a late copy can still replace what was in your clipboard. The installer is not signed, so Windows can warn: choose "More info", then "Run anyway".
- **KDE Plasma 6.3 or newer on Wayland:** tested on Plasma 6.8 in an automatic session, with a GTK text field and Konsole. In a real session only the click that closes the icons is tried. Browsers, a second monitor and a scaled screen are not tested yet.

On Hyprland, version 0.1.0 stays the one that the install command gets.

## 0.2.0-beta.3

- **Pick the provider in the popup:** click the name of the provider at the top, choose another one, and sdich translates that text again with it. The choice counts for that text only, and the order in your settings stays. "Open in window" still uses your usual order.

Still for trying out, on both systems:

- **Windows 11:** tested on GitHub's Windows machines, not yet on a real PC, with a second monitor or with a scaled screen. Reading text in a part of the screen is missing, and sdich cannot read or paste in programs that run as administrator. When you click or press a key that can copy while an app is very slow to copy, a late copy can still replace what was in your clipboard. The installer is not signed, so Windows can warn: choose "More info", then "Run anyway".
- **KDE Plasma 6.3 or newer on Wayland:** tested on Plasma 6.8 in an automatic session, with a GTK text field and Konsole. A real session, browsers, a second monitor and a scaled screen are not tested yet.

On Hyprland, version 0.1.0 stays the one that the install command gets.

## 0.2.0-beta.2

- **KDE Plasma 6.3 or newer on Wayland, to try out:** reading, replacing, the icons, text in a part of the screen, the typing window, the tray icon and the settings work as on Hyprland. Super+Shift+D reads a selection there, because KDE shows the desktop with Super+D. KDE keeps the hotkeys, and sdich never takes one from another program.
- **Fixed on Windows:** your clipboard could lose its content when an app was very slow to copy. Some apps do not tell which text is selected, so sdich copies it and then puts your old content back. When the copy came after more than 1.5 seconds, the selected text stayed in the clipboard. sdich now watches for a late copy for 10 more seconds.

On Windows, what you copy yourself stays. So when you click, or press a key that can copy, in those seconds, sdich stops watching, and a late copy can still replace the old content.

The limits of 0.2.0-beta.1 below still apply. Windows can warn about the installer, because it is not signed yet. Choose "More info", then "Run anyway".

On KDE it is tested on Plasma 6.8 in an automatic session, with a GTK text field and Konsole. A real session, browsers, a second monitor and a scaled screen are not tested yet.

On Hyprland, version 0.1.0 stays the one that the install command gets.

## 0.2.0-beta.1

The first version for Windows 11, to try out. It looks and works as on Hyprland.

- **Windows:** read a selection with Ctrl+Alt+D, replace it with Ctrl+Alt+R, open the typing window with Ctrl+Alt+T, and turn smart editing on or off with Ctrl+Alt+E. The icons beside a selection, the settings and the tray icon are there too.
- **Installer** in English and Vietnamese, without administrator rights, and a zip.
- **Fixed everywhere:** Google sometimes sends Vietnamese letters and accents apart. sdich joins them, so that a search finds the pasted text.
- **Fixed on Hyprland:** a second sdich could start beside the first.

Windows can warn about the installer, because it is not signed yet. Choose "More info", then "Run anyway".

Known limits on Windows: it is tested on GitHub's Windows machines with Chrome, Edge, Firefox and Notepad, and not yet on a real PC, with a second monitor or with a scaled screen. Reading text in a part of the screen is missing. sdich cannot read or paste in programs that run as administrator.

On Hyprland, version 0.1.0 stays the one that the install command gets.

## 0.1.0

The first release, for Hyprland on x86_64.

- **Read:** select text in any app and press Super+D, or click the icon beside the selection. The translation opens beside the pointer.
- **Replace:** Super+Alt+D translates the selection in place. The clipboard gets its old content back.
- **Smart editing:** Super+Alt+E turns rough or mixed text into clean writing, with styles and tones. It needs an AI provider.
- **Typing window and screen regions:** translate what you type, or text inside a picture.
- **18 provider choices:** Google works without a key. DeepL, AI services, local models and gateways are the others. Keys stay in the system keyring.
- **Settings** for hotkeys, icons, languages and providers, in English and Vietnamese, with a tray icon.

Install it with the command in the [README](https://github.com/luukhoahoc/sdich#install).

Known limits: Hyprland only. The tests on a real desktop ran on Arch Linux; on Fedora and Debian only the start of the programs is tested. Windows and macOS come next.
