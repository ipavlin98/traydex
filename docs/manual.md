# Traydex manual

The complete description of what Traydex does and how it works. For a short overview, see the [README](../README.md).

Traydex is a drop shelf for Windows 10/11, written in Rust on top of GPUI. The UI is rendered with DirectX; there
is no WebView inside.

## Installing and running

Every version on the [Releases](https://github.com/ipavlin98/traydex/releases/latest) page has an installer
(`*-setup.exe`) and a portable zip (`*-portable.zip`) for x64, ARM64 and 32-bit x86.

- The installer installs Traydex for the current user into `%LOCALAPPDATA%\Programs\Traydex` without admin rights,
  adds a Start menu shortcut and registers it in the list of installed apps. On uninstall it closes Traydex, removes
  autostart and the Explorer menu item, and asks whether to delete the shelf and the settings too.
- The portable zip is a folder with `Traydex.exe` and `portable.txt`. While `portable.txt` sits next to the exe, the
  shelf, settings and logs live in the `data` folder next to it instead of `%LOCALAPPDATA%\Traydex`, and autostart
  and the Explorer menu item are off by default. Turning autostart off removes only this copy's entry, so a portable
  copy never touches the autostart of an installed one.

Traydex stays in the tray after the panel hides; quit it with a right click on the tray icon → *Quit Traydex*. The
icon can be hidden in Settings (*Tray icon*); then the panel opens with the shortcut, the hot corner or by launching
Traydex again, and tray notifications aren't shown.

### Updates

With *Check for updates automatically* on (the default; off in the `--test-profile` profile), Traydex asks the
GitHub API for the repository's releases a minute after startup and then every 24 hours while it runs. The button
next to the version at the bottom of Settings checks right away and also reports when the version is current or the
check failed; automatic checks run without a sign in Settings and only write failures to the log. A check gives up after
20 seconds. The version itself is a link to the Releases page.

- **What fits this copy.** The architecture is the one Traydex was built for (x64, x86 or ARM64), the form is
  portable when `portable.txt` sits next to the exe and the installer otherwise, and the channel follows the running
  version: a pre-release (`0.2.0-alpha`) is offered pre-releases and stable releases, a stable version only stable
  ones. Versions are compared by Semantic Versioning, so `1.0.0` replaces `1.0.0-alpha`, and from then on that copy
  stays on stable releases. Drafts and releases without this copy's file or `SHA256SUMS.txt` are skipped; the newest
  remaining release wins.
- **Offer.** A newer version appears at the bottom of the window: *Version X is available* with *Later* and
  *Update*. If the window is hidden when an automatic check finds it, a tray notification says so too. *Later* hides
  that version from automatic checks until Traydex restarts; a manual check always shows it.
- **Update.** The file and `SHA256SUMS.txt` go to `%TEMP%\Traydex-update` (a job with progress that can be stopped);
  a file whose SHA-256 differs from the published one is refused. The installer then runs with
  `/SILENT /SUPPRESSMSGBOXES /NORESTART /relaunch=1` in the interface language, after Traydex has saved the shelf and
  quit; `/relaunch=1` makes it start Traydex again when it's done. The portable zip is unpacked next to the exe: every
  file except `portable.txt` is replaced (the exe keeps its own name, the previous files stay as `*.update-old`), and
  the new exe starts with `--after-update`, which waits up to 15 seconds for the old copy to quit instead of handing
  over to it. The download folder and the `*.update-old` files are removed on the next start.

## Features

- The panel appears as soon as a system drag (OLE drag-and-drop) starts in any app: files and folders from Explorer,
  text, links and images from browsers, attachments from mail clients. Focus doesn't change. Drop targets replace
  the open page immediately. Open notes accept attachments, and active Phone Share rejects drops to keep serving files.
- Selecting text, moving or resizing windows and other moves with a pressed button don't bring the panel up.
- *Only on shake* (*Off* by default): the panel doesn't appear right away, but when you shake the cursor
  horizontally while dragging. A slider sets the sensitivity from 1 to 10; its leftmost position is *Off*. Level 1
  needs three sharp changes of direction of at least 50 px within a second, level 10 needs two of at least 8 px. The
  former *Low* and *High* choices become 3 (three of 30 px) and 7 (two of 15 px).
- *Hot corner* (off by default): pick a screen corner in Settings, and pushing the cursor into it shows or hides the
  panel. Only outer corners of the desktop, where the cursor actually stops, work; a corner between two monitors
  doesn't. The corner fires again once the cursor has moved 60 px away from it or has been inside the Traydex
  window. Entering the corner with a mouse button held does nothing. If a full-screen window (video, game,
  presentation) is in front on the same monitor, the corner doesn't open the panel. Windows doesn't pass mouse
  movement and clicks to a non-elevated Traydex while a window run as administrator is in front, so then Traydex
  checks the cursor position and whether a drag is running every 30 ms instead. This also lets a drag started in an
  app run as administrator bring the panel up.
- A panel that opened by itself hides right away when the drag ends and the cursor isn't over it. If you drop
  something on Traydex, the panel stays open as if you had opened it yourself. A panel opened manually (tray icon,
  shortcut, hotkey or hot corner) or left open after a drop hides when you click anywhere outside it, after the
  button is released, so you can press outside and immediately drag something else into it. Hiding the window saves
  and closes an open note back to the shelf, while an active Phone Share server keeps the window open on focus loss.
  The pin in the title bar turns auto-hide off in every case.
- By default the window sits in the top-left corner. Drag it by the title bar and resize it by any edge or corner.
  It snaps to screen edges and remembers its position and size between launches. Both can be reset in Settings; the
  default size is a 540 × 540 square.
- Color themes: light, dark (pure black), Catppuccin Mocha, Dracula, Soft Sand, your own from JSON files, or the
  light or dark one following the system (see *Color themes* below).
- Languages: English, 简体中文, हिन्दी, Español, Français, Русский. The system language is used by default, English if
  the system language isn't in the list. Switch it in Settings. The interface font is Segoe UI in every language, so
  Latin text and digits look the same everywhere; Chinese and Hindi characters fall back to Microsoft YaHei UI and
  Nirmala UI.
- Start with Windows (on by default, off in Settings): Traydex starts hidden in the tray. The entry lives in
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Accepts files and folders, text, links, PNG and DIB images, and virtual files through the standard OLE stream.
- Adding a card manually scrolls it into view. Dropping files already on the shelf or pasting the same text
  makes all matching cards pulse together, even under the pointer and even when dropped alongside new files (only
  repeats pulse). Unpinned matches move to the top below the pins, right after any newly added cards.
  The pulse colors the row background or grid border. Selected grid cards keep their accent border and pulse
  in the background instead.
  With Windows animation effects off, the highlight stays steady until it clears. Folder scans and background
  results do not trigger this scroll.
- Drag one or several cards back out into apps and Explorer; copy them to the clipboard, open the original.
- Quick actions: while you drag, the panel shows target tiles. Whatever you drop on a tile is moved or copied to a
  folder, zipped, converted to JPEG/PNG or GIF, compressed (MozJPEG or WebP), joined into a PDF, renamed by a rule,
  copied as a data URI, hashed (SHA-256, MD5 and optionally VirusTotal), turned into text (Windows OCR) or a QR
  code, uploaded to Imgur or your own server, opened on your phone via a QR code, searched on the web (text, file
  name or image), or handed to a program or script. The *Drop here* strip above the tiles adds to the shelf; the
  gaps between tiles don't accept drops.
- Preview any card right in the panel: double-click (can be turned off in Settings, then a double-click opens the
  file), `Space` on the card under the cursor, or the eye button. Images (including animated GIF, animated WebP and
  SVG) fit the window; the mouse wheel zooms a raster image up to 16 times around the cursor, dragging moves the
  enlarged image
  without uncovering its edges, a double-click zooms 3 times at the cursor or back to fit, and the next card starts
  fitted again (SVG and images whose size can't be read don't zoom); text and code are shown with line numbers, the
  first 2 MB for large files; folders and ZIP archives as a grid of tiles with names and sizes (a tooltip
  shows a name that doesn't fit and the path inside an archive); notes and links in
  full and editable right away. Everything else (PDF, Office documents, video, HTML and so on) opens with the same
  Windows preview handler as the Explorer preview pane. If there's no handler, you see a thumbnail or icon, the file
  type and an *Open* button.
- Notes: the plus button before the storage button, the *new note* button on an empty shelf or an empty *Notes*
  tab, or `Ctrl+N` opens an empty note; selecting one or more non-note cards on the shelf and clicking `+` in the
  selection bar, pressing `Ctrl+N`, or dropping files onto the *To note* action tile opens a new note with those files
  already attached (never links notes to other notes, so the *Notes* tab stays unchanged). `Enter` or double-click opens an existing note inside Traydex with the caret
  at the end, ready to type. Notes are a separate kind with their own icon and *Notes*
  tab. By default (*Keep notes separate*) they aren't shown under *All* and *Text* and aren't included in *Drag
  everything*, copying or clearing on *All*. Search can include notes. Clearing the *Notes* tab removes only notes, while clearing
  the main shelf automatically keeps cards linked from surviving notes. Editing a note moves it to the top of its
  section and updates its subtitle (body snippet for custom titles, attachment count, and relative time). If the tabs
  don't fit a narrow window, scroll their row with the mouse wheel. Notes, text and links are edited right in
  the panel (word wrap, selection with the mouse and `Shift`, dragging selected text out into other apps or Explorer,
  `Ctrl+Z`/`Ctrl+Y`, `Ctrl+F` in-note search, automatic
  continuation for `- `, `* `, `1. ` lists, clickable `[ ]` / `[x]` checkboxes, and `Ctrl+click` on `http(s)://` URLs)
  and saved automatically; misspelled words are underlined with a wavy red line using the Windows spell checker for
  your installed keyboard and UI languages (mention chips, URLs, checkboxes and active mention queries are skipped) and
  right-clicking a misspelled word offers suggestions and *Add to dictionary*. An untitled empty note is deleted when
  closed; a note with a custom title is kept. The note header has attach, copy, open and close buttons,
  and shelf note cards also keep an *Open* button to open the `.txt` file externally when needed. Text changed and
  saved there is picked up when you return to Traydex, also in a note left open (`Ctrl+Z` brings back the previous
  text); an emptied file is ignored. Dragging a note that
  has attached files into Explorer carries its `.txt` file and the attached files together. Any other app gets the
  attached files without the `.txt`, and then Traydex puts the note's text into the field that has the focus there: as
  soon as the app reports that a text field got the focus, or 350 ms after the drop when it reports nothing (most
  browsers and messengers). Plain multi-line Windows fields (Edit, RichEdit) get the text directly; everywhere else it's
  pasted with `Ctrl+V`. The clipboard is only borrowed for that: everything on it is saved first and put
  back once the app has read the text, the text stays out of the clipboard history (`Win+V`), and anything you copy
  meanwhile wins. The text isn't pasted when the clipboard can't be saved in full (files copied from a mail app or a
  remote desktop), when another window comes to the front, when a key stays held, or into Explorer, file dialogs and
  consoles, where pasted lines could run as commands. Files from disk open read-only.
- Mentions in notes: `\` (the key above `Enter`, unshifted in both English and Russian layouts) or `@` at the start of
  a word (not inside an address like `ivan@mail.ru` or a path like `C:\Users`) opens a list under it of every file,
  picture, folder, link and text on the shelf (notes aren't offered), newest first, then filtered by what you type
  with the same matching as search (typos, keyboard layout). It shows seven rows and scrolls with the wheel; `↑`/`↓`
  or `Alt+K`/`Alt+J` move and keep the chosen row in view, the mouse picks the row it moves over, `Enter`, `Tab` or a
  click inserts, `Esc` closes the list and keeps the text; the same trigger doesn't ask again. A mention is a chip
  with the card's icon and current title (renaming the card renames the chip) that moves and selects as one character;
  `Backspace` right after it turns it back into `\` and opens the list again, a second `Backspace` removes the `\`,
  and `Ctrl+Z` brings the chip back. Hovering it for a moment shows a card: a
  picture; the first items of a folder or archive (an archive's only folder is opened); the first lines of a text or
  text file; a file's thumbnail when Windows has one. The line under it gives the type and size, or the number of
  items, and the full name when the chip cuts it. A short text the chip already shows in full gets no card. A click opens the card's preview with a back arrow in the header; `Esc` or
  the arrow returns to the note with the caret where it was, the cross goes to the shelf. `Ctrl`+click closes the note
  and shows the card on the shelf, selected. Dragging a chip out works like dragging its card. `Ctrl+V` of files or a
  screenshot and dropping files on an open note put them on the shelf and mentions to them at the caret; text is
  pasted as text. When a note has attachments, a compact attachment strip appears at the bottom of the note so you can
  see, open or drag individual files — or drag all of them out at once. Hovering an attachment there shows its picture
  or icon, name (on one line), type, size and place (a long path is shortened in the middle) and the click shortcuts. On the shelf, cards cited in notes show a
  subtle note icon with a tooltip listing the citing notes. Removing a card that another note mentions (with the cross, `Delete` or the *Selected* bar) first
  asks at the bottom of the window, since those links would break; removing the card together with every note that
  mentions it goes at once. A chip of a card removed from the shelf turns grey and says so; restoring the card from the Recycle
  Bin brings it back. The preview of a card mentioned in notes shows the newest such note at the right of its bottom
  bar (the tooltip lists all of them); with several notes the wheel over it switches to the next or previous one at
  once, with its position next to it, and a click opens the note shown at the mention. In the stored text a mention is
  `@[title](traydex:id)`; the title, search and the `.txt` file dragged into Explorer show it as `@title`. Copying a note, or a part of it,
  gives clean text: a screenshot leaves no trace, a file, a folder or a picture with a file name of its own reads as
  that name, a link or a text card is replaced by its content. Editors with formatting (mail, documents) get the
  pictures too, right where they stand in the text. Copying a note, or a part of it, that consists of attachments alone
  copies the files themselves. Pasting into another note keeps the mentions.
- *Keep attachments in notes* (Settings, off by default): files, folders and pictures added straight to a note (dropped,
  pasted, attached with the button or dropped on the *To note* tile) don't appear on the shelf, in its tabs, search,
  counts or *Drag everything*, and aren't offered to other notes. A card that was on the shelf before a note mentioned it
  stays there with its note icon, and adding a hidden file to the shelf puts it there as usual. Such attachments belong
  to their notes: removing the last note that mentions one removes it too (`Ctrl+Z` brings both back), and one erased
  from the text goes when the note is closed. The setting also covers attachments added while it was off; turning it off
  shows them all on the shelf.
- The *Send to Traydex shelf* item in the Explorer context menu for files and folders puts the selection straight
  on the shelf. On by default, can be turned off in Settings. On Windows 11 it's under *Show more options*.
- Watched folders: *Add* in the *Folders* section at the top of the *Actions* page picks a folder, and everything at
  its top level, files and subfolders (a subfolder is one card), goes on the current workspace's shelf at once, newest
  first; whatever appears in it later follows within two seconds, including while Traydex was closed. Hidden files and
  unfinished downloads (`.crdownload`, `.part`, `.partial`, `.tmp`) are skipped. Cards are links, nothing is copied.
  When a file is deleted or moved out of the folder, its card leaves the shelf, pinned or not; a renamed file gets a
  new card. A card you remove from the shelf stays off until its file leaves the folder and comes back. If the folder
  can't be read (a disconnected drive), its cards stay as they are. The cross next to a folder stops watching it and
  removes its unpinned cards. The list and the names already seen in each folder are stored in `shelf.json` under
  `watched` and aren't affected by *Reset all*.

### Workspaces

The name in the shelf title bar shows the current workspace. Scroll down over it to go to the next workspace
or up to go back. The list wraps in both directions. Click the name to open the list (right-click it to return to
the shelf from Actions or the tile editor, just like clicking the app title). A check marks the current
workspace. Click a row to switch, or use the arrow keys and press `Enter`. The list scrolls when it gets long.
When you are dragging files, text or cards from the shelf, holding the cursor over the workspace name in the title bar
for 0.35 s opens the list without taking focus, even with a single workspace. Holding over a row for 0.35 s switches to
that workspace while keeping the list open in place, holding over *New workspace* for 0.6 s creates one with the
suggested name and switches to it (one per visit of the cursor), and moving onto the shelf drop zone or an action tile closes the list so you
can drop right away. Dropping shelf cards onto another workspace's shelf moves them there, merging duplicate files
while keeping pins and note links.

- Choose *New workspace* and press `Enter` to accept the suggested name, or type another name first. The new
  workspace opens immediately. Its shelf starts empty, with a copy of the active tiles from *Main*, including
  their order and configuration, and of its tab views (list or grid). Disabled tiles stay in their original
  workspace. Editing either set leaves the other untouched. The lightning button always edits the current workspace's tiles.
- Hover over a row to rename it with the pencil or delete it with the trash button. The keyboard equivalents
  are `F2` and `Delete`. Names must be unique and nonempty. `Esc` cancels an edit or confirmation, then closes
  the list. Clicking outside closes the list without applying an unfinished edit.
- The first workspace, *Main*, holds your existing shelf and tiles. You can rename it. It stays first and
  supplies the tiles for new workspaces. Deleting any other workspace requires confirmation and removes its tile
  settings. When the workspace has cards, notes or watched folders, you can either move them to the first workspace
  (merging duplicate files while keeping pins and note links) or delete them with the workspace (original files on
  disk stay in place; managed items follow the *Delete to Recycle Bin* setting). If you delete the current workspace,
  the first one opens.
- Search, selection, clearing and dragging all cards apply to the current workspace. Switching clears the query
  and selection and opens the *All* tab, or the tab chosen to open first. Each workspace tracks its own folders, including while another is open.
  Drops, pastes and files sent from Explorer go to the current workspace. Background actions deliver shelf
  results to the workspace they started in, or to the first one if it has since been deleted.
- Right-click a tab and turn on *Open first* to make it the tab this workspace opens with: after switching to the
  workspace, starting Traydex, or hiding and showing the window (unless a search is active). Only one tab per workspace
  can be chosen, turning the switch on for another tab moves the choice, and the tabs keep their places. New cards
  still open *All*. *Reset all settings* keeps the choice.
- The same menu has *Sort cards* (*New*, *Name*, *Size*) and, on every tab except *Notes*, *Remove after* (*Never*, *Day*,
  *Week*, *Month*). The arrows or the wheel change the value, and a reset button
  appears next to a value other than the default. Both belong to the tab in this workspace; new workspaces
  copy the sorting from *Main*, and *Reset all settings* clears both. Search results use the sorting of the tab the
  search started from. Pinned cards stay first; folders and missing files come last by size.
- *Remove after* takes off cards kept longer than the term. A card on *All* and on its own tab follows the shorter term.
  Pinned cards, notes and cards mentioned in notes always stay. The term starts over when a card is added again, edited,
  unpinned, brought back or moved to another workspace; cards from versions before this setting count from the update.
  Cards leave when the menu closes, the window is shown or loses focus, or the workspace is opened, never while the menu
  is open; the menu shows how many are due. Removal works like the ordinary one: files stored only in Traydex go to the
  Recycle Bin, and `Ctrl+Z` returns the cards. With *Delete to the Recycle Bin* off such files are kept.
- Traydex remembers the current workspace on restart. Appearance, keyboard shortcuts, installed plugins, tools
  and the default tile input and output settings are shared. Uninstalling a plugin removes its tiles everywhere.

## Controls

Hover over a truncated confirmation message to read it in full. Messages that fit have no tooltip.

On the shelf, keyboard commands to copy, open, reveal, pin or remove use the selection first, then the highlighted
card. While other cards are selected, the button tooltips on a card leave out the keys that would act on the selection
instead. `Space` can still preview another card without changing the selection. Clearing the search drops selections
outside the restored tab. In a narrow window the selection bar shows the tab name in place of the tab strip.

| Action | How |
|---|---|
| Show or hide the panel | `Ctrl+Shift+Space` (can be changed or turned off under *Shortcuts* in Settings; the reset button brings back the default and turns it on), the tray icon or the hot corner |
| Hide the panel | `Esc` or the cross in the title bar; `Esc` clears the selection first, then the search |
| Switch workspaces | Scroll over the current workspace name, click it and choose a workspace, or hold over it while dragging |
| Scroll | The mouse wheel scrolls the shelf, the pages, folder and archive previews, and sideways the tabs, the tile strip and a note's attachments smoothly: each notch glides to its place, quick notches add up. The arrow buttons of the tabs and the tile strip glide too. Sideways, a notch goes straight to the end of the row when that hides nothing you haven't seen whole, instead of stopping with both sides cut. Text previews and notes keep ordinary scrolling |
| Move the window | Drag the title bar |
| Resize | Drag an edge or a corner |
| Add the clipboard contents | `Ctrl+V` or the *Ctrl V paste from clipboard* button on the shelf |
| Open the folder with saved content | The folder button in the status bar |
| Copy cards | `Ctrl+C` copies the selection, the highlighted card or, if neither exists, the current filtered list without missing files; a green check in the title bar confirms that the list was copied. The *Selected* bar copies the selection |
| Clear the current list | The trash button beside the tabs or `Ctrl+Delete` asks before removing matching cards on the current tab. The prompt shows the count and only says originals stay in place when all the cards being cleared refer to external files or folders. Pins and cards referenced by notes that will remain are protected. If the set changes, confirm the new count before clearing |
| Select cards | A click selects or deselects, `Shift` + click selects a range; switching tabs clears the selection |
| Move between cards | `↑`/`↓` highlight a card as if hovered, `PageUp`/`PageDown` go a screen up or down, `Home`/`End` go to the first or last card, and `Space` previews it. With no selection, `Enter`, `Ctrl+C` and `Delete` act on it; works from the search box too, except `Home` and `End`, which move the caret there. Moving the mouse brings back normal hover |
| Select the card under the cursor | `X`, same as clicking the card |
| Pin a card to the top | The pin button on the card or `P` (acts on the selected cards or, without a selection, the highlighted card). Pinned files, notes, images and links always stay at the start of the shelf with a highlighted pin button; new cards go below them. Clearing the shelf keeps pinned cards; remove one with its cross or `Delete` |
| Move the selected cards at once | Drag any selected card |
| Move everything at once | Drag the *Drag everything* row above the search; it counts and takes available cards on the current tab, search included. Missing files are skipped |
| Select all | `Ctrl+A` |
| Remove the selected cards | `Delete` or the button on the *Selected* bar; `Ctrl+Z` brings them back, as the tooltip of the cross on a card reminds |
| Find a card | `/`, `Ctrl+F`, or a click on the search box at the bottom. Keyboard shortcuts select the previous query for replacement; `Enter` opens the highlighted or first match, `Tab` moves focus to the filtered list without clearing the query, `Esc` clears the query and a second `Esc` leaves the search box. Another tab, a changed query and a cleared one show the list from the top. The search box is hidden while the shelf is empty and while something is dragged over the window |
| Find a setting or a tile | The same search box on Settings and the tiles page highlights matches and shows the current one and their count (`2/7`); `Enter` goes to the next match and `Shift+Enter` to the previous; the other matches get a lighter tint than the current one, and only a match that isn't fully visible is scrolled to the middle of the page when there is room |
| Edit text in a field | In the search box, note titles and other one-line fields `Ctrl+Z` undoes and `Ctrl+Y` or `Ctrl+Shift+Z` redoes, as in notes. `Ctrl+←`/`Ctrl+→` and `Ctrl+Backspace`/`Ctrl+Delete` work by words, which end at spaces and punctuation such as `\` and `.`; a double click selects a word, a triple click everything. Emoji and letters with accents move and erase whole |
| Open a card | `Enter`, the arrow button, or a double-click when *Preview on double-click* is off |
| Preview a card | Double-click (*Preview on double-click*, on by default), or hover and press `Space` or the eye button; without hover, the first selected card |
| Flip through previews | `←`/`→`, the buttons in the preview header, or `↑`/`↓` on non-scrollable previews; `↑`/`↓`, `PageUp`/`PageDown`, `Home` and `End` scroll text, folder and archive previews |
| Close the preview | `Space`, `Esc` or the cross; `Esc` also works from a system preview if its handler passes keys to the window. `Enter`, `Ctrl+C` and `Delete` in the preview act on the card shown. After flipping through previews the shelf reveals the last card viewed and highlights it only if no cards are selected |
| Drag a card out | Hold the left button and move the mouse |
| Drag a card out and take it off the shelf | Hold `Ctrl` while releasing the button over another app. With *Remove cards dragged out* (Settings, off by default) cards leave without `Ctrl`, and `Ctrl` keeps them. Pinned cards, notes and cards mentioned in notes always stay, and so does everything dropped on Traydex itself or refused by the other app. `Ctrl+Z` brings the cards back. Files kept only in Traydex are deleted (or go to the Recycle Bin) ten minutes later or on quitting, so the other app has time to read them |
| Hide the panel during a drag | Right-click during a drag (left button still held, panel open): the panel hides even when pinned and the drag goes on, so you can drop onto whatever the panel covered. The next drag shows the panel again. The click itself never reaches Windows, so no context menu appears. Ordinary right clicks without a drag aren't affected |
| Create a note | The plus button, `Ctrl+N`, or the *Ctrl N new note* button on an empty shelf and an empty *Notes* tab |
| Rename a note or a link | Click the title in the preview or press `F2` and edit; `Enter`, `Esc` or `Tab` go back to the text. An empty title brings back the automatic one |
| Show the shelf as a list or a grid | The grid (or list) button next to the storage button, `Ctrl+G`; it changes the open tab only |
| Keep the panel from hiding | The pin button |
| Theme, accent, background and text colors, themes folder, transparency and blur, title bar, scale, auto-show, hot corner, autostart, context menu, preview on double-click, keep notes separate, delete to the Recycle Bin, reset position and size, reset all settings | The settings button |
| Add or remove quick action tiles | The lightning button |
| Run an action | Drop files, an image or text on a tile |
| Add files from Explorer | Right click → *Send to Traydex shelf* |

In grid mode every card has a large preview: a photo fills the tile, a note shows the start of its text, a link its
address, and a file its system thumbnail (a video frame, a document page, an app icon), loaded in the background;
folders and files without a thumbnail get a type icon in the corner. Tiles are square, at least 148 px, and a row
holds as many as fit. When there are enough tiles for at least one full row, they stretch so the row spans the full
width up to the right edge of the buttons; with fewer tiles than a row holds, they keep the smallest size and don't
change when the window is resized. In grid mode the window can't be narrower than two columns: switching to the
grid widens a narrow window as needed. Selection, hover, the copy, preview, open and delete buttons, dragging,
double-click and right click work as in the list; `←`/`→` move between tiles, `↑`/`↓` between rows. Every tab
of every workspace remembers its own view; search results use the view of the tab the search started from. The views
are stored in `shelf.json` and reset together with the settings.

Search filters the shelf as you type and highlights matches in titles; for text and links it also looks inside the
content. Case and "ё"/"е" don't matter, and all words of the query must match. A query typed in the wrong keyboard
layout is found too (`ghbdtn` → «привет»). In the grid, text and note cards also highlight matches in their preview;
when the first match is further down the text, the preview starts next to it. Without exact matches, typos are allowed: one in words of 4–7 letters,
two in longer ones. Tab counters show only what was found.

Files and folders in Traydex are links to the originals. Under the name a card shows the type, the size of a file and
the folder it's in. If an original is moved or deleted, the card shows *Original unavailable*, and its tooltip tells where the original was. Text, pasted images and files from browsers and mail are saved in
`%LOCALAPPDATA%\Traydex\content`, one folder or file per card; the cards of such files and folders say *Stored only in
Traydex* instead of a folder. They're deleted together with their card or by *Clear current view*, after the change is
written to `shelf.json`; originals from Explorer are never touched. With *Delete to the Recycle Bin* (on by default)
they go to the Windows Recycle Bin without a question: the file itself, under its own name, not its `content`
folder. Restoring it there brings the card back as it was (kind, title, pin) the next time the window is shown or
activated, or at startup if Traydex was closed. Traydex remembers the last 100 cards sent to the Recycle Bin in
`shelf.json` (`recycled`) and checks whether their files are back only at those moments; nothing polls. A drive
without a Recycle Bin (a network share, some USB drives with the portable version) deletes for good. With the
setting off, removing a card whose file is stored only in Traydex (with the cross, `Delete` or the *Selected* bar)
first asks at the bottom of the window whether to delete it for good; `Enter` confirms and `Esc` cancels, and *Clear
current view* says how many files will be deleted for good along with the number of cards. Notes and text are removed without asking. Pressing
`Ctrl+Z` on the shelf undoes recent removals (including notes, cleared batches, and managed files sent to the Recycle
Bin). When such a
file is dropped on a tile, the temporary copy is deleted right after the action, and the result (a converted image,
for example) is saved separately and becomes a new card; for the run-program tile the copy stays until Traydex
starts next time. Anything in `content` that no card refers to is deleted on startup. The shelf and the settings
live in `%LOCALAPPDATA%\Traydex\shelf.json`; if the file is corrupted, a copy is kept as `shelf.broken.json`. (The
portable version uses its `data` folder instead of `%LOCALAPPDATA%\Traydex` everywhere in this manual.)

When text or a link is dragged into a browser, an editor or any other app, it arrives as plain text; into Explorer,
the desktop and windows with a file list (such as the *Save* dialog) it arrives as a `.txt` file. Traydex offers the
file only when `explorer.exe` asks for the data or the window under the cursor is a file list of the app that asks;
the initial format list that Windows builds when the drag starts does include the file, otherwise Explorer wouldn't
accept it. Images are offered as a file and in the available image formats, and the target picks the one it
supports. Unsupported formats show an error message.

Window transparency (a slider, 0–40% in steps of 1%, 0% by default) and blurring what's behind the
window are set in *Appearance*. Transparency applies to the whole window, text and tiles included. Blur is the system
one (*Light*, Aero); Windows doesn't let apps set its strength. With transparency off there's nothing to see through, so
the blur switch is locked.

*Window animation* in *Appearance* fades the window in and out; it's off by default. The fade changes the opacity of
the whole window in the system compositor (the window is layered, `SetLayeredWindowAttributes` with `LWA_ALPHA`), so
the blur behind it fades together with the content and both settings work at once. While the Windows *Animation
effects* setting (*Settings → Accessibility → Visual effects*) is off, Traydex doesn't animate at all, whatever its own
settings say, and it follows a change of that setting without a restart. The underline slides between shelf tabs
whenever Windows animation effects are on, independently of the *Window animation* switch; when the window opens, it
already stands at the tab that opens first. The knob of a switch slides and the mark behind the chosen color circle
glides to the new choice in the same way. These marks are drawn between device pixels, and a late frame slows them
down instead of making them jump. The check mark and the error icon in the title bar draw themselves when they
appear, and the arrow of an open drop-down list turns up. The progress and stop buttons appear there only when a job
lasts longer than 0.2 s and then stay for at least 0.4 s, so they never flash. They fade out first, and only then the
result icon draws itself in their place. With animation effects off, all of them change at once.

### Color themes

*Theme* in *Appearance* is a drop-down list: *System* (light or dark after Windows), *Light*, *Dark*, the built-in
Catppuccin Mocha, Dracula and Soft Sand, and every theme file from the themes folder. A theme changes colors only;
sizes, corners and fonts stay the same. The choice is stored as `theme` in `shelf.json`: `System`, `Light`, `Dark`
(as before) or the theme's id.

Under it, three rows recolor the current theme:

- *Accent color*: the theme's own accent (first circle), seven ready-made colors, or your own color from the palette
  (the last circle: a saturation and brightness field, a hue strip and the color's hex code). The accent paints
  buttons, marks, the selection and the logo; its text shade is darkened or lightened until it reads at 4.5:1.
- *Background color*: the theme's own background, seven ready-made ones, or your own. Surfaces, hover and selected
  rows, borders, secondary text and the danger and success colors are derived from the background and the text.
  Picking a background also picks a readable text color for it, unless you chose your own text color. The accent
  stays exactly as the theme or you set it, even when it reads poorly on the new background.
- *Text color*: picked automatically for the background until you choose your own; the circle opens the palette, and
  the reset button next to it returns to the automatic one.

The chosen circle has a translucent mark of the accent color behind it. A circle that isn't chosen and has exactly the
color of the window background gets a thin rim inside its edge, so it doesn't disappear.

Picks are kept per theme in `theme_colors` in `shelf.json` (`{"dracula": {"accent": "#22c55e"}}`); choosing the
theme's own color removes the entry. *Reset all settings* clears them.
Every setting that differs from its default shows a reset button beside it. The one next to *Theme* appears only
when colors are picked for the chosen theme: it drops them and keeps the theme itself; the ones next to the accent
and background return them to the theme's own.

A setting that can't work with the current state of another one is dimmed, shown as off and has no reset button;
its tooltip names the setting to change. *Blur* needs transparency turned on. *Only on shake* and *Open near the cursor* need *Show while dragging*; *Hot corner while dragging* needs a
hot corner and is locked while the window already appears on every drag (auto-show on, shake off). A locked setting
keeps its own value and gets it back once unlocked.

*Themes folder* opens `%LOCALAPPDATA%\Traydex\themes` (`data\themes` in the portable copy), creating it if needed.
Every `*.json` file there is a theme whose id is the file name; the folder is read at start and each time Settings
opens. A file with an error, or one whose name is taken by a built-in theme (`System`, `Light`, `Dark`,
`catppuccin-mocha`, `dracula`, `soft-sand`, in any case), is skipped and shown by the warning sign next to the button
with the reason. A theme file looks like this:

```json
{
  "name": "Night",
  "base": "dark",
  "palette": { "ink": "#e0e0e0", "background": "#101820", "text": "ink", "accent": "#ff8800" },
  "colors": { "danger": "#ff5555", "faint": "ink" }
}
```

- `name`: shown in the list; the file name if missing.
- `base`: `light` or `dark`, the built-in theme the rest starts from; without it, the background decides.
- `palette`: named colors (`#rrggbb` or `#rrggbbaa`), which may refer to each other by name. `background`, `text`
  and `accent` are special: from them the other colors are derived the same way as for the rows above.
- `colors`: exact values for single colors, as a color or a palette name: `bg`, `surface`, `hover`, `active`,
  `border`, `border_strong`, `text`, `muted`, `faint`, `accent`, `accent_text`, `accent_tint`, `selection`,
  `selection_faint` (the search matches other than the current one), `danger`, `danger_tint`, `success`, `knob`,
  `on_accent`, `brand`, `code_ink`, `code_paper`. Colors picked in Settings for the background or text replace these
  values with derived ones.

*Scale* in *Appearance* (90%, 100%, 110%, 125%, 150%, a drop-down list) enlarges or shrinks the whole interface:
text, icons, spacing and the minimum window size. It's stored as `scale` (percent) in `shelf.json`. Versions before
it stored a font size (`font_size`, 12–16 at 13 = 100%); on the first start such a value becomes the nearest scale
(12 → 90%, 14 and 15 → 110%, 16 → 125%).

*Title bar* in *Appearance* controls the Traydex logo and name. You can show both (the default), just the logo,
just the name or neither. Clicking the logo or the app name returns to the shelf. The workspace switcher remains
available on the shelf. With multiple workspaces it also appears on the Actions, tile editor and Settings pages.
The brand choice is stored as `brand` (`LogoAndName`, `Logo`, `Name`, `Hidden`) in `shelf.json`.

The log of work and errors, including caught crashes and a detailed drag trace (debug level; change it with the
`RUST_LOG` variable), goes to `%LOCALAPPDATA%\Traydex\logs`: the current file is `traydex_rCURRENT.log`, it rolls
over at 2 MB, and four previous files are kept. The *Logging* section of Settings has a button that opens the folder.

## Quick actions

The page with the lightning icon in the title bar lists your tiles and has the *Add a tile* buttons. First come
folder (picked in the standard dialog), program, web search and custom server, which can be added as many times as
you like; then ZIP, JPEG, PNG and the rest, one of each. An added tile is highlighted in that list: single tiles get
a check mark (clicking again disables the tile), repeatable ones show how many you've added. Imgur, search and custom
server tiles open their settings right away, with the caret in the field that needs filling; GIF downloads ffmpeg
(~100 MB, the gyan.dev build) into `%LOCALAPPDATA%\Traydex\tools` the first time it's added, unless ffmpeg is in
`PATH`.

Tiles with default settings are omitted from recovery, including old entries and tiles reset to defaults.
Disabling a customized tile keeps its settings, including API keys, in its workspace's tile file with `disabled: true`.
Disabled tiles do not count toward the limit. Re-enabling a single tile or plugin restores its settings.
Choosing the same folder, program or search engine when adding a tile also restores its saved configuration.
Under *Disabled tiles*, click a saved configuration to restore it and open its editor. Use this for a specific
upload server, since adding a new server starts with a blank address and no credentials. The trash button in this
section deletes the saved configuration after confirmation. Resetting all settings also clears disabled tiles
in the current workspace. Uninstalling a plugin clears its tile settings in every workspace.

Clicking a tile under *Enabled tiles* opens its settings. The name, keys and addresses are entered right in Traydex and saved
immediately, and secret keys are masked. Here you also choose whether a folder tile moves or copies, and which
engine a search tile uses: Google (default for the first search tile), Yandex, Bing, DuckDuckGo, YouTube or your own
address where `%s` is replaced by the query. An engine already used by another tile can't be picked. A tile missing
required settings is marked *Needs setup*. Clicking it on the shelf opens the editor before reading the clipboard or picking files. The arrows in a row move the tile up or down; dragging a row moves it
anywhere, and while you drag, a line shows where the tile will land. Hiding the window cancels the drag. A description
that doesn't fit its row is shown in full in a tooltip.

While an action runs, a purple progress ring fills next to the pin in the title bar (an arc spins when the percentage
is unknown). Its tooltip lists all running jobs with their stage and percentage. Stop cancels all jobs across workspaces.
The tooltip names the job or shows how many jobs will stop. Errors show up as a red icon in the
same place and successes (for example, "Text copied · 245 chars") as a green check: the text is in the tooltip, and a
click dismisses it. On other pages the message appears as a bar above the bottom strips instead; a click on the bar
dismisses it too. Text and images from a browser are saved
to a file before the action. Results (an archive, converted and compressed images, a GIF, a PDF) appear next to the
original. If the
panel is already hidden, the result is shown as a system notification. The search tile hides the panel right away
(unless it's pinned) and reports only errors.

*Settings → Tile results* controls Download video, ZIP, Extract, JPEG, PNG, GIF, Compress, PDF,
File path, Base64, OCR, Imgur, custom uploads and
plugins that declare text results. Choose *Shelf* (initial setting), *Clipboard* or *Shelf and clipboard*.
The setting is stored as `tile_output` in the shelf settings. A tile set to *Default* follows later changes.
Choosing a specific destination in the tile editor overrides the global setting until you select *Default* again.
The optional `destination` field in `actions.json` accepts `shelf`, `clipboard`, `both` or `default`.

File actions always write their results to disk. The clipboard receives file or folder paths, one per line.
*Disk only* (`disk`) skips both destinations. Without a shelf card, downloads go to a new folder under
*Downloads → Traydex*. Other file actions save beside the source when possible and use *Downloads → Traydex*
for shelf inputs or when the source folder is read-only. This keeps paths valid after startup cleanup.
File path and Base64 produce text, just like OCR and uploaded links. File hash has its own automatic copy choice of Off, SHA-256 or MD5. Both hashes remain
available to copy manually on the result page.

The original tiles are Copy to Desktop, ZIP, PNG and Google search. *Reset all settings* restores these tiles
in the current workspace and resets shared settings, including the theme, language, behavior, window position
and size. It keeps all workspaces and their contents.

The data folder contains `shelf.json`, with workspace names, IDs, the active ID, and each workspace's first tab
(`pinned_tab`) and tab views (`layouts`) under `workspaces`. The
`items`, `watched` and `recycled` lists use the optional `workspace` field. Missing IDs refer to the first
workspace. Its tile list stays in `actions.json`. Additional tile lists are stored by ID in
`workspace-actions.json`. Both files can contain credentials. Restart Traydex after editing them by hand.
If a tile file is corrupted, Traydex keeps a backup with the `.broken.json` suffix.

| `type` | Fields | What it does |
|---|---|---|
| `move`, `copy` | `folder` | Moves or copies to a folder with the standard Windows file operation and its progress window; name clashes get a renamed copy |
| `zip` | — | Packs everything dropped into one archive next to the originals |
| `unpack` | — | Extracts ZIP, 7z, RAR, TAR and other archives next to them |
| `jpeg`, `png` | — | Converts images; transparency becomes white in JPEG |
| `gif` | — | Makes a GIF from a video with ffmpeg |
| `copy_path` | — | Returns the full paths of dropped files and folders, one per line |
| `imgur` | `client_id` | Uploads an image to Imgur |
| `phone` | — | Shows a QR code with a link to the dropped files on the local network: the phone camera opens the link, images, video, PDF and text are shown in the browser, everything else is downloaded. Several files get a list page; folders aren't served. The link is random and works while the QR screen is open (started downloads finish). The phone must be on the same network; on first use Windows asks for a firewall permission |
| `upload` | `url`, `field`, `header`, `link`, `form` | Sends the file as a `multipart/form-data` form; `link` is a JSON pointer to the link in the response, without it the whole response is the link; `form` holds extra form fields and can be set only in the file |
| `run` | `program` | Runs an `.exe`, `.bat`, `.cmd` or `.ps1` with the file paths as arguments; the working folder is the folder of the first file |
| `data_uri` | — | Encodes the file as a `data:<type>;base64,…` string for HTML and CSS (SVG, PNG, fonts and so on, up to 10 MB); several files give one line each |
| `hash` | `algorithm`, `virustotal`, `skip_clipboard` | Computes SHA-256 and MD5, optionally copies the chosen one (`sha256` or `md5`) and shows both on a result page with copy buttons; for several files the clipboard gets "hash  name" lines. With a VirusTotal key it checks the file by its SHA-256 only, without uploading it: "no threats 0/70", "threats found 5/70" with a link to the report, or "hasn't seen this file yet". The key is passed to `curl` through stdin and isn't visible in the process list |
| `ocr` | `language`, a language tag (`en-US`, `ru`…), optional | Recognizes text in images and scanned PDFs (up to 100 pages) with the OCR built into Windows. The language is picked in the tile settings among those installed in Windows; without a choice, the first Windows profile language with recognition installed is used; small images are upscaled, transparent ones get a white background |
| `compress` | `format` | Makes a lighter copy `name-min.jpg` (MozJPEG, quality 80, progressive) or `name-min.webp` (WebP 80, keeps transparency) next to the original. The long side is reduced to 2560 px and EXIF rotation is applied. If the copy isn't smaller than the original, it isn't created |
| `pdf` | — | Joins images and text files (`txt`, `md`, `log`, `csv`, `json`, `xml`, `ini`, `yaml`) into one A4 PDF in name order: an image becomes a page with 1 cm margins, JPEG goes in without re-encoding; text becomes pages with embedded Arial that can be selected and searched. One file gives `name.pdf`, several give `Document.pdf` |
| `rename` | — | Opens a page to pick a rule for dropped files and folders from disk: *Date and number* (`2026-10-11_01.jpg`, the date taken from a name like `IMG_20261011` or from the modification time), *Name and number*, *Transliteration* and *For the web* (Latin, lowercase, hyphens). A preview of the new names is at the bottom. Taken names get " (2)", cards on the shelf follow the new paths; on error, files already renamed are renamed back |
| `qr` | — | Shows the dropped text or link (also a `.txt` file or a `.url` shortcut) as a large QR code; the image can be copied or put on the shelf |
| `search` | `url` | Opens a web search in the browser. The query is the dropped text or link, or the names of files and folders (`_` and `.` become spaces). An image is searched by image: in Yandex Images or Bing for tiles of those engines, otherwise in Google Lens through a temporary page `%TEMP%\traydex-lens.html` that the browser submits to Lens itself |
| `ytdlp` | — | Downloads a video from a link with yt-dlp (needs yt-dlp, ffmpeg and Deno, about 250 MB, downloaded on first use) |
| `note` | — | Creates a new note with the dropped files attached (or dropped text as its body) |
| `strip_metadata` | — | Creates `name-clean.<ext>` copies of JPEG, PNG and WebP images with EXIF, GPS, XMP and comments removed; re-encodes only when EXIF orientation must be applied to pixels |

Every tile has a `name`. Uploads go through the system `curl.exe`, which ships with Windows 10 1803 and newer. An
Imgur Client-ID is issued after registering an app at api.imgur.com; the link is in the tile settings. A free
VirusTotal key is available at virustotal.com (the link is in the *File hash* tile settings); it allows 4 requests a
minute, and files over the limit are marked "request limit reached".

## Plugins

A plugin is your own tile backed by a script. How to write, pack and install one is described in
[plugins.md](plugins.md).

For a plugin file setting, use *Change* to select a file of any type or paste its path into the field.
Folder settings open a folder picker.

By default, reinstalling a plugin opens its existing tile. If the author enables `multiple_instances`, each
installation adds a tile with fresh defaults. You can also click the plugin under *Plugins* to add one. The
counter shows how many tiles use it. The usual 36-tile limit applies. Give tiles descriptive names to tell
different prompts or accounts apart. Removing a tile affects only that tile. Uninstalling the plugin removes
all its tiles and their settings after confirmation.

## Explorer context menu

The item lives in `HKCU\Software\Classes\*\shell\Traydex` and `HKCU\Software\Classes\Directory\shell\Traydex`, so no
admin rights are needed. When several files are selected, Explorer launches Traydex for each one; those copies hand
their paths to the running instance and exit at once. If Traydex wasn't running, it starts and opens the shelf.

## Building

You need Rust stable for `x86_64-pc-windows-msvc` and Visual Studio Build Tools 2022 with C++ and the Windows SDK.
From PowerShell in the project root:

```powershell
.\build.ps1 -Run
```

The script sets up MSVC, closes a running Traydex, builds the debug version into `target/debug/traydex.exe` and
starts it hidden in the tray as on autostart: no window shows up, open it with the shortcut or the tray icon.
Without `-Run` it only builds. `.\build.ps1 -Release` makes a release build in `dist/Traydex.exe` together with this
README and the list of licenses. UI resources and the icon are embedded in the file, and the CRT is linked
statically. Dependency versions are pinned in `Cargo.lock`. More on building and testing is in
[CONTRIBUTING.md](../CONTRIBUTING.md).

### Patches in `vendor/gpui`

GPUI comes from [gpui-unofficial](https://github.com/gpui-archipelago/gpui-unofficial) 1.25.3, the crates.io release
of GPUI from Zed 1.25.3. Two of its crates are vendored with the patches below: `gpui-unofficial` in `vendor/gpui` and
the Windows backend `gpui-windows-gpui-unofficial` in `vendor/gpui_windows`, both wired in through
`[patch.crates-io]` in `Cargo.toml`. Traydex creates the Windows platform itself (`gpui_windows::WindowsPlatform` in
`src/main.rs`), so the other backends aren't built. Upstream GPUI already snaps layout, borders and painted primitives
to device pixels, rounds glyph baselines to the nearest pixel row, crops cover-fitted images, measures truncated text
again and creates pop-ups topmost, so the older Traydex patches for these were dropped. Traydex itself turns off
upstream's 30 FPS limit for inactive windows (`inactive_frame_interval`, since the panel animates while shown without
focus) and keeps grayscale text antialiasing instead of upstream's ClearType in opaque windows
(`set_text_rendering_mode` in `src/main.rs`).

1. **Pixel snapping.** Half device pixels round up, as before the move to upstream GPUI, which rounds them toward
   zero: at 125% a 2 px token is 2.5 device pixels, and rounding it down made the whole interface a pixel denser here
   and there (`round_to_device_pixel` in `vendor/gpui/src/util.rs`, `pixel_snap_f64` and the glyph baseline in
   `paint_glyph` in `vendor/gpui/src/window.rs`; the regression test is `half_device_pixels_round_up`). A layout edge
   is resolved to 1/256 of a device pixel before it is rounded (`snap_edge` in `vendor/gpui/src/taffy.rs`): float
   noise from summing flex shares (97.499998 for 97.5) pushed an edge on a half pixel to the other side of the tie
   than its parent's edge, so equal paddings differed by a pixel
   (`children_split_inside_a_fractionally_placed_parent_keep_equal_padding` in `src/gpui_tests.rs`). Clips widen to
   whole device pixels with the same tolerance (`settle_device_pixels` in `vendor/gpui/src/util.rs`): at 125% an edge
   on a whole pixel came out as 657.00006 and its clip took the 658th pixel, which the backgrounds painted up to the
   same edge leave uncovered, so a scrolled tile showed a one-pixel strip beside the scroll button
   (`clip_on_a_whole_device_pixel_ends_where_painted_edges_end`; `Window::snapped_content_mask` is public for it). Content offsets (scrolling, for example) are whole device pixels (`with_element_offset` in
   `vendor/gpui/src/window.rs`), so text moves together with the boxes around it. Anchored popups don't round their
   offset to whole logical pixels first (`prepaint` in `vendor/gpui/src/elements/anchored.rs`), so at 125% or 150% a
   popup lands on the same physical pixel as the element it opens from
   (`anchored_element_lands_on_the_device_pixel_it_was_given`). The hit test compares the cursor with element edges
   in device pixels, rounded the way painting rounds them (`hit_test` in `vendor/gpui/src/window.rs`), so the element
   drawn under the cursor is the one that gets hovered and clicked
   (`hit_test_follows_device_pixels_at_fractional_edges`).
2. **Mouse leave.** When the cursor leaves the window (`WM_MOUSELEAVE`, including when the window is hidden or
   covered), the Windows backend sends `PlatformInput::MouseExited`, as the macOS, X11 and Wayland backends do. The
   core then treats the cursor as outside the window: the hit test and tooltip checks return nothing until the next
   mouse event. Without it, hover and tooltips stayed after a quick mouse exit or after the window was hidden or
   covered. The patch is `handle_mouse_leave_msg` in `vendor/gpui_windows/src/events.rs`, the `pointer_inside` field
   and `pointer_hit_test` in `vendor/gpui/src/window.rs`, and the tooltip checks in `vendor/gpui/src/elements/div.rs`.
   While the cursor is over the window, `WM_SETCURSOR` always sets the GPUI cursor, not only when the window switches
   between having one and not, so a cursor left by Windows or another window is replaced right away
   (`handle_cursor_changed` in `vendor/gpui_windows/src/events.rs`). The regression test is
   `pointer_leaving_the_window_clears_hover`.
3. **Grab cursors.** On Windows, the `OpenHand` and `ClosedHand` cursors are shown as the system *Move* cursor;
   without the patch they were a plain arrow, since Windows has no hand cursor of its own. The patch is
   `load_cursor` in `vendor/gpui_windows/src/util.rs`.
4. **Child windows on top.** The DirectComposition layer GPUI draws into is attached below child windows
   (`CreateTargetForHwnd(hwnd, false)` in `vendor/gpui_windows/src/directx_renderer.rs`); otherwise the window of a
   system preview handler ended up under the panel content and wasn't visible.
5. **Transparency and light blur.** `Window::set_opacity` renders a translucent window per pixel in `DirectXRenderer`
   instead of dimming the whole DirectComposition visual: when opacity is below 1, the render target is cleared to the
   window opacity in alpha, ordinary UI pipelines write RGB only so the window stays uniformly translucent, image
   sprites from `paint_image` (`PolychromeSprite::opaque`) also write alpha so images stay opaque while keeping their
   own PNG/GIF/WebP transparency, and a final `premultiply` pass multiplies RGB by destination alpha for
   `DXGI_ALPHA_MODE_PREMULTIPLIED`. The `WindowBackgroundAppearance::LightBlurred` background turns on the system
   `ACCENT_ENABLE_BLURBEHIND` blur on Windows, while `Blurred` stays Acrylic and upstream's Mica backgrounds are
   untouched. The patch is `PolychromeSprite::opaque` in `vendor/gpui/src/scene.rs` and `vendor/gpui/src/window.rs`,
   `set_opacity` and the premultiply pass in `vendor/gpui_windows/src/directx_renderer.rs`,
   `vendor/gpui_windows/src/shaders.hlsl`, `vendor/gpui_windows/build.rs` and `vendor/gpui_windows/src/window.rs`,
   `PlatformWindow` and `WindowBackgroundAppearance` in `vendor/gpui/src/platform.rs`, and `Window::set_opacity` in
   `vendor/gpui/src/window.rs`; the batching regression test is `opaque_images_and_translucent_sprites_batch_separately`
   in `src/gpui_tests.rs`, while the shader and DWM compositing are checked by eye.
6. **Tooltips.** A tooltip hides as soon as the cursor leaves its element, including onto the tooltip itself.
   Upstream checks visibility against the rectangle remembered when the tooltip appeared, and only when the window is
   redrawn, while mouse moves redraw the window only when some element changes its hover look. So the tooltip stayed
   until something else redrew and didn't notice that its element was covered or moved. Now every element remembers
   its hit area each frame (`tooltip_source` in `InteractiveElementState`), the tooltip checks it against the hit test
   of the frame being drawn, and a change of the element under the cursor redraws the window while a tooltip is
   visible. The tooltip also appears under the cursor (22 px below its tip, aligned to the left) instead of right
   next to it at the bottom right, where the cursor covered it. Of nested elements with tooltips only the topmost one
   under the cursor shows its tooltip (`HitTest::tooltip`), so moving between them always waits for the usual delay
   instead of uncovering a tooltip that was already open underneath; the regression test is
   `a_nested_tooltip_replaces_the_outer_one_only_after_the_usual_delay` in `src/gpui_tests.rs`. The patch is `vendor/gpui/src/elements/div.rs`, and
   `draw_roots`, `prepaint_tooltip` and `dispatch_mouse_event` in `vendor/gpui/src/window.rs`.
7. **Line breaking.** Lines wrap by the Unicode UAX #14 algorithm (the `unicode-linebreak` crate) instead of
   upstream's list of "word characters", which still breaks a line before an opening bracket, splits Hindi words and
   starts a line with a Chinese comma. On top of UAX #14 there are typographic rules: one-letter words (and two-letter
   Cyrillic ones) and numbers stay with the next word, and a dash doesn't start a line. The patch is
   `vendor/gpui/src/text_system/line_breaks.rs`, `compute_wrap_boundaries` in `line_layout.rs`, and `wrap_line` and
   `truncate_wrapped_line` in `line_wrapper.rs`; the regression test is `text_wraps_at_grammatical_line_breaks` in
   `src/gpui_tests.rs`.
8. **Text centering.** A line of text is placed so that its capital letters sit in the middle of the line height
   (like `TextLineBounds="TrimToCapHeight"` in WinUI or `text-box-trim` in CSS). Upstream GPUI centers the whole
   ascent-to-descent box, and since Segoe UI has a much taller ascent than descent, letters sat about a pixel low in
   buttons, key caps and fields. The patch is `baseline_offset` in `vendor/gpui/src/text_system.rs`, which
   `paint_line` in `vendor/gpui/src/text_system/line.rs` uses; the regression test is
   `baseline_offset_leaves_equal_room_above_capitals_and_below_baseline` in `src/gpui_tests.rs`.
9. **Pixel-fitted icons.** Icons are drawn on a 24-unit grid and shown at 14–20 px times the Windows and interface
   scale, so their 1.75-unit lines used to fall between device pixels and spread over two half-bright ones. Before
   rasterizing, `vendor/gpui/src/svg_renderer/hint.rs` moves straight horizontal and vertical lines so that their
   whole pixels are solid (to a pixel center when a line is 1–2 pixels wide, to a pixel edge when 2–3 wide and for the
   edges of fills) and moves every other point in proportion between them, like font hinting. Stroke widths stay as
   they are, so icons keep their weight. Icons are also drawn without the contrast and gamma correction that text gets
   (`plain` in `MonochromeSprite`), which brightened their soft edges and made them look blurred. Snapping
   each line on its own broke symmetry: when the middle of a tray fell
   on a pixel edge, its walls landed on both sides of it equally but the one-pixel arrow between them could only go
   half a pixel to the right. So, like font hinters, the fitter first finds the axis between the outermost lines,
   snaps that axis (to a pixel center when a line lies on it and is 1–2 pixels wide), and places every pair of equal
   lines mirrored around it at a whole number of pixels from it; the arrow and the tray move together, and lines
   without a mirror image snap on their own. Only SVGs that ask for it with
   `shape-rendering="crispEdges"` are fitted (they stay anti-aliased): the line icons in `src/icons.rs` do, the logo
   and the progress ring don't. The logo is two layers, and fitting each on its own pushed the arrow off the center
   of the pentagon. Zero-length segments (the closing `z` of a circle, or of a path that ends where it starts) aren't
   taken for lines: they used to pull one side of a ring or a closed outline out of place. Anything but solid paths
   (gradients, images, text, clipping, masks, filters, group opacity) is rendered by resvg as before. The patch is
   `icon_mask` and `svg_icon_mask` in `vendor/gpui/src/svg_renderer.rs`; the regression tests are
   `icon_lines_land_on_whole_device_pixels_at_any_scale`, `closed_curves_stay_centered_after_pixel_fitting`,
   `arrow_stays_centered_in_its_tray_after_pixel_fitting` and
   `logo_arrow_stays_centered_in_its_pentagon` in `src/gpui_tests.rs`.
   `src/icons/optical.rs` centers every line icon and plugin icon optically, sideways only: up and down an icon is
   judged against the text beside it, where any shift looks like a mistake. A shape that takes up to half of the box's
   width, such as a chevron, is read by its mass, so the centroid of the convex hull of its ink goes to the middle of
   the box; one that takes three quarters or more is read by its edges, so the middle of its ink does; between them the
   two are blended. The shift is at most 5% of the box and never cuts the ink, and one under 1.8% is skipped. It moves
   the view box, and the fitter fits the icon as if it weren't moved, then moves the result by whole device pixels
   (`offset` in `hint.rs`), so centering never changes the size or shape of a line icon; the spinner isn't shifted, as
   it turns around the middle of the box. The room left of the ink (`icons::inset`) comes from the same measurement.
   A spinning icon turns around the center of the pixels it's drawn on (`vendor/gpui/src/elements/svg.rs`), so it doesn't
   wobble, and never samples the neighboring icons of the atlas (`clamp_to_tile` in `shaders.hlsl`), which used to
   flicker as stray dots around it.
10. **Hover style stability.** Hovering never changes the size or position of anything: upstream applies the whole
    remembered hover style during layout, the patch only its text color and decoration (`remembered_hover_style` in
    `vendor/gpui/src/elements/div.rs`). The hover state remembered for the next frame is synced with the one just
    painted, so leaving an element that became hoverable under a still cursor redraws it. The regression tests are
    `hover_applies_text_color_without_changing_size` and
    `leaving_an_element_that_became_hoverable_under_a_still_cursor_redraws_it` in `src/gpui_tests.rs`.
11. **Ellipsis.** A text cut at its end never leaves a space or punctuation before the ellipsis, including the
    Unicode dashes and quotes that upstream keeps (`cut_before_ellipsis` in
    `vendor/gpui/src/text_system/line_wrapper.rs`, which Traydex also uses for its own cuts); the regression tests are
    the `truncated_text_*` tests and `truncation_never_leaves_a_space_or_punctuation_before_the_ellipsis`.
12. **Dragged value.** `App::active_drag_value` returns the value of the current drag if it has the given type, so a
    view can lift the tile that is being dragged (`vendor/gpui/src/app.rs`). A mouse move without a pressed button
    ends a drag whose release never reached the window, for example because the window was hidden
    (`dispatch_mouse_event` in `vendor/gpui/src/window.rs`). The regression test for both is
    `active_drag_value_reports_the_dragged_value_until_release`.
13. **Tasks during modal loops.** A task that runs a modal loop (Traydex starts its OLE drag out of the window from
    one) no longer blocks the other tasks until it returns: the Windows dispatcher clears its "wake message posted"
    flag when it starts running tasks, so a task dispatched meanwhile posts a new message that the modal loop
    dispatches, as with GPUI 0.2.2. Without it, the shelf didn't follow the cursor over the tiles while dragging a
    card onto one. The patch is `run_foreground_task` in `vendor/gpui_windows/src/platform.rs`; it is covered by the
    E2E `dnd/shelf-to-tile` scenario, since headless tests don't use the Windows dispatcher.
14. **Measurement support.** With `ZED_MEASUREMENTS=1`, `log_timing` in `vendor/gpui/src/window.rs` writes when each
    frame and each opacity change happens to stderr, which the E2E `--measure` option and the `motion` suite read. In
    debug builds, `layout_line` checks that the style runs cover the whole text.
15. **Rounded clipping.** A box with rounded corners that hides its overflow on both axes cuts its content to its
    corners, the way CSS does; upstream clipped only to the rectangle, so a child filling a row at the edge of a
    rounded list (the drop line in the tile list) stuck out past the curve. `ContentMask` carries the rounded
    rectangle and its radii besides the clip rectangle (`vendor/gpui/src/window.rs`; `overflow_mask` in
    `vendor/gpui/src/style.rs` sets them using the same device-pixel bounds and stroke snapping as `paint_quad`, and
    an inner rounded box wins over an outer one), and every fragment shader multiplies its alpha by the mask's
    antialiased coverage (`content_mask_alpha` in `vendor/gpui_windows/src/shaders.hlsl`, the path rasterization
    sprite in `directx_renderer.rs` carries the mask too). Under an opaque solid border, the rounded clip sits
    0.5 device pixels inside the border rather than at its inner edge so clipped children (such as a hovered row in a
    rounded card) meet the border at full coverage without a dark seam between the two antialiased edges. The
    regression tests are `rounded_overflow_cuts_content_to_the_inner_edge_of_its_corners` and
    `rounded_overflow_snaps_fractional_borders_and_respects_translucent_ones`; the shader part is checked by eye.
16. **Frames over translucent fills.** The quad shader (`quad_fragment` in `vendor/gpui_windows/src/shaders.hlsl`)
    blends a border into its background in premultiplied alpha. Upstream lerps straight colors, so the anti-aliased
    inner edge of a frame over a transparent or translucent fill (every GPUI border, which is a quad of its own over
    a transparent fill) took the fill's RGB at full weight and came out dark and jagged on rounded shapes. Shader
    only: no headless test, check by eye.
17. **Inset fills under solid frames.** When an element has both a background and an opaque solid border, `Style::paint`
    (`vendor/gpui/src/style.rs`) paints the background inset by `(border_dp - 0.5)` device pixels via
    `Window::paint_inset_quad` (`vendor/gpui/src/window.rs`) instead of at the full outer bounds. Upstream paints
    background and border as two quads sharing the same outer curve, which antialiases the outer rounded edge twice
    (`2a - a²`), making curves harsher and leaking a background fringe past contrasting borders. Checked by eye.
18. **Non-Latin keystroke lowercasing.** `get_key_from_vkey` (`vendor/gpui_windows/src/keyboard.rs`) uses Unicode
    `to_lowercase()` instead of `to_ascii_lowercase()`, so non-Latin characters returned by `MapVirtualKeyW` (such as
    uppercase Cyrillic letters) arrive lowercase and match layout-aware shortcuts.
19. **Paint messages of a hidden window.** `ValidateRect` doesn't clear the update region of a hidden window. A window
    has such a region before it is first shown and gets one again when its opacity changes while it is hidden. After a
    start in the tray Windows therefore sent `WM_PAINT` without end and kept a CPU core busy until the panel was
    opened. `handle_paint_msg` (`vendor/gpui_windows/src/events.rs`) now leaves `WM_PAINT` of a hidden window to
    `DefWindowProcW`, whose `BeginPaint` and `EndPaint` clear the region. Headless tests don't use the Windows backend,
    so the E2E scenario `lifecycle/hidden-start` covers it.
20. **Quads between device pixels.** `paint_quad` rounds edges to device pixels, so a mark that slows down moves in
    visible steps. `Window::paint_smooth_quad` (`vendor/gpui/src/window.rs`) keeps fractional bounds and sets `smooth`
    in `Quad` (`vendor/gpui/src/scene.rs`); the quad shader (`vendor/gpui_windows/src/shaders.hlsl`) then widens the
    drawn area by a pixel and shades partly covered pixels by their coverage. The regression test is
    `smooth_quads_keep_fractions_of_a_device_pixel` in `src/gpui_tests.rs`; the shader is checked by eye.

The vendored crates leave out upstream's examples and test fonts, so their `Cargo.toml` lists no examples;
`vendor/gpui` adds the `unicode-linebreak` dependency.

### Patches in `vendor/unrar`

The `unrar` and `unrar_sys` crates live in `vendor/` with two changes. UnRAR functions and callbacks are declared
`extern "system"` instead of `extern "C"`: on x64 and ARM64 the two are the same, but on 32-bit Windows the library
exports them as `stdcall`, and without the change the x86 build doesn't link. And `vendor/unrar_sys/build.rs` links
`advapi32`, which UnRAR's random number source (`CryptGenRandom`) needs; the crate relied on another dependency to
link it.

### Releases

Releases are built by `.github/workflows/release.yml`: `Traydex.exe` for `x86_64`, `i686` and `aarch64` (the latter on
a GitHub ARM runner), then Inno Setup installers from `packaging/traydex.iss`, portable zips with
`packaging/portable.txt`, and `SHA256SUMS.txt`. The updater relies on these asset names
(`Traydex-<version>-<arch>-setup.exe`, `-portable.zip`, `SHA256SUMS.txt`), on the `v<version>` tag and on the
installer's `/relaunch=1` parameter; change them together with `src/update.rs`. CI (`ci.yml`) checks formatting, clippy and tests on x64 and runs the
tests in the x86 and ARM64 builds.

GPUI is licensed under Apache-2.0. Dependency licenses sit next to their sources; the list for a shipped build is in
`THIRD-PARTY-NOTICES.txt`.
</content>
