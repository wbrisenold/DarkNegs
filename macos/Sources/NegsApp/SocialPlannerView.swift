import AppKit
import SwiftUI

struct SocialPlannerView: View {
    @Bindable var model: SocialPlannerModel

    var body: some View {
        HStack(spacing: 0) {
            slideRail
                .frame(width: 190)
            Divider().overlay(Theme.line)
            VStack(spacing: 0) {
                canvasHeader
                canvas
            }
            Divider().overlay(Theme.line)
            inspector
                .frame(width: 356)
        }
        .background(Theme.bg)
        .onChange(of: model.plan) { _, _ in model.scheduleSave() }
        .task(id: model.plan.renderKey) { await model.refreshPreviews() }
    }

    // MARK: Rail

    private var slideRail: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text("Carousel")
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(Theme.label)
                .padding(.horizontal, 12)
                .padding(.top, 14)
            Text("\(model.plan.posts.count) post\(model.plan.posts.count == 1 ? "" : "s") · \(model.plan.slides.count) slide\(model.plan.slides.count == 1 ? "" : "s")")
                .font(.system(size: 10))
                .foregroundStyle(Theme.dim)
                .padding(.horizontal, 12)
                .padding(.top, 2)

            ScrollView {
                VStack(spacing: 4) {
                    ForEach(Array(model.plan.posts.enumerated()), id: \.element.id) { postIndex, post in
                        HStack(spacing: 5) {
                            Text("POST \(postIndex + 1)")
                                .font(.system(size: 9, weight: .semibold, design: .monospaced))
                                .foregroundStyle(Theme.dim)
                            if post.slides.count > 1 {
                                Text("\(post.slides.count) slides")
                                    .font(.system(size: 9))
                                    .foregroundStyle(Theme.accent.opacity(0.8))
                            }
                            Spacer()
                        }
                        .padding(.horizontal, 5)
                        .padding(.top, postIndex == 0 ? 0 : 8)
                        ForEach(post.slides) { slide in
                            slideRow(number: (model.plan.slides.firstIndex { $0.id == slide.id } ?? 0) + 1,
                                     slide: slide)
                        }
                    }
                }
                .padding(8)
            }

            VStack(spacing: 6) {
                Button { model.addPhoto() } label: {
                    Label("Add Photos…", systemImage: "plus")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(PlanButtonStyle(prominent: true))

                Button { model.addCarousel() } label: {
                    Label("Add Carousel…", systemImage: "rectangle.stack.badge.plus")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(PlanButtonStyle())

                Button { model.addSlideToPost() } label: {
                    Label("Add to Post…", systemImage: "text.badge.plus")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(PlanButtonStyle())

                Button { model.addPhotoToSlide() } label: {
                    Label("Photos to Slide…", systemImage: "square.grid.2x2")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(PlanButtonStyle())

                HStack(spacing: 6) {
                    Button { model.moveSlide(by: -1) } label: { Image(systemName: "arrow.up") }
                        .help("Move earlier")
                    Button { model.moveSlide(by: 1) } label: { Image(systemName: "arrow.down") }
                        .help("Move later")
                    Button { model.addSlide() } label: { Image(systemName: "plus.square") }
                        .help("Blank slide")
                    Button { model.deleteSlide() } label: { Image(systemName: "trash") }
                        .help("Delete slide")
                }
                .buttonStyle(PlanButtonStyle())
                .disabled(model.selectedIndex == nil)
            }
            .padding(8)
        }
        .background(Theme.panel)
    }

    private func slideRow(number: Int, slide: SocialSlide) -> some View {
        Button { model.select(slide.id) } label: {
            HStack(spacing: 8) {
                ZStack {
                    RoundedRectangle(cornerRadius: 3).fill(Theme.film)
                    if let image = model.previews[slide.id] {
                        Image(decorative: image, scale: 1)
                            .resizable()
                            .scaledToFill()
                    }
                }
                .frame(width: 54, height: 68)
                .clipShape(RoundedRectangle(cornerRadius: 3))

                VStack(alignment: .leading, spacing: 2) {
                    Text(String(format: "%02d", number))
                        .font(.system(size: 11, weight: .semibold, design: .monospaced))
                        .foregroundStyle(slide.id == model.selectedSlideID ? Theme.accent : Theme.label)
                    Text(slide.template.name)
                        .font(.system(size: 10))
                        .foregroundStyle(Theme.dim)
                        .lineLimit(2)
                    if !slide.caption.isEmpty {
                        Text(slide.caption)
                            .font(.system(size: 9))
                            .foregroundStyle(Theme.dim.opacity(0.7))
                            .lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(5)
            .background(slide.id == model.selectedSlideID ? Theme.card : Color.clear)
            .clipShape(RoundedRectangle(cornerRadius: 5))
            .overlay(RoundedRectangle(cornerRadius: 5)
                .strokeBorder(slide.id == model.selectedSlideID ? Theme.cardLine : .clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    // MARK: Canvas

    private var canvasHeader: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 1) {
                Text("Instagram Planner")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(Theme.paper)
                Text("\(model.plan.aspect.short) · \(Int(model.plan.pixels.width))×\(Int(model.plan.pixels.height)) px · live preview")
                    .font(.system(size: 10))
                    .foregroundStyle(Theme.dim)
            }
            Spacer()
            if let status = model.status {
                Text(status)
                    .font(.system(size: 10))
                    .foregroundStyle(Theme.dim)
                    .lineLimit(1)
            }
            Button { model.export() } label: {
                Label(model.exporting ? "Exporting…" : "Export Carousel…", systemImage: "square.and.arrow.up")
            }
            .buttonStyle(PlanButtonStyle(prominent: true))
            .disabled(model.exporting || model.plan.slides.isEmpty)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
        .background(Theme.panel)
    }

    private var canvas: some View {
        GeometryReader { proxy in
            ZStack {
                Theme.film
                if let slide = model.slide, let image = model.previews[slide.id] {
                    Image(decorative: image, scale: 1)
                        .resizable()
                        .aspectRatio(contentMode: .fit)
                        .frame(maxWidth: proxy.size.width - 48, maxHeight: proxy.size.height - 48)
                        .shadow(color: .black.opacity(0.5), radius: 18, y: 8)
                } else if model.plan.slides.isEmpty {
                    VStack(spacing: 10) {
                        Image(systemName: "rectangle.stack.badge.plus")
                            .font(.system(size: 26, weight: .light))
                            .foregroundStyle(Theme.dim)
                        Text("Add photos or a carousel to start")
                            .font(.system(size: 12))
                            .foregroundStyle(Theme.label)
                        Button { model.addPhoto() } label: { Label("Add Photos…", systemImage: "plus") }
                            .buttonStyle(PlanButtonStyle(prominent: true))
                    }
                } else {
                    VStack(spacing: 8) {
                        ProgressView().controlSize(.small)
                        Text("Rendering…")
                            .font(.system(size: 11))
                            .foregroundStyle(Theme.dim)
                    }
                }
            }
        }
        .background(Theme.film)
    }

    // MARK: Inspector

    private var inspector: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 10) {
                postSection
                layoutSection
                cellSection
                textSection
                instagramSection
            }
            .padding(10)
        }
        .background(Theme.panel)
    }

    private var postSection: some View {
        PlanSection(title: "Post") {
            Picker("", selection: $model.plan.aspect) {
                ForEach(SocialAspect.allCases) { aspect in
                    Text(aspect.title).tag(aspect)
                }
            }
            .pickerStyle(.segmented)
            .labelsHidden()

            HStack {
                Text("Handle").font(.system(size: 11)).foregroundStyle(Theme.label)
                Spacer()
                TextField("yourstudio", text: $model.plan.handle)
                    .textFieldStyle(.plain)
                    .font(.system(size: 11))
                    .multilineTextAlignment(.trailing)
                    .frame(width: 150)
            }

            Text(model.selectedPost.map { $0.slides.count > 1 ? "Caption · one for all \($0.slides.count) slides" : "Caption" } ?? "Caption")
                .font(.system(size: 11)).foregroundStyle(Theme.label)
            TextEditor(text: Binding(get: { model.postCaption }, set: { model.setCaption($0) }))
                .font(.system(size: 11))
                .frame(height: 54)
                .scrollContentBackground(.hidden)
                .padding(4)
                .background(Theme.film)
                .clipShape(RoundedRectangle(cornerRadius: 4))

            HStack {
                Button { model.movePost(by: -1) } label: { Label("Earlier Post", systemImage: "arrow.up") }
                    .disabled(model.selectedPost.flatMap { post in
                        model.plan.posts.firstIndex { $0.id == post.id }
                    } == 0)
                Button { model.movePost(by: 1) } label: { Label("Later Post", systemImage: "arrow.down") }
                    .disabled(model.selectedPost.flatMap { post in
                        model.plan.posts.firstIndex { $0.id == post.id }
                    } == (model.plan.posts.count - 1))
            }
            .buttonStyle(PlanButtonStyle())

            if let index = model.selectedIndex, index > 0,
               let post = model.selectedPost, post.slides.first?.id == model.selectedSlideID,
               model.plan.slides[index - 1].postID != post.id
            {
                Button { model.joinPreviousPost() } label: { Label("Join Previous Post", systemImage: "link") }
                    .buttonStyle(PlanButtonStyle())
            }
            if (model.selectedPost?.slides.count ?? 0) > 1 {
                Button { model.splitFromPost() } label: { Label("Split Here", systemImage: "scissors") }
                    .buttonStyle(PlanButtonStyle())
            }
        }
    }

    private var layoutSection: some View {
        PlanSection(title: "Collage") {
            let count = model.slide?.photos.count ?? 0
            let current = model.slide?.templateID ?? ""
            let choices = templateChoices(count: count, current: current)
            HStack {
                Text("Layout").font(.system(size: 11)).foregroundStyle(Theme.label)
                Spacer()
                Picker("", selection: Binding(get: { current }, set: { model.applyTemplate($0) })) {
                    ForEach(choices) { template in
                        Text("\(template.name) · \(template.cells.count)").tag(template.id)
                    }
                }
                .labelsHidden()
                .frame(width: 170)
            }

            if count > (model.slide?.template.cells.count ?? count) {
                Text("\(count - (model.slide?.template.cells.count ?? count)) photo(s) don’t fit this layout.")
                    .font(.system(size: 10))
                    .foregroundStyle(Theme.warn)
            }

            HStack {
                Button { model.addPhotoToSlide() } label: { Label("Photos", systemImage: "photo.badge.plus") }
                Spacer()
                Text("\(count)")
                    .font(.system(size: 10, design: .monospaced))
                    .foregroundStyle(Theme.dim)
            }
            .buttonStyle(PlanButtonStyle())

            PlanSlider(title: "Gap", value: $model.plan.gap, range: 0 ... 0.08, step: 0.002)
            PlanSlider(title: "Padding", value: $model.plan.padding, range: 0 ... 0.12, step: 0.002)
            PlanSlider(title: "Corners", value: $model.plan.cornerRadius, range: 0 ... 0.08, step: 0.002)
            colorRow("Background", color: $model.plan.background)
        }
    }

    private var cellSection: some View {
        PlanSection(title: "Cell") {
            if let slide = model.slide, !slide.photos.isEmpty {
                let index = min(model.selectedCell, slide.photos.count - 1)
                let photo = slide.photos[index]
                HStack {
                    Text("Photo \(index + 1) of \(slide.photos.count)")
                        .font(.system(size: 11))
                        .foregroundStyle(Theme.label)
                    Spacer()
                    Picker("", selection: $model.selectedCell) {
                        ForEach(slide.photos.indices, id: \.self) { i in
                            Text("\(i + 1)").tag(i)
                        }
                    }
                    .labelsHidden()
                    .frame(width: 60)
                }
                Text(photo.url.lastPathComponent)
                    .font(.system(size: 10))
                    .foregroundStyle(Theme.dim)
                    .lineLimit(1)
                    .truncationMode(.middle)

                PlanSlider(title: "Zoom", value: cellBinding(\.zoom, fallback: 1), range: 1 ... 3, step: 0.01)
                PlanSlider(title: "Pan X", value: cellBinding(\.panX, fallback: 0), range: -1 ... 1, step: 0.01)
                PlanSlider(title: "Pan Y", value: cellBinding(\.panY, fallback: 0), range: -1 ... 1, step: 0.01)

                HStack {
                    Button("Reset Crop") { model.resetCell() }
                    Spacer()
                    Button(role: .destructive) { model.removePhoto(photo.id) } label: {
                        Label("Remove", systemImage: "trash")
                    }
                }
                .buttonStyle(PlanButtonStyle())
            } else {
                Text("Add photos to place them.")
                    .font(.system(size: 11))
                    .foregroundStyle(Theme.dim)
            }
        }
    }

    private var textSection: some View {
        PlanSection(title: "Text") {
            let layers = model.slide?.text ?? []
            if layers.isEmpty {
                Text("No text on this slide.")
                    .font(.system(size: 11))
                    .foregroundStyle(Theme.dim)
            }
            ForEach(layers) { layer in
                Button { model.selectedTextID = layer.id } label: {
                    HStack {
                        Image(systemName: "textformat")
                            .font(.system(size: 10))
                        Text(layer.text.isEmpty ? "Empty text" : layer.text)
                            .font(.system(size: 11))
                            .lineLimit(1)
                        Spacer()
                    }
                    .padding(.vertical, 3)
                    .padding(.horizontal, 5)
                    .background(layer.id == model.selectedTextID ? Theme.card : Color.clear)
                    .clipShape(RoundedRectangle(cornerRadius: 4))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }

            HStack {
                Button { model.addText() } label: { Label("Add Text", systemImage: "plus") }
                if model.selectedText != nil {
                    Button { model.duplicateText() } label: { Image(systemName: "plus.square.on.square") }
                    Button { model.deleteText() } label: { Image(systemName: "trash") }
                }
            }
            .buttonStyle(PlanButtonStyle())

            if let layer = model.selectedText {
                textControls(layer)
            }
        }
    }

    @ViewBuilder
    private func textControls(_ layer: SocialTextLayer) -> some View {
        TextEditor(text: textBinding(layer.id, \.text, fallback: ""))
            .font(.system(size: 12))
            .frame(height: 54)
            .scrollContentBackground(.hidden)
            .padding(4)
            .background(Theme.film)
            .clipShape(RoundedRectangle(cornerRadius: 4))

        Picker("", selection: textBinding(layer.id, \.fontName, fallback: "Helvetica Neue")) {
            ForEach(fontChoices(current: layer.fontName), id: \.self) { name in
                Text(name).tag(name)
            }
        }
        .labelsHidden()

        PlanSlider(title: "Size", value: textBinding(layer.id, \.size, fallback: 0.075),
                   range: 0.02 ... 0.3, step: 0.002)

        HStack(spacing: 6) {
            styleToggle("B", active: layer.bold) { setText(layer.id, \.bold, !layer.bold) }
            styleToggle("I", active: layer.italic) { setText(layer.id, \.italic, !layer.italic) }
            styleToggle("U", active: layer.underline) { setText(layer.id, \.underline, !layer.underline) }
            Spacer()
            Picker("", selection: textBinding(layer.id, \.align, fallback: .center)) {
                ForEach(SocialTextLayer.Align.allCases) { align in
                    Image(systemName: align == .left ? "text.alignleft" : align == .center ? "text.aligncenter" : "text.alignright")
                        .tag(align)
                }
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .frame(width: 100)
        }

        Picker("", selection: textBinding(layer.id, \.fill, fallback: .solid)) {
            ForEach(SocialTextLayer.Fill.allCases) { fill in
                Text(fill.title).tag(fill)
            }
        }
        .pickerStyle(.segmented)
        .labelsHidden()

        if layer.fill == .gradient {
            colorRow("From", color: textColorBinding(layer.id, \.gradientStart))
            colorRow("To", color: textColorBinding(layer.id, \.gradientEnd))
            PlanSlider(title: "Angle", value: textBinding(layer.id, \.gradientAngle, fallback: 90),
                       range: 0 ... 360, step: 1)
        } else {
            colorRow("Colour", color: textColorBinding(layer.id, \.color))
        }
        PlanSlider(title: "Opacity", value: textBinding(layer.id, \.opacity, fallback: 1), range: 0 ... 1, step: 0.01)

        Toggle("Glow", isOn: textBinding(layer.id, \.glow, fallback: false))
            .font(.system(size: 11)).foregroundStyle(Theme.label).toggleStyle(.checkbox)
        if layer.glow {
            colorRow("Glow", color: textColorBinding(layer.id, \.glowColor))
            PlanSlider(title: "Radius", value: textBinding(layer.id, \.glowRadius, fallback: 0.02),
                       range: 0.002 ... 0.08, step: 0.001)
        }

        Toggle("Outline", isOn: textBinding(layer.id, \.stroke, fallback: false))
            .font(.system(size: 11)).foregroundStyle(Theme.label).toggleStyle(.checkbox)
        if layer.stroke {
            colorRow("Outline", color: textColorBinding(layer.id, \.strokeColor))
            PlanSlider(title: "Width", value: textBinding(layer.id, \.strokeWidth, fallback: 0.004),
                       range: 0.001 ... 0.016, step: 0.001)
        }

        Toggle("Shadow", isOn: textBinding(layer.id, \.shadow, fallback: true))
            .font(.system(size: 11)).foregroundStyle(Theme.label).toggleStyle(.checkbox)
        if layer.shadow {
            colorRow("Shadow", color: textColorBinding(layer.id, \.shadowColor))
            PlanSlider(title: "Opacity", value: textBinding(layer.id, \.shadowOpacity, fallback: 0.55),
                       range: 0 ... 1, step: 0.01)
            PlanSlider(title: "Offset X", value: textBinding(layer.id, \.shadowX, fallback: 0.004),
                       range: -0.03 ... 0.03, step: 0.001)
            PlanSlider(title: "Offset Y", value: textBinding(layer.id, \.shadowY, fallback: 0.006),
                       range: -0.03 ... 0.03, step: 0.001)
            PlanSlider(title: "Blur", value: textBinding(layer.id, \.shadowBlur, fallback: 0.012),
                       range: 0 ... 0.06, step: 0.001)
        }

        Toggle("Background", isOn: textBinding(layer.id, \.background, fallback: false))
            .font(.system(size: 11)).foregroundStyle(Theme.label).toggleStyle(.checkbox)
        if layer.background {
            colorRow("Box", color: textColorBinding(layer.id, \.backgroundColor))
            PlanSlider(title: "Opacity", value: textBinding(layer.id, \.backgroundOpacity, fallback: 0.5),
                       range: 0 ... 1, step: 0.01)
        }

        PlanSlider(title: "X", value: textBinding(layer.id, \.x, fallback: 0.5), range: 0 ... 1, step: 0.005)
        PlanSlider(title: "Y", value: textBinding(layer.id, \.y, fallback: 0.5), range: 0 ... 1, step: 0.005)
        PlanSlider(title: "Rotation", value: textBinding(layer.id, \.rotation, fallback: 0),
                   range: -45 ... 45, step: 0.5)
        Button { model.centreText() } label: { Label("Centre", systemImage: "scope") }
            .buttonStyle(PlanButtonStyle())
    }

    private var instagramSection: some View {
        PlanSection(title: "On Instagram") {
            let post = model.selectedPost
            let position = post?.slides.firstIndex { $0.id == model.selectedSlideID } ?? 0
            InstagramFeedPreview(image: model.preview(model.selectedSlideID),
                                 handle: model.plan.handle,
                                 caption: post?.caption ?? "",
                                 aspect: model.plan.aspect,
                                 carouselIndex: position,
                                 carouselCount: post?.slides.count ?? 1)
            Text("Profile grid · one cover per post, newest first")
                .font(.system(size: 10, weight: .medium))
                .foregroundStyle(Theme.dim)
                .padding(.top, 2)
            InstagramGridPreview(images: model.plan.posts.compactMap { post in
                post.cover.map { (id: $0.id, image: model.previews[$0.id]) }
            }, selected: post?.cover?.id) { model.select($0) }
        }
    }

    // MARK: Helpers

    private func templateChoices(count: Int, current: String) -> [SocialTemplate] {
        var choices = SocialTemplate.choices(for: max(1, count))
        if !choices.contains(where: { $0.id == current }),
           let template = SocialTemplate.named(current)
        {
            choices.insert(template, at: 0)
        }
        return choices
    }

    private func fontChoices(current: String) -> [String] {
        let curated = ["Helvetica Neue", "Helvetica", "Avenir Next", "Avenir", "Futura", "Didot",
                       "Baskerville", "Georgia", "Times New Roman", "Palatino", "Optima",
                       "Gill Sans", "Hoefler Text", "Bodoni 72", "Iowan Old Style", "Rockwell",
                       "Copperplate", "American Typewriter", "Courier New", "Menlo", "Impact",
                       "Trebuchet MS", "Verdana", "Chalkboard", "Marker Felt", "Snell Roundhand"]
            .filter { SocialPlannerModel.fontNames.contains($0) }
        return curated.contains(current) ? curated : [current] + curated
    }

    private func colorRow(_ title: String, color: Binding<SocialColor>) -> some View {
        HStack {
            Text(title).font(.system(size: 11)).foregroundStyle(Theme.label)
            Spacer()
            ColorPicker("", selection: Binding(get: { Color(nsColor: color.wrappedValue.nsColor) }, set: {
                color.wrappedValue = SocialColor(NSColor($0))
            }), supportsOpacity: false)
            .labelsHidden()
        }
    }

    private func styleToggle(_ title: String, active: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title)
                .font(.system(size: 11, weight: active ? .bold : .regular))
                .frame(width: 24, height: 20)
                .background(active ? Theme.accent.opacity(0.25) : Theme.card)
                .foregroundStyle(active ? Theme.accent : Theme.label)
                .clipShape(RoundedRectangle(cornerRadius: 4))
        }
        .buttonStyle(.plain)
    }

    private func slideBinding<T>(_ keyPath: WritableKeyPath<SocialSlide, T>, fallback: T) -> Binding<T> {
        Binding(get: { model.slide?[keyPath: keyPath] ?? fallback }, set: { value in
            guard var slide = model.slide else { return }
            slide[keyPath: keyPath] = value
            model.slide = slide
        })
    }

    private func cellBinding(_ keyPath: WritableKeyPath<SocialPhoto, Double>, fallback: Double) -> Binding<Double> {
        Binding(get: {
            guard let slide = model.slide, slide.photos.indices.contains(model.selectedCell) else { return fallback }
            return slide.photos[model.selectedCell][keyPath: keyPath]
        }, set: { value in
            guard var slide = model.slide, slide.photos.indices.contains(model.selectedCell) else { return }
            slide.photos[model.selectedCell][keyPath: keyPath] = value
            model.slide = slide
        })
    }

    private func textBinding<T>(_ id: UUID, _ keyPath: WritableKeyPath<SocialTextLayer, T>, fallback: T) -> Binding<T> {
        Binding(get: {
            model.slide?.text.first { $0.id == id }?[keyPath: keyPath] ?? fallback
        }, set: { value in
            guard var slide = model.slide, let index = slide.text.firstIndex(where: { $0.id == id }) else { return }
            slide.text[index][keyPath: keyPath] = value
            model.slide = slide
        })
    }

    private func setText<T>(_ id: UUID, _ keyPath: WritableKeyPath<SocialTextLayer, T>, _ value: T) {
        guard var slide = model.slide, let index = slide.text.firstIndex(where: { $0.id == id }) else { return }
        slide.text[index][keyPath: keyPath] = value
        model.slide = slide
    }

    private func textColorBinding(_ id: UUID,
                                  _ keyPath: WritableKeyPath<SocialTextLayer, SocialColor>) -> Binding<SocialColor>
    {
        Binding(get: {
            model.slide?.text.first { $0.id == id }?[keyPath: keyPath] ?? .white
        }, set: { value in
            guard var slide = model.slide, let index = slide.text.firstIndex(where: { $0.id == id }) else { return }
            slide.text[index][keyPath: keyPath] = value
            model.slide = slide
        })
    }
}

private extension SocialPlan {
    /// Everything that changes the pixels. Captions and the handle save and
    /// preview in Instagram's card without a full re-render.
    var renderKey: String {
        var copy = self
        copy.handle = ""
        for index in copy.slides.indices { copy.slides[index].caption = "" }
        let data = (try? JSONEncoder().encode(copy)) ?? Data()
        return "\(data.count)-\(data.hashValue)"
    }
}

private struct PlanSection<Content: View>: View {
    let title: String
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title.uppercased())
                .font(.system(size: 9, weight: .semibold))
                .tracking(0.6)
                .foregroundStyle(Theme.dim)
            content
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(10)
        .background(Theme.card)
        .clipShape(RoundedRectangle(cornerRadius: 6))
        .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(Theme.cardLine.opacity(0.6)))
    }
}

private struct PlanSlider: View {
    let title: String
    @Binding var value: Double
    let range: ClosedRange<Double>
    let step: Double

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(title).font(.system(size: 10)).foregroundStyle(Theme.label)
                Spacer()
                Text(String(format: step < 0.01 ? "%.3f" : "%.2f", value))
                    .font(.system(size: 9, design: .monospaced))
                    .foregroundStyle(Theme.dim)
            }
            Slider(value: $value, in: range, step: step)
                .controlSize(.mini)
        }
    }
}

private struct PlanButtonStyle: ButtonStyle {
    var prominent = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 11, weight: prominent ? .medium : .regular))
            .padding(.horizontal, 7)
            .padding(.vertical, 5)
            .frame(minHeight: 22)
            .background(prominent ? Theme.accent.opacity(configuration.isPressed ? 0.7 : 1) : Theme.card)
            .foregroundStyle(prominent ? Theme.onAccent : Theme.label)
            .clipShape(RoundedRectangle(cornerRadius: 5))
            .overlay(RoundedRectangle(cornerRadius: 5)
                .strokeBorder(prominent ? .clear : Theme.cardLine, lineWidth: 1))
            .opacity(configuration.isPressed ? 0.8 : 1)
    }
}
