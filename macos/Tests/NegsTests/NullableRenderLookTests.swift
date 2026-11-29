@testable import NegsApp
import Testing

@Test
func nullableRenderLookAcceptsToneSelectionFromLegacyNull() {
    let schema = ParameterSchema(catalog: .object(["parameter_schema": .array([
        .object(["path": .string("io.render_look"), "kind": .string("string_or_null")]),
    ])]))

    #expect(schema.path("io.render_look", accepts: .null) != nil)
    #expect(schema.path("io.render_look", accepts: .string("darktable_agx")) != nil)
    #expect(schema.path("io.render_look", accepts: .number(1)) == nil)
}
