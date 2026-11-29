/// Visits catalog indices in the Library's existing nearest-first order,
/// stopping when `visit` returns true. The caller can scan only as far as it
/// needs without allocating and sorting the rest of a large catalog.
enum ThumbnailWorkOrder {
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
