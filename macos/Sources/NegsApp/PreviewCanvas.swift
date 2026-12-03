import AppKit
import QuartzCore
import SwiftUI

/// AppKit owns scrolling and trackpad magnification, including gesture inertia.
/// Core Animation composites the photograph, so zoom and pan never redraw it.
struct PreviewCanvas: NSViewRepresentable {
    /// An IOSurface or CGImage, scaled to fill the photograph's layout size.
    let image: AnyObject
    let size: CGSize
    let rotation: Int
    /// Mirrored left to right after the crop, before `rotation` (`io.flip`).
    var flip = false
    let crop: CropSettings
    /// The tile's pixels have already been cropped and straightened.
    var cut = false
    let border: BorderSettings?
    let filmTexture: CGImage?
    let filmStrip: FilmStrip?
    var diagnosticOverlay: CGImage?
    var backgroundMaskOverlay: CGImage?
    var backgroundMaskOverlayOpacity: CGFloat = 0.55
    var comparisonImage: AnyObject?
    var wipeFraction: CGFloat = 0.5
    var split: (original: AnyObject, fraction: CGFloat)?
    var inset: CGFloat = ImageScrollView.fitInset
    var click: ((CGFloat) -> Void)?
    var link: ZoomLink?
    let zoomCommand: UUID
    let fit: Bool
    var scale: CanvasScale?
    /// Where the print is on screen, for the caption and label (§4.1, §4.2).
    var geometry: CanvasGeometry?
    /// T is held: the print on screen turns half a turn (`PhotographView.turned`).
    var upsideDown = false
    /// The image is a settled frame, not one rendered at canvas size while a
    /// slider moves or before a discrete edit's export-size render: fitted,
    /// it's shown resampled to the screen's pixels (`FitDownscale`).
    var settled = true
    /// Shares navigation between the two version panels in three-up compare.
    var navigation: CanvasNavigation?
    var navigationSlot: Int?
    /// A double-click on the photograph; true if it's zoomed from fitting.
    var doubleClick: ((_ zoomed: Bool) -> Void)?
    var colorPickTapEnabled = false
    var colorPicked: ((CGPoint) -> Void)?
    var maskPaintingEnabled = false
    var maskBrushSubtract = false
    var maskStrokeBegan: ((CGPoint) -> Void)?
    var maskStrokeChanged: ((CGPoint) -> Void)?
    var maskStrokeEnded: (() -> Void)?
    /// Relight's lights, drawn as draggable handles on the photograph.
    var relight: RelightOverlay?
    var relightDragged: ((_ index: Int, _ aim: Bool, _ point: CGPoint) -> Void)?
    var relightSelected: ((Int) -> Void)?
    /// The drag ended: the whole move is one undo step.
    var relightReleased: (() -> Void)?

    func makeNSView(context _: Context) -> ImageScrollView {
        let scroll = ImageScrollView()
        scroll.contentView = CenteringClipView()
        scroll.hasVerticalScroller = true; scroll.hasHorizontalScroller = true
        scroll.autohidesScrollers = true; scroll.scrollerStyle = .overlay
        scroll.drawsBackground = false
        scroll.allowsMagnification = true; scroll.minMagnification = 0.005; scroll.maxMagnification = 16
        scroll.documentView = PhotographView()
        scroll.setAccessibilityLabel("Photograph preview")
        scroll
            .setAccessibilityHelp(
                "Pinch to zoom, scroll or drag to pan, double-click to fit or, when fitted, to show the grid. Hold T to turn it upside down."
            )
        return scroll
    }

    func updateNSView(_ scroll: ImageScrollView, context _: Context) {
        scale?.view = scroll
        scroll.navigation = navigation
        if let navigationSlot {
            navigation?.register(scroll, slot: navigationSlot)
        }
        scroll.geometry = geometry
        scroll.doubleClick = doubleClick
        scroll.click = click
        scroll.link = link
        link?.register(scroll)
        if scroll.inset != inset { scroll.inset = inset }
        let photo = scroll.documentView as! PhotographView
        let wasPickingColor = photo.colorPickTapEnabled
        photo.colorPickTapEnabled = colorPickTapEnabled
        if wasPickingColor != colorPickTapEnabled {
            photo.window?.invalidateCursorRects(for: photo)
        }
        photo.colorPicked = colorPicked
        photo.maskPaintingEnabled = maskPaintingEnabled
        photo.maskBrushSubtract = maskBrushSubtract
        photo.maskStrokeBegan = maskStrokeBegan
        photo.maskStrokeChanged = maskStrokeChanged
        photo.maskStrokeEnded = maskStrokeEnded
        photo.relightDragged = relightDragged
        photo.relightSelected = relightSelected
        photo.relightReleased = relightReleased
        photo.relight = relight
        let cropped = crop.size(of: size)
        let displaySize = rotation % 2 != 0 ? CGSize(width: cropped.height, height: cropped.width) : cropped
        let documentSize = border.map { border in
            let canvas = border.canvas(for: displaySize, strip: filmStrip)
            return border.instagram ? border.instagramCanvas(for: canvas) : canvas
        } ?? displaySize
        let oldSize = photo.frame.size, oldPhotoSize = photo.displaySize
        let commanded = scroll.lastCommand != zoomCommand
        // A different crop (such as an undone one) is a new picture: fit it.
        let recropped = photo.crop != crop && oldSize.width != 0
        if recropped {
            scroll.fitting = true
        }
        photo.show(image, size: size, rotation: rotation, crop: crop, border: border, filmTexture: filmTexture, filmStrip: filmStrip,
                   diagnosticOverlay: diagnosticOverlay, backgroundMaskOverlay: backgroundMaskOverlay,
                   backgroundMaskOverlayOpacity: backgroundMaskOverlayOpacity,
                   comparisonImage: comparisonImage, wipeFraction: wipeFraction)
        photo.settled = settled
        photo.turned = upsideDown
        photo.split = split
        if oldSize != documentSize {
            if commanded || scroll.fitting || oldSize.width == 0 {
                photo.setFrameSize(documentSize)
            } else if oldPhotoSize != displaySize {
                scroll.keepVisibleContent(resizingDocumentFrom: oldSize, to: documentSize)
            } else {
                // Only the border changed: keep the photograph where it is.
                scroll.keepPhotographInPlace(resizingDocumentFrom: oldSize, to: documentSize)
            }
        }
        if commanded {
            scroll.lastCommand = zoomCommand; scroll.fitting = fit
            scroll.applyZoom()
        } else if oldSize != documentSize || recropped, scroll.fitting {
            scroll.applyZoom()
        }
    }

    /// The photograph's size on the canvas, cropped and turned.
    static func displaySize(_ size: CGSize, rotation: Int, crop: CropSettings) -> CGSize {
        let cropped = crop.size(of: size)
        return rotation % 2 != 0 ? CGSize(width: cropped.height, height: cropped.width) : cropped
    }

    /// The print's size: the photograph in its border.
    static func documentSize(_ size: CGSize, rotation: Int, crop: CropSettings, border: BorderSettings?, filmStrip: FilmStrip?) -> CGSize {
        let displaySize = displaySize(size, rotation: rotation, crop: crop)
        return border.map { border in
            let canvas = border.canvas(for: displaySize, strip: filmStrip)
            return border.instagram ? border.instagramCanvas(for: canvas) : canvas
        } ?? displaySize
    }
}

/// Compare's two canvases zoom and pan together: each at the same multiple
/// of its own fit, showing the same fraction of its photograph.
@MainActor final class ZoomLink {
    private final class Entry { weak var view: ImageScrollView?; init(_ view: ImageScrollView) {
        self.view = view
    } }
    private var entries: [Entry] = []
    private var following = false

    func register(_ view: ImageScrollView) {
        entries.removeAll { $0.view == nil }
        if !entries.contains(where: { $0.view === view }) {
            entries.append(Entry(view))
        }
    }

    /// `view` was zoomed or panned by hand: the others follow.
    func moved(_ view: ImageScrollView) {
        guard !following, let state = view.linkState else { return }
        following = true
        defer { following = false }
        for entry in entries {
            if let other = entry.view, other !== view {
                other.follow(state)
            }
        }
    }
}

/// How many screen pixels a pixel of the photograph covers at the canvas's
/// zoom. A render this much smaller than the photograph looks the same on screen.
@MainActor final class CanvasScale {
    fileprivate weak var view: ImageScrollView?
    /// Stands in for the canvas in tests, which have no window.
    var fixed: CGFloat?
    var screenPixelsPerPhotoPixel: CGFloat? {
        if let fixed {
            return fixed
        }
        guard let view, let window = view.window, view.magnification > 0 else { return nil }
        return view.magnification * window.backingScaleFactor
    }

    func zoom(by factor: CGFloat) {
        view?.zoom(by: factor)
    }
}

/// Keeps Version 1 and Version 2 on the same zoom and image location.
@MainActor final class CanvasNavigation {
    private final class WeakScroll {
        weak var view: ImageScrollView?
        init(_ view: ImageScrollView) {
            self.view = view
        }
    }

    private var views: [Int: WeakScroll] = [:]
    private var isSynchronizing = false

    func register(_ view: ImageScrollView, slot: Int) {
        guard (1 ... 2).contains(slot) else { return }
        views[slot] = WeakScroll(view)
        view.navigation = self
    }

    func synchronize(from source: ImageScrollView) {
        guard !isSynchronizing, let document = source.documentView,
              document.frame.width > 0, document.frame.height > 0 else { return }
        let visible = source.documentVisibleRect
        let x = min(max(visible.midX / document.frame.width, 0), 1)
        let y = min(max(visible.midY / document.frame.height, 0), 1)
        isSynchronizing = true
        defer { isSynchronizing = false }
        for weakView in views.values {
            guard let view = weakView.view, view !== source,
                  let targetDocument = view.documentView,
                  targetDocument.frame.width > 0, targetDocument.frame.height > 0 else { continue }
            view.matchNavigation(magnification: source.magnification,
                                 center: CGPoint(x: x * targetDocument.frame.width,
                                                 y: y * targetDocument.frame.height))
        }
    }
}

final class CenteringClipView: NSClipView {
    override func constrainBoundsRect(_ proposedBounds: NSRect) -> NSRect {
        var bounds = super.constrainBoundsRect(proposedBounds)
        guard let documentView else { return bounds }
        if bounds.width > documentView.frame.width {
            bounds.origin.x = (documentView.frame.width - bounds.width) / 2
        }
        if bounds.height > documentView.frame.height {
            bounds.origin.y = (documentView.frame.height - bounds.height) / 2
        }
        return bounds
    }
}

/// The print's rectangle on the canvas, cut to what's on screen, in the
/// scroll view's top-left coordinates. Zoomed in, it's the whole viewport,
/// so scrolling doesn't move the caption or the label.
@MainActor @Observable final class CanvasGeometry {
    private(set) var print = CGRect.zero
    /// The scroll view's size.
    private(set) var viewport = CGSize.zero
    private(set) var zoomed = false
    /// The canvas on screen: only its reports count. When the develop
    /// replaces the stand-in, SwiftUI keeps the stand-in's scroll view in
    /// the window for a few passes, and until a menu opened by a click
    /// closes. Both reporting, a print a point apart, they took turns until
    /// AppKit gave up on the window's layout and the app crashed (0.20.1).
    @ObservationIgnored weak var reporter: ImageScrollView?

    func update(from view: ImageScrollView, print: CGRect, viewport: CGSize, zoomed: Bool) {
        if reporter == nil {
            reporter = view
        }
        guard view === reporter else { return }
        update(print: print, viewport: viewport, zoomed: zoomed)
    }

    private func update(print: CGRect, viewport: CGSize, zoomed: Bool) {
        // Whole points: sub-point scroll jitter never reaches SwiftUI.
        let print = print.integral
        if print != self.print {
            self.print = print
        }
        if viewport != self.viewport {
            self.viewport = viewport
        }
        if zoomed != self.zoomed {
            self.zoomed = zoomed
        }
    }
}

final class ImageScrollView: NSScrollView {
    var lastCommand: UUID?
    var fitting = true {
        didSet {
            if fitting != oldValue {
                photograph?.refreshSharp()
            }
        }
    }

    weak var navigation: CanvasNavigation?
    weak var link: ZoomLink?
    private var photograph: PhotographView? {
        documentView as? PhotographView
    }

    var doubleClick: ((_ zoomed: Bool) -> Void)?
    var click: ((CGFloat) -> Void)?
    var inset: CGFloat = ImageScrollView.fitInset {
        didSet { if inset != oldValue, fitting { applyZoom() } }
    }
    var geometry: CanvasGeometry? {
        didSet {
            if geometry !== oldValue {
                observeBounds(); reportGeometry()
            }
        }
    }

    /// Space left and right of a fitted photograph (§2.3). The caption and
    /// label bands above and below are outside the scroll view.
    static let fitInset: CGFloat = 48
    private var lastViewport = CGSize.zero
    override func layout() {
        super.layout()
        if lastViewport != contentSize {
            lastViewport = contentSize
            if fitting {
                applyZoom()
            }
        }
        reportGeometry()
    }

    /// The viewport a fitted photograph fills.
    var fitViewport: CGSize {
        CGSize(width: max(contentSize.width - inset * 2, 1), height: contentSize.height)
    }

    static func fitViewport(_ size: CGSize) -> CGSize {
        CGSize(width: max(size.width - fitInset * 2, 1), height: size.height)
    }

    func applyZoom() {
        guard let documentView, documentView.frame.width > 0, contentSize.width > 0 else { return }
        let size = documentView.frame.size
        let amount = Self.magnification(
            fitting: fitting,
            document: size,
            viewport: fitViewport,
            backingScale: window?.backingScaleFactor ?? 2
        )
        setMagnification(min(max(amount, minMagnification), maxMagnification), centeredAt: NSPoint(x: size.width / 2, y: size.height / 2))
        reportGeometry()
        photograph?.refreshSharp()
    }

    func zoom(by factor: CGFloat) {
        guard factor.isFinite, factor > 0, documentView != nil else { return }
        fitting = false
        let center = CGPoint(x: contentView.bounds.midX, y: contentView.bounds.midY)
        setMagnification(min(max(magnification * factor, minMagnification), maxMagnification), centeredAt: center)
        reportGeometry()
        photograph?.refreshSharp()
    }

    func matchNavigation(magnification amount: CGFloat, center: CGPoint) {
        guard documentView != nil, contentSize.width > 0 else { return }
        fitting = false
        let amount = min(max(amount, minMagnification), maxMagnification)
        setMagnification(amount, centeredAt: center)
        let bounds = contentView.bounds
        let origin = CGPoint(x: center.x - bounds.width / 2, y: center.y - bounds.height / 2)
        contentView.scroll(to: origin)
        reflectScrolledClipView(contentView)
        reportGeometry()
        photograph?.refreshSharp()
    }

    var linkState: (magnification: CGFloat, center: CGPoint)? {
        guard let documentView, documentView.frame.width > 0, documentView.frame.height > 0 else { return nil }
        let visible = documentVisibleRect
        return (magnification, CGPoint(x: visible.midX / documentView.frame.width, y: visible.midY / documentView.frame.height))
    }

    func follow(_ state: (magnification: CGFloat, center: CGPoint)) {
        guard let documentView else { return }
        matchNavigation(magnification: state.magnification,
                        center: CGPoint(x: state.center.x * documentView.frame.width, y: state.center.y * documentView.frame.height))
    }

    /// Every scroll and zoom, gestures included, moves the clip view's bounds.
    override func reflectScrolledClipView(_ clipView: NSClipView) {
        super.reflectScrolledClipView(clipView)
        photograph?.refreshSharp()
        navigation?.synchronize(from: self)
        link?.moved(self)
    }

    private var boundsObserver: NSObjectProtocol?
    private func observeBounds() {
        if let boundsObserver {
            NotificationCenter.default.removeObserver(boundsObserver)
        }
        boundsObserver = nil
        guard geometry != nil else { return }
        contentView.postsBoundsChangedNotifications = true
        boundsObserver = NotificationCenter.default.addObserver(
            forName: NSView.boundsDidChangeNotification,
            object: contentView,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.reportGeometry() }
        }
    }

    deinit {
        if let boundsObserver {
            NotificationCenter.default.removeObserver(boundsObserver)
        }
    }

    func reportGeometry() {
        guard let geometry, let documentView, documentView.frame.width > 0 else { return }
        var print = documentView.convert(documentView.bounds, to: self)
        if !isFlipped {
            print.origin.y = bounds.height - print.maxY
        }
        geometry.update(from: self, print: print.intersection(CGRect(origin: .zero, size: bounds.size)), viewport: bounds.size,
                        zoomed: zoomedFromFit)
    }

    /// 1:1 is one photograph pixel per screen pixel. Fitting shows the whole
    /// photograph, but never enlarges a small one past 1:1.
    static func magnification(fitting: Bool, document: CGSize, viewport: CGSize, backingScale: CGFloat) -> CGFloat {
        let oneToOne = 1 / backingScale
        guard fitting else { return oneToOne }
        return min(viewport.width / document.width, viewport.height / document.height, oneToOne)
    }

    /// Zoomed in or out from fitting the window. A zoom that happens to
    /// match the fit, such as 1:1 on a small photograph, isn't.
    var zoomedFromFit: Bool {
        guard !fitting, let documentView else { return false }
        return Self.zoomed(magnification, minimum: minMagnification, maximum: maxMagnification, document: documentView.frame.size,
                           viewport: fitViewport, backingScale: window?.backingScaleFactor ?? 2)
    }

    static func zoomed(
        _ magnification: CGFloat,
        minimum: CGFloat,
        maximum: CGFloat,
        document: CGSize,
        viewport: CGSize,
        backingScale: CGFloat
    ) -> Bool {
        guard document.width > 0, document.height > 0, viewport.width > 0, viewport.height > 0 else { return false }
        let fit = min(
            max(Self.magnification(fitting: true, document: document, viewport: viewport, backingScale: backingScale), minimum),
            maximum
        )
        return abs(magnification / fit - 1) > 0.005
    }

    func doubleClicked() {
        if let doubleClick {
            doubleClick(zoomedFromFit)
        } else {
            fitting = true; applyZoom()
        }
    }

    /// A higher-resolution render of the same photograph replaces the shown
    /// one; keep the same region on screen at the same apparent scale.
    func keepVisibleContent(resizingDocumentFrom old: CGSize, to new: CGSize) {
        guard let documentView else { return }
        let visible = contentView.bounds
        let center = CGPoint(x: visible.midX / old.width, y: visible.midY / old.height)
        let ratio = old.width / new.width
        documentView.setFrameSize(new)
        magnification = min(max(magnification * ratio, minMagnification), maxMagnification)
        let bounds = contentView.bounds
        contentView.scroll(to: CGPoint(x: center.x * new.width - bounds.width / 2, y: center.y * new.height - bounds.height / 2))
        reflectScrolledClipView(contentView)
    }

    func keepPhotographInPlace(resizingDocumentFrom old: CGSize, to new: CGSize) {
        guard let documentView else { return }
        let origin = contentView.bounds.origin
        documentView.setFrameSize(new)
        contentView.scroll(to: CGPoint(x: origin.x + (new.width - old.width) / 2, y: origin.y + (new.height - old.height) / 2))
        reflectScrolledClipView(contentView)
    }

    override func magnify(with event: NSEvent) {
        fitting = false; super.magnify(with: event)
    }

    override func scrollWheel(with event: NSEvent) {
        if event.modifierFlags.contains(.option) {
            fitting = false
            let center = documentView?.convert(event.locationInWindow, from: nil) ?? .zero
            setMagnification(
                min(max(magnification * exp(-event.scrollingDeltaY * 0.01), minMagnification), maxMagnification),
                centeredAt: center
            )
        } else {
            super.scrollWheel(with: event)
        }
    }
}

extension NSWindow {
    /// A point in the window's coordinates, in its backing pixels.
    func backingPoint(_ point: CGPoint) -> CGPoint {
        convertToBacking(CGRect(origin: point, size: .zero)).origin
    }

    func pointFromBacking(_ point: CGPoint) -> CGPoint {
        convertFromBacking(CGRect(origin: point, size: .zero)).origin
    }
}

final class PhotographView: NSView {
    /// The print, with its border: turned half a turn about the middle of
    /// what's on screen while T is held. Only the layers turn; the
    /// photograph, its layout and the caption and label over it don't change.
    private let turn = CALayer()
    /// The crop: it clips the photograph and takes the quarter turns.
    private let clip = CALayer()
    /// The whole photograph, straightened inside the crop.
    private let photo = CALayer()
    private let comparisonPhoto = CALayer()
    private let comparisonMask = CALayer()
    /// Fitted view resampled to physical screen pixels for a crisp settled frame.
    let sharp = CALayer()
    private let clipping = CALayer()
    private let backgroundMask = CALayer()
    private var borderLayers: BorderLayers!
    /// Original ⌄ › Split line: a copy of the turn, crop and photograph
    /// holding the original, cut off at the line in the view's coordinates.
    private let splitHost = CALayer(), splitTurn = CALayer(), splitClip = CALayer(), splitPhoto = CALayer()
    var split: (original: AnyObject, fraction: CGFloat)? {
        didSet {
            guard split?.original !== oldValue?.original || split?.fraction != oldValue?.fraction else { return }
            if split?.original !== oldValue?.original {
                splitPhoto.contents = split?.original
            }
            placeSplit()
        }
    }

    private var image: AnyObject?
    private var comparisonImage: AnyObject?
    private var wipeFraction: CGFloat = 0.5
    private var size = CGSize.zero
    private var rotation = 0
    private var flip = false
    private(set) var crop = CropSettings()
    private var cut = false
    private var border: BorderSettings?
    private var filmTexture: CGImage?
    private var filmStrip: FilmStrip?
    private var diagnosticOverlay: CGImage?
    private var backgroundMaskOverlay: CGImage?
    var turned = false {
        didSet {
            if turned != oldValue {
                placeTurn()
            }
        }
    }

    var colorPickTapEnabled = false
    var colorPicked: ((CGPoint) -> Void)?
    var maskPaintingEnabled = false
    var maskBrushSubtract = false
    var maskStrokeBegan: ((CGPoint) -> Void)?
    var maskStrokeChanged: ((CGPoint) -> Void)?
    var maskStrokeEnded: (() -> Void)?
    // MARK: Relight handles

    /// The lights to draw, and which one the panel edits.
    var relight: RelightOverlay? {
        didSet {
            guard relight != oldValue else { return }
            placeRelight()
            // The handles moved: so does the hand the pointer takes over them.
            window?.invalidateCursorRects(for: self)
        }
    }
    var relightDragged: ((_ index: Int, _ aim: Bool, _ point: CGPoint) -> Void)?
    var relightSelected: ((Int) -> Void)?
    var relightReleased: (() -> Void)?
    private var relightLayers: [String: CAShapeLayer] = [:]
    private var relightDrag: (index: Int, aim: Bool)?
    /// One container for the handles, on the view's own layer: above the
    /// photograph and its fitted resample, and independent of the crop layer's
    /// pixel-space layout.
    private let relightHost = CALayer()

    /// The zoom the handles are drawn at: they stay one size on screen.
    private var relightZoom: CGFloat {
        max(enclosingScrollView?.magnification ?? 1, 0.01)
    }

    /// A point of the photograph, as fractions from its top left, in the view.
    private func handlePoint(_ u: CGFloat, _ v: CGFloat) -> CGPoint {
        guard photo.bounds.width > 0, photo.bounds.height > 0 else { return .zero }
        return photo.convert(
            CGPoint(x: u * photo.bounds.width, y: (1 - v) * photo.bounds.height),
            to: layer
        )
    }

    private func relightShape(_ key: String) -> CAShapeLayer {
        if let shape = relightLayers[key] { return shape }
        let shape = CAShapeLayer()
        shape.actions = [
            "path": NSNull(), "bounds": NSNull(), "position": NSNull(), "hidden": NSNull(),
            "strokeColor": NSNull(), "fillColor": NSNull(), "lineWidth": NSNull(),
        ]
        shape.lineCap = .round
        relightHost.addSublayer(shape)
        relightLayers[key] = shape
        return shape
    }

    /// Draws the handles where the lights are, in the photograph's own frame,
    /// so crop, straightening, zoom and pan carry them along.
    private func placeRelight() {
        guard let root = layer else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        relightHost.removeFromSuperlayer()
        relightHost.frame = root.bounds
        root.addSublayer(relightHost)
        var used: Set<String> = []
        let zoom = relightZoom
        let radius = 8.5 / zoom
        if let overlay = relight, !overlay.lights.isEmpty {
            for (index, light) in overlay.lights.enumerated() {
                let selected = index == overlay.selection
                let position = handlePoint(light.position.x, light.position.y)
                let key = "dot\(index)"
                used.insert(key)
                let dot = relightShape(key)
                dot.frame = root.bounds
                dot.path = CGPath(
                    ellipseIn: CGRect(x: position.x - radius, y: position.y - radius, width: radius * 2, height: radius * 2),
                    transform: nil
                )
                // A white disc reads on any photograph; the light being edited
                // takes the accent colour's rim.
                dot.fillColor = NSColor.white.cgColor
                dot.strokeColor = (selected ? NSColor.controlAccentColor : NSColor.black.withAlphaComponent(0.7)).cgColor
                dot.lineWidth = (selected ? 2.8 : 1.6) / zoom
                dot.isHidden = false

                let aim = handlePoint(light.aim.x, light.aim.y)
                let aimKey = "aim\(index)"
                used.insert(aimKey)
                let aimDot = relightShape(aimKey)
                aimDot.frame = root.bounds
                aimDot.isHidden = !(light.spot && selected)
                if !aimDot.isHidden {
                    let small = radius * 0.62
                    aimDot.path = CGPath(
                        ellipseIn: CGRect(x: aim.x - small, y: aim.y - small, width: small * 2, height: small * 2),
                        transform: nil
                    )
                    aimDot.fillColor = NSColor.white.cgColor
                    aimDot.strokeColor = NSColor.black.withAlphaComponent(0.6).cgColor
                    aimDot.lineWidth = 1 / zoom
                }

                let coneKey = "cone\(index)"
                used.insert(coneKey)
                let cone = relightShape(coneKey)
                cone.frame = root.bounds
                cone.isHidden = !(light.spot && selected)
                if !cone.isHidden {
                    let path = CGMutablePath()
                    let half = light.halfAngle * .pi / 180
                    let dx = light.aim.x - light.position.x
                    let dy = light.aim.y - light.position.y
                    let bearing = atan2(dy, dx)
                    let reach = min(0.9, max(0.2, hypot(dx, dy) * 2.4 + 0.15))
                    for angle in [bearing - half, bearing + half] {
                        // The beam stops at the photograph's edge rather than
                        // running on over the canvas beside it.
                        let edge = handlePoint(
                            min(max(light.position.x + cos(angle) * reach, 0), 1),
                            min(max(light.position.y + sin(angle) * reach, 0), 1)
                        )
                        path.move(to: position)
                        path.addLine(to: edge)
                    }
                    path.move(to: position)
                    path.addLine(to: aim)
                    cone.path = path
                    cone.strokeColor = NSColor.white.withAlphaComponent(0.7).cgColor
                    cone.fillColor = NSColor.clear.cgColor
                    cone.lineWidth = 1.2 / zoom
                    cone.lineDashPattern = [4 / zoom, 3 / zoom].map { NSNumber(value: Double($0)) }
                }
            }
        }
        for (key, shape) in relightLayers where !used.contains(key) {
            shape.isHidden = true
        }
    }

    /// The handle under the pointer: a spot's aim first, then any light.
    private func relightHit(at event: NSEvent) -> (index: Int, aim: Bool)? {
        guard let overlay = relight, !overlay.lights.isEmpty else { return nil }
        let point = convert(event.locationInWindow, from: nil)
        let slop = 13 / relightZoom
        for (index, light) in overlay.lights.enumerated().reversed() {
            if light.spot, index == overlay.selection {
                let aim = handlePoint(light.aim.x, light.aim.y)
                if hypot(point.x - aim.x, point.y - aim.y) < slop { return (index, true) }
            }
            let position = handlePoint(light.position.x, light.position.y)
            if hypot(point.x - position.x, point.y - position.y) < slop { return (index, false) }
        }
        return nil
    }

    /// The pointer's place on the photograph, as fractions from its top left,
    /// clamped to the frame so a light can be pushed to the edge.
    private func photoFraction(_ event: NSEvent) -> CGPoint? {
        guard let root = layer, photo.bounds.width > 0, photo.bounds.height > 0 else { return nil }
        let imagePoint = photo.convert(convert(event.locationInWindow, from: nil), from: root)
        return CGPoint(
            x: min(max(imagePoint.x / photo.bounds.width, 0), 1),
            y: min(max(1 - imagePoint.y / photo.bounds.height, 0), 1)
        )
    }

    var maskOverlayOpacity: CGFloat = 0.55
    /// The photograph's size on the canvas, after cropping and rotation.
    var displaySize: CGSize {
        let cropped = crop.size(of: size)
        return rotation % 2 != 0 ? CGSize(width: cropped.height, height: cropped.width) : cropped
    }

    override var acceptsFirstResponder: Bool {
        true
    }

    override var wantsUpdateLayer: Bool {
        true
    }

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
        photo.contentsGravity = .resize
        photo.minificationFilter = .trilinear
        photo.magnificationFilter = .linear
        photo.isOpaque = true
        comparisonPhoto.contentsGravity = .resize
        comparisonPhoto.minificationFilter = .trilinear
        comparisonPhoto.magnificationFilter = .linear
        comparisonPhoto.isOpaque = true
        sharp.contentsGravity = .resize
        sharp.minificationFilter = .linear
        sharp.magnificationFilter = .linear
        sharp.isOpaque = true
        sharp.isHidden = true
        let none = ["contents": NSNull(), "bounds": NSNull(), "position": NSNull(), "transform": NSNull(), "hidden": NSNull()]
        photo.actions = none; comparisonPhoto.actions = none; comparisonMask.actions = none; clip.actions = none; turn.actions = none; sharp
            .actions = none
        comparisonMask.backgroundColor = NSColor.white.cgColor
        comparisonPhoto.mask = comparisonMask
        clipping.contentsGravity = .resize
        clipping.actions = none
        clipping.opacity = 0.88
        backgroundMask.contentsGravity = .resize
        backgroundMask.actions = none
        clip.masksToBounds = true
        clip.addSublayer(photo)
        clip.addSublayer(sharp)
        // The original occupies the wiped portion over both the current
        // frame and its sharper fitted resample.
        clip.addSublayer(comparisonPhoto)
        clip.addSublayer(clipping)
        clip.addSublayer(backgroundMask)
        turn.addSublayer(clip)
        layer?.addSublayer(turn)
        borderLayers = BorderLayers(in: turn, around: clip)
        for split in [splitHost, splitTurn, splitClip, splitPhoto] {
            split.actions = none
        }
        splitPhoto.contentsGravity = .resize
        splitPhoto.minificationFilter = .trilinear
        splitPhoto.magnificationFilter = .linear
        splitClip.masksToBounds = true
        splitHost.masksToBounds = true
        splitHost.anchorPoint = .zero
        splitHost.isHidden = true
        splitClip.addSublayer(splitPhoto)
        splitTurn.addSublayer(splitClip)
        splitHost.addSublayer(splitTurn)
        layer?.addSublayer(splitHost)
    }

    /// Mirrors the photograph's layers into the split's, and cuts them at
    /// the line: a fraction of the visible width, so it stays put on screen
    /// while the photograph pans and zooms.
    func placeSplit() {
        guard let split else {
            if !splitHost.isHidden {
                splitHost.isHidden = true
            }
            return
        }
        CATransaction.begin(); CATransaction.setDisableActions(true)
        let visible = enclosingScrollView.map { convert($0.contentView.bounds, from: $0.contentView) } ?? bounds
        let x = min(max(visible.minX + visible.width * split.fraction, 0), bounds.width)
        splitHost.position = .zero
        splitHost.bounds = CGRect(x: 0, y: 0, width: x, height: bounds.height)
        for (copy, layer) in [(splitTurn, turn), (splitClip, clip), (splitPhoto, photo)] {
            copy.bounds = layer.bounds; copy.anchorPoint = layer.anchorPoint
            copy.position = layer.position; copy.setAffineTransform(layer.affineTransform())
        }
        splitHost.isHidden = false
        CATransaction.commit()
    }

    @available(*, unavailable)
    required init?(coder _: NSCoder) {
        fatalError("init(coder:) is not supported")
    }

    func show(
        _ image: AnyObject,
        size: CGSize,
        rotation: Int,
        crop: CropSettings = CropSettings(),
        border: BorderSettings? = nil,
        filmTexture: CGImage? = nil,
        filmStrip: FilmStrip? = nil,
        diagnosticOverlay: CGImage? = nil,
        backgroundMaskOverlay: CGImage? = nil,
        backgroundMaskOverlayOpacity: CGFloat = 0.55,
        comparisonImage: AnyObject? = nil,
        wipeFraction: CGFloat = 0.5
    ) {
        guard image !== self.image || size != self.size || rotation != self.rotation || crop != self.crop
            || border != self.border || filmTexture !== self.filmTexture || filmStrip != self.filmStrip || diagnosticOverlay !== self
            .diagnosticOverlay
            || backgroundMaskOverlay !== self.backgroundMaskOverlay || backgroundMaskOverlayOpacity != maskOverlayOpacity
            || comparisonImage !== self.comparisonImage || wipeFraction != self.wipeFraction else { return }
        self.image = image; self.size = size; self.rotation = rotation; self.crop = crop
        self.comparisonImage = comparisonImage; self.wipeFraction = min(max(wipeFraction, 0), 1)
        self.border = border; self.filmTexture = filmTexture; self.filmStrip = filmStrip; self.diagnosticOverlay = diagnosticOverlay
        self.backgroundMaskOverlay = backgroundMaskOverlay
        maskOverlayOpacity = min(max(backgroundMaskOverlayOpacity, 0), 1)
        backgroundMask.opacity = Float(maskOverlayOpacity)
        photo.contents = image
        comparisonPhoto.contents = comparisonImage
        comparisonPhoto.isHidden = comparisonImage == nil
        clipping.contents = diagnosticOverlay
        clipping.isHidden = diagnosticOverlay == nil
        backgroundMask.contents = backgroundMaskOverlay
        backgroundMask.isHidden = backgroundMaskOverlay == nil
        needsLayout = true
        // A new picture never shows the last one's resample, not even for a frame.
        refreshSharp()
    }

    override func layout() {
        super.layout()
        CATransaction.begin(); CATransaction.setDisableActions(true)
        turn.bounds = CGRect(origin: .zero, size: bounds.size)
        placeTurn()
        Self.layout(clip: clip, photo: photo, size: size, crop: crop, rotation: rotation, center: CGPoint(x: bounds.midX, y: bounds.midY))
        Self.layout(
            clip: clip,
            photo: comparisonPhoto,
            size: size,
            crop: crop,
            rotation: rotation,
            center: CGPoint(x: bounds.midX, y: bounds.midY)
        )
        comparisonMask.anchorPoint = .zero
        comparisonMask.position = .zero
        comparisonMask.bounds = CGRect(
            x: 0,
            y: 0,
            width: comparisonPhoto.bounds.width * wipeFraction,
            height: comparisonPhoto.bounds.height
        )
        Self.layout(
            clip: clip,
            photo: clipping,
            size: size,
            crop: crop,
            rotation: rotation,
            center: CGPoint(x: bounds.midX, y: bounds.midY)
        )
        Self.layout(
            clip: clip,
            photo: backgroundMask,
            size: size,
            crop: crop,
            rotation: rotation,
            center: CGPoint(x: bounds.midX, y: bounds.midY)
        )
        borderLayers.layout(border, photo: displaySize, host: turn, texture: filmTexture, filmStrip: filmStrip)
        CATransaction.commit()
        placeSplit()
        placeRelight()
    }

    // MARK: The fitted photograph, resampled

    /// Set by the canvas: false for frames rendered at canvas size.
    var settled = true {
        didSet {
            if settled != oldValue {
                refreshSharp()
            }
        }
    }

    private struct SharpKey: Equatable {
        let source: ObjectIdentifier, seed: UInt32, width: Int, height: Int
    }

    private struct Resampled {
        weak var source: IOSurface?
        let key: SharpKey
        let surface: IOSurface
    }

    /// The last two resamples (the developed photograph's and the original's,
    /// for Before and After), dropped with their sources.
    private var resampled: [Resampled] = []
    private var shownSharp: SharpKey?
    /// The resample on its way, and the one waiting for the canvas to settle.
    private var resampling: SharpKey?
    private var pendingSharp: DispatchWorkItem?
    private var failedSharp: SharpKey?
    private var lastSharpSize: (width: Int, height: Int)?
    /// The last picture checked for `FitDownscale.canResample`, which reads its tag.
    private weak var checkedSource: IOSurface?
    private var checkedResamples = false
    /// After the canvas changes size, the resample waits this long for it to
    /// stop, as while the inspector slides in.
    static let sharpSettle: TimeInterval = 0.15

    /// What the fitted view would show resampled now, or nil for Core
    /// Animation's own scaling: zoomed, in a live resize, a straightened
    /// photograph, a frame rendered at canvas size, or nothing to downscale.
    private func wantedSharp() -> (source: IOSurface, key: SharpKey, scale: CGFloat)? {
        guard settled, crop.angle == 0, let source = image as? IOSurface, let window, !inLiveResize,
              let scroll = enclosingScrollView as? ImageScrollView, scroll.fitting, scroll.magnification > 0 else { return nil }
        if checkedSource !== source {
            checkedSource = source; checkedResamples = FitDownscale.canResample(source)
        }
        guard checkedResamples else { return nil }
        let scale = scroll.magnification * window.backingScaleFactor
        guard let target = FitDownscale.targetSize(photo: size, scale: scale), source.width > target.width,
              source.height > target.height else { return nil }
        return (source, SharpKey(source: ObjectIdentifier(source), seed: source.seed, width: target.width, height: target.height), scale)
    }

    /// Shows, places, hides or asks for the resampled photograph. Cheap; called
    /// on every change to the picture, its layout, the zoom or the window.
    func refreshSharp() {
        resampled.removeAll { $0.source == nil }
        guard let wanted = wantedSharp() else {
            hideSharp(); pendingSharp?.cancel(); pendingSharp = nil
            return
        }
        let key = wanted.key
        if shownSharp != key {
            if let hit = resampled.first(where: { $0.key == key && $0.source === wanted.source }) {
                CATransaction.begin(); CATransaction.setDisableActions(true)
                sharp.contents = hit.surface
                shownSharp = key
                CATransaction.commit()
            } else {
                hideSharp()
                requestSharp(wanted.source, key: key)
                return
            }
        }
        placeSharp(scale: wanted.scale)
    }

    private func hideSharp() {
        guard shownSharp != nil || !sharp.isHidden else { return }
        CATransaction.begin(); CATransaction.setDisableActions(true)
        sharp.isHidden = true; sharp.contents = nil
        shownSharp = nil
        CATransaction.commit()
    }

    private func requestSharp(_ source: IOSurface, key: SharpKey) {
        guard resampling != key, failedSharp != key else { return }
        let resized = lastSharpSize.map { $0 != (key.width, key.height) } ?? true
        lastSharpSize = (key.width, key.height)
        pendingSharp?.cancel()
        let work = DispatchWorkItem { [weak self, weak source] in
            MainActor.assumeIsolated {
                guard let self, let source else { return }
                self.pendingSharp = nil
                // Still wanted: the canvas may have moved on meanwhile.
                guard let wanted = self.wantedSharp(), wanted.key == key, self.resampling != key else { return }
                self.resampling = key
                FitResampler.shared.resample(source, width: key.width, height: key.height) { [weak self, weak source] surface in
                    guard let self else { return }
                    if resampling == key {
                        resampling = nil
                    }
                    guard let surface, let source else {
                        if surface == nil {
                            failedSharp = key
                        }; return
                    }
                    resampled.removeAll { $0.key == key || $0.source == nil }
                    resampled.append(Resampled(source: source, key: key, surface: surface))
                    if resampled.count > 2 {
                        resampled.removeFirst(resampled.count - 2)
                    }
                    refreshSharp()
                }
            }
        }
        pendingSharp = work
        // A new picture at the same size goes at once; a new size waits for
        // the canvas to stop changing.
        DispatchQueue.main.asyncAfter(deadline: .now() + (resized ? Self.sharpSettle : 0), execute: work)
    }

    /// Sizes the resample to its pixels and puts its corner on a physical
    /// pixel, where the photograph's corner is to within half a pixel.
    private func placeSharp(scale: CGFloat) {
        guard let shownSharp, let window else { return }
        CATransaction.begin(); CATransaction.setDisableActions(true)
        let extent = CGSize(width: CGFloat(shownSharp.width) / scale, height: CGFloat(shownSharp.height) / scale)
        let corner = CGPoint(x: photo.position.x - photo.bounds.width / 2, y: photo.position.y - photo.bounds.height / 2)
        let snapped = FitDownscale.snapped(
            corner,
            toBacking: { window.backingPoint(self.convert(self.turn.convert($0, from: self.clip), to: nil)) },
            fromBacking: { self.clip.convert(self.convert(window.pointFromBacking($0), from: nil), from: self.turn) }
        )
        sharp.bounds = CGRect(origin: .zero, size: extent)
        sharp.position = CGPoint(x: snapped.x + extent.width / 2, y: snapped.y + extent.height / 2)
        sharp.isHidden = false
        CATransaction.commit()
    }

    override func viewDidEndLiveResize() {
        super.viewDidEndLiveResize()
        refreshSharp()
    }

    override func viewWillStartLiveResize() {
        super.viewWillStartLiveResize()
        refreshSharp()
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        refreshSharp()
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        refreshSharp()
        // Handles stay one size on screen, so the zoom changes what they cover.
        NotificationCenter.default.removeObserver(self, name: NSView.boundsDidChangeNotification, object: nil)
        if let clipView = enclosingScrollView?.contentView {
            clipView.postsBoundsChangedNotifications = true
            NotificationCenter.default.addObserver(
                self, selector: #selector(clipViewChanged), name: NSView.boundsDidChangeNotification, object: clipView
            )
        }
        placeRelight()
    }

    deinit {
        NotificationCenter.default.removeObserver(self)
    }

    @objc private func clipViewChanged() {
        placeRelight()
    }

    /// Turns the print about the middle of the part on screen, so zoomed in
    /// the same place stays in view, upside down. At once, as the original shows.
    /// The middle is on a whole or half physical pixel, so the turn keeps the
    /// resampled photograph on the pixel grid.
    private func placeTurn() {
        CATransaction.begin(); CATransaction.setDisableActions(true)
        let clipView = enclosingScrollView?.contentView
        let visible = clipView.map { convert($0.bounds, from: $0) }
        var centre = Self.turnCentre(visible: visible, bounds: CGRect(origin: .zero, size: bounds.size))
        if let window {
            centre = FitDownscale.snappedHalf(centre, toBacking: { window.backingPoint(self.convert($0, to: nil)) },
                                              fromBacking: { self.convert(window.pointFromBacking($0), from: nil) })
        }
        turn.anchorPoint = bounds.width > 0 && bounds
            .height > 0 ? CGPoint(x: centre.x / bounds.width, y: centre.y / bounds.height) : CGPoint(
                x: 0.5,
                y: 0.5
            )
        turn.position = centre
        turn.setAffineTransform(turned ? CGAffineTransform(rotationAngle: .pi) : .identity)
        CATransaction.commit()
        placeSplit()
        placeRelight()
    }

    /// The middle of the photograph's part on screen: all of it when fitted.
    static func turnCentre(visible: CGRect?, bounds: CGRect) -> CGPoint {
        let shown = visible.map { $0.intersection(bounds) } ?? bounds
        let area = shown.isNull || shown.isEmpty ? bounds : shown
        return CGPoint(x: area.midX, y: area.midY)
    }

    /// Places a photograph of `size` in `clip`, cropped, straightened,
    /// flipped and turned as the exporter does, centred on `center`. The
    /// edited thumbnails use it too. `cut`: the photograph's image is the
    /// crop already, straightened.
    static func layout(clip: CALayer, photo: CALayer, size: CGSize, crop: CropSettings, rotation: Int, flip: Bool = false,
                       center: CGPoint, cut: Bool = false)
    {
        // The crop's pixels, as the exporter cuts them. Layers are y-up, so
        // the rectangle's top-left origin flips, and clockwise is negative.
        // The flip mirrors the cut about its middle before it turns.
        let pixels = crop.pixels(in: size)
        clip.bounds = CGRect(origin: .zero, size: pixels.size)
        clip.position = center
        let turn = CGAffineTransform(rotationAngle: -.pi / 2 * CGFloat(rotation))
        clip.setAffineTransform(flip ? CGAffineTransform(scaleX: -1, y: 1).concatenating(turn) : turn)
        if cut {
            photo.bounds = clip.bounds
            photo.position = CGPoint(x: pixels.width / 2, y: pixels.height / 2)
            photo.setAffineTransform(.identity)
            return
        }
        photo.bounds = CGRect(origin: .zero, size: size)
        photo.position = CGPoint(x: size.width / 2 - pixels.minX, y: pixels.height - (size.height / 2 - pixels.minY))
        photo.setAffineTransform(CGAffineTransform(rotationAngle: -crop.angle * .pi / 180))
    }

    /// `PreviewCanvas.pick`.
    var pick: ((CGPoint) -> Void)?
    /// Where `point` (in this view) lies on the whole photograph, as
    /// fractions from its top left: back through the turns, flip, crop and
    /// straightening as shown, and T's half turn. That's the frame the
    /// helper's `negative_base` and `negative_neutral` read: the decoded
    /// photograph, upright as its file says, before any of Negs' geometry.
    /// Nil off the shown photograph, such as on the border.
    func photographFraction(_ point: CGPoint) -> CGPoint? {
        guard let layer, size.width > 0, size.height > 0 else { return nil }
        guard clip.bounds.contains(clip.convert(point, from: layer)) else { return nil }
        let local = photo.convert(point, from: layer)
        // The photograph's layer is y-up.
        return CGPoint(x: local.x / size.width, y: 1 - local.y / size.height)
    }

    private var grabbing = false
    private var paintingMask = false
    private static let eyedropperCursor: NSCursor = {
        guard let image = NSImage(systemSymbolName: "eyedropper", accessibilityDescription: "Sample white balance") else {
            return .crosshair
        }
        image.size = NSSize(width: 18, height: 18)
        return NSCursor(image: image, hotSpot: CGPoint(x: 2, y: 16))
    }()

    override func resetCursorRects() {
        addCursorRect(bounds, cursor: colorPickTapEnabled ? Self.eyedropperCursor : .openHand)
        // Over a light's handle the pointer says it can be picked up and moved.
        for light in relight?.lights ?? [] {
            let point = handlePoint(light.position.x, light.position.y)
            addCursorRect(CGRect(x: point.x - 11, y: point.y - 11, width: 22, height: 22), cursor: .openHand)
        }
    }

    override func mouseDown(with event: NSEvent) {
        if let hit = relightHit(at: event) {
            relightDrag = hit
            relightSelected?(hit.index)
            return
        }
        if maskPaintingEnabled, let maskStrokeBegan, let point = normalizedPhotoPoint(event) {
            paintingMask = true
            maskStrokeBegan(point)
        } else if colorPickTapEnabled, let colorPicked, let point = normalizedPhotoPoint(event) {
            // Convert through the actual photo layer so crop, straighten,
            // quarter-turn, zoom, and the temporary upside-down view all map
            // to the pixel under the pointer.
            colorPicked(point)
        } else if event.clickCount == 2, let scroll = enclosingScrollView as? ImageScrollView {
            scroll.doubleClicked()
        } else if let scroll = enclosingScrollView as? ImageScrollView, let click = scroll.click, bounds.width > 0 {
            let point = convert(event.locationInWindow, from: nil)
            click(min(max(point.x / bounds.width, 0), 1))
        } else if !grabbing {
            grabbing = true; NSCursor.closedHand.push()
        }
    }

    override func mouseDragged(with event: NSEvent) {
        if let drag = relightDrag, let point = photoFraction(event) {
            relightDragged?(drag.index, drag.aim, point)
            return
        }
        if paintingMask {
            if let point = normalizedPhotoPoint(event) {
                maskStrokeChanged?(point)
            }
            return
        }
        guard let scroll = enclosingScrollView else { return }
        var point = scroll.contentView.bounds.origin
        point.x -= event.deltaX / scroll.magnification
        point.y += event.deltaY / scroll.magnification
        scroll.contentView.scroll(to: point); scroll.reflectScrolledClipView(scroll.contentView)
    }

    override func mouseUp(with _: NSEvent) {
        if relightDrag != nil {
            relightDrag = nil
            relightReleased?()
        }
        if paintingMask {
            paintingMask = false; maskStrokeEnded?()
        }
        if grabbing {
            grabbing = false; NSCursor.pop()
        }
    }

    private func normalizedPhotoPoint(_ event: NSEvent) -> CGPoint? {
        guard let root = layer, photo.bounds.width > 0, photo.bounds.height > 0 else { return nil }
        let point = convert(event.locationInWindow, from: nil)
        let imagePoint = photo.convert(point, from: root)
        guard photo.bounds.contains(imagePoint) else { return nil }
        return CGPoint(x: min(max(imagePoint.x / photo.bounds.width, 0), 1),
                       y: min(max(1 - imagePoint.y / photo.bounds.height, 0), 1))
    }
}
