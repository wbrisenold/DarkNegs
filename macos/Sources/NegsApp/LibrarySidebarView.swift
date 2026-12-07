import AppKit
import SwiftUI

/// The Library catalog rail: marks, folders, face clusters, cull filters and
/// Statistics. The workspace owns page and dialog state; this view only
/// presents it and routes commands.
struct LibrarySidebarView: View {
    @Bindable var library: MediaLibrary
    @Binding var page: LibraryPage
    let visibleCount: Int
    let folders: [LibraryFolderEntry]
    @Binding var showingNewFolder: Bool
    @Binding var newFolderName: String
    let folderDestinationName: String
    let onReview: () -> Void
    let onOpenFolder: (String) -> Void
    let onNewFolder: (String?) -> Void
    let onImport: (String?) -> Void
    let onCreateFolder: () -> Void
    let onReviewFocus: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Circle().fill(Theme.accent).frame(width: 5, height: 5)
                    Text("NEGS")
                        .font(Theme.text(10, weight: 700)).tracking(1.8)
                        .foregroundStyle(Theme.accent)
                    Spacer(minLength: 0)
                }
                Text(library.rootURL?.lastPathComponent ?? "No source")
                    .font(Theme.ui(13, weight: .semibold)).foregroundStyle(Theme.paper)
                    .lineLimit(1).truncationMode(.middle)
                    .help(library.rootURL?.path ?? "Choose a folder to begin")
                Text("\(library.items.count) photographs")
                    .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 14).padding(.top, 18).padding(.bottom, 14)

            ScrollView {
                VStack(alignment: .leading, spacing: 15) {
                    VStack(alignment: .leading, spacing: 2) {
                        sidebarRow(.all, count: library.count(.all))
                        Button {
                            onReview()
                        } label: {
                            sidebarLabel("Review", symbol: "rectangle.stack", count: visibleCount,
                                         selected: page == .review)
                        }
                        .buttonStyle(.plain)
                        .help("Walk the Library with culling marks (R)")
                        sidebarRow(.unflagged, count: library.count(.unflagged))
                        sidebarRow(.picked, count: library.count(.picked))
                        sidebarRow(.rejected, count: library.count(.rejected))
                        sidebarRow(.unrated, count: library.count(.unrated))
                        if library.count(.missing) > 0 {
                            sidebarRow(.missing, count: library.count(.missing))
                        }
                    }

                                        if library.rootURL != nil {
                        sidebarSection("FOLDERS") {
                            if folders.isEmpty {
                                Text("No folders yet")
                                    .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                                    .padding(.horizontal, 7).padding(.vertical, 4)
                            }
                            ForEach(folders) { folder in
                                Button {
                                    onOpenFolder(folder.path)
                                } label: {
                                    sidebarLabel(folder.name, symbol: "folder", count: folder.count,
                                                 selected: page == .photos && library.folderFilter == folder.path,
                                                 indent: folder.depth)
                                }
                                .buttonStyle(.plain)
                                .help(folder.path)
                                .contextMenu {
                                    Button("New Folder Here…") { onNewFolder(folder.path) }
                                    Button("Import Photos Here…") { onImport(folder.path) }
                                    Divider()
                                    Button("Show in Finder", systemImage: "folder") {
                                        if let url = library.folderURL(for: folder.path) {
                                            NSWorkspace.shared.activateFileViewerSelecting([url])
                                        }
                                    }
                                }
                            }
                            LibraryAddActions(
                                presentation: .sidebar,
                                hasRoot: library.rootURL != nil,
                                isImporting: library.isImporting,
                                importPhotos: { onImport(library.folderFilter) },
                                newFolder: { onNewFolder(library.folderFilter) })
                            .padding(.horizontal, 7).padding(.top, 4)
                        }
                    }

                    if !library.people.isEmpty {
                        sidebarSection("PEOPLE") {
                            ForEach(library.people) { person in
                                Button {
                                    page = .photos
                                    library.showPerson(person.id)
                                } label: {
                                    sidebarLabel(MediaLibrary.personLabel(person.id), symbol: "person.crop.square",
                                                 count: person.count,
                                                 selected: page == .photos && library.personFilter == person.id)
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }

                    sidebarSection("CULL") {
                        ForEach(CullFilter.allCases) { filter in
                            cullRow(filter, count: library.count(filter))
                        }
                        if !library.reviewFilters.isEmpty {
                            Button("Clear Cull Filters") {
                                library.reviewFilters = []
                                library.pruneSelection()
                            }
                            .buttonStyle(LibraryTextButton())
                            .padding(.horizontal, 6)
                        }
                    }

                    sidebarSection("INSIGHTS") {
                        Button {
                            library.beginStatistics()
                            page = .statistics
                        } label: {
                            sidebarLabel("Statistics", symbol: "chart.bar.xaxis", count: nil,
                                         selected: page == .statistics)
                        }
                        .buttonStyle(.plain)
                        .disabled(library.rootURL == nil)
                    }
                }
                .padding(.horizontal, 8)
                .padding(.bottom, 20)
            }
            .scrollIndicators(.hidden)

            Spacer(minLength: 0)
            HStack(spacing: 7) {
                Circle()
                    .fill(library.isAnalyzing ? Theme.accent : library.analyzedCount > 0 ? Theme.accent.opacity(0.55) : Theme.track)
                    .frame(width: 5, height: 5)
                Text(library.isImporting ? "Importing…" : "\(library.analyzedCount)/\(library.items.count) analyzed")
                    .font(Theme.ui(9)).foregroundStyle(Theme.dim).monospacedDigit()
                Spacer(minLength: 0)
                Button {
                    onImport(library.folderFilter)
                } label: {
                    Image(systemName: "square.and.arrow.down").font(.system(size: 10, weight: .medium))
                        .frame(width: 20, height: 20)
                }
                .buttonStyle(.plain).foregroundStyle(Theme.dim)
                .disabled(library.rootURL == nil || library.isImporting)
                .help("Import Photos…")
                Button {
                    onNewFolder(library.folderFilter)
                } label: {
                    Image(systemName: "folder.badge.plus").font(.system(size: 10, weight: .medium))
                        .frame(width: 20, height: 20)
                }
                .buttonStyle(.plain).foregroundStyle(Theme.dim)
                .disabled(library.rootURL == nil)
                .help("New Folder…")
                Button {
                    Task { await library.scan() }
                } label: {
                    Image(systemName: "arrow.clockwise").font(.system(size: 10, weight: .medium))
                        .frame(width: 20, height: 20)
                }
                .buttonStyle(.plain).foregroundStyle(Theme.dim)
                .disabled(library.rootURL == nil || library.isLoading)
                .help("Rescan")
            }
            .padding(.horizontal, 14).padding(.vertical, 9)
            .overlay(alignment: .top) { Rectangle().fill(Theme.line).frame(height: 1) }
        }
        .background(Theme.panel)
        .alert("New Folder", isPresented: $showingNewFolder) {
            TextField("Folder name", text: $newFolderName)
            Button("Create") { onCreateFolder() }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(folderDestinationName)
        }
    }

    private func sidebarSection<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
                .font(Theme.text(8.5, weight: 700)).tracking(1.3)
                .foregroundStyle(Theme.dim.opacity(0.8))
                .padding(.horizontal, 7).padding(.bottom, 3)
            content()
        }
    }

    private func sidebarRow(_ filter: LibraryFilter, count: Int) -> some View {
        Button {
            page = .photos
            library.clearFilters()
            library.filter = filter
            library.pruneSelection()
        } label: {
            sidebarLabel(filter.title, symbol: filter.symbol, count: count,
                         selected: page == .photos && library.filter == filter && !library.hasBrowseFilter)
        }
        .buttonStyle(.plain)
    }

    private func sidebarLabel(_ title: String, symbol: String, count: Int?, selected: Bool,
                              indent: Int = 0) -> some View {
        HStack(spacing: 8) {
            Image(systemName: symbol)
                .font(.system(size: 10, weight: .medium))
                .frame(width: 14)
                .foregroundStyle(selected ? Theme.accent : Theme.dim)
            Text(title).lineLimit(1)
            Spacer(minLength: 4)
            if let count {
                Text("\(count)").font(Theme.ui(9)).foregroundStyle(Theme.dim).monospacedDigit()
            }
        }
        .foregroundStyle(selected ? Theme.paper : Theme.label)
        .padding(.leading, 7 + CGFloat(indent) * 9).padding(.trailing, 7).padding(.vertical, 5.5)
        .background(selected ? Theme.card : .clear,
                    in: RoundedRectangle(cornerRadius: 5, style: .continuous))
        .contentShape(Rectangle())
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private func cullRow(_ filter: CullFilter, count: Int) -> some View {
        let active = library.reviewFilters.contains(filter) && page != .statistics
        return Button {
            if page != .review { page = .photos }
            if library.reviewFilters.contains(filter) {
                library.reviewFilters.remove(filter)
            } else {
                library.reviewFilters.insert(filter)
            }
            library.pruneSelection()
            if page == .review { onReviewFocus() }
        } label: {
            HStack(spacing: 8) {
                Image(systemName: filter.symbol)
                    .font(.system(size: 10))
                    .frame(width: 14)
                    .foregroundStyle(active ? Theme.warn : Theme.dim)
                Text(filter.title).lineLimit(1)
                Spacer(minLength: 4)
                Text("\(count)").font(Theme.ui(9)).foregroundStyle(Theme.dim).monospacedDigit()
            }
            .foregroundStyle(active ? Theme.paper : Theme.label)
            .padding(.horizontal, 7).padding(.vertical, 5.5)
            .background(active ? Theme.warn.opacity(0.11) : .clear,
                        in: RoundedRectangle(cornerRadius: 5, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(active ? .isSelected : [])
    }
}
