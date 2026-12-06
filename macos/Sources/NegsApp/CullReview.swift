import AppKit
import SwiftUI

// OpenPhotoCull's review, feature for feature: the same chips, badges,
// duplicate grouping, scene dividers, comparison, bulk marks, thresholds and
// keyboard. SwiftUI replaces React; the catalog and flags replace its store.

private enum CullMark {
    case keep, delete, unmark

    var flag: LibraryFlag {
        switch self {
        case .keep: .picked
        case .delete: .rejected
        case .unmark: .none
        }
    }
}

private enum CullSort: String, CaseIterable, Identifiable {
    case date, name, blurScore, exposure
    var id: String { rawValue }
    var title: String {
        switch self {
        case .date: "Sort: Date"
        case .name: "Sort: Name"
        case .blurScore: "Sort: Blur Score"
        case .exposure: "Sort: Exposure"
        }
    }
}

struct CullReview: View {
    let library: PhotoLibrary
    let model: EditorModel
    let scope: Set<URL>
    let engine: EngineClient

    @Environment(\.dismiss) private var dismiss
    @State private var settings = CullSettings.load()
    @State private var selectedURL: URL?
    @State private var selection = Set<URL>()
    @State private var showBlurry = false
    @State private var showExposure = false
    @State private var showClosedEyes = false
    @State private var showBackFocus = false
    @State private var showDuplicates = false
    @State private var personFilter: String?
    @State private var sort = CullSort.date
    @State private var showingSettings = false
    @State private var comparing = false
    @State private var confirmingDelete = false
    @State private var pipeline: CullPipeline?
    @State private var analyzing = false
    @State private var regrouping = false
    @FocusState private var keyboardFocused: Bool
    @State private var keyMonitor: Any?
    @State private var regroupTask: Task<Void, Never>?
    @State private var regroupGeneration = 0

    private var photos: [LibraryPhoto] {
        library.photos.filter { scope.contains($0.file.url) && !$0.missing }
    }

    private var selectedPhoto: LibraryPhoto? {
        guard let selectedURL else { return nil }
        return photos.first { $0.file.url == selectedURL }
    }

    private var filtered: [LibraryPhoto] {
        var list = photos
        if showBlurry {
            list = list.filter { cullIsBlurry($0.analysis?.blur, $0.analysis?.subjectFocus, settings) }
        }
        if showExposure {
            list = list.filter { cullHasExposureIssue($0.analysis?.exposure, settings) }
        }
        if showClosedEyes {
            list = list.filter { $0.analysis?.closedEyes?.hasClosedEyes == true }
        }
        if showBackFocus {
            list = list.filter { $0.analysis?.subjectFocus?.verdict == "BackFocus" }
        }
        if let personFilter {
            list = list.filter { photo in
                photo.analysis?.faces?.contains { $0.personID == personFilter } == true
            }
        }
        if showDuplicates {
            list = list.filter { $0.analysis?.duplicateGroupID != nil }
        }
        list = sorted(list)
        return groupedDuplicates(list)
    }

    /// Duplicate members sit where their group's first member sorted, exactly
    /// as `filteredImages` re-anchors them upstream.
    private func groupedDuplicates(_ list: [LibraryPhoto]) -> [LibraryPhoto] {
        var firstIndex: [String: Int] = [:]
        for (index, photo) in list.enumerated() {
            if let group = photo.analysis?.duplicateGroupID, firstIndex[group] == nil {
                firstIndex[group] = index
            }
        }
        guard !firstIndex.isEmpty else { return list }
        let indexed = list.enumerated().map { (photo: $0.element, index: $0.offset) }
        return indexed.sorted { a, b in
            let groupA = a.photo.analysis?.duplicateGroupID
            let groupB = b.photo.analysis?.duplicateGroupID
            let anchorA = groupA.flatMap { firstIndex[$0] } ?? a.index
            let anchorB = groupB.flatMap { firstIndex[$0] } ?? b.index
            if anchorA != anchorB { return anchorA < anchorB }
            if groupA != nil, groupB == nil { return true }
            if groupA == nil, groupB != nil { return false }
            return a.index < b.index
        }.map(\.photo)
    }

    private func sorted(_ list: [LibraryPhoto]) -> [LibraryPhoto] {
        let indexed = list.enumerated().map { (photo: $0.element, index: $0.offset) }
        return indexed.sorted { a, b in
            let result: ComparisonResult
            switch sort {
            case .date:
                let av = a.photo.file.modified ?? .distantPast
                let bv = b.photo.file.modified ?? .distantPast
                result = av == bv ? .orderedSame : (av > bv ? .orderedAscending : .orderedDescending)
            case .name:
                result = a.photo.file.name.localizedCompare(b.photo.file.name)
            case .blurScore:
                let av = a.photo.analysis?.blur?.laplacianVariance ?? .infinity
                let bv = b.photo.analysis?.blur?.laplacianVariance ?? .infinity
                result = av == bv ? .orderedSame : (av < bv ? .orderedAscending : .orderedDescending)
            case .exposure:
                let av = abs((a.photo.analysis?.exposure?.meanLuminance ?? 0.5) - 0.5)
                let bv = abs((b.photo.analysis?.exposure?.meanLuminance ?? 0.5) - 0.5)
                result = av == bv ? .orderedSame : (av < bv ? .orderedAscending : .orderedDescending)
            }
            return result == .orderedSame ? a.index < b.index : result == .orderedAscending
        }.map(\.photo)
    }

    private var counts: CullCounts {
        var value = CullCounts()
        var scenes = Set<String>()
        for photo in photos {
            let analysis = photo.analysis
            if cullIsBlurry(analysis?.blur, analysis?.subjectFocus, settings) { value.blurry += 1 }
            if cullHasExposureIssue(analysis?.exposure, settings) { value.exposure += 1 }
            if analysis?.duplicateGroupID != nil { value.duplicates += 1 }
            if analysis?.closedEyes?.hasClosedEyes == true { value.closedEyes += 1 }
            if analysis?.subjectFocus?.verdict == "BackFocus" { value.backFocus += 1 }
            if let scene = analysis?.sceneGroupID { scenes.insert(scene) }
            if photo.flag == .picked { value.keep += 1 }
            if photo.flag == .rejected { value.delete += 1 }
        }
        value.scenes = scenes.count
        return value
    }

    /// Every person gets their best face thumbnail and their photograph
    /// count; upstream sorts the strip by count, highest first.
    private var persons: [(id: String, thumbnail: String?, count: Int)] {
        var facesByPerson: [String: (thumbnail: String?, photos: Set<URL>)] = [:]
        for photo in photos {
            for face in photo.analysis?.faces ?? [] {
                guard let person = face.personID else { continue }
                var entry = facesByPerson[person] ?? (nil, [])
                if entry.thumbnail == nil { entry.thumbnail = face.faceThumbnailPath }
                entry.photos.insert(photo.file.url)
                facesByPerson[person] = entry
            }
        }
        return facesByPerson.map { ($0.key, $0.value.thumbnail, $0.value.photos.count) }
            .sorted { $0.count == $1.count ? $0.id < $1.id : $0.count > $1.count }
    }

    var body: some View {
        content
            .background(Theme.bg)
            .preferredColorScheme(Theme.colorScheme)
            .frame(minWidth: 1100, minHeight: 720)
            .overlay { if analyzing { analysisOverlay } }
            .sheet(isPresented: $showingSettings, onDismiss: { keyboardFocused = true }) {
                CullSettingsSheet(settings: $settings, photos: photos, regrouping: regrouping)
                    .preferredColorScheme(Theme.colorScheme)
            }
            .alert("Delete \(markedForDeletion.count) marked files?", isPresented: $confirmingDelete) {
                Button("Delete", role: .destructive) { deleteMarked() }
                Button("Cancel", role: .cancel) { keyboardFocused = true }
            } message: {
                Text("They go to the Trash with their .negs sidecars. Undo in Edit puts them back.")
            }
            .focusable()
            .focused($keyboardFocused)
            .onKeyPress { press in keyboard(press) }
            .onAppear {
                keyboardFocused = true
                installKeyMonitor()
            }
            .onDisappear {
                removeKeyMonitor()
                regroupGeneration += 1
                regroupTask?.cancel()
            }
            .onChange(of: settings) { _, value in
                value.save()
                keyboardFocused = true
            }
            .onChange(of: selectedURL) { _, _ in keyboardFocused = true }
            .onChange(of: selectedPhoto?.file.url) { _, url in
                // A filter or regroup can remove the comparison's photograph.
                if comparing, url == nil { comparing = false }
            }
            .onChange(of: settings.duplicateThreshold) { _, _ in scheduleRegroup() }
            .onChange(of: settings.sceneWindowSecs) { _, _ in scheduleRegroup() }
            .onChange(of: selectedPhoto?.analysis?.duplicateGroupID) { _, group in
                // Re-grouping can dissolve the comparison's group; leave it
                // instead of comparing a photograph with itself.
                if group == nil { comparing = false }
            }
            .task {
                if pipeline == nil {
                    pipeline = CullPipeline(library: library, engine: engine, scope: scope,
                                            settings: { settings })
                }
                // Opening the review is this app's "folder scanned": analyze once.
                if photos.contains(where: { $0.analysis == nil }) {
                    await analyze()
                } else if let pipeline, photos.contains(where: { $0.analysis != nil }) {
                    // Groups are persisted with the catalog; refresh them for
                    // the settings currently in force without re-decoding.
                    await pipeline.regroup(settings: settings)
                }
            }
    }

    private var content: some View {
        VStack(spacing: 0) {
            filterBar
            if !persons.isEmpty { personStrip }
            if comparing, let selected = selectedPhoto {
                CullComparisonView(
                    members: duplicateMembers(of: selected),
                    settings: settings,
                    onMark: mark,
                    onPickBest: pickBest,
                    onClose: {
                        comparing = false
                        keyboardFocused = true
                    }
                )
            } else {
                HStack(spacing: 0) {
                    grid
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                    if let selected = selectedPhoto {
                        Divider()
                        CullDetailPanel(
                            photo: selected,
                            members: duplicateMembers(of: selected),
                            settings: settings,
                            onMark: { mark($0, [selected.file.url]) },
                            onCompare: { comparing = true; keyboardFocused = true }
                        )
                        .frame(width: 420)
                    }
                }
            }
            if !comparing { bulkBar }
        }
    }

    // MARK: Chrome

    private var filterBar: some View {
        HStack(spacing: 8) {
            Text("\(filtered.count) of \(photos.count) photos")
                .font(Theme.ui(11)).foregroundStyle(Theme.dim)
            Text("\(counts.keep) keep").font(Theme.ui(11, weight: .medium)).foregroundStyle(.green)
            Text("\(counts.delete) delete").font(Theme.ui(11, weight: .medium)).foregroundStyle(Theme.warn)
            if counts.scenes > 0 {
                Text("\(counts.scenes) scenes").font(Theme.ui(11)).foregroundStyle(Theme.dim)
            }
            if let error = library.cullError {
                Text(error).font(Theme.ui(10)).foregroundStyle(Theme.warn).lineLimit(1)
            }
            Rectangle().fill(Theme.line).frame(width: 1, height: 20).padding(.horizontal, 4)
            chip("Blurry (\(counts.blurry))", active: showBlurry) { showBlurry.toggle() }
            chip("Exposure (\(counts.exposure))", active: showExposure) { showExposure.toggle() }
            if counts.closedEyes > 0 {
                chip("Closed Eyes (\(counts.closedEyes))", active: showClosedEyes) { showClosedEyes.toggle() }
            }
            if counts.backFocus > 0 {
                chip("Back-focused (\(counts.backFocus))", active: showBackFocus) { showBackFocus.toggle() }
            }
            chip("Duplicates (\(counts.duplicates))", active: showDuplicates) { showDuplicates.toggle() }
            Spacer(minLength: 8)
            Button(analyzing ? "Analyzing \(library.cullProgress)/\(library.cullTotal)" : "Analyze") {
                Task { await analyze() }
            }
            .buttonStyle(StudioActionButtonStyle(kind: .primary))
            .disabled(analyzing)
            Button("Settings") { showingSettings = true }
                .buttonStyle(StudioActionButtonStyle(kind: .secondary))
            Menu {
                ForEach(CullSort.allCases) { option in
                    Button {
                        sort = option
                        keyboardFocused = true
                    } label: {
                        if sort == option { Label(option.title, systemImage: "checkmark") } else { Text(option.title) }
                    }
                }
            } label: {
                Label(sort.title, systemImage: "arrow.up.arrow.down")
            }
            .menuStyle(.borderlessButton).fixedSize().controlSize(.small)
            Button("Done") { dismiss() }
                .buttonStyle(StudioActionButtonStyle(kind: .secondary))
                .disabled(analyzing)
        }
        .padding(.horizontal, 14).padding(.vertical, 8)
        .background(Theme.panel)
        .overlay(alignment: .bottom) { Rectangle().fill(Theme.line).frame(height: 1) }
    }

    private func chip(_ title: String, active: Bool, action: @escaping () -> Void) -> some View {
        Button {
            action()
            keyboardFocused = true
        } label: {
            Text(title).font(Theme.ui(11, weight: .medium))
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 10).padding(.vertical, 4)
        .foregroundStyle(active ? Theme.paper : Theme.label)
        .background(active ? Theme.select.opacity(0.18) : Color.clear,
                    in: RoundedRectangle(cornerRadius: 5, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 5, style: .continuous)
            .stroke(active ? Theme.select : Theme.line, lineWidth: 1))
    }

    private var personStrip: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                Text("People:").font(Theme.text(9, weight: 700)).tracking(0.8).foregroundStyle(Theme.dim)
                if personFilter != nil {
                    Button("Show All") { personFilter = nil; keyboardFocused = true }
                        .buttonStyle(StudioActionButtonStyle(kind: .secondary))
                        .controlSize(.mini)
                }
                ForEach(persons, id: \.id) { person in
                    Button {
                        personFilter = personFilter == person.id ? nil : person.id
                        keyboardFocused = true
                    } label: {
                        HStack(spacing: 6) {
                            CullPersonThumbnail(path: person.thumbnail,
                                                number: person.id.filter(\.isNumber))
                            Text("\(person.count)")
                                .font(Theme.ui(10, weight: .medium))
                        }
                        .padding(.horizontal, 8).padding(.vertical, 4)
                        .background(personFilter == person.id ? Theme.select.opacity(0.18) : Theme.panel,
                                    in: Capsule())
                        .overlay(Capsule().stroke(personFilter == person.id ? Theme.select : Theme.line, lineWidth: 1))
                        .foregroundStyle(Theme.label)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 14).padding(.vertical, 6)
        }
        .background(Theme.bg)
        .overlay(alignment: .bottom) { Rectangle().fill(Theme.line).frame(height: 1) }
    }

    private var grid: some View {
        GeometryReader { geometry in
            let cellWidth = max(1, (geometry.size.width - 8 - 5 * 4) / 6)
            ScrollView {
                LazyVStack(spacing: 4) {
                    ForEach(gridRows) { row in
                        VStack(spacing: 0) {
                            if let scene = row.scene {
                                sceneDivider(scene)
                            }
                            HStack(spacing: 4) {
                                ForEach(row.photos) { photo in
                                    // Six fixed columns, even on a partial last row.
                                    CullGridCell(
                                        photo: photo,
                                        selected: isSelected(photo.file.url),
                                        multiSelected: selection.contains(photo.file.url),
                                        multiSelecting: !selection.isEmpty,
                                        height: row.breakAtStart ? 158 : 180,
                                        settings: settings,
                                        onSelect: { flags in select(photo.file.url, flags: flags) }
                                    )
                                    .frame(width: cellWidth)
                                }
                            }
                        }
                        .frame(height: 180, alignment: .top)
                    }
                }
                .padding(4)
            }
            .background(Theme.bg)
        }
    }

    private struct GridRow: Identifiable {
        var id: Int
        var photos: [LibraryPhoto]
        var scene: String?
        var breakAtStart: Bool
    }

    /// Rows of six, with upstream's divider only where a scene starts a row.
    private var gridRows: [GridRow] {
        let list = filtered
        guard !list.isEmpty else { return [] }
        var rows: [GridRow] = []
        var index = 0
        while index < list.count {
            let end = min(index + 6, list.count)
            let rowPhotos = Array(list[index ..< end])
            let previousScene = index > 0 ? list[index - 1].analysis?.sceneGroupID : nil
            let scene = list[index].analysis?.sceneGroupID
            // Upstream breaks on every scene change, including scene → none;
            // only a scene that starts a row draws the divider/label.
            let breakAtStart = index > 0 && scene != previousScene
            rows.append(GridRow(id: index, photos: rowPhotos,
                                scene: breakAtStart ? scene : nil,
                                breakAtStart: breakAtStart))
            index = end
        }
        return rows
    }

    private func sceneDivider(_ scene: String) -> some View {
        HStack(spacing: 8) {
            Rectangle().fill(Theme.line).frame(height: 1)
            Text("Scene \(scene.filter(\.isNumber))")
                .font(Theme.ui(10)).foregroundStyle(Theme.dim).fixedSize()
            Rectangle().fill(Theme.line).frame(height: 1)
        }
        .padding(.leading, 4)
        .frame(height: 20)
        .padding(.bottom, 2)
    }

    private var bulkBar: some View {
        HStack(spacing: 8) {
            if !selection.isEmpty {
                Text("\(selection.count) selected").font(Theme.ui(11)).foregroundStyle(Theme.label)
                Button("Keep Selected") { mark(.keep, selection) }
                    .buttonStyle(StudioActionButtonStyle(kind: .primary))
                Button("Delete Selected") { mark(.delete, selection) }
                    .buttonStyle(StudioActionButtonStyle(kind: .secondary))
                Button("Clear Selection") {
                    selection.removeAll()
                    keyboardFocused = true
                }
                    .buttonStyle(StudioActionButtonStyle(kind: .secondary))
                Rectangle().fill(Theme.line).frame(width: 1, height: 20)
            }
            Button("Auto-Suggest Deletions") { autoSuggest() }
                .buttonStyle(StudioActionButtonStyle(kind: .secondary))
            Spacer(minLength: 8)
            if !markedForDeletion.isEmpty {
                Button(confirmingDelete
                    ? "Confirm: Delete \(markedForDeletion.count) files"
                    : "Delete \(markedForDeletion.count) marked files") {
                    confirmingDelete = true
                }
                .buttonStyle(StudioActionButtonStyle(kind: .secondary))
                .foregroundStyle(Theme.warn)
            }
        }
        .padding(.horizontal, 14).padding(.vertical, 8)
        .background(Theme.panel)
        .overlay(alignment: .top) { Rectangle().fill(Theme.line).frame(height: 1) }
    }

    private var analysisOverlay: some View {
        VStack(spacing: 10) {
            ProgressView(value: Double(library.cullProgress), total: Double(max(1, library.cullTotal)))
                .frame(width: 260)
            Text("Analyzing \(library.cullProgress) of \(library.cullTotal)")
                .font(Theme.ui(11)).foregroundStyle(Theme.label)
            Text("Blur, exposure, focus, faces, duplicates and scenes.")
                .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
        }
        .padding(24)
        .background(Theme.panel, in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).stroke(Theme.line))
    }

    // MARK: Marks and scope

    private var markedForDeletion: [URL] {
        photos.filter { $0.flag == .rejected }.map(\.file.url)
    }

    private func duplicateMembers(of photo: LibraryPhoto) -> [LibraryPhoto] {
        guard let group = photo.analysis?.duplicateGroupID else { return [photo] }
        let members = photos.filter { $0.analysis?.duplicateGroupID == group }
        return members.isEmpty ? [photo] : members
    }

    private func isSelected(_ url: URL) -> Bool {
        selectedURL == url || selection.contains(url)
    }

    private func select(_ url: URL, flags: NSEvent.ModifierFlags) {
        if flags.contains(.command) || flags.contains(.control) {
            if selection.contains(url) { selection.remove(url) } else { selection.insert(url) }
        } else if flags.contains(.shift), let selectedURL {
            let order = filtered.map(\.file.url)
            if let from = order.firstIndex(of: selectedURL), let to = order.firstIndex(of: url) {
                let range = from <= to ? from ... to : to ... from
                selection.formUnion(order[range])
            }
        } else {
            selection.removeAll()
            selectedURL = url
        }
        keyboardFocused = true
    }

    private func mark(_ mark: CullMark, _ urls: Set<URL>) {
        guard !urls.isEmpty else { return }
        library.setFlag(mark.flag, for: Array(urls))
        keyboardFocused = true
    }

    private func pickBest() {
        guard let selected = selectedPhoto else { return }
        let members = duplicateMembers(of: selected)
        guard let first = members.first else { return }
        let best = members.dropFirst().reduce(first) { best, candidate in
            (candidate.analysis?.blur?.laplacianVariance ?? 0)
                > (best.analysis?.blur?.laplacianVariance ?? 0) ? candidate : best
        }
        let rest = Set(members.map(\.file.url)).subtracting([best.file.url])
        library.setFlag(.picked, for: [best.file.url])
        if !rest.isEmpty { library.setFlag(.rejected, for: Array(rest)) }
        keyboardFocused = true
    }

    private func autoSuggest() {
        let blurry = photos.filter {
            cullIsBlurry($0.analysis?.blur, $0.analysis?.subjectFocus, settings)
        }.map(\.file.url)
        guard !blurry.isEmpty else { return }
        library.setFlag(.rejected, for: blurry)
        keyboardFocused = true
    }

    private func deleteMarked() {
        keyboardFocused = true
        let targets = markedForDeletion
        guard !targets.isEmpty else { return }
        guard model.canDelete else {
            library.cullFail("Finish the current render or export before deleting photographs.")
            return
        }
        // DeletePlan trashes a physical file only when all of its sidecar
        // duplicates are chosen. The review marks photographs, not their
        // virtual copies, so choose those too: the file is what Delete means.
        var variants: [URL: [String]] = [:]
        var chosen = Set(targets)
        for url in targets {
            let ids = sidecarVariantIDs(for: url)
            variants[url] = ids
            for id in ids { chosen.insert(url.variant(id)) }
        }
        // DeletePlan decides files from the same variant set the review chose;
        // Edit's folder map is only its fallback when the sidecar is unavailable.
        let plan = model.deletePlan(Array(chosen)) { variants[$0] ?? [] }
        let removed = library.photos.enumerated().compactMap { index, photo in
            targets.contains(photo.file.url) ? (index: index, photo: photo) : nil
        }
        confirmingDelete = false
        // The catalog row goes only after the Trash move succeeded; a failed
        // delete keeps every photograph where the review can retry it. Undo
        // in Edit puts the rows back with the files; Redo removes them again.
        model.delete(plan, onDelete: {
            library.removeCullPhotos(Set(targets))
        }, onRestore: {
            library.restoreCullPhotos(removed)
        }) { succeeded in
            guard succeeded else { return }
            selection.subtract(targets)
            if let selectedURL, targets.contains(selectedURL) {
                self.selectedURL = nil
                comparing = false
            }
        }
    }

    /// Variant ids beside the photograph itself. Reading the sidecar here,
    /// not Edit's current folder library, keeps delete correct when the
    /// review spans an album from other folders.
    private func sidecarVariantIDs(for url: URL) -> [String] {
        guard let store = library.store,
              let raw = try? store.readPending(photo: url) else {
            return model.library.duplicates[url] ?? []
        }
        return raw["variants"].array.compactMap { $0["id"].string }
    }

    private func analyze() async {
        guard !analyzing else { return }
        if pipeline == nil {
            pipeline = CullPipeline(library: library, engine: engine, scope: scope,
                                    settings: { settings })
        }
        guard let pipeline else { return }
        analyzing = true
        await pipeline.analyze(photos)
        analyzing = false
        keyboardFocused = true
    }

    /// Debounced regrouping for the two settings that need only stored
    /// timestamps and hashes. Opening the review performs its own pass.
    private func scheduleRegroup() {
        regroupGeneration += 1
        let generation = regroupGeneration
        regroupTask?.cancel()
        regroupTask = Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(300))
            guard !Task.isCancelled, generation == regroupGeneration,
                  let pipeline else { return }
            regrouping = true
            await pipeline.regroup(settings: settings)
            if generation == regroupGeneration { regrouping = false }
        }
    }

    // MARK: Keyboard

    private enum CullKey: Equatable {
        case left, right, up, down, escape, character(String)
    }

    private func keyboard(_ press: KeyPress) -> KeyPress.Result {
        let key: CullKey
        switch press.key {
        case .leftArrow: key = .left
        case .rightArrow: key = .right
        case .upArrow: key = .up
        case .downArrow: key = .down
        case .escape: key = .escape
        default:
            guard !press.characters.isEmpty else { return .ignored }
            key = .character(press.characters.lowercased())
        }
        let command = press.modifiers.contains(.command) || press.modifiers.contains(.control)
        return handle(key, command: command, shift: press.modifiers.contains(.shift)) ? .handled : .ignored
    }

    /// One handler for the sheet's SwiftUI key path and the window monitor,
    /// so shortcuts keep working after a button or an alert takes focus.
    private func handle(_ key: CullKey, command: Bool, shift: Bool) -> Bool {
        let character: String?
        if case let .character(value) = key { character = value } else { character = nil }

        if command, character == "a" {
            selection = Set(filtered.map(\.file.url))
            return true
        }
        if command, shift, character == "i" {
            let all = Set(filtered.map(\.file.url))
            selection = all.subtracting(selection)
            return true
        }
        if character == "c" {
            if let selected = selectedPhoto, selected.analysis?.duplicateGroupID != nil {
                comparing.toggle()
            }
            return true
        }
        if case .escape = key {
            if !selection.isEmpty {
                selection.removeAll()
            } else if comparing {
                comparing = false
            }
            return true
        }
        if comparing { return true }

        let order = filtered.map(\.file.url)
        guard !order.isEmpty else { return false }
        let current = selectedURL.flatMap { order.firstIndex(of: $0) }
        switch key {
        case .right, .down, .left, .up:
            let forward = key == .right || key == .down
            let next = forward ? min((current ?? -1) + 1, order.count - 1) : max((current ?? -1) - 1, 0)
            let target = order[next]
            if shift {
                if let selectedURL {
                    selection.formUnion(range(from: selectedURL, to: target, in: order))
                }
            } else if !selection.isEmpty {
                selection.removeAll()
            }
            selectedURL = target
            return true
        default:
            break
        }

        let kind: CullMark? = character == "k" ? .keep
            : character == "d" ? .delete
            : character == "u" ? .unmark : nil
        guard let kind else { return false }
        var targets = selection
        if let selectedURL { targets.insert(selectedURL) }
        if targets.isEmpty { return true }
        mark(kind, targets)
        return true
    }

    private func installKeyMonitor() {
        guard keyMonitor == nil else { return }
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            MainActor.assumeIsolated { handleKeyEvent(event) } ? nil : event
        }
    }

    private func removeKeyMonitor() {
        guard let keyMonitor else { return }
        NSEvent.removeMonitor(keyMonitor)
        self.keyMonitor = nil
    }

    private func handleKeyEvent(_ event: NSEvent) -> Bool {
        guard event.window?.isSheet == true, !showingSettings, !confirmingDelete,
              !event.modifierFlags.contains(.option)
        else { return false }
        let key: CullKey
        switch event.keyCode {
        case 123: key = .left
        case 124: key = .right
        case 125: key = .down
        case 126: key = .up
        case 53: key = .escape
        default:
            guard let characters = event.charactersIgnoringModifiers?.lowercased(),
                  !characters.isEmpty else { return false }
            key = .character(characters)
        }
        let command = event.modifierFlags.contains(.command) || event.modifierFlags.contains(.control)
        return handle(key, command: command, shift: event.modifierFlags.contains(.shift))
    }

    private func range(from: URL, to: URL, in order: [URL]) -> Set<URL> {
        guard let from = order.firstIndex(of: from), let to = order.firstIndex(of: to) else { return [] }
        return Set(order[(from <= to ? from ... to : to ... from)])
    }
}

private struct CullCounts {
    var blurry = 0
    var exposure = 0
    var duplicates = 0
    var closedEyes = 0
    var backFocus = 0
    var scenes = 0
    var keep = 0
    var delete = 0
}

// MARK: - Grid

private struct CullGridCell: View {
    let photo: LibraryPhoto
    let selected: Bool
    let multiSelected: Bool
    let multiSelecting: Bool
    let height: CGFloat
    let settings: CullSettings
    let onSelect: (NSEvent.ModifierFlags) -> Void

    private var analysis: CullAnalysis? { photo.analysis }
    private var mark: LibraryFlag { photo.flag }

    var body: some View {
        CullThumbnail(url: photo.file.url)
            .frame(maxWidth: .infinity)
            .frame(height: height)
            .clipped()
            .overlay(alignment: .topLeading) {
                if multiSelecting {
                    ZStack {
                        RoundedRectangle(cornerRadius: 4)
                            .fill(multiSelected ? Theme.select : .black.opacity(0.4))
                        if !multiSelected {
                            RoundedRectangle(cornerRadius: 4)
                                .strokeBorder(.white.opacity(0.6), lineWidth: 1.5)
                        }
                        if multiSelected {
                            Image(systemName: "checkmark")
                                .font(.system(size: 10, weight: .bold))
                                .foregroundStyle(.white)
                        }
                    }
                    .frame(width: 18, height: 18)
                    .padding(4)
                }
            }
            .overlay(alignment: .topTrailing) {
                VStack(alignment: .trailing, spacing: 2) {
                    if analysis?.subjectFocus?.verdict == "BackFocus" {
                        CullBadge(text: "BACKFOCUS", color: Theme.warn, darkText: false)
                    } else if analysis?.subjectFocus?.verdict != "SubjectSharp",
                              cullIsBlurry(analysis?.blur, analysis?.subjectFocus, settings)
                    {
                        CullBadge(text: "BLUR", color: Theme.accent)
                    }
                    if cullHasExposureIssue(analysis?.exposure, settings) {
                        let verdict = cullExposureVerdict(analysis?.exposure, settings)
                        CullBadge(text: verdict == "Overexposed" ? "OVER"
                            : verdict == "Underexposed" ? "UNDER" : "HICON", color: Theme.accent)
                    }
                    if analysis?.closedEyes?.hasClosedEyes == true {
                        CullBadge(text: "EYES", color: Color(cullHex: 0xFB923C))
                    }
                    if let group = analysis?.duplicateGroupID {
                        CullBadge(text: "DUP \(CullDuplicatePalette.label(group))",
                                  color: Color(cullHex: CullDuplicatePalette.colors[CullDuplicatePalette.colorIndex(group)]))
                    }
                }
                .padding(4)
            }
            .overlay(alignment: .topLeading) {
                if mark != .none {
                    CullBadge(text: mark == .picked ? "KEEP" : "DEL",
                              color: mark == .picked ? Color(cullHex: 0x4ADE80) : Color(cullHex: 0xF87171))
                        .padding(4)
                }
            }
            .opacity(mark == .rejected ? 0.4 : 1)
            .overlay(RoundedRectangle(cornerRadius: 4)
                .strokeBorder(selected ? Theme.select : Color.clear, lineWidth: 2))
            .contentShape(Rectangle())
            .onTapGesture { onSelect(NSEvent.modifierFlags) }
            .help(photo.file.name)
    }
}

private struct CullBadge: View {
    let text: String
    let color: Color
    var darkText = true

    var body: some View {
        Text(text)
            .font(.system(size: 9, weight: .bold))
            .padding(.horizontal, 4).padding(.vertical, 1)
            .background(color, in: RoundedRectangle(cornerRadius: 2))
            .foregroundStyle(darkText ? .black : .white)
    }
}

private struct CullThumbnail: View {
    let url: URL
    var fit = false
    @State private var image: CGImage?

    var body: some View {
        ZStack {
            Color.black
            if let image {
                Image(decorative: image, scale: 1)
                    .resizable()
                    .aspectRatio(contentMode: fit ? .fit : .fill)
            }
        }
        .clipped()
        .task(id: url) {
            image = await PhotoThumbnails.shared.image(for: PhotoFile(url: url), size: .large)
        }
    }
}

private struct CullPersonThumbnail: View {
    let path: String?
    let number: String
    @State private var image: NSImage?

    var body: some View {
        Group {
            if let image {
                Image(nsImage: image).resizable().scaledToFill()
            } else {
                Text(number).font(.system(size: 10)).foregroundStyle(Theme.dim)
            }
        }
        .frame(width: 22, height: 22)
        .clipShape(Circle())
        .task(id: path) {
            image = nil
            if let path { image = NSImage(contentsOfFile: path) }
        }
    }
}

// MARK: - Detail

private struct CullDetailPanel: View {
    let photo: LibraryPhoto
    let members: [LibraryPhoto]
    let settings: CullSettings
    let onMark: (CullMark) -> Void
    let onCompare: () -> Void

    private var analysis: CullAnalysis? { photo.analysis }
    private var mark: LibraryFlag { photo.flag }

    var body: some View {
        VStack(spacing: 0) {
            CullThumbnail(url: photo.file.url, fit: true)
                .frame(maxWidth: .infinity).frame(height: 260)
                .background(Color.black)
            ScrollView {
                VStack(alignment: .leading, spacing: 8) {
                    Text(photo.file.name).font(Theme.text(13, weight: 600))
                        .foregroundStyle(Theme.paper).lineLimit(2)
                    exif
                    if let analysis { results(analysis) }
                    markButtons
                }
                .padding(14)
            }
        }
        .background(Theme.panel)
    }

    private var exif: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text("Info").font(Theme.ui(10, weight: .bold)).foregroundStyle(Theme.dim)
            let size = photo.file.size.map { ByteCountFormatter.string(fromByteCount: Int64($0), countStyle: .file) } ?? "—"
            CullInfoRow("Size", size)
            if let width = analysis?.pixelWidth, let height = analysis?.pixelHeight {
                CullInfoRow("Dimensions", "\(width) × \(height)")
            }
            if let camera = analysis?.camera, !camera.isEmpty { CullInfoRow("Camera", camera) }
            if let iso = analysis?.iso { CullInfoRow("ISO", "\(iso)") }
            if let aperture = analysis?.aperture { CullInfoRow("Aperture", "f/\(aperture.formatted(.number.precision(.fractionLength(1))))") }
            if let shutter = analysis?.shutterSpeed { CullInfoRow("Shutter", "\(shutter)s") }
            if let focal = analysis?.focalLengthMM { CullInfoRow("Focal", "\(focal.formatted(.number.precision(.fractionLength(0))))mm") }
        }
    }

    @ViewBuilder
    private func results(_ analysis: CullAnalysis) -> some View {
        Divider()
        Text("Analysis").font(Theme.ui(10, weight: .bold)).foregroundStyle(Theme.dim)
        if let blur = analysis.blur {
            let blurry = cullIsBlurry(blur, analysis.subjectFocus, settings)
            let intent = cullBlurIntent(blur, analysis.subjectFocus)
            Text("Blur: \(intent.title) — global \(Int(blur.laplacianVariance.rounded())), max-tile \(Int(blur.maxTileVariance.rounded())), sharp \(Int((blur.sharpTileFraction * 100).rounded()))%")
                .font(Theme.ui(10.5))
                .foregroundStyle(blurry ? Theme.accent : .green)
            if blur.bokehLikely || blur.shakeRisk {
                Text([blur.bokehLikely ? "bokeh-likely" : nil, blur.shakeRisk ? "shake-risk" : nil]
                    .compactMap { $0 }.joined(separator: " · "))
                    .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
            }
        }
        if let exposure = analysis.exposure {
            Text("Exposure: \(cullExposureVerdict(exposure, settings)) (mean \(Int((exposure.meanLuminance * 100).rounded()))%, under \(Int((exposure.pctUnderexposed * 100).rounded()))%, over \(Int((exposure.pctOverexposed * 100).rounded()))%)")
                .font(Theme.ui(10.5))
                .foregroundStyle(cullHasExposureIssue(exposure, settings) ? Theme.accent : .green)
        }
        if let focus = analysis.subjectFocus {
            Text(focusLine(focus)).font(Theme.ui(10.5))
                .foregroundStyle(focus.verdict == "BackFocus" ? Theme.warn
                    : focus.verdict == "SubjectSharp" ? .green : Theme.accent)
        }
        if let eyes = analysis.closedEyes {
            Text("Faces: \(eyes.faceCount)\(eyeLine(eyes))\(eyes.hasClosedEyes ? " — someone blinked!" : "")")
                .font(Theme.ui(10.5))
                .foregroundStyle(eyes.hasClosedEyes ? Color(cullHex: 0xFB923C) : .green)
        }
        if let group = analysis.duplicateGroupID {
            let color = Color(cullHex: CullDuplicatePalette.colors[CullDuplicatePalette.colorIndex(group)])
            HStack(spacing: 6) {
                CullBadge(text: "DUP \(CullDuplicatePalette.label(group))", color: color)
                Text("\(members.count) photos in group").font(Theme.ui(10.5)).foregroundStyle(color)
                Button("Compare (C)") { onCompare() }
                    .buttonStyle(StudioActionButtonStyle(kind: .secondary))
                    .controlSize(.mini)
            }
            Text(members.map(\.file.name).joined(separator: ", "))
                .font(Theme.ui(9.5)).foregroundStyle(Theme.dim).lineLimit(2)
        }
    }

    private func focusLine(_ focus: CullSubjectFocus) -> String {
        let verdict: String
        switch focus.verdict {
        case "SubjectSharp": verdict = "Subject sharp"
        case "BackFocus": verdict = "Back-focused (subject blurry, background sharp)"
        case "AllBlurry": verdict = "All blurry"
        default: verdict = "Subject blurry"
        }
        return "Focus: \(verdict) (subject \(Int(focus.subjectBlurVariance.rounded())), bg \(Int(focus.backgroundBlurVariance.rounded())), ratio \(focus.focusRatio.formatted(.number.precision(.fractionLength(2)))), source \(focus.subjectSource))"
    }

    private func eyeLine(_ eyes: CullClosedEyes) -> String {
        guard !eyes.faces.isEmpty else { return "" }
        return " (" + eyes.faces.map { $0.eyesClosed ? "closed" : "open" }.joined(separator: ", ") + ")"
    }

    private var markButtons: some View {
        HStack(spacing: 6) {
            markButton("Keep (K)", active: mark == .picked, color: .green) { onMark(.keep) }
            markButton("Unmark (U)", active: mark == .none, color: Theme.dim) { onMark(.unmark) }
            markButton("Delete (D)", active: mark == .rejected, color: Theme.warn) { onMark(.delete) }
        }
        .padding(.top, 4)
    }

    private func markButton(_ title: String, active: Bool, color: Color, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title).font(Theme.ui(10, weight: .semibold)).frame(maxWidth: .infinity)
        }
        .buttonStyle(.plain)
        .padding(.vertical, 7)
        .background(active ? color.opacity(0.25) : Theme.bg,
                    in: RoundedRectangle(cornerRadius: 4))
        .overlay(RoundedRectangle(cornerRadius: 4).stroke(active ? color : Theme.line, lineWidth: 1))
        .foregroundStyle(active ? color : Theme.label)
    }
}

private struct CullInfoRow: View {
    let label: String
    let value: String
    init(_ label: String, _ value: String) { self.label = label; self.value = value }
    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(label).font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
            Spacer(minLength: 8)
            Text(value).font(Theme.ui(10)).foregroundStyle(Theme.label)
                .multilineTextAlignment(.trailing).textSelection(.enabled)
        }
    }
}

// MARK: - Comparison

private struct CullComparisonView: View {
    let members: [LibraryPhoto]
    let settings: CullSettings
    let onMark: (CullMark, Set<URL>) -> Void
    let onPickBest: () -> Void
    let onClose: () -> Void

    private var best: LibraryPhoto? {
        guard let first = members.first else { return nil }
        return members.dropFirst().reduce(first) { best, candidate in
            (candidate.analysis?.blur?.laplacianVariance ?? 0)
                > (best.analysis?.blur?.laplacianVariance ?? 0) ? candidate : best
        }
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Text("Comparing Duplicate Group \(groupNumber) — \(members.count) photos")
                    .font(Theme.text(13, weight: 700)).foregroundStyle(Theme.paper)
                Spacer()
                Button("Pick Best (keep sharpest)") { onPickBest() }
                    .buttonStyle(StudioActionButtonStyle(kind: .primary))
                Button("Close (Esc)") { onClose() }
                    .buttonStyle(StudioActionButtonStyle(kind: .secondary))
            }
            .padding(.horizontal, 16).padding(.vertical, 10)
            .background(Theme.panel)
            ScrollView(.horizontal) {
                HStack(spacing: 8) {
                    ForEach(members) { photo in
                        card(photo)
                    }
                }
                .padding(8)
            }
            .background(Theme.bg)
        }
    }

    private var groupNumber: String {
        members.first?.analysis?.duplicateGroupID.map(CullDuplicatePalette.label) ?? ""
    }

    private func card(_ photo: LibraryPhoto) -> some View {
        let analysis = photo.analysis
        let mark = photo.flag
        let isBest = photo.file.url == best?.file.url
        let blurVar = analysis?.blur?.laplacianVariance ?? 0
        let blurry = cullIsBlurry(analysis?.blur, analysis?.subjectFocus, settings)
        return VStack(spacing: 0) {
            CullThumbnail(url: photo.file.url, fit: true)
                .frame(width: 300, height: 380)
                .background(Color.black)
            VStack(alignment: .leading, spacing: 5) {
                HStack(spacing: 6) {
                    Text(photo.file.name).font(Theme.ui(10.5, weight: .semibold))
                        .foregroundStyle(Theme.paper).lineLimit(1)
                    if isBest {
                        Text("SHARPEST").font(.system(size: 9, weight: .bold)).foregroundStyle(Theme.accent)
                    }
                }
                HStack(spacing: 8) {
                    Text("Blur: \(Int(blurVar.rounded()))")
                        .foregroundStyle(blurry ? Theme.accent : .green)
                    if let exposure = analysis?.exposure {
                        Text("Exp: \(Int((exposure.meanLuminance * 100).rounded()))%")
                    }
                    if analysis?.closedEyes?.hasClosedEyes == true {
                        Text("Eyes closed").foregroundStyle(Color(cullHex: 0xFB923C))
                    }
                    if analysis?.subjectFocus?.verdict == "BackFocus" {
                        Text("Back-focused").foregroundStyle(Theme.warn)
                    }
                }
                .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                HStack(spacing: 4) {
                    Button("Keep") { onMark(.keep, [photo.file.url]) }
                        .buttonStyle(StudioActionButtonStyle(kind: mark == .picked ? .primary : .secondary))
                    Button("Delete") { onMark(.delete, [photo.file.url]) }
                        .buttonStyle(StudioActionButtonStyle(kind: mark == .rejected ? .primary : .secondary))
                }
            }
            .padding(8)
        }
        .frame(width: 300)
        .background(Theme.panel)
        .overlay(RoundedRectangle(cornerRadius: 6)
            .stroke(mark == .picked ? .green : mark == .rejected ? Theme.warn : isBest ? Theme.select : Theme.line,
                    lineWidth: 2))
        .clipShape(RoundedRectangle(cornerRadius: 6))
        .opacity(mark == .rejected ? 0.5 : 1)
    }
}

// MARK: - Settings

private struct CullSettingsSheet: View {
    @Binding var settings: CullSettings
    let photos: [LibraryPhoto]
    let regrouping: Bool
    @Environment(\.dismiss) private var dismiss

    private var blurryCount: Int {
        photos.filter { ($0.analysis?.blur?.laplacianVariance ?? .infinity) < settings.blurThreshold }.count
    }

    private var exposureCount: Int {
        photos.filter {
            guard let exposure = $0.analysis?.exposure else { return false }
            return exposure.pctUnderexposed > settings.exposureThreshold
                || exposure.pctOverexposed > settings.exposureThreshold
        }.count
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack {
                Text("Analysis Settings").font(Theme.text(16, weight: 700)).foregroundStyle(Theme.paper)
                Spacer()
                Button("Done") { dismiss() }
                    .buttonStyle(StudioActionButtonStyle(kind: .secondary))
            }
            slider("Blur Detection",
                   description: "How sharp a photo must be to pass. Higher values flag more photos as blurry.",
                   value: $settings.blurThreshold, range: 20 ... 500, step: 10,
                   display: "\(Int(settings.blurThreshold))", low: "Lenient", high: "Aggressive",
                   badge: "\(blurryCount) flagged", badged: blurryCount > 0)
            slider("Exposure Detection",
                   description: "What percentage of pixels must be in extreme dark/bright zones to flag. Lower values flag more photos.",
                   value: $settings.exposureThreshold, range: 0.05 ... 0.6, step: 0.05,
                   display: "\(Int((settings.exposureThreshold * 100).rounded()))%", low: "Aggressive", high: "Lenient",
                   badge: "\(exposureCount) flagged", badged: exposureCount > 0)
            slider("Duplicate Sensitivity",
                   description: "How similar photos must be to group as duplicates. Higher values match more loosely.",
                   value: Binding(get: { Double(settings.duplicateThreshold) },
                                  set: { settings.duplicateThreshold = Int($0) }),
                   range: 2 ... 20, step: 1,
                   display: "\(settings.duplicateThreshold)", low: "Strict", high: "Loose")
            slider("Scene Grouping Window",
                   description: "How many seconds between photos before starting a new scene. Photos taken within this window are grouped together.",
                   value: Binding(get: { Double(settings.sceneWindowSecs) },
                                  set: { settings.sceneWindowSecs = Int($0) }),
                   range: 10 ... 120, step: 5,
                   display: "\(settings.sceneWindowSecs)s", low: "Tight (10s)", high: "Loose (120s)")
            Text(regrouping ? "Regrouping…" : "All thresholds apply instantly — no re-scan needed.")
                .font(Theme.ui(10.5)).foregroundStyle(Theme.dim)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(10)
                .background(Theme.bg, in: RoundedRectangle(cornerRadius: 5))
            Spacer(minLength: 0)
        }
        .padding(22)
        .frame(width: 480, height: 560)
        .background(Theme.panel)
    }

    private func slider(
        _ title: String, description: String, value: Binding<Double>,
        range: ClosedRange<Double>, step: Double, display: String,
        low: String, high: String, badge: String? = nil, badged: Bool = false
    ) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(title).font(Theme.ui(12, weight: .semibold)).foregroundStyle(Theme.paper)
                Spacer()
                if let badge {
                    Text(badge).font(.system(size: 10, weight: .bold))
                        .padding(.horizontal, 5).padding(.vertical, 1)
                        .background(badged ? Theme.accent : Color.green, in: RoundedRectangle(cornerRadius: 3))
                        .foregroundStyle(.black)
                }
                Text(display).font(Theme.ui(11, weight: .bold)).foregroundStyle(Theme.accent)
            }
            Text(description).font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
            Slider(value: value, in: range, step: step).controlSize(.small)
            HStack {
                Text(low); Spacer(); Text(high)
            }
            .font(Theme.ui(9)).foregroundStyle(Theme.dim)
        }
    }
}

private extension Color {
    init(cullHex: UInt32) {
        self.init(.sRGB,
                  red: Double((cullHex >> 16) & 0xFF) / 255,
                  green: Double((cullHex >> 8) & 0xFF) / 255,
                  blue: Double(cullHex & 0xFF) / 255)
    }
}
