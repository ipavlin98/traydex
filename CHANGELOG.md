# Changelog

Notable changes in each release. Versions follow [Semantic Versioning](https://semver.org/).

## [1.6.0-alpha] — 2027-01-01

### New

- `Home`, `End`, `PageUp` and `PageDown` move through the cards on the shelf.
- `Esc` in the list of found cards clears the search first and hides the window only when pressed again.
- `Ctrl+C` without a selection copies the whole list even when some of its files are missing, and a green check in the
  title bar confirms it.
- Point at *Original unavailable* on a card to see where the file was.
- In folder and archive previews, point at a file to see its full name or its path inside the archive.
- The tooltip of the cross on a card reminds that `Ctrl+Z` brings the card back.
- The progress and stop buttons in the title bar fade out smoothly, and then the result icon appears in their place.
  Quick actions show only the result, without a flashing loader.
- Switches respond faster: the knob keeps its round shape while it slides, and the color changes sooner.

### Fixes

- Opening another tab, typing in the search box or clearing it shows the list from the top, so the first cards are no
  longer hidden above.
- The last card on the shelf is no longer dimmed when you reach it with the keyboard.
- The hint about the tab menu no longer covers the first card of the tab you have just opened.
- The bar of a locked slider in Settings no longer shows through its knob.

## [1.5.2-alpha] — 2027-01-01

### New

- On/off switches slide smoothly, and the mark behind the chosen color circle glides to the new choice. Both follow the
  Windows *Animation effects* setting.
- Color circles in Settings no longer have outlines; only an unchosen circle that exactly matches the window background
  gets a thin one.
- Options in drop-down lists are spaced evenly.

### Fixes

- The line under the shelf tabs moves without jerks at the end.
- The knob of a switch is centered at every display scale.
- Tiles no longer flicker when you start dragging a card from the shelf: unsuitable ones are marked right away.

## [1.5.1-alpha] — 2027-01-01

- The hot corner buttons in Settings have even gaps around them, and sliders line up with the controls above and below
  them at every display scale.
- Arrows that point left or right look centered on their buttons.

## [1.5.0-alpha] — 2026-12-30

### New

- *Only on shake* is now a slider: pick a sensitivity from 1 to 10, or move it all the way left to turn it off. Your
  previous choice is kept.
- Transparency can be set in steps of 1%.
- Tabs, the tile strip and note attachments scroll sideways as smoothly as lists do, with the wheel and the arrow
  buttons. One notch of the wheel goes straight to the end of the row when that skips nothing.
- While dragging, holding over the workspace name opens the list even with one workspace, and holding over *New
  workspace* creates one to drop into.
- Sliders, drop-down lists and the hot corner buttons in Settings line up.

### Fixes

- Icons look sharper: the soft edges of their lines are no longer brightened.
- Spinning icons no longer leave flickering dots around them.
- The automatic update check no longer hides the check button in Settings, and a check gives up after 20 seconds.

## [1.4.2-alpha] — 2026-12-28

### New

- Transparency in Settings is now a slider with the value beside it instead of a long list.
- The check mark and the error icon in the title bar now draw themselves when they appear. Turned off together with
  Windows animation effects.
- The arrow of a drop-down list in Settings points up while the list is open.

### Fixes

- The tab underline no longer slides when you open the window: it already stands at the tab that opens first.
- Reset buttons in Settings and in the tab menu now brighten under the pointer instead of getting a background, and sit
  evenly next to their controls.
- The color picker in Settings has rounder corners and more even spacing.

## [1.4.1-alpha] — 2026-12-27

### New

- Right-click a tab to sort its cards: new first, by name or by size.
- Right-click a tab to have old cards removed after a day, a week or a month. Off by default; pinned cards, notes and
  cards mentioned in notes always stay, and `Ctrl+Z` brings the removed cards back.
- In the grid, search now highlights the found words in the preview of text and note cards and shows the part of the
  text where they are.
- A tab stays highlighted while its right-click menu is open.

### Fixes

- Notes and text cards changed in another app, such as Notepad, now show the new text when you return to Traydex.
  Before, the next edit in Traydex silently overwrote those changes.

## [1.4.0-alpha] — 2026-12-27

### New

- Right-click a shelf tab and turn on *Open first*, and that tab opens first when you switch to the workspace, start
  Traydex or open its window again. Each workspace has its own choice.
- Every tab now remembers its own view, list or grid, in every workspace. New workspaces copy the views from *Main*.
- When the show or hide shortcut is turned off, a reset button appears next to it and turns it back on. The field keeps
  its width while you enter a new shortcut and grows when the keys don't fit.
- Cut-off descriptions of enabled tiles show their full text in a tooltip.
- Previews of folders mentioned in notes have better spacing, and previews of pictures no longer have a line under
  them.

### Fixes

- The tooltip of an attachment under a note keeps a long name on one line.
- Tooltips on the title bar buttons no longer follow the cursor while their page is open, and tooltips on buttons inside
  cards appear and go after the usual delay.
- Dragging an enabled tile shows the move cursor, and hiding the window during such a drag no longer leaves the tile
  stuck to the cursor.

## [1.3.0-alpha] — 2026-12-26

- The shortcut that shows or hides Traydex can now be turned off in Settings.
- The *Remove cards dragged out* setting has a clearer description.
- The underline glides between shelf tabs when Windows animation effects are on.
- The shelf scrolls to newly added cards. Dropping files already on the shelf or pasting the same text makes all
  matching cards pulse together, including in mixed drops with new files (only repeats pulse). Unpinned matches move up
  below the pins. After browsing previews, the shelf reveals the last card viewed and highlights it only when nothing is
  selected.
- Keyboard actions prioritize selected cards, and button tooltips on other cards no longer show keys that would act on
  the selection. Copying the whole list and clearing it respect tabs and search results. Clear shows a count, names the
  number of files that would be deleted for good, keeps pins and cards linked from surviving notes, and only promises to
  keep originals for external files and folders.
- Search shortcuts select the previous query. Drag everything counts only available cards. Starting a drag keeps Phone
  Share active.
- Active tiles are listed under *Enabled tiles*. Clicking an unconfigured tile on the shelf opens its editor.
- Confirmation messages show a tooltip only when the text is cut off.
- The selection bar, preview controls and stop button have clearer labels and cues.

## [1.2.0-alpha] — 2026-12-23

### New

- Hovering an attachment in the strip under a note now shows its picture or icon, type, size and where it's kept.
- Dragging a note into another app now adds its text as soon as the app is ready, and fills plain text fields directly,
  without using the clipboard.
- Action tiles now fill the whole row on every row while you drag something, not only when there is a single row.
- The divider in the preview of a mention now has small margins, like in the other menus.

### Fixes

- Fixed high CPU and power usage while Traydex sat hidden in the tray after starting with Windows, before its window was
  opened for the first time.
- Animated GIF and WebP cards now use far less CPU while they play, and cards scrolled out of view rest.
- While you drag something into a note, the highlight now stays inside the dashed frame.

## [1.1.0-alpha] — 2026-12-23

- Hovering a mention in a note now shows a cleaner preview that fits what it is: the picture itself, the first items of a
  folder or archive, the first lines of a text file, or a file's thumbnail, with one short line below.
- Copying a note gives clean text without `@Image 606 × 532` in the middle; mail and document editors also get the
  pictures in their places.
- Dragging a note into another app now gives it the attached files and the note's text instead of a `.txt` file. The text
  is pasted for you, and whatever you had on the clipboard stays there.
- New setting *Keep attachments in notes* (off by default): files and pictures added to a note don't clutter the shelf.
- New setting *Remove cards dragged out* (off by default): a card leaves the shelf once you drop it into another app. Hold
  `Ctrl` while dropping to do it just once, or to keep the card when the setting is on. `Ctrl+Z` brings it back.
- The full path of a watched folder now appears on hover only when it doesn't fit.

## [1.0.0-alpha] — 2026-12-22

- Fixed `Ctrl+A/C/X/V/Z/Y`, `Alt+J/K` and letter shortcuts on non-Latin keyboard layouts (such as Russian).
- Fixed attaching files to an open note by dragging and dropping or pasting with `Ctrl+V`, refreshed copied mention
  chips immediately across notes, and protected cards linked in separate notes when clearing the shelf.
- Auto-hiding on focus loss or outside click saves and collapses an open note back to the shelf (matching closing via
  the cross button, hotkey or hot corner), keeps an active Phone Share server open, and lets the global toggle
  shortcut reopen immediately.
- Added `Ctrl+F` to open search, `Enter` to open and `Tab` to focus filtered results from search, restricted keyboard
  hover actions to visible cards, and made `↑`/`↓`/`PageUp`/`PageDown`/`Home`/`End` scroll text, folder and archive
  previews.
- Dragging cards from the shelf over the workspace name and dropping them onto another workspace now moves them there.
- Added `Ctrl+Z` on the shelf to undo deleting notes, files, managed Recycle Bin items, and cleared batches, and
  made right-clicking the workspace name or app title in the title bar return to the shelf along the breadcrumbs.
- Added creating a note with selected files via `+` in the selection bar, `Ctrl+N`, or the new *To note* action tile
  (outside the *Notes* tab), plus a *Strip metadata* action tile to remove EXIF/GPS/XMP from JPEG, PNG and WebP.
- Notes polish: `Enter` opens notes inside Traydex focused at the end while keeping the external Open button; header
  shows a Note crumb with attach-from-Explorer, copy, open and close controls; dragging a note with attached files
  carries both the note and its attachments together, and selected text inside a note can be dragged out directly;
  edited notes move to the top with preview/attachment/time subtitles; added `Ctrl+click` URLs, right-click spellcheck
  suggestions and Add to dictionary, `Ctrl+F` find-in-note, list continuation and clickable `[ ]` checkboxes, a compact
  attachment strip with Drag all, and a subtle note-link badge on shelf cards.
- Hovering a shortened or clipped path/storage subtitle on shelf cards now shows a tooltip with the full path.
- Traydex no longer covers dragged objects partially when appearing or staying open during drag-and-drop.

## [0.9.1-alpha] — 2026-12-20

- Hold a dragged file or text over the workspace name in the title bar to open the workspace list, hold over a
  workspace to switch to it, then move onto the shelf or an action tile to close the list and drop.
- Multiline note and text editing now underlines misspelled words with a wavy line using the built-in Windows spell
  checker.
- Shortcut keycaps now center letters accurately while keeping single-character keys the same width.
- Rounded card corners and hovered rows inside rounded lists now render cleanly without a dark seam or
  double-antialiased edges.

## [0.9.0-alpha] — 2026-12-20

- Workspaces: scroll over the workspace name in the title bar to switch shelves, or click it to create, rename and
  delete workspaces (either moving their contents to the first workspace or deleting them). Each workspace has its own
  cards, notes, watched folders (configured at the top of *Actions*) and action tiles.
- New workspaces copy the active action tiles from your first workspace so you can customize each set independently.
- Animated GIF and WebP images now play on the shelf, in previews and in note link previews, pausing while the window is
  hidden.
- Images stay fully opaque when window transparency is enabled, while keeping their own transparent areas.
- Cards in grid view no longer shrink when you remove items.
- Single-letter keys in shortcut labels now have a uniform square width.

## [0.8.0-alpha] — 2026-12-13

- Choose the shelf, clipboard or both for tile results in Settings or per tile. The shelf is the default. File actions
  copy paths, and file hashes can be copied manually or automatically.
- Download video, File path and Base64 follow the selected destination. Downloads and other results without a writable
  source folder go to Downloads/Traydex when the shelf is off.
- Keep customized settings and API keys when disabling a tile. Skip unchanged tiles. Restore or permanently delete saved
  configurations under Disabled tiles.
- Plugins can now allow multiple tiles with separate settings. Drop the same bundle again or click the plugin card to
  add a tile.
- Fixed the plugin file picker so it shows all file types, including text prompts.
- Plugin descriptions now appear under the tile heading instead of between the tile settings.

## [0.7.2-alpha] — 2026-11-30

- Typing in the search field on the Settings and Actions pages no longer makes the page twitch by a pixel back and
  forth while the found setting is centered.
- Choosing a background no longer replaces the theme accent with the text color: switches and buttons keep the accent
  shown in Settings. Only the text color follows the background, and only until you pick your own.
- The text color hint in Settings says that it matches the background automatically and can be set by hand.
- Color circles in Settings show a tooltip only where you can pick your own color; ready-made and theme colors have
  none.
- Transparency is now a drop-down list: Off (the default) or 5–40% in steps of 5%.
- *Scale* moved down in Settings, just above *Language*.
- Search on Settings and the tiles page tints the other matches lighter than the current one, and Enter no
  longer scrolls the page when the next match is already fully visible.

## [0.7.1-alpha] — 2026-11-29

- Settings that depend on each other behave the same way: a locked setting is dimmed, shows as off, has no reset
  button, and its tooltip names the setting to change. Blur is now locked while transparency is 0%.
- Blur and window animation work together: the window fades in and out along with the blur behind it.
- The knob of a switch that is on takes the window's background color instead of flipping between light and dark
  with the accent's brightness.
- The reset button next to Theme appears only when colors are picked for the chosen theme and returns that theme to
  its own colors instead of switching to the system theme.

## [0.7.0-alpha] — 2026-11-27

- Content inside rounded boxes, such as the drop line in the tile list, no longer sticks out past their corners.
- Dragging a tile in the tile list shows a line where it will land.
- Title bar setting in Appearance: show the logo and the name, only the logo, only the name or nothing on the left of
  the title bar.
- The page name in the title bar is now separated by a dot instead of a slash, and with nothing shown before it the
  page name stands alone.
- Dropdown menus and segmented switches keep the highlight while the pointer crosses the gap between options, and
  the already selected option no longer lights up on hover.
- Notes can mention texts from the shelf, such as text pasted from the clipboard, alongside files, pictures, folders
  and links.
- Latin text and digits (the Traydex title, percentages, shortcuts) no longer change weight and shape when the
  interface language is Chinese or Hindi: every language uses Segoe UI, with Chinese and Hindi characters drawn in
  their own fonts.
- A right click during a drag only hides the panel and the drag goes on, so files can be dropped onto whatever the
  panel covered. The next drag shows the panel again.
- Drop-down lists in Settings fit their longest option: they keep a fixed width for short options, grow for longer
  ones up to a limit, and the open list is as wide as the button.
- Color themes: pick Light, Dark, Catppuccin Mocha, Dracula, Soft Sand or your own JSON theme from a drop-down list
  in Settings, or follow the system. Themes change colors only.
- Recolor any theme with your own accent and background (circles with ready-made colors and a palette); the text
  color follows the background automatically or can be picked by hand. Picks are remembered for each theme.
- Themes folder in Settings: put JSON files there for themes of your own; broken files are reported.
- Every setting that differs from its default shows a reset button next to it that restores the default value.
- Rounded frames (color circles, switches, buttons) have smooth edges instead of a dark jagged fringe.
- Search in Settings and on the tiles page shows how many matches there are and which one is current; Enter goes
  to the next one, Shift+Enter to the previous, and the current match is scrolled to the middle of the page when there
  is room.

## [0.6.2-alpha] — 2026-11-06

- The 32-bit and ARM64 versions start on a clean Windows: like the 64-bit one, they no longer need the Visual C++
  Redistributable installed.
- Traydex follows the Windows *Animation effects* setting: while it's off, the window and the interface don't animate,
  whatever Traydex's own animation settings say. A change of the setting applies without a restart.
- One-line fields (search, note titles, settings) get undo and redo: `Ctrl+Z`, `Ctrl+Y` or `Ctrl+Shift+Z`, as in
  notes.
- Moving the cursor and erasing keep emoji and letters with accents whole, in fields and in notes.

## [0.6.1-alpha] — 2026-10-29

- A scrolled tile strip or tab row no longer shows a one-pixel strip of the hidden tile beside its scroll button
  at fractional display scaling.

## [0.6.0-alpha] — 2026-10-29

- Dragging files, text or images out of an app run as administrator now brings the panel up too.
- Icons with closed outlines (circles, rounded frames, the eye, the drag grip and others) are no longer lopsided at
  some Windows and interface scales.
- Moved to a current GPUI (gpui-unofficial 1.25.3, from Zed 1.25.3): the interface engine is a year newer and
  brings its upstream fixes for text, images and pixel-exact drawing.
- Symmetric icons stay symmetric at every Windows and interface scale: the arrows in the drop zone and the
  drag-all bar sit exactly in the middle of their trays instead of half a pixel to the right.
- Text cards have a new icon, a clipboard with a "T", so they no longer look like a list of lines.

## [0.5.1-alpha] — 2026-10-28

- Removing a card that a note mentions asks first, since the note's link to it would break.
- The mouse wheel scrolls the shelf, the pages and folder and archive previews smoothly instead of jumping.
- Settings: *Font size* became *Scale*, a drop-down list from 90% to 150% that enlarges the whole interface. A font
  size chosen before carries over as the nearest scale.
- The version at the bottom of Settings opens the Releases page on GitHub.
- Line icons are sharp at any Windows and interface scale: their lines land on whole screen pixels instead of blurring
  across two.

## [0.5.0-alpha] — 2026-10-27

- The window opened by the hot corner takes keyboard focus even when another app is in front, so typed text no
  longer goes to the browser or editor behind it.
- Pages that load in the background (file hashes, sharing, renaming, media) no longer shift by a pixel when the
  result replaces the placeholder at larger font sizes.
- Zoom images in the preview: the mouse wheel zooms around the cursor, dragging moves the enlarged image, a
  double-click zooms in or back to fit.
- Mentions in notes: type `\` (or `@`) to link a file, picture, folder or link from the shelf. Hover a mention to peek
  at it, click to open its preview and `Esc` to come back, `Ctrl`+click to find the card on the shelf, or drag it out
  like the card itself. `Backspace` after a mention turns it back into `\` with the list open.
- Pasting or dropping files and screenshots into an open note puts them on the shelf and mentions them in the text.
- The preview of a card mentioned in notes links to them at the bottom; the mouse wheel switches between the notes.
- Notes have a little more space between lines.
- Pop-ups line up exactly with what they open from at 125% and 150% display scaling.

## [0.4.0-alpha] — 2026-10-22

- Delete to the Recycle Bin (Settings, on by default): files and notes stored only in Traydex go to the Windows
  Recycle Bin when their cards are removed, without a question. Restoring a file there brings its card back.
  With the setting off, Traydex warns before deleting them for good.

## [0.3.6-alpha] — 2026-10-22

- A tile whose action failed keeps showing its description instead of a red "Last run failed"; the error itself is
  still shown as a message.

## [0.3.5-alpha] — 2026-10-22

- Cards of files and folders show the folder they're in after the type and size, or *Stored only in Traydex* for
  pasted images and files kept by Traydex itself.
- Removing a card whose file is stored only in Traydex, or clearing the shelf with such cards, warns first, since
  the file is deleted for good.

## [0.3.4-alpha] — 2026-10-22

- A click on the message bar at the bottom of a page dismisses it, successes included, like a click on the message
  icon in the title bar.

## [0.3.3-alpha] — 2026-10-22

- The loading spinner turns around its own center instead of wobbling, and icons are no longer stretched by half a
  pixel at fractional Windows scales.

## [0.3.2-alpha] — 2026-10-21

- The hot corner works while a window run as administrator is in front.

## [0.3.1-alpha] — 2026-10-21

- Middle-clicking an item on the shelf shows it in its folder, like Ctrl+click.

## [0.3.0-alpha] — 2026-10-21

- Watched folders: add folders such as *Downloads* in Settings, and their files and subfolders appear on the shelf by
  themselves, including new ones. Cards of files deleted or moved out of the folder go away; a card you remove
  yourself doesn't come back. Removing a folder from the list also removes its unpinned cards.

## [0.2.0-alpha] — 2026-10-19

- Updates: Traydex checks GitHub at startup and once a day and offers a new version at the bottom of the window.
  *Update* downloads the installer or portable zip for your architecture, verifies its SHA-256, installs it and
  restarts Traydex. Alpha builds get alpha and stable releases, stable builds only stable ones.
- A button next to the version at the bottom of Settings checks for updates right away; automatic checks can be
  turned off in Settings.
- Text no longer sits up to a pixel above the middle of buttons, fields and rows: letters land on the nearest pixel
  row to where they belong instead of the one above.

## [0.1.0-alpha] — 2026-10-18

First public release.

- Builds for x64, ARM64 and 32-bit x86, each as an installer and a portable zip.
- Portable mode: with `portable.txt` next to `Traydex.exe`, all data stays in the `data` folder beside it.

- Shelf that appears while dragging, by a hot corner, by `Ctrl+Shift+Space` or from the tray.
- Files, folders, text, links and images from any app; drag back out one by one or all at once.
- Quick action tiles: folder, ZIP, extract, JPEG/PNG, compress, PDF, OCR, QR code, to phone, rename, web search,
  Imgur and custom upload, file hash with VirusTotal, GIF, video download, copy path, Base64, run a program.
- Plugins in PowerShell, Python, `.bat` or `.exe`.
- Preview, notes, search with typo and keyboard-layout tolerance, list and grid views.
- Light and dark themes, transparency and blur, six languages.

[1.6.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.6.0-alpha
[1.5.2-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.5.2-alpha
[1.5.1-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.5.1-alpha
[1.5.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.5.0-alpha
[1.4.2-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.4.2-alpha
[1.4.1-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.4.1-alpha
[1.4.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.4.0-alpha
[1.3.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.3.0-alpha
[1.2.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.2.0-alpha
[1.1.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.1.0-alpha
[1.0.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v1.0.0-alpha
[0.9.1-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.9.1-alpha
[0.9.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.9.0-alpha
[0.8.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.8.0-alpha
[0.7.2-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.7.2-alpha
[0.7.1-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.7.1-alpha
[0.7.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.7.0-alpha
[0.6.2-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.6.2-alpha
[0.6.1-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.6.1-alpha
[0.6.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.6.0-alpha
[0.5.1-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.5.1-alpha
[0.5.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.5.0-alpha
[0.4.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.4.0-alpha
[0.3.6-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.3.6-alpha
[0.3.5-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.3.5-alpha
[0.3.4-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.3.4-alpha
[0.3.3-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.3.3-alpha
[0.3.2-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.3.2-alpha
[0.3.1-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.3.1-alpha
[0.3.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.3.0-alpha
[0.2.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.2.0-alpha
[0.1.0-alpha]: https://github.com/ipavlin98/traydex/releases/tag/v0.1.0-alpha
