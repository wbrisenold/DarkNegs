import SwiftUI

/// One owner for Import Photos and New Folder wherever the Library offers
/// them: both menus, the sidebar footer, and an empty folder.
struct LibraryAddActions: View {
    enum Presentation {
        case menu
        case sidebar
        case empty
    }

    let presentation: Presentation
    let hasRoot: Bool
    let isImporting: Bool
    let importPhotos: () -> Void
    let newFolder: () -> Void

    var body: some View {
        switch presentation {
        case .menu:
            Button("Import Photos…", systemImage: "square.and.arrow.down", action: importPhotos)
                .disabled(!hasRoot || isImporting)
            Button("New Folder…", systemImage: "folder.badge.plus", action: newFolder)
                .disabled(!hasRoot)
        case .sidebar:
            HStack(spacing: 8) {
                Button("New Folder…", action: newFolder).disabled(!hasRoot)
                Button("Import Photos…", action: importPhotos).disabled(!hasRoot || isImporting)
            }
            .buttonStyle(LibraryTextButton())
        case .empty:
            HStack(spacing: 8) {
                Button("Import Photos…", action: importPhotos)
                    .buttonStyle(LibraryActionButton(kind: .primary, fill: true))
                    .disabled(!hasRoot || isImporting)
                Button("New Folder…", action: newFolder)
                    .buttonStyle(LibraryActionButton(kind: .secondary))
                    .disabled(!hasRoot)
            }
        }
    }
}
