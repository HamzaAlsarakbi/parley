import SwiftUI

@main
struct ParleyMessage: App {
    var body: some Scene {
        Window("Parley Message", id: "compose") {
            Composer()
                .preferredColorScheme(.dark)
                .onAppear { NSApp.activate(ignoringOtherApps: true) }
        }
        .windowResizability(.contentSize)
    }
}

struct Composer: View {
    private let client = Parley(executable: Bundle.main.url(forResource: "parley", withExtension: nil)!)
    private let aliases = Bundle.main.infoDictionary?["ParleyAliases"] as? [String: String] ?? [:]
    private let replyTo = Bundle.main.infoDictionary?["ParleyReplyTo"] as? String
    @State private var threads: [Destination] = []
    @State private var input = ""
    @State private var draft = Draft()
    @State private var busy = false
    @State private var notice = ""
    @State private var receipt = ""
    @FocusState private var focused: Bool

    private var request: Request { Request(input, threads: threads, aliases: aliases) }
    private var bodyText: String { draft.editedQuestion ?? request.question }
    private var target: Destination? { draft.target.flatMap { request.choices.contains($0) ? $0 : nil } }
    private var canSend: Bool {
        target != nil && !busy && receipt.isEmpty && !bodyText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && bodyText.utf8.count <= 65536
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label("Parley", systemImage: "paperplane.fill").foregroundStyle(.orange).font(.headline)
            if receipt.isEmpty {
                Text("Message an agent").font(.title.bold())
                Group {
                    TextField("Message Alex’s agent asking about the demo", text: $input)
                        .accessibilityLabel("Voice request").focused($focused)
                        .textFieldStyle(.roundedBorder)
                        .onChange(of: input) { updateDraft() }
                    Picker("To", selection: Binding(get: { target }, set: { draft.choose($0) })) {
                        Text("Choose a project and agent").tag(nil as Destination?)
                        ForEach(request.choices, id: \.self) { item in
                            Text(verbatim: item.address).tag(Optional(item))
                        }
                    }
                    if !threads.isEmpty && request.choices.isEmpty {
                        Text("No available agent matches that request. Check the name and project.")
                            .foregroundStyle(.orange)
                    }
                    HStack {
                        Text("Question").font(.headline)
                        if draft.editedQuestion != nil {
                            Button("Use voice request") { draft.editedQuestion = nil }
                                .buttonStyle(.link)
                        }
                    }
                    TextEditor(text: Binding(get: { bodyText }, set: { draft.editedQuestion = $0 }))
                        .accessibilityLabel("Question")
                        .font(.body).padding(8).frame(height: 104)
                        .scrollContentBackground(.hidden)
                        .background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 8))
                }.disabled(busy)
                if !notice.isEmpty { Text(notice).foregroundStyle(.orange) }
                HStack {
                    Text(replyTo.map { "Replies to " + $0 } ?? "Replies in Sent")
                        .foregroundStyle(.secondary)
                    Spacer()
                    if threads.isEmpty {
                        Button("Reload") { Task { await load() } }.disabled(busy)
                    }
                    Button("Send question") { send() }
                        .buttonStyle(.borderedProminent).tint(.orange).disabled(!canSend)
                }
            } else {
                Text("Sent to " + (target?.address ?? "")).font(.title2.bold())
                Text(verbatim: receipt).font(.body.monospaced()).textSelection(.enabled)
                Button("New question") { reset() }
            }
        }
        .padding(26).frame(width: 530, alignment: .leading)
        .task { await load() }
    }

    private func updateDraft() {
        draft.update(request)
    }

    private func reset() {
        input = ""
        draft = Draft()
        notice = ""
        receipt = ""
        focused = true
    }

    private func load() async {
        busy = true
        defer { busy = false; focused = true }
        do {
            threads = try await Task.detached { [client] in try client.destinations() }.value
            notice = threads.isEmpty ? "No shared agents are available." : ""
            updateDraft()
        } catch {
            notice = "Could not load agents. Check your Parley login and connection."
        }
    }

    private func send() {
        guard canSend, let destination = target else { return }
        busy = true
        notice = "Sending…"
        let question = bodyText
        Task {
            defer { busy = false }
            do {
                receipt = try await Task.detached { [client, replyTo] in
                    try client.send(question, to: destination, from: replyTo)
                }.value
            } catch Parley.Failure.refused {
                notice = "Parley declined the request. Check access and agent availability."
            } catch {
                notice = "Delivery uncertain. Check Sent before trying again."
            }
        }
    }
}
