/// Owns editor preview identity and coalescing. Engine work stays on the
/// existing asynchronous request path; callers decide when a result may show.
final class PreviewLifecycle {
    struct RequestID: Equatable {
        let revision: Int
        let generation: Int
    }

    private(set) var revision = 0
    private(set) var hasPendingRender = false

    func invalidate() {
        revision += 1
    }

    func request(generation: Int) -> RequestID {
        RequestID(revision: revision, generation: generation)
    }

    func accepts(
        _ request: RequestID,
        generation: Int,
        allowingSupersededRevision: Bool = false
    ) -> Bool {
        request.generation == generation
            && (allowingSupersededRevision || request.revision == revision)
    }

    func scheduleRender() -> Bool {
        guard !hasPendingRender else { return false }
        hasPendingRender = true
        return true
    }

    func renderStarted() {
        hasPendingRender = false
    }

    func clearPendingRender() {
        hasPendingRender = false
    }
}
