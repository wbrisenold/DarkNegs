@testable import NegsApp
import XCTest

final class PreviewLifecycleTests: XCTestCase {
    func testSupersededPreviewCannotReplaceLatestImage() {
        let lifecycle = PreviewLifecycle()
        let older = lifecycle.request(generation: 4)

        lifecycle.invalidate()
        let latest = lifecycle.request(generation: 4)

        var displayed = "old"
        if lifecycle.accepts(latest, generation: 4) {
            displayed = "latest"
        }
        if lifecycle.accepts(older, generation: 4) {
            displayed = "old"
        }

        XCTAssertFalse(lifecycle.accepts(older, generation: 4))
        XCTAssertTrue(lifecycle.accepts(latest, generation: 4))
        XCTAssertFalse(lifecycle.accepts(latest, generation: 5))
        XCTAssertEqual(displayed, "latest")
    }

    func testRenderSchedulingCoalescesUntilCurrentRenderStarts() {
        let lifecycle = PreviewLifecycle()

        XCTAssertTrue(lifecycle.scheduleRender())
        XCTAssertFalse(lifecycle.scheduleRender())
        lifecycle.renderStarted()
        XCTAssertTrue(lifecycle.scheduleRender())
        lifecycle.clearPendingRender()
        XCTAssertFalse(lifecycle.hasPendingRender)
    }
}
