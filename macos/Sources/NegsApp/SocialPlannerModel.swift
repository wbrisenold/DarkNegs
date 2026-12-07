import AppKit
import Observation
import SwiftUI
import UniformTypeIdentifiers

/// The Instagram planner's state. The plan is the document; thumbnails and
/// loaded images are derived and never saved.
@MainActor @Observable final class SocialPlannerModel {
    var plan: SocialPlan
    var selectedSlideID: UUID?
    var selectedTextID: UUID?
    var selectedCell = 0
    var previews: [UUID: CGImage] = [:]
    var status: String?
    var exporting = false
    var gridOrder = false
    /// Feed posts upload newest-first; a tiled grid needs the last tile first.
    var reverseForGrid = false

    private var images: [URL: CGImage] = [:]
    private var saveTask: Task<Void, Never>?

    static let fontNames = NSFontManager.shared.availableFontFamilies.sorted()

    init(initialPhotos: [URL] = []) {
        plan = SocialPlan.load()
        if plan.slides.isEmpty {
            plan.slides = [SocialSlide()]
        }
        selectedSlideID = plan.slides.first?.id
        if !initialPhotos.isEmpty {
            addPhotos(initialPhotos, collage: initialPhotos.count > 1)
        }
    }

    // MARK: Selection

    var selectedIndex: Int? {
        guard let selectedSlideID else { return nil }
        return plan.slides.firstIndex { $0.id == selectedSlideID }
    }

    var slide: SocialSlide? {
        get { selectedIndex.map { plan.slides[$0] } }
        set {
            guard let index = selectedIndex, let newValue else { return }
            plan.slides[index] = newValue
            scheduleSave()
        }
    }

    var selectedText: SocialTextLayer? {
        guard let selectedTextID else { return nil }
        return slide?.text.first { $0.id == selectedTextID }
    }

    func select(_ id: UUID) {
        selectedSlideID = id
        selectedTextID = nil
        selectedCell = 0
    }

    // MARK: Slides

    func addPhoto() {
        let panel = NSOpenPanel()
        panel.title = "Add Photos to the Plan"
        panel.prompt = "Add"
        panel.allowedContentTypes = [.image]
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = false
        guard panel.runModal() == .OK else { return }
        addPhotos(panel.urls, collage: panel.urls.count > 1)
    }

    func addPhotos(_ urls: [URL], collage: Bool) {
        guard !urls.isEmpty else { return }
        if collage, urls.count > 1 {
            var slide = SocialSlide(photos: urls.map { SocialPhoto(url: $0) })
            slide.templateID = SocialTemplate.choices(for: urls.count).first?.id ?? "1-full"
            plan.slides.append(slide)
            selectedSlideID = slide.id
        } else {
            var lastID: UUID?
            for url in urls {
                let slide = SocialSlide(photos: [SocialPhoto(url: url)])
                plan.slides.append(slide)
                lastID = slide.id
            }
            selectedSlideID = lastID
        }
        selectedTextID = nil
        scheduleSave()
    }

    func addPhotoToSlide() {
        guard let index = selectedIndex else { return }
        let panel = NSOpenPanel()
        panel.title = "Add Photos to Slide \(index + 1)"
        panel.prompt = "Add"
        panel.allowedContentTypes = [.image]
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = false
        guard panel.runModal() == .OK else { return }
        plan.slides[index].photos.append(contentsOf: panel.urls.map { SocialPhoto(url: $0) })
        if plan.slides[index].photos.count > plan.slides[index].template.cells.count,
           let template = SocialTemplate.choices(for: plan.slides[index].photos.count).first
        {
            plan.slides[index].templateID = template.id
        }
        scheduleSave()
    }

    func addSlide() {
        let slide = SocialSlide()
        plan.slides.append(slide)
        selectedSlideID = slide.id
        selectedTextID = nil
        scheduleSave()
    }

    func deleteSlide() {
        guard let index = selectedIndex, plan.slides.count > 1 else { return }
        plan.slides.remove(at: index)
        selectedSlideID = plan.slides[min(index, plan.slides.count - 1)].id
        selectedTextID = nil
        scheduleSave()
    }

    func moveSlide(by offset: Int) {
        guard let index = selectedIndex else { return }
        let destination = index + offset
        guard plan.slides.indices.contains(destination) else { return }
        plan.slides.swapAt(index, destination)
        scheduleSave()
    }

    func applyTemplate(_ id: String) {
        guard let index = selectedIndex else { return }
        plan.slides[index].templateID = id
        selectedCell = min(selectedCell, max(0, plan.slides[index].template.cells.count - 1))
        scheduleSave()
    }

    func removePhoto(_ id: UUID) {
        guard var slide else { return }
        slide.photos.removeAll { $0.id == id }
        self.slide = slide
        selectedCell = min(selectedCell, max(0, slide.photos.count - 1))
    }

    func resetCell() {
        guard var slide, slide.photos.indices.contains(selectedCell) else { return }
        slide.photos[selectedCell].panX = 0
        slide.photos[selectedCell].panY = 0
        slide.photos[selectedCell].zoom = 1
        self.slide = slide
    }

    // MARK: Text

    func addText() {
        guard var slide else { return }
        var layer = SocialTextLayer.new(size: plan.pixels)
        layer.fontName = SocialPlannerModel.fontNames.contains("Helvetica Neue") ? "Helvetica Neue" : "Helvetica"
        slide.text.append(layer)
        self.slide = slide
        selectedTextID = layer.id
    }

    func duplicateText() {
        guard var slide, let selectedText, let index = slide.text.firstIndex(where: { $0.id == selectedText.id }) else {
            return
        }
        var copy = selectedText
        copy.id = UUID()
        copy.y = min(0.95, copy.y + 0.06)
        slide.text.insert(copy, at: index + 1)
        self.slide = slide
        selectedTextID = copy.id
    }

    func deleteText() {
        guard var slide, let selectedTextID else { return }
        slide.text.removeAll { $0.id == selectedTextID }
        self.slide = slide
        self.selectedTextID = slide.text.last?.id
    }

    func centreText() {
        guard var slide, let selectedTextID,
              let index = slide.text.firstIndex(where: { $0.id == selectedTextID }) else { return }
        slide.text[index].x = 0.5
        slide.text[index].y = 0.5
        self.slide = slide
    }

    // MARK: Previews

    /// Loads the photographs once, then renders every slide at preview size.
    func refreshPreviews() async {
        var cache = images
        for url in Set(plan.slides.flatMap { $0.photos.map(\.url) }) where cache[url] == nil {
            if let image = await PhotoThumbnails.shared.image(for: PhotoFile(url: url), size: .large) {
                cache[url] = image
            }
        }
        images = cache
        guard !Task.isCancelled else { return }
        var rendered: [UUID: CGImage] = [:]
        for slide in plan.slides {
            if let drawn = SocialRenderer.render(plan: plan, slide: slide, images: cache, width: 900) {
                rendered[slide.id] = drawn.image
            }
        }
        previews = rendered
    }

    func preview(_ id: UUID?) -> CGImage? {
        guard let id else { return nil }
        return previews[id]
    }

    // MARK: Export

    func export() {
        let panel = NSOpenPanel()
        panel.title = "Export Carousel"
        panel.message = "Choose a folder for the numbered posts."
        panel.prompt = "Export"
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        guard panel.runModal() == .OK, let folder = panel.url else { return }
        Task { await export(to: folder) }
    }

    func export(to folder: URL) async {
        exporting = true
        status = "Rendering \(plan.slides.count) posts…"
        defer { exporting = false }
        do {
            var cache = images
            for url in Set(plan.slides.flatMap { $0.photos.map(\.url) }) {
                if let image = await PhotoThumbnails.shared.image(for: PhotoFile(url: url), size: .review) {
                    cache[url] = image
                }
            }
            let result = try SocialRenderer.export(plan: plan, to: folder,
                                                  reversed: reverseForGrid, images: cache)
            status = result.skipped == 0
                ? "Exported \(result.files.count) posts at \(Int(plan.pixels.width))×\(Int(plan.pixels.height))"
                : "Exported \(result.files.count) posts, skipped \(result.skipped)"
            NSWorkspace.shared.activateFileViewerSelecting(result.files)
        } catch {
            status = "Export failed: \(error.localizedDescription)"
        }
    }

    // MARK: Persistence

    func scheduleSave() {
        saveTask?.cancel()
        saveTask = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(400))
            guard !Task.isCancelled else { return }
            self?.plan.save()
        }
    }

    func saveNow() {
        saveTask?.cancel()
        plan.save()
    }
}
