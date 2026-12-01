/// Visits catalog indices in the Library's existing nearest-first order,
/// stopping when `visit` returns true. The caller can scan only as far as it
/// needs without allocating and sorting the rest of a large catalog.
enum ThumbnailWorkOrder {
    /// A per-generation ordering, advanced once as candidates are checked.
    /// Rebuilding after each thumbnail completion needlessly walks completed
    /// entries again in large catalogs.
    struct Plan: Sendable {
        private let count: Int
        private let visible: [Int]
        private let visibleSet: Set<Int>
        private let centre: Int
        private let onlyVisible: Bool
        private var visibleCursor = 0
        private var distance = 0
        private var outwardPhase = 0

        init(count: Int, visible: [Int], visibleSet: Set<Int>, centre: Int, onlyVisible: Bool) {
            self.count = count
            self.visible = visible
            self.visibleSet = visibleSet
            self.centre = centre
            self.onlyVisible = onlyVisible
        }

        mutating func next() -> Int? {
            if visible.indices.contains(visibleCursor) {
                defer { visibleCursor += 1 }
                return visible[visibleCursor]
            }
            guard !onlyVisible, count > 0 else { return nil }

            let radius = max(centre, count - centre - 1)
            while distance <= radius {
                let index = outwardPhase == 0 ? centre - distance : centre + distance
                let valid = outwardPhase == 0 ? index >= 0 : distance > 0 && index < count
                if outwardPhase == 0 {
                    outwardPhase = 1
                } else {
                    outwardPhase = 0
                    distance += 1
                }
                if valid, !visibleSet.contains(index) {
                    return index
                }
            }
            return nil
        }
    }

    /// Builds stable, nearest-first order once for one visibility/catalog
    /// generation without materializing catalog-sized index storage. The
    /// caller must discard plan when either changes.
    static func plan(count: Int, visibleIndices: [Int], from centre: Int, onlyVisible: Bool = false) -> Plan {
        let visible = visibleIndices.filter { $0 >= 0 && $0 < count }
        return Plan(count: count, visible: visible, visibleSet: Set(visible),
                    centre: count > 0 ? min(max(centre, 0), count - 1) : 0,
                    onlyVisible: onlyVisible)
    }

    /// Visits visible catalog indices first, then eligible off-screen indices
    /// in outward order. Returning true from `visit` stops the traversal.
    static func visitCandidates(
        count: Int,
        visibleIndices: [Int],
        from centre: Int,
        onlyVisible: Bool = false,
        visit: (Int) -> Bool
    ) {
        for index in visibleIndices where index >= 0 && index < count {
            if visit(index) {
                return
            }
        }
        guard !onlyVisible else { return }

        let visible = Set(visibleIndices)
        visitIndicesOutward(count: count, from: centre) { index in
            guard !visible.contains(index) else { return false }
            return visit(index)
        }
    }

    static func visitIndicesOutward(
        count: Int,
        from centre: Int,
        preferBeforeFirst: Bool = true,
        visit: (Int) -> Bool
    ) {
        guard count > 0 else { return }
        let middle = min(max(centre, 0), count - 1)
        let radius = max(middle, count - middle - 1)
        for distance in 0 ... radius {
            let before = middle - distance
            let after = middle + distance
            let first = preferBeforeFirst ? before : after
            let second = preferBeforeFirst ? after : before
            if preferBeforeFirst ? first >= 0 : first < count, visit(first) {
                return
            }
            if distance > 0, preferBeforeFirst ? second < count : second >= 0, visit(second) {
                return
            }
        }
    }
}
