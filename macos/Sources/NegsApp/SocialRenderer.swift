import AppKit
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers

/// Draws a slide with Core Graphics at any size: the same code makes the
/// on-screen preview and the 1080 px export, so spacing and text match.
enum SocialRenderer {
    struct Drawn {
        let image: CGImage
    }

    static func render(plan: SocialPlan, slide: SocialSlide, images: [URL: CGImage],
                       width: Int) -> Drawn? {
        let size = CGSize(width: CGFloat(width), height: CGFloat(width) * plan.pixels.height / plan.pixels.width)
        guard size.width >= 1, size.height >= 1,
              let context = CGContext(data: nil, width: Int(size.width), height: Int(size.height),
                                      bitsPerComponent: 8, bytesPerRow: 0,
                                      space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        context.setAllowsAntialiasing(true)
        context.interpolationQuality = .high
        // A top-left origin, like SwiftUI and Instagram's own preview.
        context.translateBy(x: 0, y: size.height)
        context.scaleBy(x: 1, y: -1)

        context.setFillColor(plan.background.cgColor)
        context.fill(CGRect(origin: .zero, size: size))

        let short = min(size.width, size.height)
        let padding = CGFloat(plan.padding) * short
        let canvas = CGRect(origin: .zero, size: size).insetBy(dx: padding, dy: padding)
        let gap = CGFloat(plan.gap) * short
        let radius = CGFloat(plan.cornerRadius) * short
        let cells = slide.template.cells

        for (index, normalized) in cells.enumerated() where index < slide.photos.count {
            let photo = slide.photos[index]
            guard let image = images[photo.url] else { continue }
            let cell = CGRect(x: canvas.minX + normalized.minX * canvas.width,
                              y: canvas.minY + normalized.minY * canvas.height,
                              width: normalized.width * canvas.width,
                              height: normalized.height * canvas.height)
            // Each cell gives up half the gap, so neighbours share it; the
            // outer edge keeps only half, which the padding absorbs.
            let inner = cell.insetBy(dx: gap / 2, dy: gap / 2)
            guard inner.width > 1, inner.height > 1 else { continue }
            draw(image, in: inner, photo: photo, radius: radius, context: context)
        }

        for layer in slide.text where !layer.text.isEmpty {
            draw(layer, in: canvas, short: short, context: context)
        }
        guard let image = context.makeImage() else { return nil }
        return Drawn(image: image)
    }

    private static func draw(_ image: CGImage, in cell: CGRect, photo: SocialPhoto,
                             radius: CGFloat, context: CGContext)
    {
        context.saveGState()
        if radius > 0.5 {
            context.addPath(CGPath(roundedRect: cell, cornerWidth: radius, cornerHeight: radius, transform: nil))
            context.clip()
        } else {
            context.clip(to: cell)
        }
        let base = max(cell.width / CGFloat(image.width), cell.height / CGFloat(image.height))
        let scale = base * CGFloat(max(1, photo.zoom))
        let width = CGFloat(image.width) * scale
        let height = CGFloat(image.height) * scale
        let overflowX = max(0, (width - cell.width) / 2)
        let overflowY = max(0, (height - cell.height) / 2)
        let centreX = cell.midX + CGFloat(photo.panX) * overflowX
        let centreY = cell.midY + CGFloat(photo.panY) * overflowY
        let target = CGRect(x: centreX - width / 2, y: centreY - height / 2, width: width, height: height)
        // The context is flipped; drawing a CGImage needs its own flip back.
        context.translateBy(x: target.minX, y: target.maxY)
        context.scaleBy(x: 1, y: -1)
        context.draw(image, in: CGRect(origin: .zero, size: target.size))
        context.restoreGState()
    }

    private static func font(for layer: SocialTextLayer, size: CGFloat) -> NSFont {
        let base = NSFont(name: layer.fontName, size: size) ?? NSFont.systemFont(ofSize: size, weight: .bold)
        var traits: NSFontTraitMask = []
        if layer.bold { traits.insert(.boldFontMask) }
        if layer.italic { traits.insert(.italicFontMask) }
        return traits.isEmpty ? base : NSFontManager.shared.convert(base, toHaveTrait: traits)
    }

    private static func draw(_ layer: SocialTextLayer, in canvas: CGRect, short: CGFloat,
                             context: CGContext)
    {
        let pointSize = max(4, CGFloat(layer.size) * short)
        let font = font(for: layer, size: pointSize)
        let paragraph = NSMutableParagraphStyle()
        paragraph.alignment = layer.align.nsAlignment
        paragraph.lineBreakMode = .byWordWrapping

        let colour = layer.color.nsColor.withAlphaComponent(CGFloat(layer.opacity))
        let string = NSAttributedString(string: layer.text, attributes: [
            .font: font,
            .foregroundColor: colour,
            .paragraphStyle: paragraph,
            .underlineStyle: layer.underline ? NSUnderlineStyle.single.rawValue : 0,
        ])
        let maxWidth = canvas.width * 0.88
        let bounds = string.boundingRect(with: CGSize(width: maxWidth, height: .greatestFiniteMagnitude),
                                         options: [.usesLineFragmentOrigin, .usesFontLeading])
        guard bounds.width > 0, bounds.height > 0 else { return }

        let centre = CGPoint(x: canvas.minX + CGFloat(layer.x) * canvas.width,
                             y: canvas.minY + CGFloat(layer.y) * canvas.height)
        let shadow = NSShadow()
        shadow.shadowColor = layer.shadowColor.nsColor.withAlphaComponent(CGFloat(layer.shadowOpacity))
        shadow.shadowOffset = NSSize(width: CGFloat(layer.shadowX) * short, height: CGFloat(layer.shadowY) * short)
        shadow.shadowBlurRadius = CGFloat(layer.shadowBlur) * short
        let shadowAttribute: [NSAttributedString.Key: Any] = layer.shadow ? [.shadow: shadow] : [:]

        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
        context.saveGState()
        context.translateBy(x: centre.x, y: centre.y)
        context.rotate(by: -CGFloat(layer.rotation) * .pi / 180)

        // Box hugs the longest line, so a short label gets a short background,
        // not an 88%-wide bar.
        let textWidth = min(maxWidth, max(1, ceil(bounds.width)))
        let box = CGRect(x: -textWidth / 2, y: -bounds.height / 2, width: textWidth, height: bounds.height)
        if layer.background {
            let pad = short * 0.015
            let backgroundRect = box.insetBy(dx: -pad, dy: -pad)
            let path = CGPath(roundedRect: backgroundRect, cornerWidth: short * 0.012,
                              cornerHeight: short * 0.012, transform: nil)
            context.addPath(path)
            context.setFillColor(layer.backgroundColor.nsColor
                .withAlphaComponent(CGFloat(layer.backgroundOpacity)).cgColor)
            context.fillPath()
        }

        if layer.glow {
            let glow = NSShadow()
            glow.shadowColor = layer.glowColor.nsColor.withAlphaComponent(CGFloat(layer.opacity) * 0.85)
            glow.shadowOffset = .zero
            glow.shadowBlurRadius = CGFloat(layer.glowRadius) * short
            var glowAttributes = string.attributes(at: 0, effectiveRange: nil)
            glowAttributes[.foregroundColor] = layer.gradientStart.nsColor.withAlphaComponent(CGFloat(layer.opacity))
            glowAttributes[.shadow] = glow
            NSAttributedString(string: layer.text, attributes: glowAttributes).draw(in: box)
        }

        if layer.stroke {
            var strokeAttributes = string.attributes(at: 0, effectiveRange: nil)
            strokeAttributes[.foregroundColor] = NSColor.clear
            strokeAttributes[.strokeColor] = layer.strokeColor.nsColor
            // AppKit takes a percentage of the point size, not pixels.
            strokeAttributes[.strokeWidth] = CGFloat(layer.strokeWidth) * short / pointSize * 100
            strokeAttributes.merge(shadowAttribute) { _, new in new }
            NSAttributedString(string: layer.text, attributes: strokeAttributes).draw(in: box)
        }

        if layer.fill == .gradient {
            if layer.shadow {
                var shadowAttributes = string.attributes(at: 0, effectiveRange: nil)
                shadowAttributes[.foregroundColor] = layer.gradientStart.nsColor
                shadowAttributes.merge(shadowAttribute) { _, new in new }
                NSAttributedString(string: layer.text, attributes: shadowAttributes).draw(in: box)
            }
            drawGradient(layer, string: string, box: box, short: short, context: context)
        } else {
            var fillAttributes = string.attributes(at: 0, effectiveRange: nil)
            fillAttributes.merge(shadowAttribute) { _, new in new }
            NSAttributedString(string: layer.text, attributes: fillAttributes).draw(in: box)
        }

        context.restoreGState()
        NSGraphicsContext.restoreGraphicsState()
    }

    /// Gradient fill clips the glyphs out of a white mask, then paints the
    /// gradient through them; AppKit has no gradient text fill.
    private static func drawGradient(_ layer: SocialTextLayer, string: NSAttributedString,
                                     box: CGRect, short: CGFloat, context: CGContext)
    {
        let width = Int(ceil(box.width))
        let height = Int(ceil(box.height))
        guard width > 0, height > 0,
              let mask = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8,
                                   bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                   bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return }
        let maskString = NSMutableAttributedString(attributedString: string)
        maskString.addAttribute(.foregroundColor, value: NSColor.white,
                                range: NSRange(location: 0, length: maskString.length))
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: mask, flipped: true)
        maskString.draw(in: CGRect(x: 0, y: 0, width: CGFloat(width), height: CGFloat(height)))
        NSGraphicsContext.restoreGraphicsState()
        guard let maskImage = mask.makeImage() else { return }

        var start = layer.gradientStart
        var end = layer.gradientEnd
        start.alpha *= layer.opacity
        end.alpha *= layer.opacity
        guard let gradient = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB),
                                        colors: [start.cgColor, end.cgColor] as CFArray,
                                        locations: [0, 1]) else { return }
        let radians = CGFloat(layer.gradientAngle) * .pi / 180
        let dx = cos(radians) * box.width / 2
        let dy = sin(radians) * box.height / 2

        context.saveGState()
        context.clip(to: box, mask: maskImage)
        context.drawLinearGradient(gradient,
                                   start: CGPoint(x: box.midX - dx, y: box.midY - dy),
                                   end: CGPoint(x: box.midX + dx, y: box.midY + dy),
                                   options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        context.restoreGState()
    }

    // MARK: Export

    struct ExportResult {
        var files: [URL]
        var captions: URL?
        var skipped: Int
        var missing: Int
    }

    /// Writes JPEGs in authored order: slide 1 is the carousel cover.
    static func export(plan: SocialPlan, to folder: URL,
                       images: [URL: CGImage]) throws -> ExportResult
    {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        // A shorter re-export must not leave older, higher-numbered slides.
        let existing = (try? FileManager.default.contentsOfDirectory(at: folder,
                                                                     includingPropertiesForKeys: nil)) ?? []
        for file in existing where file.pathExtension.lowercased() == "jpg" {
            let head = file.lastPathComponent.split(separator: "-", maxSplits: 1).first ?? ""
            if head.count == 2, Int(head) != nil { try? FileManager.default.removeItem(at: file) }
        }
        try? FileManager.default.removeItem(at: folder.appendingPathComponent("captions.txt"))
        let missing = plan.slides.flatMap(\.photos).filter { images[$0.url] == nil }.count
        var files: [URL] = []
        var skipped = 0
        var written = 0
        var captionLines: [String] = []
        var captioned: Set<UUID> = []
        for slide in plan.slides {
            // An untouched placeholder is not a slide.
            if slide.photos.isEmpty, slide.text.isEmpty { skipped += 1; continue }
            let number = String(format: "%02d", written + 1)
            guard let drawn = render(plan: plan, slide: slide, images: images,
                                     width: Int(plan.pixels.width)) else {
                skipped += 1
                continue
            }
            let url = folder.appendingPathComponent("\(number)-\(slug(slide)).jpg")
            guard let destination = CGImageDestinationCreateWithURL(
                url as CFURL, UTType.jpeg.identifier as CFString, 1, nil) else {
                skipped += 1
                continue
            }
            CGImageDestinationAddImage(destination, drawn.image,
                                       [kCGImageDestinationLossyCompressionQuality: 0.95] as CFDictionary)
            guard CGImageDestinationFinalize(destination) else {
                skipped += 1
                continue
            }
            files.append(url)
            written += 1
            // One caption per Instagram post, on its cover's number.
            if captioned.insert(slide.postID).inserted {
                captionLines.append("\(number) — \(slide.caption.replacingOccurrences(of: "\n", with: " "))")
            }
        }
        if !captionLines.isEmpty {
            let captions = folder.appendingPathComponent("captions.txt")
            try? captionLines.joined(separator: "\n\n").write(to: captions, atomically: true, encoding: .utf8)
            return ExportResult(files: files, captions: captions, skipped: skipped, missing: missing)
        }
        return ExportResult(files: files, captions: nil, skipped: skipped, missing: missing)
    }

    private static func slug(_ slide: SocialSlide) -> String {
        let words = slide.caption.split(whereSeparator: { !$0.isLetter && !$0.isNumber }).prefix(4)
        let slug = words.joined(separator: "-").lowercased()
        return slug.isEmpty ? "post" : String(slug.prefix(40))
    }
}
