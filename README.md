<div align="center">

<img src="assets/traydex.png" width="96" alt="Traydex logo">

# Traydex

A native drop shelf for Windows, written in Rust.<br>
It appears when you start dragging a file and keeps files, images, text and links at hand.

[![Release](https://img.shields.io/github/v/release/ipavlin98/traydex?include_prereleases&label=release)](https://github.com/ipavlin98/traydex/releases/latest)
![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows&logoColor=white)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

English | [Русский](README.ru.md)

<img src="docs/media/drop.webp" alt="Dragging photos from Explorer onto the Traydex shelf" width="100%">

</div>

<br>

<!-- SHOWREEL: paste the https://github.com/user-attachments/assets/... link of the uploaded showreel video on the next line -->


Traydex is a panel that opens as soon as you start dragging something in Windows. Drop files, folders, images,
text or links on it to keep them for later, then drag them out into any folder or app, one by one or all at once.
Dropping on one of the action tiles instead processes the files right away: zip, convert, compress, make a PDF,
recognize text, upload and more.

**Native, with no web engine inside.** Traydex is written in Rust on [GPUI](https://www.gpui.rs/), the
GPU-accelerated UI framework of the [Zed](https://zed.dev/) editor. It doesn't use Electron, Tauri, WebView or any
other browser engine: the interface is drawn directly with DirectX. It's a single executable that starts quickly
and stays light while it waits in the tray.

> **Note:** this is an alpha version. I use Traydex every day, but there will be bugs. If you find one, please
> [report it](https://github.com/ipavlin98/traydex/issues/new/choose).

## Download

The latest version is on the [Releases](https://github.com/ipavlin98/traydex/releases/latest) page:

| | Installer | Portable |
|---|---|---|
| 64-bit (most PCs) | `Traydex-<version>-x64-setup.exe` | `Traydex-<version>-x64-portable.zip` |
| ARM64 (Snapdragon, Surface Pro X) | `Traydex-<version>-arm64-setup.exe` | `Traydex-<version>-arm64-portable.zip` |
| 32-bit Windows 10 | `Traydex-<version>-x86-setup.exe` | `Traydex-<version>-x86-portable.zip` |

If you're not sure, choose **x64**. Your system type is shown in *Settings → System → About*.

- **Installer:** installs for the current user without admin rights, adds a Start menu shortcut and an entry in
  *Installed apps*.
- **Portable:** a folder that can live anywhere, including a USB drive. All data stays in the `data` folder next to
  the exe, and Traydex doesn't start with Windows unless you turn that on.

After launch Traydex runs in the tray. Start dragging any file to open the shelf.

Traydex checks GitHub for a new version at startup and once a day and offers it at the bottom of the window. **Update**
downloads the file for your system (installer or portable, x64, ARM64 or x86), verifies its SHA-256 checksum, installs
it and restarts Traydex. Alpha builds are offered alpha and stable releases; stable builds only stable ones. Check by
hand with the button next to the version at the bottom of Settings, or turn automatic checks off there.

Requirements: Windows 10 (1803 or newer) or Windows 11.

The app isn't code-signed yet, so Windows may show "Windows protected your PC" on the first launch. Click
**More info → Run anyway**. Releases are built from this repository by
[GitHub Actions](https://github.com/ipavlin98/traydex/actions/workflows/release.yml) and include SHA-256 checksums.

## Features

### Opening the shelf

<img src="docs/media/corner.webp" alt="Opening Traydex by dragging a file, a hot corner or a shortcut" width="100%">

The shelf opens when a drag starts and hides when you click outside it. It can also be opened with a hot corner,
`Ctrl+Shift+Space` (can be changed or turned off) or the tray icon. With *Only on shake* enabled, it opens only when you shake the
cursor during a drag.

Dragging a file over an open note lets you attach it. An active phone transfer stays open and ignores new drops.

### Workspaces

Scroll over the workspace name in the title bar to switch shelves. Click the name to see all workspaces, create
one, or hover over a row to rename or delete it. While dragging files, text or cards from the shelf, hold the cursor over the workspace
name to open the list, hold over a workspace to switch to it or over *New workspace* to create one, and move back onto the shelf or an action tile to close
the list and drop or move cards there. Each workspace has its own cards, notes, watched folders and action tiles. New workspaces start
with a copy of the active tiles and tab views in *Main*. You can then change them independently. Right-click a tab and
turn on *Open first* to choose the tab a workspace opens with, sort its cards by date, name or size, or have old cards
removed after a day, week or month.

### Actions on drop

<img src="docs/media/actions.webp" alt="Dropping photos on Compress and To PDF tiles" width="100%">

During a drag, the shelf shows action tiles. A photo dropped on *Compress* gets a smaller copy next to it; several
images dropped on *To PDF* become one document. Progress is shown in the title bar, and the result is added to the
shelf.

In Settings, choose where tile results go by default. The shelf is selected initially. You can also
choose the clipboard or both, and override the choice for individual tiles. File actions copy paths.
Downloads without a shelf card go to *Downloads → Traydex*. File path and Base64 follow the same text options as OCR.

Traydex scrolls to the card you add. Drop files already on the shelf or paste the same text again and all matching cards pulse together, even when dropped alongside new files (only repeats pulse). Unpinned matches move to the top below the pins.

### Tile setup

<img src="docs/media/tiles.webp" alt="Adding and reordering quick action tiles" width="100%">

Choose which tiles to show, change their order and configure each one: target folder, search engine, upload server
and so on. All available actions are listed [below](#quick-actions).

Open *Actions → Enabled tiles* to edit or reorder your tiles. Click a shelf tile marked *Needs setup* to open its editor directly.

Only tiles with custom settings or saved credentials appear in the recovery list. Re-enable it or choose a saved configuration under *Disabled tiles*.

<table>
<tr>
<td width="50%" valign="top">

### Dragging out

<img src="docs/media/dragout.webp" alt="Dragging several cards out of Traydex into a folder" width="100%">

Select several cards and drag them into a folder or an app. *Drag everything* takes the available cards in the current tab or search results. Hold `Ctrl` while dropping to take the cards off the shelf, or make that the default in Settings.<br><br>

</td>
<td width="50%" valign="top">

### Preview

<img src="docs/media/preview.webp" alt="Previewing images and documents inside Traydex" width="100%">

Double-click a card or press `Space`. After browsing, the shelf shows the last card you viewed. Images (including animated GIF and WebP), text, code, folders, archives, PDF and
Office files open inside the panel; the arrow keys switch between them. The mouse wheel zooms into a photo, dragging
moves it.<br><br>

</td>
</tr>
<tr>
<td width="50%" valign="top">

### Notes and search

<img src="docs/media/notes.webp" alt="Creating a note and finding it with search" width="100%">

`Ctrl+N` creates a note that saves as you type, supports lists, clickable `[ ]` checkboxes, `Ctrl+click` URLs, `Ctrl+F` search, and right-click Windows spellcheck suggestions. Attach files with the paperclip button, drag-and-drop, `Ctrl+V`, or `\` (`@`): hover a link to peek, click to open it, or drag all attachments out at once from the bottom strip; cards linked in notes stay safe when clearing the shelf. Copy a note or drag it into an app, and its text and files arrive together; a setting keeps files added to notes off the shelf. `/` or `Ctrl+F` searches the shelf, tolerating typos and text typed in the wrong keyboard
layout.<br><br>

</td>
<td width="50%" valign="top">

### Text recognition

<img src="docs/media/ocr.webp" alt="Recognizing text from a screenshot" width="100%">

Drop a screenshot, a photo or a scanned PDF on *Recognize text* to extract its text. It uses the OCR built into
Windows and works offline.<br><br>

</td>
</tr>
<tr>
<td width="50%" valign="top">

### QR codes

<img src="docs/media/qr.webp" alt="Turning a note into a QR code" width="100%">

Show a link or a note as a QR code. *To phone* does the same for files: scan the code to open them on a phone over
Wi-Fi.<br><br>

</td>
<td width="50%" valign="top">

### Appearance

<img src="docs/media/customize.webp" alt="Switching layout, theme and language" width="100%">

List or grid view for each tab, color themes (light, dark, Catppuccin, Dracula, Soft Sand or your own JSON files) with your
own accent, background and text colors, transparency and blur, interface scale from 90% to 150%, logo and name in
the title bar or a cleaner title, smooth scrolling. Animations follow the Windows *Animation effects* setting.
When enabled, the underline glides between shelf tabs.
Available in English, Russian, Chinese, Hindi, Spanish and French.<br><br>

</td>
</tr>
</table>

### Watched folders

Add folders such as *Downloads* at the top of the *Actions* page, and their files and subfolders appear on that
workspace's shelf by themselves, new ones included. A card goes away when its file is deleted or moved; a card you
remove yourself doesn't come back.

## Quick actions

| Tile | What it does |
|---|---|
| Folder | Moves or copies files to a chosen folder |
| ZIP archive, Extract | Packs files into a ZIP; extracts ZIP, 7z, RAR, TAR and other archives |
| To JPEG, To PNG, Compress photos | Converts images or makes a smaller copy (MozJPEG or WebP) |
| Strip metadata | Removes EXIF, GPS and camera info from JPEG, PNG and WebP (lossless unless EXIF orientation requires rotating pixels) |
| To PDF | Joins images and text files into one PDF |
| To note | Creates a new note with the dropped files attached |
| Recognize text | Extracts text from screenshots, photos and scanned PDFs |
| QR code, To phone | Shows text as a QR code; shares files with a phone over Wi-Fi |
| Rename | Renames files by a rule: date and number, custom name, transliteration, web-friendly names |
| Web search | Searches text, file names or images in Google, Bing, Yandex, DuckDuckGo, YouTube or a custom engine |
| Imgur, Custom server | Uploads a file and returns a link |
| File hash | SHA-256 and MD5, with an optional VirusTotal check |
| Video to GIF, Download video | Converts a video to GIF; downloads a video by link (ffmpeg / yt-dlp are downloaded on first use) |
| File path, Base64 | Returns full file paths, or a file as a `data:` URI |
| Program | Passes files to any program or script |
| Plugins | Custom tiles in PowerShell, Python, `.bat` or `.exe` ([documentation](docs/plugins.md)) |

## Shortcuts

Selection takes priority over the pointer when copying, opening, pinning or removing cards with the keyboard. With no selection or highlighted card, `Ctrl+C` copies the current list.

| Action | Keys |
|---|---|
| Show or hide the shelf | `Ctrl+Shift+Space` |
| Paste from clipboard | `Ctrl+V` |
| New note | `Ctrl+N` |
| Search | `/` or `Ctrl+F` |
| Preview | `Space` or double-click |
| Open | `Enter` |
| Move between cards | Arrows, `PageUp`/`PageDown`, `Home`/`End` |
| Clear the current tab or search results | `Ctrl+Delete` |
| Copy, delete, undo removal | `Ctrl+C`, `Delete`, `Ctrl+Z` |
| Undo, redo in text fields | `Ctrl+Z`, `Ctrl+Y` |
| Select all, select a range | `Ctrl+A`, `Shift`+click |
| Pin to the top | `P` |
| List / grid | `Ctrl+G` |
| Hide the shelf and keep dragging | Right-click while dragging |
| Take a card off the shelf as you drop it into an app | Hold `Ctrl` while dropping |
| Hide | `Esc` |

Explorer's context menu also gets a *Send to Traydex shelf* item (on Windows 11, under *Show more options*).

## Data and privacy

All data is stored locally: in `%LOCALAPPDATA%\Traydex`, or in the `data` folder of the portable version. There are
no accounts and no telemetry. Traydex connects to the internet only for tiles that need it (uploads, web search,
VirusTotal and downloading ffmpeg) and to check GitHub for updates, which can be turned off in Settings. Files from Explorer aren't copied; the shelf stores a link to the original, and a card shows the folder the file is in.
Pasted images and files from browsers are kept in Traydex itself: their cards say *Stored only in Traydex*.
Removing such a card sends the file to the Recycle Bin, and restoring it there brings the card back; with that
setting off, Traydex asks first, because the file is deleted for good. Logs are in the `logs` subfolder.

## FAQ

**How do I disable autostart?**
Settings → *Start with Windows*.

**The shelf opens too often.**
Enable *Only on shake*, or disable *Show while dragging* and use the shortcut or a hot corner.

**How do I uninstall it?**
Installer version: *Settings → Apps → Installed apps*. Portable version: turn off *Start with Windows* and the
Explorer menu item in Settings, quit from the tray icon and delete the folder.

**Is there a macOS or Linux version?**
No. Traydex is built around Windows drag-and-drop, Explorer and the tray.

## Plugins

A plugin is a tile backed by your own script in PowerShell, Python, `.bat` or any `.exe`. Add an `action.json`,
pack the folder as `.tdx` and drop it on Traydex to install. See [docs/plugins.md](docs/plugins.md) and the examples
in [examples/plugins](examples/plugins). The complete description of every feature is in the
[manual](docs/manual.md).

Plugin file settings accept any file type, including a `.txt` prompt. You can also paste a path directly.

If the author enables `"multiple_instances": true` in `action.json`, drop the same bundle again or click the plugin
under *Plugins* to add another tile with its own settings.

## Contributing

Bug reports, ideas and pull requests are welcome. Build instructions and code rules are in
[CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE). Third-party licenses are listed in `THIRD-PARTY-NOTICES.txt`, included in every release.
</content>
