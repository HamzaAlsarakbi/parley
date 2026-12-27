// swiftc -enable-bare-slash-regex Parley.swift Smoke.swift -o /tmp/parley-routing && /tmp/parley-routing
import Foundation

@main
struct Smoke {
    static func main() {
        let atlas = Destination(owner: "alex", project: "atlas", slug: "main", paused: false)
        let orbit = Destination(owner: "alex", project: "orbit", slug: "main", paused: false)
        func parse(_ input: String) -> Request {
            Request(input, threads: [atlas, orbit], aliases: ["al": "alex"])
        }
        let request = parse("Message Al’s Atlas agent asking about Atlas.")
        precondition(request.suggestion == atlas)
        precondition(request.question == "Can you tell me about Atlas?")
        precondition(parse("Message Alex's Orbit agent asking what changed?").suggestion == orbit)
        precondition(parse("Message Alex's agent asking about the demo").suggestion == nil)
        precondition(parse("Message Alex's agent asking about Atlas and Orbit").suggestion == nil)
        precondition(parse("Message Jo's agent asking about Atlas").choices.isEmpty)
        precondition(parse("What changed?").suggestion == nil)
        precondition(parse("Message Alex’s agent asking when the Atlas demo ships").suggestion == nil)
        var draft = Draft()
        draft.update(request)
        draft.update(parse("Message Alex’s agent asking about Atlas"))
        precondition(draft.target == nil)
        draft.choose(atlas)
        draft.editedQuestion = "Keep my edit"
        draft.update(parse("Message Alex’s agent asking when Atlas ships"))
        precondition(draft.target == atlas && draft.editedQuestion == "Keep my edit")
        draft.update(parse("Message Alex’s Orbit agent asking when it ships"))
        precondition(draft.target == nil && draft.editedQuestion == "Keep my edit")
    }
}
