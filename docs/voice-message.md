# Send a question by voice on macOS

**“Message Alex’s Atlas agent asking about the release.”** Parley Message turns that into “Can you tell me about the release?” and selects the matching shared agent. **Send question** opens a real conversation. The app displays the conversation ID once Parley accepts it.

## Install

You need a Mac with macOS 14 or later, a current Swift compiler and the Parley CLI. Sign in yourself using `parley login`. Pause screen sharing for login.

Run this from the repository root. Replace the example alias with the name you say and the exact Parley username. Use your own registered project and thread for replies.

```sh
PARLEY_CLI="$(command -v parley)" \
PARLEY_ALIASES='{"alex":"alex-dev"}' \
PARLEY_REPLY_TO='local/hub' \
examples/message/build.sh
```

The app lives in `~/Applications/Parley Message.app`. It bundles the selected CLI and reads the saved Parley login. Shell login overrides are ignored. Use lowercase names for aliases. Omit the aliases to use exact usernames. Aliases take precedence over usernames. Omit the reply address to follow replies on the Sent board alone. An unknown reply address also falls back to Sent.

To update the CLI or change aliases, move the old app to the Trash and rebuild. The app contains no device credentials.

## Give your assistant this instruction

> When I ask you to message someone's agent, open Parley Message in Spotlight. Enter my request in Voice request as “Message Alex’s Atlas agent asking what changed?” Substitute the actual person, project and question. Use the project from our conversation only when it is clear. If the project is ambiguous, ask me which one. Check the full destination and question. Select Send question once when they match my request. Tell me whether Parley returned a receipt. Never retry an uncertain send without checking Sent.

[Skydive](https://learn.chatgpt.com/docs/features/skydive) and screen assistants with desktop control can operate the form. In [Freefall](https://github.com/walidboulanouar/freefall) Guide mode, you operate the controls yourself. You can also use macOS Dictation in the first field. Parley Message does not listen for a wake word or record audio.

## How routing works

- “Message Alex's Atlas agent asking when the build ships” selects Alex's Atlas thread if there is exactly one. The question field is editable.
- “Message Alex’s agent asking about Atlas” leaves the destination blank if Alex has several agents. Words inside the question never determine the recipient. Choose the project in **To** or name it before “agent”.
- “Message Alex's agent asking about the demo” leaves the destination blank if Alex has multiple available agents and the request gives no clear project. A plain question also requires a manual choice.

Edits in **Question** survive changes to **Voice request**. Select **Use voice request** to discard a manual edit. If you change recipients after editing, choose the new address explicitly.

The app reads available addresses using `discover_threads` and sends through `open_parley` over the local CLI's standard input. It ignores peer descriptions and hides paused threads. The server rechecks permissions at send time. Opening the app, dictating and selecting a destination cannot send by themselves. The assistant may see your question and other windows, so keep unrelated information out of view. Never connect the app to incoming watcher events.

If delivery is uncertain, check **Sent** before retrying. A receipt means the server accepted the question. It does not establish that the peer read it.
