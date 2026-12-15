# One linear export flow

Status: ready-for-agent. This spec replaces the Photos/Carousel shell in the
social export design. The export jobs, Carousel model, one crop, renderer,
project store and export core stay.

## Problem Statement

The owner calls the Carousel workflow convoluted and the UI terrible. To export,
the owner must first choose **Quick Export** or **Carousel**. Carousel then opens
a project library, and a project must exist before the editor appears. The
editor is one long page: project name and folder, a five-word strip that looks
like steps but does nothing, add and move controls, crop, a slide rail, a canvas,
and a narrow inspector stacked with Format, Background, Photo, Text, Layers,
Post and Export. Several buttons can start an export.

One photograph and many photographs take different paths. A single photograph
through Carousel is more work than a normal export. There is no clear start, no
single next action and no clear end. The owner cannot take one or many
photographs through one linear path to files.

The five words **Photos · Format · Crop · Text · Export** look like a workflow
but are only a label. Every control stays visible, so the label does not guide
anything. The owner must understand the whole surface before the first step.

## Solution

The Export command opens one full-window **Export flow**. The same five steps
serve one photograph or many:

| Step | Name | What the photographer does |
|---|---|---|
| 1 | **Photos** | Checks the ordered set; adds, removes and reorders photographs. |
| 2 | **Output** | Chooses **Separate photos** or **Carousel**. |
| 3 | **Format** | Chooses size, file type and quality, or the Slide format, crop, background and supported layers. |
| 4 | **Review** | Checks the finished frame, destination, file names, order, warnings and, for Carousel, the caption. |
| 5 | **Export** | Confirms once, then sees progress and the finished files. |

Only the current step is on screen. A step indicator at the top names all five
steps. **Back** and **Continue** stay in the same place at the bottom. Continue
is disabled with a short reason when the step is incomplete. Earlier steps can
be opened again without losing the set or its edits.

The preview stays beside the controls. For Carousel it is the exact 1080-wide
render. For Separate photos, Review shows the finished frame at display
resolution, with the planned crop, border and output shape; the plan's pixel
numbers are authoritative. The flow does not render a separate full-size
preview before export.

**Separate photos** keeps the current photo exporter: each photograph writes
its own file with its own edits and Photo crop. **Carousel** keeps the current
social export: the set writes as one ordered post with Slide formats, one Photo
crop, background, caption and existing supported image layers. Unsupported
stored content warns and refuses, as today.

A new Carousel is created only when the photographer leaves Output with
Carousel selected, and it is saved as a set while it is edited. Switching to
Separate and back reuses it. The photographer does not have to create a project
first. **Saved sets…** in the flow header opens a simple picker for an earlier
Carousel; it does not open a library screen or a three-pane editor.

The flow starts from the Library selection, the open photograph, or the Export
command with no selection. It returns to the workspace the photographer came
from. Library, Develop and Retouch keep their current layout.

## User Stories

### Entry and set

1. As a photographer, I want Export to open one flow, so that I do not choose a mode before I see the path.
2. As a photographer, I want my Library selection to fill the set in shown order, so that I do not add the same photographs twice.
3. As a photographer, I want the open photograph to start the flow alone, so that a single export stays quick.
4. As a photographer, I want to add photographs from a file dialog, so that I can export without a Library selection.
5. As a photographer, I want the flow to open with an empty Photos step when nothing is selected, so that I always know how to start.
6. As a photographer, I want to close the flow and return to my previous workspace, so that an export does not trap me.
7. As a photographer, I want my edits and selection to stay intact when I close, so that closing the flow is safe.

### Photos step

8. As a photographer, I want to see the set as ordered thumbnails with a count, so that I know what will export.
9. As a photographer, I want to remove a photograph, so that an unwanted file is not written.
10. As a photographer, I want to reorder photographs, so that a Carousel has the exact post order.
11. As a photographer, I want to add more photographs after I start, so that a set can grow without starting over.
12. As a photographer, I want one photograph and many photographs to use the same steps, so that I learn one path.
13. As a photographer, I want a clear empty state with an Add photos action, so that a new flow is not a blank page.
14. As a photographer, I want Continue to require at least one photograph, so that an empty export cannot start.

### Output step

15. As a photographer, I want Separate photos explained as one file per photograph, so that I know when to choose it.
16. As a photographer, I want Carousel explained as one ordered post, so that I know when to choose it.
17. As a photographer, I want one photograph to be allowed as a one-Slide Carousel, so that the same flow covers both jobs.
18. As a photographer, I want several photographs to be allowed as Separate photos, so that a batch export does not need a Carousel.
19. As a photographer, I want Separate photos selected by default, so that the current export habit needs no extra choice.
20. As a photographer, I want to change the output choice before export, so that a wrong choice is not fatal.
21. As a photographer, I want changing the output to keep the set, order and Photo crops, so that I do not start over.

### Format step

22. As a photographer, I want Separate photos to keep the current file type, edge, pixels, colour space, bit depth and quality choices, so that the output bytes do not change.
23. As a photographer, I want advanced Separate photo choices under More, so that the common path stays short.
24. As a photographer, I want Carousel to use the named Slide formats, so that each frame has the right shape.
25. As a photographer, I want a project format and an optional per-Slide override, so that one Slide can differ without a second project.
26. As a photographer, I want Use photo shape, so that a full-bleed Slide takes one action.
27. As a photographer, I want to crop a Slide with the existing Photo crop, so that Develop and the export never disagree.
28. As a photographer, I want the crop confirmation to say it changes every export, so that a social crop is not a hidden second crop.
29. As a photographer, I want a background colour when the crop and Slide shapes differ, so that the preview shows the whole result.
30. As a photographer, I want to see the exact selected Slide preview, so that the file matches the screen.
31. As a photographer, I want to move between Slides without leaving Format, so that I can prepare the set in one place.
32. As a photographer, I want defaults that are already valid, so that I can press Continue through Format when I do not need changes.
33. As a photographer, I want unsupported text or video content to show a warning here, so that a refusal does not surprise me after Review.

### Review step

34. As a photographer, I want Review to list every output file with its name, pixel size and file type, so that I know exactly what will be written.
35. As a photographer, I want Review to show the set order, so that a Carousel sequence is correct.
36. As a photographer, I want Review to show blocking problems and warnings before export, so that a missing photo, font or asset stops me at the right step.
37. As a photographer, I want to choose the destination folder in Review, so that I control where the files go.
38. As a photographer, I want to edit the project name and caption in Review, so that the file names and captions are right.
39. As a photographer, I want a short link back to the step that owns a problem, so that I can fix it without guessing.
40. As a photographer, I want Review to use the existing preflight and naming rules, so that a batch and a Carousel keep their current guarantees.
41. As a photographer, I want no export to start before I leave Review, so that I can check the plan first.

### Export step

42. As a photographer, I want one Export button on the last step, so that I never wonder which button starts the run.
43. As a photographer, I want a final summary of the file count, folder, format and size, so that the last action is informed.
44. As a photographer, I want per-file progress, so that I know which file is running and which files are done.
45. As a photographer, I want to cancel after the current file, so that finished files are kept.
46. As a photographer, I want a failed file to show its reason, so that I can fix the cause.
47. As a photographer, I want to retry a failed file without rebuilding the set, so that recovery is quick.
48. As a photographer, I want a Done state with Show in Files and Export another, so that the flow ends clearly.
49. As a photographer, I want Close to be safe after a run, so that I do not cancel or lose finished files by leaving.

### Saved sets

50. As a photographer, I want a Carousel saved while I work, so that I do not have to create a project before I start.
51. As a photographer, I want Saved sets… in the header, so that I can reopen an earlier Carousel without a library screen.
52. As a photographer, I want a saved set to open at Photos with its Slides and order, so that I can review it before exporting again.
53. As a photographer, I want existing Carousel projects to open unchanged, so that this change loses no saved work.
54. As a photographer, I want a simple picker with name, Slide count and last change, so that I can find a set quickly.
55. As a photographer, I want no project management in the main path, so that duplicate, delete and folders do not slow an export.

### Navigation, keyboard and visual

56. As a photographer, I want the five steps always named at the top, so that I know where I am and what comes next.
57. As a photographer, I want only the current step's controls, so that the screen is not a wall of unrelated settings.
58. As a photographer, I want Back and Continue in the same place on every step, so that the flow is predictable.
59. As a photographer, I want an earlier step to be clickable, so that I can fix a choice without stepping back through every screen.
60. As a photographer, I want a disabled Continue to say what is missing, so that I am not stuck on a dead button.
61. As a keyboard user, I want Enter to continue and Escape to close, so that I can use the flow without the pointer.
62. As a keyboard user, I want focus to move to the step heading, so that I know the screen changed.
63. As a screen-reader user, I want each step named and the current step announced, so that the flow has a clear structure.
64. As a photographer, I want the flow to use the darkroom theme, so that it belongs to Negs.
65. As a photographer, I want the preview to stay in one place, so that the layout does not jump while I choose.

### Maintainer

66. As a maintainer, I want the flow to reuse the existing export jobs, so that it is a shell, not a second exporter.
67. As a maintainer, I want one flow model for step, set, output, choices and validation, so that GPUI stays thin.
68. As a maintainer, I want the existing Photo crop, Carousel renderer, project store, preflight and journal, so that output behaviour does not change.
69. As a maintainer, I want old project files to open without migration, so that the new shell preserves saved work.
70. As a maintainer, I want the old mode switch, Carousel library and three-pane editor gone, so that there is one export path.
71. As a maintainer, I want no new dependency, network, account or schema, so that the change stays local.
72. As a photographer, I want Review to show the finished frame for the selected file, so that crop, border and shape are visible before export.
73. As a photographer, I want a new Carousel created only when I continue with Carousel, so that a Separate-only export does not create a project.
74. As a photographer, I want Saved sets… to save a draft before switching, so that I do not lose a set.
75. As a photographer, I want removing a photo to remove only it from the set, so that the original file and its other exports are safe.
76. As a photographer, I want Export another to start a new set, so that the previous files and saved Carousel stay.
77. As a photographer, I want Save Preview to keep its menu command, so that saving the current view is still possible outside the flow.

## Implementation Decisions

- **One export shell.** The Export command opens one full-window flow. The
  Photos/Carousel switch, the Carousel project library screen and the
  three-pane Carousel editor are removed. The flow is not a third top-level
  workspace; Library and Develop stay as they are.
- **One owner.** An app-layer export flow model owns the current step, the
  ordered set, the output kind, the existing choices, the destination, the
  optional Carousel project id and session, and the plan. The model owns
  `Choices`; it moves out of the old Export card. The flow holds the
  `SocialSession`; the app does not keep a second one. The Library `Model`
  remains the owner of its selection and is read once at entry; the flow stores
  ordered `Item` clones. No other owner mutates the flow's set, choices or
  destination. The GPUI view reads a snapshot and sends intents: add, remove,
  move, set output, set choices, set Slide format, set crop, next, back, go to
  step, export, cancel and retry.
- **Flow contract.** `can_advance(step)` returns `Ready` or `Needs(reason)`.
  `plan()` returns ordered `PlanItem` values with name, pixels, file type,
  source, slide index and `Ready`, `Warning` or `Blocked`. `start()` hands that
  plan to the existing exporters. The plan is metadata; it does not encode or
  write files.
- **Five fixed steps.** The steps are Photos, Output, Format, Review and
  Export. No step disappears when the output changes, so the indicator and
  Back/Continue always mean the same thing. Step 3 changes its controls for
  Separate photos or Carousel.
- **Defaults.** Separate photos is the default for one photograph and for many.
  Carousel is one clear choice. A one-photograph Carousel is valid. Opening a
  saved Carousel starts with Carousel selected.
- **Entry.** The existing Export command and Export button open the flow with
  the current export targets. A Library selection keeps its shown order. An
  open photograph is a one-item set. No selection opens the empty Photos step.
  The New Carousel menu entries are removed from the main path; Saved sets…
  covers an earlier Carousel.
- **Photos step.** It shows the ordered set, a count, add, remove and reorder.
  Reorder is pointer drag plus keyboard move actions. The existing export
  targets remain the source for the initial set. Add photos uses the existing
  Library import, then adds the items; it does not add a second catalog.
  Removing takes the item or Slide out of the set and the saved project. It
  never deletes the original file, its sidecar or a project asset.
- **Output step.** Two large choices with one-line explanations and the current
  count. Changing the choice preserves the set and its order. It does not
  create a second set, a second project or a second crop.
- **Format step, Separate photos.** It binds the existing `Choices`,
  `OutputFormat`, `ExportEngine`, edge, pixels, colour space, bit depth,
  quality, naming and existing-file policy. The common controls are visible;
  the rest sit under More. The current defaults and byte behaviour do not
  change.
- **File type owner.** Format owns file type, size and quality for both
  outputs. Review displays those values and owns only the destination, project
  name and caption. Export shows them read-only.
- **Format step, Carousel.** It binds the existing `SlideFormat` table, project
  format and per-Slide override, background, one Photo crop, PNG/JPEG/TIFF
  choice and existing supported image layers. It shows one selected Slide and
  its exact 1080-wide preview. It does not add a second crop, a new text editor
  or video.
- **Unsupported content.** A stored text layer or video that the current build
  cannot render keeps its existing warning and refusal. The flow reports it at
  Format and Review. This spec does not add the missing renderer or editor.
- **Review step.** It builds the read-only plan from the existing naming,
  sizing and preflight functions: each file's name, pixels, file type, source
  and status. It shows the selected file's finished frame at display resolution
  through the existing preview engine, with crop, border and output shape. The
  Carousel uses its exact 1080 render. Blocking problems disable Export;
  warnings do not. The plan is metadata; the export itself still calls the
  existing single, batch or Carousel export functions.
- **Destination.** Review owns the destination folder and, for Carousel, the
  caption and project name. Format owns file type, size and quality. The last
  folder and choices come from the existing preferences. The export step shows
  the same values read-only.
- **Export step.** It shows a summary, one Export button, then the journal's
  per-file progress, cancel and retry rows in place. If the flow is closed while
  a run continues, the run is not cancelled; the existing progress panel remains
  the monitor and reopens from the title bar or status line. The spec does not
  change how a run continues in the background, and it does not add a second
  progress model.
- **Saved sets.** A new Carousel project is created once, when the flow leaves
  Output with Carousel selected. It is saved through the existing project store
  while it is edited and starts with the name Untitled Carousel; it can be
  renamed in Review. Switching to Separate and back reuses the same project. If
  creation fails, Output shows the reason and Carousel cannot advance; Separate
  still works. Saved sets… opens a simple picker with name, Slide count and last
  change. If the current draft has unsaved changes, it saves before the picker
  opens. Opening a saved project replaces the flow at Photos with Carousel
  selected; it does not merge sets. Folders, duplicate and delete are not in the
  main path; existing project data and folder fields are preserved.
- **One crop.** The Carousel uses the photograph's existing `.negs` crop.
  Changing it from Format writes the same sidecar state as Develop and says so.
  No new crop field, sidecar migration or second crop is added.
- **Preview.** The Carousel preview is the existing exact 1080-wide render,
  downscaled only for display. Review renders the Separate photo's finished
  frame at display resolution through the existing preview engine, using the
  planned crop, border and output shape; the plan's pixels are authoritative.
  No full-resolution preflight render is added.
- **No duplicate export logic.** The flow reuses `Job`, `Choices`,
  `batch::Options`, `export_preflight`, the batch journal, `batch_view`, the
  Carousel renderer, `SocialSession`, `ProjectStore` and the existing encoders.
  The flow adds state and presentation only.
- **Save Preview.** File > Save Preview remains a separate command. It saves
  the current view, is not one of the five steps and does not build a plan.
- **State.** The flow keeps the set, current step and choices for the session.
  Closing and reopening starts at Photos with the last set, not at a stale
  Review. Export another clears the set and project id, keeps output, choices
  and destination, and returns to Photos; the prior Carousel stays saved. A
  Carousel's durable state is the existing project file; no new persistence is
  added.
- **Accessibility.** The step indicator is a named list with the current step
  marked. Enter continues, Escape closes, and focus moves to the new step
  heading. Buttons have names that state their effect, not only icons.
- **Performance.** The Review preview is display-sized, not a second
  full-resolution export; no new render pipeline and no extra decode for the
  set. The Carousel preview keeps the current cache and one-at-a-time
  development. The flow changes layout, not film maths.

## Testing Decisions

A good test checks an externally observable contract: the step reached, the
set and order kept, the output choice, the plan's file names and sizes, the
validation reason, or the file written. It does not snapshot a widget tree,
assert private fields or pin a colour.

- **Flow model.** Test the step order and guards through `can_advance`: empty
  Photos cannot continue; one photo can; many keep order; Back and GoTo preserve
  the set; changing output preserves order, crops and choices; Review blocks a
  missing source and allows a warning.
- **One or many.** Test a one-photo Separate export, a many-photo Separate
  export, a one-Slide Carousel and a multi-Slide Carousel through the flow
  model and the existing export core.
- **Plan.** Test `plan()` for names, pixels, file type, order, caption,
  destination and Ready/Warning/Blocked states, using the existing naming
  functions rather than a second implementation.
- **Saved sets.** Test that a new project is created once when the flow leaves
  Output with Carousel selected, that switching output and back reuses it, that
  Saved sets… saves a draft and opens the chosen project, and that an old
  project round-trips unchanged.
- **Preview.** Test that Review's Separate preview uses the plan's crop, border
  and output shape at display size, and that it does not call a full-resolution
  export.
- **Entry.** Test Library selection order, the open photograph as a one-item
  set, no selection as the empty state, and closing back to the prior workspace.
- **Existing behaviour.** Keep the current Photos single and batch tests,
  Carousel renderer and one-crop tests, preflight, journal and export-byte
  results. The new shell must not change them.
- **Prior art.** Use the `negs-app` model and lifecycle tests, the export
  selection model tests, the social renderer/store tests and the existing
  preflight/journal tests. No new UI test harness.
- **Seam.** The highest seam is the flow model plus the existing export and
  Carousel cores. The GPUI view compiles; the owner checks the screen. No
  widget-level seam is added.
- **Gate.** `./bin/tpl check` proves the structural gate. CI runs the shared
  tests. A green build is not a screen pass.

## Out of Scope

- A redesign of Library, Develop or Retouch. The flow changes the Export shell
  and its entry from those workspaces.
- A new film engine, crop model, renderer, encoder, naming scheme, preflight
  rule or project schema.
- A new text editor, text renderer, video, animation or new layer type. Stored
  unsupported content keeps its current warning and refusal.
- Full Carousel project management: folders, duplicate, delete, asset library,
  relinking UI and layer clipboard. Existing data and project files remain.
- Mixed output in one run. A run is all Separate photos or one Carousel.
- Persisting the flow's current step across launches.
- A new background-export model, a new progress surface or a change to how an
  active run continues after the flow closes.
- Network, accounts, cloud share, MCP, AI control or a webview.
- Changes to the film maths or existing export bytes.

## Further Notes

The failure is structural, not a lack of controls. The old shell asks the
photographer to choose a mode before knowing the job, then asks for a project
before showing the editor, then shows every control at once. This spec makes the
job choice one step, makes the project optional, and shows one step at a time.

The old five-word strip was a guide that hid nothing. The new indicator is the
navigation: it names the five steps, marks the current one, and lets the
photographer return to an earlier one. The content below it changes.

This keeps the decisions that still hold: ADR-0002's one Photo crop, ADR-0003's
native Carousel renderer and project model, and ADR-0004's reuse of the photo
exporter jobs. It replaces ADR-0004's Photos/Carousel mode switch with the
Output step, recorded in ADR-0005.

This supersedes the mode-specific parts of the open export work:

- #121: the Photos/Carousel tabs and progress-as-surface requirement go. Its
  in-memory Carousel session and project store goals remain.
- #123: the progress panel remains, but step 5 renders the same journal in
  place; no new progress model.
- #132: the finished-frame export preview is absorbed into Review.
- #134: File > Carousel and New Carousel as mode entries go. Saved sets… and
  the Output step replace them.
- #139: the owner check steps that use Photos mode or the Carousel tab are
  replaced by the flow check at the end of this spec.

Those issues stay open until the owner or a maintainer re-scopes or closes them;
this spec does not edit them.

The owner verifies the screen. The agent does not drive, click or screenshot the
app. The owner runs one photograph through Separate photos and three
photographs through Carousel, then compares the files with Review.

Published as issue #140.
