import XCTest
import SwiftTreeSitter
import TreeSitterBasic2

final class TreeSitterBasic2Tests: XCTestCase {
    func testCanLoadGrammar() throws {
        let parser = Parser()
        let language = Language(language: tree_sitter_basic2())
        XCTAssertNoThrow(try parser.setLanguage(language),
                         "Error loading Basic2 grammar")
    }
}
