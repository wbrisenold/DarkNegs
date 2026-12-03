import SwiftUI

/// LumaGrader Photo Studio's Library, vendored unchanged from
/// https://github.com/LumaGrader/photo-studio (GPL-3.0; see
/// LICENSE-LumaGrader.txt). `ContentView` and `LibraryStore` stay internal to
/// this target, so Negs presents the window through this one entry point.
public struct LumaGraderLibraryWorkspace: View {
    @StateObject private var store = LibraryStore()

    public init() {}

    public var body: some View {
        ContentView()
            .environmentObject(store)
            .frame(minWidth: 900, minHeight: 560)
            .preferredColorScheme(.dark)
    }
}
