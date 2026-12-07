import AppKit
import SwiftUI

/// A standalone planner window: photos come in from the open panel or the
/// Library's selection; posts go out as numbered JPEGs.
@MainActor final class SocialPlannerWindowController: NSWindowController {
    init(model: SocialPlannerModel) {
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1280, height: 840),
                              styleMask: [.titled, .closable, .miniaturizable, .resizable],
                              backing: .buffered, defer: false)
        window.title = "Instagram Planner"
        window.minSize = NSSize(width: 1120, height: 720)
        window.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: SocialPlannerView(model: model))
        host.sizingOptions = []
        window.contentView = host
        window.center()
        super.init(window: window)
        window.setFrameAutosaveName("instagram-planner")
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
}
