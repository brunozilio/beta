import XCTest
@testable import BetaRemote

final class TimelineTests: XCTestCase {
    private let now = Date(timeIntervalSince1970: 1_000)

    private func timeline(_ events: [Event]) -> Timeline {
        var timeline = Timeline()
        for event in events {
            timeline.apply(.event(event), at: now)
        }
        return timeline
    }

    func testTextPiecesAppendToTheLastAssistantText() {
        let result = timeline([.text("Hel"), .text("lo")])
        XCTAssertEqual(result.items.map(\.body), [.text("Hello")])
    }

    func testTextAfterAnotherItemStartsANewItem() {
        let result = timeline([.text("One"), .user("next"), .text("Two")])
        XCTAssertEqual(result.items.map(\.body), [.text("One"), .user("next"), .text("Two")])
    }

    func testThinkingPiecesAppendAndCloseWhenTheAnswerStarts() {
        var result = Timeline()
        result.apply(.event(.thinking("a")), at: now)
        result.apply(.event(.thinking("b")), at: now)
        result.apply(.event(.text("answer")), at: now.addingTimeInterval(4))
        guard case .thinking(let thought) = result.items.first?.body else { return XCTFail("expected thinking") }
        XCTAssertEqual(thought.text, "ab")
        XCTAssertEqual(thought.ended, now.addingTimeInterval(4))
        XCTAssertEqual(result.items.count, 2)
    }

    func testResultPairsWithTheCallOfTheSameID() {
        let result = timeline([
            .call(id: 1, name: "bash", args: .object([:]), preview: nil),
            .call(id: 2, name: "read", args: .object([:]), preview: nil),
            .result(id: 1, ok: false, text: "boom", preview: nil),
        ])
        guard case .call(let first) = result.items[0].body, case .call(let second) = result.items[1].body else { return XCTFail("expected calls") }
        XCTAssertEqual(first.result, ToolResult(ok: false, text: "boom", preview: nil))
        XCTAssertNil(second.result)
    }

    func testResultForAnUnknownCallIsIgnored() {
        let result = timeline([.result(id: 9, ok: true, text: "x", preview: nil)])
        XCTAssertTrue(result.items.isEmpty)
    }

    func testTasksAreReplacedWhole() {
        let result = timeline([
            .tasks([TaskEntry(content: "a", status: .pending), TaskEntry(content: "b", status: .pending)]),
            .tasks([TaskEntry(content: "c", status: .running)]),
        ])
        XCTAssertEqual(result.tasks, [TaskEntry(content: "c", status: .running)])
        XCTAssertTrue(result.items.isEmpty)
    }

    func testAgentStepsAndDoneUpdateTheRunningAgentWithThatID() {
        let result = timeline([
            .agentStart(id: "explore-1", agent: "explore", label: "map", prompt: "go"),
            .agentStep(id: "explore-1", step: "Grep", tokens: 120),
            .agentDone(id: "explore-1", ok: true, text: "report"),
        ])
        guard case .agent(let run) = result.items.first?.body else { return XCTFail("expected agent") }
        XCTAssertEqual(run.step, "Grep")
        XCTAssertEqual(run.tokens, 120)
        XCTAssertEqual(run.outcome, AgentOutcome(ok: true, text: "report"))
    }

    func testTwoAgentsWithOneLabelKeepTheirOwnTranscripts() {
        let result = timeline([
            .agentStart(id: "explore-1", agent: "explore", label: "map", prompt: "a"),
            .agentStart(id: "explore-2", agent: "explore", label: "map", prompt: "b"),
            .agentText(id: "explore-1", text: "Fo"),
            .agentStep(id: "explore-2", step: "Grep", tokens: 5),
            .agentText(id: "explore-1", text: "und"),
            .agentResult(id: "explore-2", ok: false, text: "boom"),
        ])
        guard case .agent(let first) = result.items[0].body, case .agent(let second) = result.items[1].body else {
            return XCTFail("expected two agents")
        }
        XCTAssertEqual(first.entries, [.text("Found")])
        XCTAssertEqual(second.entries, [.step("Grep"), .result(ok: false, text: "boom")])
    }

    func testHelloReplacesTheTimelineAndPendingPrompts() {
        var result = timeline([.text("old"), .tasks([TaskEntry(content: "old", status: .pending)])])
        result.apply(.approve(approval(1)), at: now)
        let hello = Hello(info: SessionInfo(title: "T"), busy: true, items: [.user("hi")], pending: [.approval(approval(2))])
        result.apply(.hello(hello), at: now)
        XCTAssertEqual(result.items.map(\.body), [.user("hi")])
        XCTAssertEqual(result.prompts.map(\.id), [2])
        XCTAssertTrue(result.tasks.isEmpty)
        XCTAssertTrue(result.busy)
        XCTAssertEqual(result.info.title, "T")
    }

    func testSettledRemovesThePendingPrompt() {
        var result = Timeline()
        result.apply(.approve(approval(1)), at: now)
        result.apply(.approve(approval(2)), at: now)
        result.apply(.approve(approval(2)), at: now)
        result.apply(.settled(1), at: now)
        XCTAssertEqual(result.prompts.map(\.id), [2])
    }

    func testStatusKeepsFieldsItDoesNotCarry() {
        var result = Timeline()
        result.apply(.status(Status(title: "A", model: "m", mode: "default", context: 10)), at: now)
        result.apply(.status(Status(title: nil, model: nil, mode: nil, context: 55)), at: now)
        XCTAssertEqual(result.info.title, "A")
        XCTAssertEqual(result.info.context, 55)
    }

    private func approval(_ id: Int) -> Approval {
        Approval(id: id, tool: "bash", args: .object(["command": .string("ls")]), preview: nil)
    }
}
