import AppKit
import ImageIO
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

    private var images: [URL: CGImage] = [:]
    private var saveTask: Task<Void, Never>?
    private var terminationObserver: NSObjectProtocol?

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
        terminationObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.willTerminateNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.saveNow() }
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

    var selectedPost: SocialPost? { plan.post(containing: selectedSlideID) }

    var postCaption: String { selectedPost?.caption ?? "" }

    /// One caption per post: writing it writes every slide in the carousel.
    func setCaption(_ text: String) {
        guard let postID = slide?.postID else { return }
        for index in plan.slides.indices where plan.slides[index].postID == postID {
            plan.slides[index].caption = text
        }
        scheduleSave()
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
        removeBlankPlaceholder()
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

    /// Adds each chosen photo as a slide of one carousel post.
    func addCarousel() {
        addSlidesToPost(newPost: true)
    }

    /// Appends slides to the selected post, so a carousel can grow later.
    func addSlideToPost() {
        addSlidesToPost(newPost: false)
    }

    private func addSlidesToPost(newPost: Bool) {
        let panel = NSOpenPanel()
        panel.title = newPost ? "Add Carousel Photos" : "Add Slides to Post"
        panel.prompt = "Add"
        panel.allowedContentTypes = [.image]
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = false
        guard panel.runModal() == .OK, !panel.urls.isEmpty else { return }
        let postID = newPost ? UUID() : selectedPost?.id ?? UUID()
        let insertion = plan.slides.indices.filter { plan.slides[$0].postID == postID }.last.map { $0 + 1 }
        var at = insertion ?? plan.slides.count
        removeBlankPlaceholder()
        if plan.slides.isEmpty { at = 0 }
        var lastID: UUID?
        for url in panel.urls {
            var slide = SocialSlide(photos: [SocialPhoto(url: url)])
            slide.postID = postID
            plan.slides.insert(slide, at: min(at, plan.slides.count))
            at += 1
            lastID = slide.id
        }
        selectedSlideID = lastID
        selectedTextID = nil
        scheduleSave()
    }

    /// Combines the selected post with the one before it into one carousel.
    func joinPreviousPost() {
        guard let index = selectedIndex, index > 0,
              let selectedPost,
              let target = plan.posts.first(where: { $0.slides.contains { $0.id == plan.slides[index - 1].id } })
        else { return }
        let caption = target.caption
        for i in plan.slides.indices where plan.slides[i].postID == selectedPost.id {
            plan.slides[i].postID = target.id
            plan.slides[i].caption = caption
        }
        scheduleSave()
    }

    /// Splits the selected slide and the rest of its post into a new post.
    func splitFromPost() {
        guard let index = selectedIndex else { return }
        let oldID = plan.slides[index].postID
        let newID = UUID()
        let caption = plan.slides[index].caption
        for i in index ..< plan.slides.count where plan.slides[i].postID == oldID {
            plan.slides[i].postID = newID
            plan.slides[i].caption = caption
        }
        scheduleSave()
    }

    func movePost(by offset: Int) {
        guard let selectedPost else { return }
        var posts = plan.posts
        guard let index = posts.firstIndex(where: { $0.id == selectedPost.id }) else { return }
        let destination = index + offset
        guard posts.indices.contains(destination) else { return }
        posts.swapAt(index, destination)
        plan.slides = posts.flatMap(\.slides)
        scheduleSave()
    }

    /// A new plan starts with one empty slide so the inspector has a target;
    /// adding real work replaces it instead of exporting a blank first post.
    private func removeBlankPlaceholder() {
        guard plan.slides.count == 1, let only = plan.slides.first,
              only.photos.isEmpty, only.text.isEmpty, only.caption.isEmpty else { return }
        plan.slides.removeAll()
        selectedSlideID = nil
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
        removeBlankPlaceholder()
        let slide = SocialSlide()
        plan.slides.append(slide)
        selectedSlideID = slide.id
        selectedTextID = nil
        scheduleSave()
    }

    func deleteSlide() {
        guard let index = selectedIndex else { return }
        let slide = plan.slides[index]
        let members = plan.slides.indices.filter { plan.slides[$0].postID == slide.postID }
        let wasCover = members.first == index
        let caption = slide.caption
        plan.slides.remove(at: index)
        // The post's caption lives on its cover; deleting the cover hands it
        // to the next slide instead of blanking the post.
        if wasCover, let next = members.first(where: { $0 != index }) {
            let adjusted = next > index ? next - 1 : next
            if plan.slides.indices.contains(adjusted) { plan.slides[adjusted].caption = caption }
        }
        selectedSlideID = plan.slides.isEmpty ? nil : plan.slides[min(index, plan.slides.count - 1)].id
        selectedTextID = nil
        scheduleSave()
    }

    /// Reorders within the slide's own post; a carousel never jumps posts.
    func moveSlide(by offset: Int) {
        guard let index = selectedIndex else { return }
        let postID = plan.slides[index].postID
        let members = plan.slides.indices.filter { plan.slides[$0].postID == postID }
        guard let position = members.firstIndex(of: index) else { return }
        let destination = position + offset
        guard members.indices.contains(destination) else { return }
        plan.slides.swapAt(index, members[destination])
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
        status = "Rendering \(plan.slides.count) slides…"
        defer { exporting = false }
        do {
            var cache = images
            for url in Set(plan.slides.flatMap { $0.photos.map(\.url) }) {
                if let full = await Self.fullImage(url) {
                    cache[url] = full
                } else if let preview = await PhotoThumbnails.shared.image(for: PhotoFile(url: url), size: .review) {
                    cache[url] = preview
                }
            }
            let result = try SocialRenderer.export(plan: plan, to: folder, images: cache)
            var message = result.skipped == 0
                ? "Exported \(result.files.count) slides at \(Int(plan.pixels.width))×\(Int(plan.pixels.height))"
                : "Exported \(result.files.count) slides, skipped \(result.skipped)"
            if result.missing > 0 { message += "; \(result.missing) photos could not load" }
            status = message
            NSWorkspace.shared.activateFileViewerSelecting(result.files)
        } catch {
            status = "Export failed: \(error.localizedDescription)"
        }
    }

    /// Export needs more than the 1536 px review cache for a 1920 px story.
    private nonisolated static func fullImage(_ url: URL) async -> CGImage? {
        await Task.detached(priority: .userInitiated) {
            guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { return nil }
            let options: [CFString: Any] = [
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceThumbnailMaxPixelSize: 2400,
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceShouldCacheImmediately: true,
            ]
            return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
        }.value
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
