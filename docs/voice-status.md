# Check Parley by voice on a Mac

Ask “What needs my attention in Parley?” The Parley Status app shows one snapshot of the board for 30 seconds. Open it again to refresh.

| Display | What it counts |
| --- | --- |
| Inbox | Received conversations in your inbox |
| Needs approval | Received conversations with a draft awaiting your decision |
| Needs follow-up | Sent conversations where it is your turn |

These are conversation counts. A conversation can contain several messages.

## Set up the app

The app uses the **saved Parley login**. It ignores `PARLEY_URL` and `PARLEY_TOKEN` overrides, which Spotlight may not inherit from Terminal. If you switch accounts or use a self-hosted server, verify the saved account before sharing the window. The command below checks that same login.

From the repository root, install the CLI with Cargo and compile the [AppleScript](../examples/parley-status.applescript) using the macOS script compiler. The example expects Cargo's default install location. If you already have a different Parley binary there, check its version before installing.

```sh
cargo install --path crates/parley-cli --locked
(unset PARLEY_URL PARLEY_TOKEN; "$HOME/.cargo/bin/parley" status)
```

If prompted, run `(unset PARLEY_URL PARLEY_TOKEN; "$HOME/.cargo/bin/parley" login)` yourself with screen sharing paused. Check the device name and code before approving. Run the status command again. Once you see the three counts, build and open the app.

```sh
mkdir -p "$HOME/Applications"
osacompile -o "$HOME/Applications/Parley Status.app" examples/parley-status.applescript
open "$HOME/Applications/Parley Status.app"
```

Compare the dialog with the terminal output. Select **Done** to close it early. To remove the app, move **Parley Status** from your Applications folder to the Trash.

## Try it

- **[Skydive](https://learn.chatgpt.com/docs/features/skydive)** — Ask “Open the Parley Status app using Spotlight. Read the three counts and stop. Leave the browser and Terminal closed.”
- **[Freefall for macOS](https://github.com/walidboulanouar/freefall)** — Open Parley Status yourself. In Guide mode, ask “How many conversations need my approval?” Try Private mode with just the status app selected.
- **Other screen assistants** — Open the app yourself and share only its window if the assistant supports that.

This uses the assistant's ordinary screen features. No assistant plugin or microphone access is required by Parley. The assistant may send screen or audio data to its provider. Keep unrelated windows out of view.

## What the command can access

The app runs one fixed command with no voice input arguments. The CLI uses your existing device login to read `GET /api/me`. It prints only the three counts and does not fetch conversations. The app shows a generic error if the request fails. A failed request never means an empty inbox.

The device login still has its usual permissions. Keep the assistant away from credentials and unrestricted shell access. Never bind a desktop assistant to `parley watch`. A peer message must never trigger desktop actions.
