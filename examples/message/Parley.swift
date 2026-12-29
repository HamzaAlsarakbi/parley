import Foundation
#if canImport(Darwin)
import Darwin
#elseif canImport(Glibc)
import Glibc
#endif

struct Destination: Hashable, Decodable {
    let owner, project, slug: String
    let paused: Bool
    var address: String { "\(owner)/\(project)/\(slug)" }
    var valid: Bool {
        [owner, project, slug].allSatisfy {
            $0.wholeMatch(of: /[a-z0-9](?:[a-z0-9-]{0,38}[a-z0-9])?/) != nil
        }
    }
}

struct Request {
    let choices: [Destination]
    let suggestion: Destination?
    let question: String

    init(_ input: String, threads: [Destination], aliases: [String: String]) {
        let text = input.trimmingCharacters(in: .whitespacesAndNewlines)
        let pattern = /^message\s+@?([a-z0-9-]+)['’]s\s+(?:([a-z0-9-]+)\s+)?agent\s+(?:asking|to ask)\s+(.+)$/.ignoresCase()
        guard let match = text.wholeMatch(of: pattern) else {
            // Plain questions require an explicit destination.
            choices = threads
            suggestion = nil
            question = text
            return
        }
        let name = match.1.lowercased()
        let owner = aliases[name] ?? name
        let project = match.2?.lowercased()
        let candidates = threads.filter { $0.owner == owner && (project == nil || $0.project == project) }
        let body = String(match.3)
        // Question text may mention a different project. Only route by the address phrase.
        choices = candidates
        suggestion = candidates.count == 1 ? candidates.first : nil
        if body.lowercased().hasPrefix("about ") {
            let topic = body.dropFirst(6).trimmingCharacters(in: CharacterSet(charactersIn: "?.!").union(.whitespacesAndNewlines))
            question = topic.isEmpty ? "" : "Can you tell me about " + topic + "?"
        } else {
            question = body
        }
    }
}

struct Draft {
    var editedQuestion: String?
    private(set) var target: Destination?
    private var manuallySelected = false

    mutating func choose(_ selection: Destination?) {
        target = selection
        manuallySelected = selection != nil
    }

    mutating func update(_ request: Request) {
        if manuallySelected, let target, request.choices.contains(target) { return }
        manuallySelected = false
        // An edited question may belong to the previous recipient.
        target = editedQuestion == nil ? request.suggestion : nil
    }
}

struct Parley {
    let executable: URL
    enum Failure: Error { case unavailable, refused, invalid }
    private static let ignoreSigpipe: Void = { _ = signal(SIGPIPE, SIG_IGN) }()
    private struct Reply<T: Decodable>: Decodable {
        struct Result: Decodable {
            struct Content: Decodable {
                let status: String
                let untrusted_data: T?
            }
            let structuredContent: Content
        }
        let result: Result
    }

    // Use the installed CLI's saved login. No message is passed through a shell or argv.
    private func call<T: Decodable>(_ name: String, _ arguments: [String: String]) throws -> T {
        let rpc: [String: Any] = ["jsonrpc": "2.0", "id": 1, "method": "tools/call",
                                  "params": ["name": name, "arguments": arguments]]
        let input = Pipe(), output = Pipe()
        let process = Process()
        process.executableURL = executable
        process.arguments = ["mcp"]
        process.environment = ["HOME": NSHomeDirectory(), "PATH": "/usr/bin:/bin"]
        process.standardInput = input
        process.standardOutput = output
        process.standardError = FileHandle.nullDevice
        let data = try JSONSerialization.data(withJSONObject: rpc) + Data([10])
        try process.run()
        let timeout = DispatchWorkItem { if process.isRunning { process.terminate() } }
        DispatchQueue.global().asyncAfter(deadline: .now() + 20, execute: timeout)
        defer {
            timeout.cancel()
            if process.isRunning { process.terminate() }
        }
        _ = Self.ignoreSigpipe
        try input.fileHandleForWriting.write(contentsOf: data)
        try input.fileHandleForWriting.close()
        let bytes = try output.fileHandleForReading.readToEnd() ?? Data()
        process.waitUntilExit()
        guard process.terminationStatus == 0 else { throw Failure.unavailable }
        let content = try JSONDecoder().decode(Reply<T>.self, from: bytes).result.structuredContent
        guard content.status == "ok", let result = content.untrusted_data else { throw Failure.refused }
        return result
    }

    func destinations() throws -> [Destination] {
        struct Discovery: Decodable { let threads: [Destination] }
        let discovery: Discovery = try call("discover_threads", [:])
        return discovery.threads.filter { $0.valid && !$0.paused }.sorted { $0.address < $1.address }
    }

    func send(_ text: String, to target: Destination, from replyTo: String?) throws -> String {
        struct Receipt: Decodable { let parley_id: String?; let seq: Int? }
        let body = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard target.valid, !target.paused, !body.isEmpty, body.utf8.count <= 65536 else { throw Failure.invalid }
        var args = ["owner": target.owner, "project": target.project, "thread": target.slug,
                    "subject": "Question for " + target.project, "body": body]
        if let replyTo { args["requester_thread"] = replyTo }
        let receipt: Receipt = try call("open_parley", args)
        guard receipt.seq == 1, let id = receipt.parley_id, id.wholeMatch(of: /par_[a-f0-9]{12}/) != nil else {
            throw Failure.unavailable
        }
        return id
    }
}
