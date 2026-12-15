# Rating, filtering and the grid (macOS)

The folder you choose is your library. **Import Photos…** adds photographs and
folders to the Library where they are; the originals stay in place.
Each photograph remembers its own rating, flag and edits in a small file beside
it, `IMG_0412.CR3.negs`, written only once you rate, flag or edit it
([format](sidecar-format.md)). Turn this off in Settings with *Save ratings and
edits next to photos*.

## Rating and flagging

Stars (0–5) and flags (pick, reject) are independent: a photograph can be a
four-star reject. The keys work as in Lightroom and Capture One, and never
while you're typing in a field.

| Action | Key | Menu |
| --- | --- | --- |
| Rate 1–5 stars | 1–5 | Photo › Rating |
| Clear the rating | 0 | Photo › Rating › None |
| Raise / lower the rating | ] / [ | Photo › Rating |
| Pick | P | Photo › Flag › Pick |
| Reject | X | Photo › Flag › Reject |
| Unflag | U | Photo › Flag › Unflagged |

In the edit view a key rates the photograph you're editing, and a brief note
over it says what changed. In the grid it rates every selected photograph.
Photo › Advance After Rating moves on to the next photograph after each key.

## The Library

The Library is one folder tree, not an album catalog. Choose a folder with
**Choose Folder…**; Negs reads it and every folder inside it. Changing the root
changes the whole Library. The choice is remembered with a security-scoped
bookmark.

**Add** in the Library toolbar opens **Import Photos…**, **New Folder…** and
**Rescan**. **New Folder…** creates a folder in the current folder; **Import
Photos…** adds photographs or whole folders to the Library where they are.
Import also appears when a folder is empty. **New Album…** at the Albums
heading makes an album. Import accepts the same formats as the grid; a
selected folder is listed with its photographs and `.negs` files, and its
other files are left out. Importing never moves, copies or rewrites an
original: the catalog references it where it is. **Move to Trash…** later
moves that original file and its sidecar to the Trash. The result is reported
above the grid. Rescan reads the tree again; neither command changes ratings
or flags. Whether Import should also offer a managed copy is a separate
question, tracked in #102.

The sidebar has **All Assets**, **Review**, **Unflagged**, **Picks**,
**Rejected** and **Unrated**, then every folder in the tree, and
**Statistics**. **Missing** appears when files are offline. **Gear & Date**
starts closed; open it to narrow by camera, lens or year. Active camera, lens
or date filters stay pinned at the top, open or closed.

The search field matches file and folder names. **Filters** opens the
**Blurry**, **Exposure**, **Closed Eyes**, **Back Focus** and **Duplicates**
chips; active camera, lens, folder and date filters also show as chips.
**Clear Filters** removes all filters and the search, but keeps the current set.
Filters narrow what the grid shows; they never change a mark. A file that goes
offline stays under **Missing** with the rating and flag it had, so a
disconnected drive does not erase the decisions made on it.

The gallery is a justified contact sheet by default; **View** switches to
equal squares, changes Grid thumbnail size, and shows or hides the inspector. Click
selects, ⌘-click toggles, ⇧-click extends a range, and double-click opens the
photograph in Develop. The inspector shows the photograph, its folder, rating,
flag, file metadata and, once analyzed, the cull verdicts, duplicate group,
scene and face count.

**Review** (sidebar, View menu, or R) is a full-stage culling page: one photograph,
its rating and flag controls, the cull verdicts, and a filmstrip of the filtered
set. ← and → move; P, X and U mark; 0–5 rate; Return opens Develop; Esc returns
to the gallery. The details rail hides automatically on narrow windows and can
be toggled from the Review toolbar.

Ratings and flags are written to the same `.negs` file as Develop:

| Action | Key |
| --- | --- |
| Pick | P |
| Reject | X |
| Unflag | U |
| Rate 1–5 stars | 1–5 |
| Clear the rating | 0 |
| Move the selection | Arrow keys |
| Open in Develop | Return or Space |
| Move the selection to the Trash | Delete |

They act on the whole selection, or on the current photograph when nothing is
selected. **Move to Trash…** asks first and uses the editor's existing Trash
and Undo path; a photograph's sidecar goes with it.

### Culling

**Analyze** runs the OpenPhotoCull port on photographs that have no stored
result. **Analyze All Again** re-runs every frame, and **Regroup Duplicates &
Scenes** uses stored timestamps and dHashes so it never decodes again. The
progress count is in the toolbar and the analyzed total is at the bottom of
the sidebar. Results are cached in `MediaCull.json`; the cache is keyed by the
file's path, size and modification date, so a replaced file is measured again.

The cull chips and the inspector use the same thresholds as the port. **Cull
Settings…** changes the blur variance, exposure tail percentage, duplicate
Hamming distance and scene window; grouping thresholds apply immediately to
stored results. **Reject Blurry Frames** marks every frame whose verdict is
blurry. **Pick Best** in a duplicate group keeps the sharpest frame and rejects
the rest. **Move to Trash…** deletes the selection through Edit, so Undo puts
the files and sidecars back.

## Edits per photograph

Opening a photograph shows its own edits. One you have never edited starts from
the defaults, with the film and paper of Settings › New photographs (until you
choose, the defaults table's Kodak Gold 200 on Portra Endura) and the Image Size
and output colour of the photograph before it. Changing that film or paper
changes the open photograph too while it has no edits of its own, without an
undo step; edited photographs keep theirs, since a sidecar always names its film
and paper. Its Match camera brightness is solved when it opens and
written nowhere beside it; the session keeps the open photograph's, so
relaunching on it doesn't solve it again, unless the file or the settings the
match depends on changed.

| Command | Shortcut | Does |
| --- | --- | --- |
| Copy Edits | ⇧⌘C or ⌘C | Copies the photograph's edits |
| Copy Edits… | ⌥⇧⌘C | The same, after choosing which; the choice is remembered |
| Paste Edits | ⇧⌘V or ⌘V | Applies them to the selected photographs |
| Paste from Previous | ⌥⇧⌘V | Applies the edits of the last photograph you left edited |
| Duplicate | ⌘D | A copy, `IMG_0412.CR3 (2)`, that starts with the photograph's rating, flag and edits and then keeps its own |
| Reset Edits | ⇧⌘R | Back to how an unedited photograph opens; rating and flag stay |

These are in the Photo menu and in the context menu of the film strip and the
grid. ⌘C and ⌘V are Edit › Copy and Paste: in a text field they copy and paste
text, as everywhere. A plain Copy Edits takes the film and paper, Prep, Lab,
the border, Image Size and output colour; the output transform and AgX look
are part of Lab, as they change the look rather than how the file is read. It
does not take the crop and rotation, nor lens correction and input
interpretation, which belong to each file. Match camera brightness is
solved again for each photograph it's pasted onto, when that photograph opens.
Edits copied from an unedited photograph are none: pasted onto an unedited
photograph they leave it unedited, and onto an edited one they take away its
edits in what was copied, so it's unedited again unless it keeps others, such
as a crop.

In the grid these act on every selected photograph, and so do they in the edit
view while the film strip shows; with the strip hidden, on the open photograph.
The context menu acts on the selected photographs if you click one of them,
otherwise on the one you clicked. A paste, reset or duplicate of several
photographs is one step to undo (⌘Z), even after you've moved on to another
photograph.

A duplicate copies no file: it lives in the photograph's `.negs` file, so it
shows the same photograph developed its own way.

## Deleting

| Action | Key | Menu |
| --- | --- | --- |
| Move to the Trash, after asking | ⌫ | Photo › Move to Trash… |
| Move to the Trash at once | ⌘⌫ | Photo › Move to Trash (hold ⌘) |
| Delete every rejected photograph, after asking | | Photo › Delete Rejected Photographs… |

In the develop grid these act on every selected photograph; in the edit view on
the open one only, as the rating keys do. In the Library they act on its
selection, or on the current photograph when nothing is selected, from the
same Photo menu and keys. A photograph that has duplicates keeps
its file while any of them stays: deleting the photograph removes its rating
and edits from the `.negs` file, and its first duplicate takes its place and
name. A duplicate on its own is removed from the `.negs` file, and the
photograph stays. Only a photograph deleted together with all its duplicates
goes to the Trash, with its `.negs` file. Deleting
`IMG_0412.JPG` leaves `IMG_0412.CR3` alone. The next photograph becomes
current.

Undo (⌘Z) puts everything back, files and `.negs` files from the Trash. On a
volume without a Trash, such as some network shares, Negs always asks first,
because the files are deleted for good.

## Exporting several photographs

In the grid, Export (⇧⌘E, or the toolbar's Export) acts on the selection: the
menu reads *Export 12 Photographs…*. Choose a folder, the format, engine, size,
colour space and quality as for a single export, and two more rows:

| Row | Choices |
| --- | --- |
| File Name | Name_Film (`IMG_0412_kodak_gold_200.jpeg`, as a single export suggests), Name, or your own text with `{name}` and `{film}` |
| If a File Exists | Add a Number (`IMG_0412_kodak_gold_200 2.jpeg`), Replace, Skip |

A duplicate's number follows the name: `IMG_0412 (2)_kodak_gold_200.jpeg`. Two
photographs of the batch that would get the same name, such as a RAW+JPEG pair,
are numbered too. One photograph selected exports alone: the open one exactly
as from the edit view, another through the same Save dialog.

Each photograph exports with its own edits as they were when you chose Export,
so editing meanwhile changes nothing queued, and each file is the same, byte for
byte, as exporting that photograph alone. A photograph you never edited
exports as opening it would show it: the defaults, with the default film and
paper and the open photograph's image size and output colour. If that includes *Match camera
brightness*, it's solved just before the photograph exports. Photographs are
exported one at a time, in the background, while you keep working, and the Mac
doesn't sleep while idle meanwhile.

While a batch runs, the Export button shows a ring that fills as it goes. Click
it for the progress, any failures with their reason, and Cancel, Retry Failed
and Show in Finder. A photograph that fails doesn't stop the others; a batch
that ended with failures shows a warning on the button until you've looked. A
notification says when a batch finishes while Negs is in the background.

Quitting during a batch asks first. The next time Negs opens, it offers to
export the rest.

Every export, single or batch, carries the photograph's rating as `xmp:Rating`
(1 to 5 stars, or −1 for a reject, as Lightroom writes it), which Bridge, Photo
Mechanic, digiKam and Windows Explorer read. An unrated photograph's file gets
none. Picks have no standard field. Adding it never changes the pixels.

## Filtering

The Library's sidebar and filter row are described under [The Library](#the-library).
The Develop toolbar's Filter button still filters the film strip and grid by
rating, flag and edited state. Clear it from the menu or with ⌥⌘L. The
Library's **Clear Filters** button clears its search and every filter chip, but
keeps the current set; it does not rate, flag or edit anything.

## The grid

The Photo | Grid switch in the toolbar, or these keys, change between editing
one photograph and seeing the whole folder:

| Action | Key |
| --- | --- |
| Show the grid | G, Esc, or double-click the photograph; a zoomed-in one fits the window first (not while cropping) |
| Edit the current photograph | E, Return, G, Esc, or double-click it |
| Larger / smaller thumbnails | ⌘+ / ⌘−, or the Size slider |
| Move | Arrow keys |

The grid opens on the photograph you were editing. Moving around it never
develops a RAW; only leaving it opens the current photograph.

## Large folders

Measured on 2026-11-09 (ticket 30, phase 8) on an M1 Pro with a 120 Hz display,
on mains power, with the benchmarks in [native-macos-ui.md](native-macos-ui.md#validation).
The folders are APFS clones of one 24 MP NEF, 30% of them with a sidecar and
half of those edited, read with a warm file cache.

**Launch** doesn't get slower. Twelve alternating launches of each build
against main's, each reopening the photograph its own last launch left open:

| Photograph | Window and photograph, sorted runs (ms) | Developed preview, median (ms) |
| --- | --- | --- |
| Never edited, alone | main 440–482 or 674–723; library 448–478 or 684–711 | 2466 / 2472 |
| With a sidecar | main 462–482 or 665–721; library 440–484 or 670–728 | 2685 / 2704 |
| In a folder of 1,000 | main 435–476 or 673–710; library 438–471 or 696–727 | 2495 / 2496 |
| In a folder of 5,000 | main 466–478 or 674–709; library 438–480 or 671–705 | 2488 / 2499 |

Launch times fall into two groups a few hundred milliseconds apart in both
builds, so the sorted runs are compared rather than medians. The photograph is
in the window's first frame in every run.

**Stars** (every sidecar's rating in) arrive 840 ms after the process starts
with 1,000 photographs (90 ms after the folder is listed) and 1.25–1.45 s with
5,000 (about 0.5 s after the listing). Applying them is one main-thread pass of
about 45 ms with 5,000, and about 20 ms with 1,000.

**Scrolling the grid** of 5,000 (1400 × 900 window, 7 columns, three runs each;
missed frames at 120 Hz):

| Speed | Ratings only | Edited thumbnails on disk | Edited thumbnails being made |
| --- | --- | --- | --- |
| 600 pt/s | 0–0.1% | 0.2–0.4% | 0.1% |
| 1,500 pt/s | 0% | 1.4–2.1% | 0.1% |
| 4,000 pt/s | 0.4–0.7% | 8.5–10.2% | 1.8–2.5% |

No frame took longer than 26 ms (three refreshes); the main run loop's longest
pass was 42 ms. At 1,500 pt/s and faster the cells show their placeholder while
they pass and fill in within about a second of stopping. Memory goes from about
430 MB to a peak of 555–575 MB while scrolling.

### Every photograph developed

Measured on 2026-11-10 (ticket 35) on the same M1 Pro on mains power, against
main as it was before (`1aa0fb6`). The folders are APFS clones of 109 Z 6 NEFs in
turn (24 MP), with sidecars as above (799 of 5,000 edited, their match solved);
the match for new photographs is on, as it is by default. Each NEF is read 9 or
46 times, so the file cache is warmer than with a real shoot.

**Developing a folder** from an empty cache, while the grid shows:

| Folder | Time | Each | Helper (peak) | App (peak) | On disk |
| --- | --- | --- | --- | --- | --- |
| 1,000 | 9.7 min | 0.58 s | 540 MB | 480 MB | 48 MB |
| 5,000 | 55.5 min | 0.67 s | 550 MB | 470 MB | 240 MB |
| 1,000, now | 4.3 min | 0.26 s | 640 + 520 MB | 460 MB | 48 MB |

An unedited photograph was about half a second: the reduced read and a develop
220 ms, its match 280 ms (the RAW's preview colour space 50 ms, the camera's
preview 35 ms, the placement's trial renders 200 ms), its render 20 ms and
saving it 3 ms. The helper runs at utility priority and gives way to anything
else the Mac is doing, which is why the 5,000, measured with more else
running, came out slower per photograph.

Two changes since (the last row). The decode the match is solved on is no
longer developed, and the preview's colour space is read on a second thread
while the RAW decodes: on 100 photographs, alternating, 485–500 ms each before
and 425–430 after, the same solved match, the helper about 40 MB larger. Then
two helpers at once, on a Mac with at least 8 cores and 16 GB: 422–442 ms each
with one and 237–260 with two (1.7×; they share the GPU), the second helper
490–790 MB at its peak. The editor's own helper is unchanged
(1.1–1.6 GB at its peak in both). Main's background helper, reading edited
photographs whole, peaked at 1.0–1.2 GB.

**Launch** doesn't get slower: 52 alternating launches of each build with each
folder and 12 with a single photograph, window, photograph, preview and settled
times all within the run-to-run spread (each set's window median within 21 ms
of main's, either way). With two helpers, 12 more of each against main: each
folder's window, preview and settled medians within 56 ms, either way.
With every photograph to develop, the background helper waits until the open
photograph's preview is in, and the folder's scan for the next thumbnail runs
off the main thread.

**Scrolling the grid** of 5,000 while its thumbnails are being developed (three
runs each, missed frames at 120 Hz): main develops only the 799 edited ones, from
the whole RAW; every photograph now, from the reduced read.

| Speed | Main | Every photograph |
| --- | --- | --- |
| 600 pt/s | 0–0.2% | 0% |
| 1,500 pt/s | 0–0.2% | 0–0.1% |
| 4,000 pt/s | 1.5–2.1% | 0.5–0.8% |

The app's memory while scrolling is about 25 MB more (a peak of 606–608 MB
against 580–591 MB). With two helpers (three alternating runs each), 4,000 pt/s
missed 0.8–1.7% against 0.4–1.5% with one, and 600 and 1,500 pt/s 0–0.1%; the
main thread's busy passes were the same.

## Selecting

In Develop's grid there is always one current photograph (the one the edit
view shows, outlined thickly) and any number of other selected ones (outlined
thinly). The Library uses the same click, ⌘-click, ⇧-click and ⌘A, and clears
a selection when a filter or a new mark hides it.

| Action | Shortcut |
| --- | --- |
| Select one, make it current | Click |
| Add or remove one | ⌘-click |
| Select a range from the last click | ⇧-click, ⇧← / ⇧→ (⇧↑ / ⇧↓ in the grid) |
| Select all shown | ⌘A |
| Select only the current photograph | ⌥⌘A |
| Rubber-band select | Drag in empty grid space (⌘ or ⇧ adds) |

In the film strip, ← and → open the previous and next photograph once you have
clicked a thumbnail. ⌘- and ⇧-clicks only select, so they never develop each
photograph on the way.
