import AppKit
import SwiftUI

// Settings in the T2 · Label look, as "B · Index" in design/proposals/r19-settings.html:
// the title band over the inspector's tabs (Photographs, Defaults, Speed,
// Upkeep, Look), each a short page of the inspector's rows. The window opens
// fitted to its page and can be resized; a tall page scrolls.

/// Settings' pages, in the order of their tabs.
enum SettingsTab: String, CaseIterable {
    case photographs = "Photographs", defaults = "Defaults", speed = "Speed", upkeep = "Upkeep", look = "Look"

    var symbol: String {
        switch self {
        case .photographs: "photo"
        case .defaults: "slider.horizontal.3"
        case .speed: "speedometer"
        case .upkeep: "wrench.and.screwdriver"
        case .look: "paintpalette"
        }
    }
}

/// The Settings window: Newsreader's title in the 38 pt band over the tabs,
/// no toolbar, and the keyboard focus box rather than the system's ring.
@MainActor final class SettingsWindowController: NSWindowController {
    static let width: CGFloat = 440
    private let band = TitleBand()
    private let host: NSHostingView<SettingsView>

    init(updates: UpdateController, model: EditorModel, removeAppData: @escaping () -> Void) {
        host = NSHostingView(rootView: SettingsView(updates: updates, model: model, removeAppData: removeAppData))
        host.sizingOptions = []
        host.safeAreaRegions = []
        host.identifier = InkKeyLoop.inspectorIdentifier
        let window = SettingsWindow(contentRect: NSRect(x: 0, y: 0, width: Self.width, height: 520),
                                    styleMask: [.titled, .closable, .resizable, .fullSizeContentView], backing: .buffered, defer: true)
        window.contentMinSize = NSSize(width: Self.width, height: 320)
        window.title = "Settings"
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.titlebarSeparatorStyle = .none
        // As in the editing window: an empty compact toolbar puts the
        // traffic lights in the middle of the 38 pt band.
        let toolbar = NSToolbar(identifier: "settings-title")
        toolbar.allowsUserCustomization = false
        if #available(macOS 15, *) {
            toolbar.allowsDisplayModeCustomization = false
        }
        window.toolbar = toolbar
        window.toolbarStyle = .unifiedCompact
        window.isReleasedWhenClosed = false
        window.isRestorable = false
        band.showsStudioControls = false
        band.title = "Settings"
        let frame = EditorFrameView(band: band, content: host)
        Theme.follow(frame) { [weak window, weak frame] in
            window?.backgroundColor = Theme.NS.panel
            frame?.layer?.backgroundColor = Theme.NS.panel.cgColor
        }
        frame.addSubview(host)
        frame.addSubview(band)
        window.contentView = frame
        super.init(window: window)
        host.rootView.resize = { [weak self] height in self?.fit(contentHeight: height) }
        window.center()
    }

    @available(*, unavailable)
    required init?(coder _: NSCoder) {
        fatalError("init(coder:) is not supported")
    }

    /// Sizes the window to the page under the band, keeping its top edge
    /// where it is, as the system's Settings windows do between panes. Pages
    /// taller than the screen open at the screen's height and scroll; the
    /// window is resizable, and a live resize never fights the measurement.
    private func fit(contentHeight: CGFloat) {
        guard let window, !window.inLiveResize else { return }
        let available = (window.screen ?? NSScreen.main)?.visibleFrame.height ?? 900
        let height = min(ceil(contentHeight), max(available - 48, 320)) + Theme.Size.titleBar
        let width = window.frame.width
        let content = NSSize(width: width, height: height)
        var frame = window.frameRect(forContentRect: NSRect(origin: .zero, size: content))
        guard abs(frame.height - window.frame.height) > 0.5 else { return }
        frame.origin = NSPoint(x: window.frame.minX, y: window.frame.maxY - frame.height)
        window.setFrame(frame, display: true, animate: window.isVisible)
    }
}

/// Notes keyboard use for the focus box, and Tab from nothing focused
/// moves to the page's first control (⇧Tab its last), as in the inspector.
@MainActor final class SettingsWindow: NSWindow {
    /// Opens with nothing focused: AppKit would give the first tab the keys,
    /// and with them the focus box, before anyone pressed Tab.
    override func makeKeyAndOrderFront(_ sender: Any?) {
        let opening = !isVisible
        super.makeKeyAndOrderFront(sender)
        if opening {
            makeFirstResponder(nil)
        }
    }

    override func sendEvent(_ event: NSEvent) {
        InputMode.shared.note(event)
        if event.type == .keyDown, event.keyCode == 48, event.modifierFlags.isDisjoint(with: [.command, .control, .option]),
           !(firstResponder is NSText), (firstResponder as? NSView).flatMap(InkKeyLoop.root(of:)) == nil,
           let root = (contentView as? EditorFrameView)?.content,
           InkKeyLoop.advance(in: root, from: nil, forward: !event.modifierFlags.contains(.shift))
        {
            return
        }
        super.sendEvent(event)
    }
}

struct SettingsView: View {
    @ObservedObject var updates: UpdateController
    var model: EditorModel
    var removeAppData: () -> Void
    /// Called with the page's height, for the window to fit it.
    var resize: (CGFloat) -> Void = { _ in }
    @AppStorage("settingsTab") private var tab = SettingsTab.photographs
    @AppStorage(ViewerSheet.key) private var sheet = ViewerSheet.theme
    @State private var thumbnailBytes: Int?
    @State private var emptyingThumbnails = false
    @State private var lightroomBytes: [LightroomKind: Int] = [:]
    @State private var deletingSent = false
    @State private var openAIAPIKey = ""
    @State private var openAIKeySaved = OpenAIImageInpainting.hasAPIKey
    @State private var openAIKeyMessage = ""
    @State private var showingLayout = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 24) {
                ForEach(SettingsTab.allCases, id: \.self) { item in
                    TabWord(title: item.rawValue, symbol: item.symbol, chosen: tab == item) { tab = item }
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, Theme.Size.gutter)
            .padding(.top, 8)
            .frame(height: Theme.Size.tabRow, alignment: .top)
            .overlay(alignment: .bottom) { InkRule() }
            .accessibilityElement(children: .contain)
            .accessibilityLabel("Settings tabs")
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 0) {
                    switch tab {
                    case .photographs: photographs
                    case .defaults: newPhotoDefaults
                    case .speed: speed
                    case .upkeep: upkeep
                    case .look: look
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.bottom, Theme.Size.gutter)
                .fixedSize(horizontal: false, vertical: true)
                .onGeometryChange(for: CGFloat.self, of: \.size.height) { resize($0) }
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .frame(minWidth: SettingsWindowController.width, maxWidth: .infinity, alignment: .top)
        .frame(maxHeight: .infinity, alignment: .top)
        .background(Theme.panel)
        .environment(\.colorScheme, Theme.colorScheme)
    }

    // MARK: Photographs: how films are listed, kept and remembered

    @ViewBuilder private var photographs: some View {
        InkSection(title: "Films") {
            ChoiceRow(title: "Fotufilm films", items: FotufilmFilms.allCases.map { .option($0.title, tag: $0.rawValue) },
                      selection: model.fotufilmFilms.rawValue) { model.fotufilmFilms = FotufilmFilms(rawValue: $0) ?? .all }
            HintText(
                "Films ported from Fotufilm. From datasheets hides the eight it models from sample photographs rather than the manufacturer’s data. Photos already using a hidden film keep it."
            )
        }
        InkSection(title: "Changing film") {
            TickRow(title: "Keep paper when changing film", isOn: Binding(
                get: { model.previews.keepPaper }, set: { model.setKeepPaper($0) }
            ))
            HintText("Leave the paper as it is when you choose another film, instead of switching to the paper made for that film.")
        }
        InkSection(title: "Edits") {
            TickRow(title: "Save ratings and edits next to photos", isOn: Binding(
                get: { model.sidecarsEnabled }, set: { model.sidecarsEnabled = $0 }
            ))
            HintText(model.sidecarsEnabled
                ? "Each photo remembers its own edits in a small file beside it, such as IMG_0412.CR3.negs, which travels with the folder. A photo you haven’t edited starts with the defaults on the Defaults tab, default Prep and Lab settings and no border; the Image Size and output colour stay."
                : "Ratings and edits won’t be saved. Reopening a photo starts from the defaults.")
        }
    }

    // MARK: Defaults: what a new photograph starts with

    @ViewBuilder private var newPhotoDefaults: some View {
        let slide = model.films.first { $0.id == model.newPhotoFilm }?.positive ?? false
        InkSection(title: "New photographs") {
            ChoiceRow(
                title: "Film",
                items: Self.items(StockGroup.films(model.listedFilms(keeping: [model.newPhotoFilm]), papers: model.papers)),
                selection: model.newPhotoFilm
            ) { model.setNewPhotoFilm($0) }
                .inkDisabled(model.films.isEmpty)
            if slide {
                // A slide is scanned, without a paper: struck through, as under the photograph.
                StruckRow(title: "Paper", value: model.papers.first { $0.id == model.newPhotoPaper }?.name ?? model.newPhotoPaper)
                HintText("not printed — scanning the film")
            } else {
                ChoiceRow(title: "Paper", items: Self.items(model.paperGroups), selection: model.newPhotoPaper) {
                    model.setNewPhotoPaper($0)
                }
                .inkDisabled(model.papers.isEmpty)
            }
            HintText(
                "A photo you haven’t edited opens with this film and paper, and its thumbnail shows them. Photos you’ve edited keep their own."
            )
            let formatMM = model.newPhotoFilmFormat
            ChoiceRow(title: "Film format",
                      items: FilmFormatPicker.formats.map { .option($0.name, tag: "\(Int($0.mm))") },
                      selection: FilmFormatPicker.formats.first { abs($0.mm - formatMM) < 0.05 }
                          .map { "\(Int($0.mm))" } ?? "35") { tag in
                if let mm = Double(tag) { model.newPhotoFilmFormat = mm }
            }
            HintText(
                "The film frame's long edge, in millimetres. It sets the scale of grain and halation: 35 mm is the engine's default, 56 mm covers 6×4.5 and 6×6, 120 mm is 4×5. Existing edited photos keep their own."
            )
            ChoiceRow(title: "Spectral upsampling", items: [
                .option("Arctic 2026 (Beta 04)", tag: "arctic2026beta04"),
                .option("Hanatos 2025", tag: "hanatos2025"),
                .option("Mallett 2019", tag: "mallett2019"),
            ], selection: model.newPhotoSpectralMethod) { model.newPhotoSpectralMethod = $0 }
            HintText(
                "Sets how RGB colours become film-exposure spectra for new photographs. Existing edited photos keep their chosen method."
            )
            ChoiceRow(title: "RAW decoder", items: [
                .option("Automatic", tag: "auto"),
                .option("Apple RAW", tag: "apple"),
                .option("FlashRaw", tag: "flashraw"),
                .option("rawler", tag: "rawler"),
            ], selection: model.defaultRawDecoder) { model.defaultRawDecoder = $0 }
            HintText(
                "Which RAW developer reads a new photograph. Automatic uses Apple RAW where it reads the file and falls back to rawler; FlashRaw and rawler are portable developers with their own demosaic and colour. Existing edited photos keep the decoder saved with them, and you can change it per photo in the Inspector."
            )
            TickRow(title: "Match to camera brightness", isOn: Binding(
                get: { model.autoPlaceNewImages }, set: { model.autoPlaceNewImages = $0 }
            ))
            HintText(
                "New photographs start with Prep › Match camera brightness on: a RAW develops about as bright as the camera's own preview, a JPEG or TIFF as the file itself."
            )
        }
    }

    // MARK: Look: the theme and the sheet behind the photograph (round 28)

    @ViewBuilder private var look: some View {
        InkSection(title: "Theme") {
            ThemePicker()
            HintText(ThemeStore.shared.theme.hint)
        }
        InkSection(title: "Viewer") {
            ChoiceRow(title: "Sheet", items: ViewerSheet.allCases.map { .option($0.title, tag: $0.rawValue) },
                      selection: sheet.rawValue) { sheet = ViewerSheet(rawValue: $0) ?? .theme }
            HintText(
                "The colour behind the photograph. Theme’s own follows the theme; a grey is fairer for judging a photograph. The caption and the label under it change their ink to suit."
            )
        }
        InkSection(title: "Inspector") {
            ButtonRow {
                FigureText(figure: "Tabs and sections")
            } button: {
                Button("Arrange…") { showingLayout = true }
                    .buttonStyle(OutlinedButtonStyle())
            }
            HintText(
                "Choose the order of the inspector’s tabs, and of the sections inside each tab. Nothing here changes a photograph."
            )
        }
        .sheet(isPresented: $showingLayout) { InspectorLayoutEditor() }
    }

    // MARK: Speed

    @ViewBuilder private var speed: some View {
        InkSection(title: "Previews") {
            TickRow(title: "Film, paper and preset previews", isOn: Binding(
                get: { model.previews.enabled }, set: { model.setPreviews($0) }
            ))
            HintText("Show each film, paper and preset on your photograph. Turn off to use simple menus and lists on slower computers.")
            TickRow(title: "Limit preview to 12 MP", isOn: Binding(
                get: { model.limitsPreview }, set: { model.limitsPreview = $0 }
            ))
            HintText("Develops the preview faster on large photographs. Export keeps the full Image Size.")
        }
        InkSection(title: "Export") {
            TickRow(title: "Use less memory for export", isOn: Binding(
                get: { model.lowMemoryExport }, set: { model.lowMemoryExport = $0 }
            ))
            HintText("Develops the grain one colour at a time. Same result, less memory, longer export.")
        }
    }

    // MARK: Upkeep: updates, the thumbnail cache, app data

    @ViewBuilder private var upkeep: some View {
        InkSection(title: "Updates") {
            if updates.configured {
                TickRow(title: "Automatically check for updates", isOn: Binding(
                    get: { updates.automaticChecks }, set: { updates.setAutomaticChecks($0) }
                ))
                HintText("Updates are installed only when you choose to restart Negs.")
                ButtonRow {
                    if let lastCheck = updates.lastCheck {
                        FigureText(lead: "Last checked", figure: lastCheck.formatted(date: .abbreviated, time: .shortened))
                    }
                } button: {
                    Button("Check for Updates…", action: updates.check).buttonStyle(OutlinedButtonStyle())
                        .inkDisabled(!updates.canCheck)
                }
                if let error = updates.configurationError {
                    HintText(error, warning: true)
                }
            } else {
                ReadoutRow(title: "Updates are not configured for this build.", value: "")
                HintText("Install a release build to receive updates.")
            }
        }
        InkSection(title: "Thumbnails") {
            ButtonRow {
                FigureText(
                    figure: thumbnailBytes.map { ByteCountFormatter.string(fromByteCount: Int64($0), countStyle: .file) } ?? "…",
                    trail: "of 1 GB"
                )
            } button: {
                Button("Empty Thumbnail Cache") {
                    Task {
                        emptyingThumbnails = true
                        await model.emptyThumbnailCache()
                        thumbnailBytes = await model.thumbnailCacheSize()
                        emptyingThumbnails = false
                    }
                }
                .buttonStyle(OutlinedButtonStyle())
                .inkDisabled(emptyingThumbnails || thumbnailBytes == 0)
            }
            HintText(
                "The strip and grid show each photograph as developed; the least recently shown are removed first. Emptied, the open folder’s are developed again in the background."
            )
        }
        .task { thumbnailBytes = await model.thumbnailCacheSize() }
        InkSection(title: "GPT Image erase") {
            SecureField("OpenAI API key", text: $openAIAPIKey)
                .textFieldStyle(.roundedBorder)
                .textContentType(.password)
                .privacySensitive()
            ButtonRow {
                FigureText(figure: openAIKeySaved ? "Saved in Keychain" : "No key saved",
                           trail: openAIKeyMessage)
            } button: {
                HStack(spacing: 8) {
                    Button("Save Key") {
                        do {
                            try OpenAIImageInpainting.saveAPIKey(openAIAPIKey)
                            openAIAPIKey = ""
                            openAIKeySaved = true
                            openAIKeyMessage = ""
                        } catch { openAIKeyMessage = error.localizedDescription }
                    }
                    .buttonStyle(OutlinedButtonStyle())
                    .inkDisabled(openAIAPIKey.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    Button("Remove") {
                        do {
                            try OpenAIImageInpainting.deleteAPIKey()
                            openAIAPIKey = ""
                            openAIKeySaved = false
                            openAIKeyMessage = ""
                        } catch { openAIKeyMessage = error.localizedDescription }
                    }
                    .buttonStyle(OutlinedButtonStyle())
                    .inkDisabled(!openAIKeySaved)
                }
            }
            HintText(
                "The key stays in macOS Keychain. GPT Image sends a cropped image and mask to OpenAI only when selected and run. API billing is separate from ChatGPT."
            )
        }
        InkSection(title: "App data") {
            ButtonRow {
                EmptyView()
            } button: {
                Button("Remove All App Data and Quit…", role: .destructive, action: removeAppData).buttonStyle(OutlinedButtonStyle())
                    .inkDisabled(model.saving || model.exporting || updates.installing || updates.sessionInProgress)
            }
            if model.saving || model.exporting {
                HintText("Wait for the current save or export to finish before removing app data.", reason: true)
            } else if updates.sessionInProgress || updates.installing {
                HintText("Finish or close the update dialog before removing app data.", reason: true)
            }
            HintText("Removes settings, the saved editing session, and caches. Your original photographs and exported images are kept.")
        }
    }

    /// Ticket 48: the copies sent to Lightroom, with their size and a button
    /// to delete them. Shown with Lightroom installed or copies left.
    @ViewBuilder private var lightroom: some View {
        let kinds = LightroomKind.allCases.filter { model.lightroomKinds.contains($0) || (lightroomBytes[$0] ?? 0) > 0 }
        if !kinds.isEmpty {
            InkSection(title: "Lightroom") {
                ForEach(kinds, id: \.self) { kind in
                    let bytes = lightroomBytes[kind]
                    ButtonRow {
                        FigureText(lead: kinds.count > 1 ? kind.title : nil,
                                   figure: bytes.map { ByteCountFormatter.string(fromByteCount: Int64($0), countStyle: .file) } ?? "…",
                                   trail: "sent")
                    } button: {
                        Button(kind == .cloud ? "Delete Sent Copies" : "Delete Copies…") { deleteSent(kind) }
                            .buttonStyle(OutlinedButtonStyle())
                            .inkDisabled(deletingSent || (bytes ?? 0) == 0 || model.batch?.running == true)
                    }
                    HintText(kind == .cloud
                        ? "Open in Lightroom sends full-size 16-bit TIFFs. Each is deleted once Lightroom has copied it into its library, or after a week."
                        :
                        "Lightroom Classic adds the TIFFs in “Negs for Lightroom” in Pictures where they are, so Negs never deletes them. Delete them only once Classic no longer needs them.",
                        warning: kind == .classic)
                }
            }
            .task { await measureSent() }
        }
    }

    private func measureSent() async {
        let sizes = await Task.detached(priority: .utility) {
            Dictionary(uniqueKeysWithValues: LightroomKind.allCases.compactMap { kind in
                Lightroom.size(of: kind.folder).map { (kind, $0) }
            })
        }.value
        lightroomBytes = sizes
    }

    private func deleteSent(_ kind: LightroomKind) {
        Task {
            if kind == .classic {
                let answer = await model.ask(AppAlert(
                    title: "Delete the TIFFs sent to Lightroom Classic?",
                    detail: "Lightroom Classic may still use them: photos it added from “Negs for Lightroom” go missing there.",
                    buttons: [.init(title: "Delete", role: .destructive), .init(title: "Cancel", role: .cancel)]
                ))
                guard answer.button == 0 else { return }
            }
            deletingSent = true
            await Task.detached(priority: .userInitiated) { Lightroom.deleteSent(in: kind.folder) }.value
            await measureSent()
            deletingSent = false
        }
    }

    /// A stock menu's items, one section per group.
    static func items(_ groups: [StockGroup]) -> [ChoiceItem] {
        groups.flatMap { group in [ChoiceItem.header(group.title)] + group.stocks.map { .stock($0.name, tag: $0.id, help: $0.guidance) } }
    }
}

/// Settings › Look › Arrange…: the inspector's tabs and the sections inside
/// them. A sheet keeps a long list on a small screen; nothing of it shows in
/// the inspector itself.
private struct InspectorLayoutEditor: View {
    @Environment(\.dismiss) private var dismiss
    @AppStorage(InspectorOrder.tabsKey) private var tabOrder = ""
    @AppStorage(InspectorOrder.blocksKey) private var blockOrder = ""
    @AppStorage("inspectorLayoutTab") private var chosen = InspectorTab.exposure

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline) {
                Text("Inspector Layout").font(Theme.text(18, italic: true)).foregroundStyle(Theme.paper)
                Spacer(minLength: 8)
                Button("Done") { dismiss() }.buttonStyle(OutlinedButtonStyle())
            }
            .padding(.horizontal, Theme.Size.gutter)
            .padding(.top, 14)
            .padding(.bottom, 10)
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    let tabs = InspectorOrder.tabs(tabOrder)
                    InkSection(title: "Tabs") {
                        ForEach(Array(tabs.enumerated()), id: \.element) { index, item in
                            OrderRow(title: item.title, symbol: item.symbol,
                                     canMoveUp: index > 0, canMoveDown: index < tabs.count - 1,
                                     up: { move(tabs, index, -1) }, down: { move(tabs, index, 1) })
                        }
                        HintText("The words above the adjustments, in this order.")
                    }
                    InkSection(title: "Sections") {
                        ChoiceRow(title: "Tab", items: InspectorTab.allCases.map { .option($0.title, tag: $0.rawValue) },
                                  selection: chosen.rawValue,
                                  help: "Which tab’s sections to arrange.") {
                            chosen = InspectorTab(rawValue: $0) ?? .exposure
                        }
                        let blocks = InspectorOrder.blocks(blockOrder, in: chosen)
                        ForEach(Array(blocks.enumerated()), id: \.element) { index, block in
                            OrderRow(title: block.title, symbol: nil,
                                     canMoveUp: index > 0, canMoveDown: index < blocks.count - 1,
                                     up: { moveBlocks(blocks, index, -1) }, down: { moveBlocks(blocks, index, 1) })
                        }
                        HintText("Sections scroll in this order inside \(chosen.title), which has \(blocks.count).")
                        ButtonRow {
                            EmptyView()
                        } button: {
                            Button("Reset Order") {
                                tabOrder = ""
                                blockOrder = ""
                            }
                            .buttonStyle(OutlinedButtonStyle())
                            .inkDisabled(tabOrder.isEmpty && blockOrder.isEmpty)
                        }
                    }
                }
            }
            .scrollIndicators(.automatic)
        }
        .frame(width: 380, height: 520)
        .background(Theme.panel)
        .environment(\.colorScheme, Theme.colorScheme)
    }

    private func move(_ order: [InspectorTab], _ index: Int, _ offset: Int) {
        var moved = order
        let target = index + offset
        guard moved.indices.contains(target) else { return }
        moved.swapAt(index, target)
        tabOrder = moved.map(\.rawValue).joined(separator: ",")
    }

    private func moveBlocks(_ order: [InspectorBlock], _ index: Int, _ offset: Int) {
        var moved = order
        let target = index + offset
        guard moved.indices.contains(target) else { return }
        moved.swapAt(index, target)
        blockOrder = InspectorOrder.storing(blocks: moved, for: chosen, in: blockOrder)
    }
}

/// One item in the layout lists: its name and a step up or down.
private struct OrderRow: View {
    let title: String
    var symbol: String?
    let canMoveUp: Bool
    let canMoveDown: Bool
    let up: () -> Void
    let down: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            if let symbol {
                Image(systemName: symbol).font(.system(size: 11)).foregroundStyle(Theme.dim).frame(width: 16)
            }
            RowLabel(title: title)
            Spacer(minLength: 8)
            Button(action: up) { Image(systemName: "chevron.up") }
                .buttonStyle(.borderless)
                .disabled(!canMoveUp)
                .accessibilityLabel("Move \(title) up")
                .help("Move \(title) up one place")
            Button(action: down) { Image(systemName: "chevron.down") }
                .buttonStyle(.borderless)
                .disabled(!canMoveDown)
                .accessibilityLabel("Move \(title) down")
                .help("Move \(title) down one place")
        }
        .padding(.horizontal, Theme.Size.gutter)
        .frame(minHeight: Theme.Size.row)
        .controlSize(.small)
    }
}

/// A row whose value can't be chosen now: struck through in pencil, in `dim`.
private struct StruckRow: View {
    let title: String
    let value: String

    var body: some View {
        HStack(spacing: 8) {
            RowLabel(title: title)
            Spacer(minLength: 8)
            Text(value).font(Theme.text(14.5)).foregroundStyle(Theme.dim).lineLimit(1)
                .overlay { PencilStroke().pencil().frame(height: 5).offset(y: 1) }
        }
        .padding(.horizontal, Theme.Size.gutter)
        .frame(height: Theme.Size.row)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(title)
        .accessibilityValue("\(value), not printed, scanning the film")
    }
}

/// Something to read at the row's start and an outlined button at its end.
private struct ButtonRow<Lead: View, Trailing: View>: View {
    @ViewBuilder let lead: Lead
    @ViewBuilder let button: Trailing

    var body: some View {
        HStack(spacing: 8) {
            lead
            Spacer(minLength: 8)
            button
        }
        .padding(.horizontal, Theme.Size.gutter)
        .frame(minHeight: Theme.Size.row)
    }
}

/// A figure in the serif, with words before or after it in `dim` italic:
/// "*Last checked* 10 Nov 2026, 21:14", "4,9 MB *of 1 GB*".
private struct FigureText: View {
    var lead: String?
    let figure: String
    var trail: String?

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 5) {
            if let lead {
                Text(lead).font(Theme.text(14.5, italic: true)).foregroundStyle(Theme.dim)
            }
            Text(figure).font(Theme.text(14.5)).foregroundStyle(Theme.paper)
            if let trail {
                Text(trail).font(Theme.text(14.5, italic: true)).foregroundStyle(Theme.dim)
            }
        }
        .lineLimit(1)
        .accessibilityElement(children: .combine)
    }
}
