import AppKit
import Observation
import SwiftUI

// Facet's Culling page, ported: one scene group at a time, a keep suggestion
// derived from strictness, and a confirm that keeps the selection and rejects
// the rest. Scores come from `negs-cull`. Facet measures a burst score per
// frame; Negs has the frame's aggregate score only, so the strictness margin
// is applied to that 0–10 value.

enum CullReviewSort: String, CaseIterable, Identifiable, Sendable {
    case easiest, redundant, best, recent, oldest

    var id: String {
        rawValue
    }

    /// Facet's `culling.sort.*` labels.
    var title: String {
        switch self {
        case .easiest: "Easiest first"
        case .redundant: "Most redundant"
        case .best: "Best first"
        case .recent: "Most recent"
        case .oldest: "Oldest first"
        }
    }
}

struct CullReviewGroup: Identifiable, Hashable {
    /// Sorted member paths, so a group's identity survives a rebuild.
    let id: String
    /// Score order, best first.
    let photos: [LibraryPhoto]

    var best: LibraryPhoto { photos[0] }
    var bestScore: Double { Self.score(best) }
    var secondScore: Double { photos.count > 1 ? Self.score(photos[1]) : 0 }
    var captureDate: Date? { photos.compactMap { $0.cull?.captureDate }.min() }

    /// Facet's 0–10 scale; the crate keeps it, the Library shows it.
    static func score(_ photo: LibraryPhoto) -> Double {
        Double(photo.cull?.score ?? 0) / 10
    }
}

@Observable
final class CullReview {
    private(set) var groups: [CullReviewGroup] = []
    private(set) var kept: [String: Set<URL>] = [:]
    private(set) var confirmed: Set<String> = []
    private(set) var skipped: Set<String> = []
    private(set) var focusedPhoto: URL?
    private(set) var index = 0
    private(set) var undoLabel: String?
    private(set) var strictness: Int
    private(set) var excludeRejected: Bool
    private(set) var sort: CullReviewSort
    private var sourceScenes: [[URL]] = []
    private var undoAction: UndoAction?

    private enum UndoAction {
        case decision(groupIDs: [String], flags: [URL: LibraryFlag])
        case skip(groupID: String)
    }

    init() {
        strictness = UserDefaults.standard.object(forKey: "negs.cull.strictness") as? Int ?? 100
        excludeRejected = UserDefaults.standard.object(forKey: "negs.cull.excludeRejected") as? Bool ?? true
        sort = CullReviewSort(rawValue: UserDefaults.standard.string(forKey: "negs.cull.sort") ?? "") ?? .easiest
    }

    // MARK: Reading the view

    /// Facet hides a group once it is confirmed or skipped.
    var visibleGroups: [CullReviewGroup] {
        groups.filter { !confirmed.contains($0.id) && !skipped.contains($0.id) }
    }

    var currentGroup: CullReviewGroup? {
        let visible = visibleGroups
        return visible.indices.contains(index) ? visible[index] : nil
    }

    var currentKept: Set<URL> {
        guard let group = currentGroup else { return [] }
        return kept[group.id] ?? []
    }

    var canUndo: Bool {
        undoAction != nil
    }

    func isKept(_ url: URL) -> Bool {
        currentKept.contains(url)
    }

    // MARK: Loading

    @MainActor
    func load(from photos: [LibraryPhoto], library: PhotoLibrary) {
        let scenes = library.detectedScenes(in: photos)
        sourceScenes = scenes.map { $0.map(\.file.url) }
        groups = []
        kept = [:]
        confirmed = []
        skipped = []
        index = 0
        rebuild(in: library)
    }

    @MainActor
    private func rebuild(in library: PhotoLibrary) {
        var byURL: [URL: LibraryPhoto] = [:]
        for photo in library.photos where byURL[photo.file.url] == nil {
            byURL[photo.file.url] = photo
        }
        var built: [CullReviewGroup] = []
        for urls in sourceScenes {
            var photos = urls.compactMap { byURL[$0] }
            if excludeRejected {
                photos.removeAll { $0.flag == .rejected }
            }
            photos.removeAll { $0.cull == nil || ($0.cull?.failed ?? true) }
            guard photos.count > 1 else { continue }
            photos.sort { first, second in
                let a = CullReviewGroup.score(first), b = CullReviewGroup.score(second)
                return a == b ? first.file.url.path < second.file.url.path : a > b
            }
            built.append(CullReviewGroup(id: urls.map(\.path).sorted().joined(separator: "\n"), photos: photos))
        }
        groups = built.sorted(by: order)
        for group in groups where kept[group.id] == nil {
            kept[group.id] = autoKeep(group)
        }
        let ids = Set(groups.map(\.id))
        kept = kept.filter { ids.contains($0.key) }
        confirmed = Set(confirmed.filter { ids.contains($0) })
        skipped = Set(skipped.filter { ids.contains($0) })
        clampIndex()
        ensureFocus()
    }

    private func order(_ a: CullReviewGroup, _ b: CullReviewGroup) -> Bool {
        switch sort {
        case .easiest:
            let gapA = a.bestScore - a.secondScore, gapB = b.bestScore - b.secondScore
            return gapA == gapB ? a.id < b.id : gapA > gapB
        case .redundant:
            return a.photos.count == b.photos.count ? a.bestScore > b.bestScore : a.photos.count > b.photos.count
        case .best:
            return a.bestScore == b.bestScore ? a.id < b.id : a.bestScore > b.bestScore
        case .recent:
            let dateA = a.captureDate ?? .distantPast, dateB = b.captureDate ?? .distantPast
            return dateA == dateB ? a.id < b.id : dateA > dateB
        case .oldest:
            let dateA = a.captureDate ?? .distantFuture, dateB = b.captureDate ?? .distantFuture
            return dateA == dateB ? a.id < b.id : dateA < dateB
        }
    }

    // MARK: Suggestion

    /// Facet's `computeAutoKeep`: the best frame is always kept; the rest join
    /// it when they sit within `(100 - strictness) / 100 * 5` points of it.
    /// Strictness 100 keeps only the best, 0 keeps everything within 5 points.
    private func autoKeep(_ group: CullReviewGroup) -> Set<URL> {
        let best = group.best
        var keep: Set<URL> = [best.file.url]
        let margin = Double(100 - strictness) / 100 * 5
        guard margin > 0 else { return keep }
        let bestScore = CullReviewGroup.score(best)
        for photo in group.photos where bestScore - CullReviewGroup.score(photo) <= margin {
            keep.insert(photo.file.url)
        }
        return keep
    }

    /// Confirmed groups keep their decision; the rest follow the slider.
    private func reseed() {
        for group in visibleGroups {
            kept[group.id] = autoKeep(group)
        }
    }

    // MARK: Settings

    func setStrictness(_ value: Int) {
        let bounded = min(100, max(0, value))
        guard bounded != strictness else { return }
        strictness = bounded
        UserDefaults.standard.set(bounded, forKey: "negs.cull.strictness")
        reseed()
    }

    @MainActor
    func setExcludeRejected(_ value: Bool, in library: PhotoLibrary) {
        guard value != excludeRejected else { return }
        excludeRejected = value
        UserDefaults.standard.set(value, forKey: "negs.cull.excludeRejected")
        rebuild(in: library)
    }

    @MainActor
    func setSort(_ value: CullReviewSort, in library: PhotoLibrary) {
        guard value != sort else { return }
        sort = value
        UserDefaults.standard.set(value.rawValue, forKey: "negs.cull.sort")
        rebuild(in: library)
    }

    // MARK: Decisions

    func setKept(_ url: URL, _ keep: Bool) {
        guard let group = currentGroup,
              group.photos.contains(where: { $0.file.url == url }) else { return }
        var selection = kept[group.id] ?? []
        if keep {
            selection.insert(url)
        } else {
            selection.remove(url)
        }
        kept[group.id] = selection
        focusedPhoto = url
    }

    func toggle(_ url: URL) {
        setKept(url, !isKept(url))
    }

    /// Facet's double-click: keep only this frame.
    func keepOnly(_ url: URL) {
        guard let group = currentGroup else { return }
        kept[group.id] = [url]
        focusedPhoto = url
    }

    func moveFocus(by delta: Int) {
        guard let group = currentGroup else { return }
        let urls = group.photos.map(\.file.url)
        guard !urls.isEmpty else { return }
        let current = focusedPhoto.flatMap { urls.firstIndex(of: $0) } ?? 0
        focusedPhoto = urls[min(max(current + delta, 0), urls.count - 1)]
    }

    func moveGroup(by delta: Int) {
        let count = visibleGroups.count
        guard count > 0 else { return }
        index = min(max(index + delta, 0), count - 1)
        ensureFocus()
    }

    @MainActor
    func confirmCurrent(in library: PhotoLibrary) {
        guard let group = currentGroup else { return }
        let keep = kept[group.id] ?? []
        guard !keep.isEmpty else { return }
        let discard = group.photos.map(\.file.url).filter { !keep.contains($0) }
        recordDecision(for: [group], label: "Confirm group")
        library.setFlag(.picked, for: Array(keep))
        if !discard.isEmpty {
            library.setFlag(.rejected, for: discard)
        }
        confirmed.insert(group.id)
        advance()
    }

    func skipCurrent() {
        guard let group = currentGroup else { return }
        undoAction = .skip(groupID: group.id)
        undoLabel = "Skip group"
        skipped.insert(group.id)
        advance()
    }

    // MARK: Auto-cull

    func autoCullCounts() -> (groups: Int, keep: Int, reject: Int) {
        var keep = 0, reject = 0
        let groups = visibleGroups
        for group in groups {
            let selection = autoKeep(group)
            keep += selection.count
            reject += group.photos.count - selection.count
        }
        return (groups.count, keep, reject)
    }

    /// Facet's Auto-cull: keep each group's suggestion and reject the rest.
    @MainActor
    func applyAutoCull(in library: PhotoLibrary) {
        let groups = visibleGroups
        guard !groups.isEmpty else { return }
        recordDecision(for: groups, label: "Auto-cull")
        for group in groups {
            let selection = autoKeep(group)
            let discard = group.photos.map(\.file.url).filter { !selection.contains($0) }
            library.setFlag(.picked, for: Array(selection))
            if !discard.isEmpty {
                library.setFlag(.rejected, for: discard)
            }
            kept[group.id] = selection
            confirmed.insert(group.id)
        }
        advance()
    }

    // MARK: Undo

    private func recordDecision(for groups: [CullReviewGroup], label: String) {
        var flags: [URL: LibraryFlag] = [:]
        for group in groups {
            for photo in group.photos where flags[photo.file.url] == nil {
                flags[photo.file.url] = photo.flag
            }
        }
        undoAction = .decision(groupIDs: groups.map(\.id), flags: flags)
        undoLabel = label
    }

    @MainActor
    func undoLast(in library: PhotoLibrary) {
        guard let action = undoAction else { return }
        switch action {
        case let .decision(groupIDs, flags):
            var byFlag: [LibraryFlag: [URL]] = [:]
            for (url, flag) in flags {
                byFlag[flag, default: []].append(url)
            }
            for (flag, urls) in byFlag {
                library.setFlag(flag, for: urls)
            }
            confirmed.subtract(groupIDs)
            skipped.subtract(groupIDs)
            restorePosition(of: groupIDs.first)
        case let .skip(groupID):
            skipped.remove(groupID)
            restorePosition(of: groupID)
        }
        undoAction = nil
        undoLabel = nil
        ensureFocus()
    }

    private func restorePosition(of groupID: String?) {
        guard let groupID,
              let position = visibleGroups.firstIndex(where: { $0.id == groupID }) else { return }
        index = position
    }

    // MARK: Position

    private func advance() {
        clampIndex()
        ensureFocus()
    }

    private func clampIndex() {
        index = min(max(index, 0), max(0, visibleGroups.count - 1))
    }

    private func ensureFocus() {
        guard let group = currentGroup else {
            focusedPhoto = nil
            return
        }
        if let focusedPhoto, group.photos.contains(where: { $0.file.url == focusedPhoto }) {
            return
        }
        focusedPhoto = group.best.file.url
    }
}

// MARK: - Sheet

struct CullReviewSheet: View {
    let library: PhotoLibrary
    let photos: [LibraryPhoto]

    @Environment(\.dismiss) private var dismiss
    @State private var review = CullReview()
    @State private var darkroomPhoto: URL?
    @State private var confirmingAutoCull = false
    @State private var loaded = false
    @FocusState private var keysFocused: Bool

    private var group: CullReviewGroup? {
        review.currentGroup
    }

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            if group == nil {
                emptyState
            } else {
                groupBody
            }
            Divider()
            footer
        }
        .frame(minWidth: 940, minHeight: 640)
        .background(Theme.bg)
        .preferredColorScheme(.dark)
        .focusable()
        .focusEffectDisabled()
        .focused($keysFocused)
        .onAppear {
            if !loaded {
                loaded = true
                review.load(from: photos, library: library)
            }
            keysFocused = true
        }
        .onKeyPress(keys: [.upArrow, .downArrow, .leftArrow, .rightArrow, .space, .escape], phases: [.down, .repeat]) { press in
            guard press.modifiers.isDisjoint(with: [.command, .option, .control]) else { return .ignored }
            switch press.key {
            case .upArrow:
                if let url = review.focusedPhoto { review.setKept(url, true) }
            case .downArrow:
                if let url = review.focusedPhoto { review.setKept(url, false) }
            case .leftArrow:
                review.moveFocus(by: -1)
            case .rightArrow:
                review.moveFocus(by: 1)
            case .space:
                review.confirmCurrent(in: library)
            case .escape:
                dismiss()
            default:
                return .ignored
            }
            return .handled
        }
        .onKeyPress(characters: CharacterSet(charactersIn: "zZ")) { _ in
            guard let url = review.focusedPhoto else { return .ignored }
            darkroomPhoto = url
            return .handled
        }
        .onChange(of: darkroomPhoto) { _, value in
            keysFocused = value == nil
        }
        .alert("Auto-cull preview", isPresented: $confirmingAutoCull) {
            Button("Cancel", role: .cancel) {}
            Button("Auto-cull") { review.applyAutoCull(in: library) }
        } message: {
            let counts = review.autoCullCounts()
            Text("\(counts.groups) groups: keep \(counts.keep) photos, reject \(counts.reject)")
        }
        .overlay {
            if let url = darkroomPhoto {
                CullDarkroomView(review: review, photoURL: $darkroomPhoto, url: url)
            }
        }
    }

    private var header: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text("CULLING").font(Theme.text(9, weight: 700)).tracking(1)
                    .foregroundStyle(Theme.dim)
                if let group {
                    Text("Group \(review.index + 1) of \(review.visibleGroups.count)")
                        .font(Theme.text(17, weight: 600)).foregroundStyle(Theme.paper)
                    Text("Similar · \(group.photos.count) photos")
                        .font(Theme.ui(10)).foregroundStyle(Theme.dim).monospacedDigit()
                } else {
                    Text("Group 0 of 0")
                        .font(Theme.text(17, weight: 600)).foregroundStyle(Theme.paper)
                }
            }
            Spacer(minLength: 8)
            Menu {
                Picker("Sort", selection: Binding(
                    get: { review.sort },
                    set: { review.setSort($0, in: library) }
                )) {
                    ForEach(CullReviewSort.allCases) { sort in
                        Text(sort.title).tag(sort)
                    }
                }
                .pickerStyle(.inline)
            } label: {
                Label(review.sort.title, systemImage: "arrow.up.arrow.down")
                    .font(Theme.ui(10.5))
            }
            .menuStyle(.borderlessButton).fixedSize()
            .help("Order the groups (easiest first, most redundant, best, recent…)")
            HStack(spacing: 6) {
                Text("Strictness").font(Theme.ui(10)).foregroundStyle(Theme.dim)
                Slider(value: Binding(
                    get: { Double(review.strictness) },
                    set: { review.setStrictness(Int($0.rounded())) }
                ), in: 0 ... 100, step: 5)
                .frame(width: 110)
                .help("Higher keeps only the single best photo; lower keeps near-ties too")
                Text("\(review.strictness)%").font(Theme.ui(10)).monospacedDigit()
                    .foregroundStyle(Theme.label).frame(width: 32, alignment: .trailing)
            }
            Toggle("Exclude rejected", isOn: Binding(
                get: { review.excludeRejected },
                set: { review.setExcludeRejected($0, in: library) }
            ))
            .toggleStyle(.checkbox).font(Theme.ui(10.5)).controlSize(.small)
            Button {
                confirmingAutoCull = true
            } label: {
                Label("Auto-cull", systemImage: "wand.and.stars").font(Theme.ui(10.5))
            }
            .buttonStyle(CullReviewButtonStyle(kind: .secondary))
            .disabled(review.visibleGroups.isEmpty)
            .help("Automatically keep the best of every group and reject the rest")
            Button {
                review.undoLast(in: library)
            } label: {
                Label(review.undoLabel ?? "Undo", systemImage: "arrow.uturn.backward")
                    .font(Theme.ui(10.5))
            }
            .buttonStyle(CullReviewButtonStyle(kind: .secondary))
            .disabled(!review.canUndo)
            Button("Done") { dismiss() }
                .buttonStyle(CullReviewButtonStyle(kind: .primary))
        }
        .padding(.horizontal, 16).padding(.vertical, 10)
    }

    private var groupBody: some View {
        ScrollView {
            if let group {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 210), spacing: 12)], spacing: 14) {
                    ForEach(group.photos) { photo in
                        CullReviewTile(
                            photo: photo,
                            kept: review.isKept(photo.file.url),
                            focused: review.focusedPhoto == photo.file.url,
                            isBest: photo.file.url == group.best.file.url,
                            onKeep: { review.toggle(photo.file.url) },
                            onKeepOnly: { review.keepOnly(photo.file.url) }
                        )
                    }
                }
                .padding(16)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var emptyState: some View {
        VStack(spacing: 8) {
            Text("No groups to review").font(Theme.text(15, weight: 600))
                .foregroundStyle(Theme.paper)
            Text("Analyze Culling in the Library first. Scene groups with two or more analyzed frames appear here; a rejected frame drops out while Exclude rejected is on.")
                .font(Theme.ui(11)).foregroundStyle(Theme.dim)
                .multilineTextAlignment(.center).frame(maxWidth: 460)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .padding(24)
    }

    private var footer: some View {
        HStack(spacing: 10) {
            if let group {
                if review.currentKept.isEmpty {
                    Text("Keep at least one photo to confirm this group.")
                        .font(Theme.ui(10.5)).foregroundStyle(Theme.warn)
                } else {
                    Text("\(review.currentKept.count) of \(group.photos.count) kept")
                        .font(Theme.ui(10.5)).foregroundStyle(Theme.dim).monospacedDigit()
                }
            }
            Spacer()
            Text("↑ keep · ↓ reject · ← → move · Space confirm · Z darkroom · Esc close")
                .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
            Button("Previous") { review.moveGroup(by: -1) }
                .buttonStyle(CullReviewButtonStyle(kind: .secondary))
                .disabled(group == nil || review.index == 0)
            Button("Next") { review.moveGroup(by: 1) }
                .buttonStyle(CullReviewButtonStyle(kind: .secondary))
                .disabled(group == nil || review.index + 1 >= review.visibleGroups.count)
            Button {
                if let url = review.focusedPhoto {
                    darkroomPhoto = url
                }
            } label: {
                Label("Darkroom", systemImage: "arrow.up.left.and.arrow.down.right")
                    .font(Theme.ui(10.5))
            }
            .buttonStyle(CullReviewButtonStyle(kind: .secondary))
            .disabled(review.focusedPhoto == nil)
            Button("Skip") { review.skipCurrent() }
                .buttonStyle(CullReviewButtonStyle(kind: .secondary))
                .disabled(group == nil)
                .help("Move to next group without deciding")
            Button("Confirm") { review.confirmCurrent(in: library) }
                .buttonStyle(CullReviewButtonStyle(kind: .primary))
                .disabled(review.currentKept.isEmpty)
                .help("Keep selected photos, discard the rest")
        }
        .padding(.horizontal, 16).padding(.vertical, 10)
    }
}

// MARK: - Tile

private struct CullReviewTile: View {
    let photo: LibraryPhoto
    let kept: Bool
    let focused: Bool
    let isBest: Bool
    let onKeep: () -> Void
    let onKeepOnly: () -> Void
    @State private var image: CGImage?

    private var border: Color {
        kept ? Color.green : Color.red
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            ZStack {
                RoundedRectangle(cornerRadius: 4).fill(Theme.film)
                if let image {
                    Image(decorative: image, scale: 2).resizable().scaledToFit().padding(4)
                } else if photo.missing {
                    Text("Offline").font(Theme.text(12, italic: true)).foregroundStyle(Theme.warn)
                } else {
                    Image(systemName: "photo").font(.system(size: 15)).foregroundStyle(Theme.dim)
                }
            }
            .frame(height: 168)
            .overlay(alignment: .topTrailing) {
                Image(systemName: kept ? "checkmark.circle.fill" : "xmark.circle.fill")
                    .font(.system(size: 12, weight: .semibold))
                    .symbolRenderingMode(.palette)
                    .foregroundStyle(Theme.onAccent, kept ? Color.green : Color.red)
                    .padding(6)
            }
            .overlay(alignment: .topLeading) {
                if isBest {
                    Text("BEST").font(Theme.ui(8.5, weight: .bold)).tracking(0.6)
                        .padding(.horizontal, 4).padding(.vertical, 1)
                        .background(Theme.accent, in: RoundedRectangle(cornerRadius: 3))
                        .foregroundStyle(Theme.onAccent)
                        .padding(6)
                }
            }
            .overlay(alignment: .bottomLeading) {
                Text(String(format: "%.1f", CullReviewGroup.score(photo)))
                    .font(Theme.ui(9.5, weight: .semibold)).monospacedDigit()
                    .padding(.horizontal, 4).padding(.vertical, 1)
                    .background(Color.black.opacity(0.6), in: RoundedRectangle(cornerRadius: 3))
                    .foregroundStyle(Theme.paper)
                    .padding(6)
            }
            .overlay {
                RoundedRectangle(cornerRadius: 4)
                    .strokeBorder(focused ? Theme.accent : border, lineWidth: focused ? 2.4 : 1.6)
            }
            Text(photo.file.name).font(Theme.ui(10)).lineLimit(1).truncationMode(.middle)
                .foregroundStyle(focused ? Theme.paper : Theme.label)
        }
        .contentShape(Rectangle())
        .onTapGesture(count: 2, perform: onKeepOnly)
        .onTapGesture(perform: onKeep)
        .help(kept
            ? "Kept — click to drop, double-click to keep only this frame"
            : "Rejected — click to keep, double-click to keep only this frame")
        .task(id: photo.file.url) {
            guard !photo.missing else { image = nil; return }
            let file = photo.file
            let task = Task.detached(priority: .utility) {
                await PhotoThumbnails.shared.image(for: file, size: .large)
            }
            let result = await withTaskCancellationHandler { await task.value } onCancel: { task.cancel() }
            guard !Task.isCancelled else { return }
            image = result
        }
    }
}

// MARK: - Darkroom

private struct CullDarkroomView: View {
    let review: CullReview
    @Binding var photoURL: URL?
    let url: URL

    @State private var image: CGImage?
    @State private var zoomed = false
    @State private var grid = false
    @FocusState private var focused: Bool

    var body: some View {
        ZStack {
            Color.black.opacity(0.96).ignoresSafeArea()
            if let image {
                Image(decorative: image, scale: 1)
                    .resizable()
                    .aspectRatio(contentMode: .fit)
                    .scaleEffect(zoomed ? 1.8 : 1)
                    .padding(40)
            } else {
                ProgressView().controlSize(.small)
            }
            if grid {
                GeometryReader { geometry in
                    Path { path in
                        for step in 1 ..< 3 {
                            let x = geometry.size.width * CGFloat(step) / 3
                            path.move(to: CGPoint(x: x, y: 0))
                            path.addLine(to: CGPoint(x: x, y: geometry.size.height))
                            let y = geometry.size.height * CGFloat(step) / 3
                            path.move(to: CGPoint(x: 0, y: y))
                            path.addLine(to: CGPoint(x: geometry.size.width, y: y))
                        }
                    }
                    .stroke(Color.white.opacity(0.32), lineWidth: 1)
                }
                .allowsHitTesting(false)
            }
            VStack(spacing: 0) {
                HStack(spacing: 10) {
                    Text("DARKROOM").font(Theme.text(9, weight: 700)).tracking(1)
                        .foregroundStyle(Theme.dim)
                    Text(url.lastPathComponent).font(Theme.ui(11)).foregroundStyle(Theme.paper)
                        .lineLimit(1).truncationMode(.middle)
                    Spacer()
                    Text("← → move · ↑ keep · ↓ reject · Z zoom · G grid · Esc back")
                        .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                    Button("Close") { photoURL = nil }
                        .buttonStyle(CullReviewButtonStyle(kind: .secondary))
                }
                .padding(.horizontal, 14).padding(.vertical, 9)
                .background(Color.black.opacity(0.55))
                Spacer()
                HStack(spacing: 12) {
                    Button {
                        review.setKept(url, !review.isKept(url))
                    } label: {
                        Label(review.isKept(url) ? "Kept" : "Keep", systemImage: "checkmark")
                            .font(Theme.ui(11))
                    }
                    .buttonStyle(CullReviewButtonStyle(kind: review.isKept(url) ? .primary : .secondary))
                    Button {
                        review.setKept(url, false)
                    } label: {
                        Label("Reject", systemImage: "xmark").font(Theme.ui(11))
                    }
                    .buttonStyle(CullReviewButtonStyle(kind: .secondary))
                }
                .padding(.bottom, 16)
            }
        }
        .focusable()
        .focusEffectDisabled()
        .focused($focused)
        .onAppear { focused = true }
        .onKeyPress(keys: [.upArrow, .downArrow, .leftArrow, .rightArrow, .escape], phases: [.down, .repeat]) { press in
            guard press.modifiers.isDisjoint(with: [.command, .option, .control]) else { return .ignored }
            switch press.key {
            case .upArrow: review.setKept(url, true)
            case .downArrow: review.setKept(url, false)
            case .leftArrow: step(-1)
            case .rightArrow: step(1)
            case .escape: photoURL = nil
            default: return .ignored
            }
            return .handled
        }
        .onKeyPress(characters: CharacterSet(charactersIn: "zZgG")) { press in
            switch press.characters.lowercased() {
            case "z": zoomed.toggle()
            case "g": grid.toggle()
            default: return .ignored
            }
            return .handled
        }
        .task(id: url) {
            image = nil
            let maxPixels = 2048
            let task = Task.detached(priority: .utility) {
                EditorModel.thumbnail(url, maxPixels: maxPixels)?.0
            }
            let result = await withTaskCancellationHandler { await task.value } onCancel: { task.cancel() }
            guard !Task.isCancelled else { return }
            image = result
            zoomed = false
        }
    }

    private func step(_ delta: Int) {
        review.moveFocus(by: delta)
        if let next = review.focusedPhoto {
            photoURL = next
        }
    }
}

// MARK: - Buttons

private struct CullReviewButtonStyle: ButtonStyle {
    enum Kind { case primary, secondary }

    let kind: Kind

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .padding(.horizontal, 9).padding(.vertical, 4)
            .foregroundStyle(kind == .primary ? Theme.onAccent : Theme.label)
            .background(kind == .primary ? Theme.accent : Theme.panel,
                        in: Capsule(style: .continuous))
            .overlay(Capsule().stroke(Theme.line, lineWidth: kind == .primary ? 0 : 1))
            .opacity(configuration.isPressed ? 0.7 : 1)
            .contentShape(Capsule())
    }
}
