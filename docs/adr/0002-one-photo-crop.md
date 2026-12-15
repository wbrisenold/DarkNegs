# One crop for the editor and the export

A photograph had two possible crops: the saved edit crop and a separate social crop in the export. The owner wants one crop location, and the export must use the same crop as the editor. A photograph therefore stores one crop rectangle and one straighten angle in its `.negs` sidecar. The export places that crop in the **Slide format** and never crops again. If the crop shape and the slide shape differ, the whole crop is fitted inside the frame and the slide background fills the rest. A **Crop for this slide** action opens the same crop tool with the slide format selected.

## Consequences

- The crop panel gains the named slide formats. They are stored as a Custom ratio, so existing sidecars still load.
- "Crop for this slide" changes the photograph's saved crop in Develop and in every other export. The confirmation says so.
- A full-bleed slide needs a crop with the same shape as its format. The preview shows the background when it does not. The default background is white and the slide can change it.
- Carouselbot pans and zooms the base photo inside the slide. This app does not: that would be a second crop.
- Image layers keep their own frame because they are assets placed on the slide, not the developed photograph.
