# Agent Co-op privacy notice

**Last updated:** 30 December 2026, for version 1.0.2

**Publisher:** MaxTheMiracle

**Privacy and deletion requests:** mbottan@outlook.com

## What the dashboard reads and why

Agent Co-op uses local information to show account activity, match chats to windows and deliver project messages. You choose which accounts to add. Sign in through the official provider apps. The dashboard does not ask for your provider password or read your sign-in files.

- **Accounts and windows.** The dashboard uses account labels, agent names, app and profile paths, plan settings, launch commands, running process details and window identifiers to find the right app. It uses usage readings, limits and reset times to estimate activity. Local estimates may miss work on another device.
- **Chats.** For Claude, it reads local session status, chat identifiers, titles and timestamps from app profiles and session files under `~/.claude/sessions`. When you open a chat, it can read recent conversation content from `~/.claude/projects`. For Codex, it reads thread titles and identifiers from local state databases, checks session locks and reads portions of session logs under the configured Codex homes, including the default `~/.codex`. Those portions can contain conversation text even when the dashboard is checking only usage, timing, what a finished task cost or whether a turn ended in a question. Task costs are worked out on this PC and are not sent anywhere. Opening a linked chat displays recent content. The dashboard does not maintain a separate transcript archive.
- **Projects and tasks.** Messages, questions, replies, queued assignments, project names, shared folder paths, coordinator rules, status and stop requests support coordination. A task’s first line can become its title. Keep sensitive information out of titles and include only material you intend to share with participating agents.

## Where information is kept

Here, `~` means your Windows user folder. The default dashboard folder is `~/.agent-coop`. The environment setting `AGENT_COOP_HOME` can change it. A custom accounts path can also be used.

- **`accounts.json` and `accounts.json.bak`**: Current and previous settings, account details, project references and paths
- **`profiles/<agent>`**: Separate app profiles created through the dashboard. Provider apps may store session data, credentials and chat history here. For a new Codex profile the dashboard sets Codex’s own option to keep its sign-in in a file under codex-home. Codex writes and reads that file, the dashboard never does
- **window**: Browser profile, cache and local preferences such as appearance, selected view, guide completion and notices
- **`running.json`**: Temporary local address and session key used to reopen the running dashboard. Treat this file as private
- **mailbox, `projects/<id>/mailbox` or a configured agent-post folder elsewhere**: Agent names, messages and replies, queues, rules, notes, usage records, limits, chat links, wake requests and shared files
- **`~/.agent-post`**: Mailbox configuration and local links that can include profile paths and launch commands

Night work, while it is on, asks Windows to keep the computer awake; nothing about it leaves the computer. Connecting agents can install agent-post under `~/.agents/skills/agent-post` or `~/.claude/skills/agent-post` and place integration files under the dashboard’s agent-post and runtime folders. Turning off Save usage, a setting of earlier versions, changes a Codex home’s `config.toml` and can leave a previous copy named `config.toml.before-agent-coop`. Start with Windows adds an Agent Co-op entry under the current user’s Windows Run key.

## What can leave your computer

The dashboard serves its interface on the local loopback address `127.0.0.1` with a new access key for each launch. The dashboard has no built-in analytics upload.

Sending a task writes its full text to the selected mailbox. People and programs with access to that folder may read or change it. If you choose a shared or synchronized location, its sharing and backup settings apply.

Agent-post can request usage through the provider app and send a wake prompt to a linked chat. That prompt includes agent names and the title of the task or message, and may include a message count. The title becomes part of that chat, so the agent’s provider receives it even before the agent reads the rest. Do not put confidential details in titles. An agent may then read the full task, replies or shared files and use them in a provider session. If you chose "They start by themselves", this can happen without another click, for Claude and Codex alike. If you chose "I start them", messages and tasks stay on this PC until you press Wake up. Until you choose, nothing starts by itself. If you turn it on in Settings, a waiting task that would not fit before an agent's limit can move to a free agent of the other maker, so that maker receives the task instead. It is off until you choose "Move it" or "Ask me before it moves". A task you gave to one agent yourself stays with it. Provider services may receive that content and charge the turn against your account allowance. Their own retention and privacy terms apply.

If you press Shorten chat, or while "Shorten its chat by itself" is on for a Codex account, Agent Co-op asks Codex to sum up that chat. That setting is off until you turn it on for an account. It works only while "Let me open and close my apps from here" is on. OpenAI processes the chat for it and it uses your allowance. Agent Co-op keeps only the chat's identifier, its size before and after, the time and any error.

Setup and wake actions can copy instructions to the Windows clipboard. Clipboard history or synchronization may retain them. Desktop notices can expose names or activity to someone looking at your screen. Browser services, custom launch commands and the Store may process data under their own settings and terms.

## Purchases

Paid plans are sold through the Microsoft Store. The app asks Windows which Agent Co-op add-ons you own and keeps the last known plan on this computer. It does not receive your payment details. Microsoft processes purchases under its own privacy statement.

## Retention, controls and deletion

Local settings and mailbox records can remain after you close or uninstall the app. There is no single automatic deletion period for these records. Removing an account card leaves its profile and messages in place. Previous settings can remain in the backup.

- To stop every automatic start, open Settings, "Who starts your agents", and choose "I start them". It covers Claude and Codex in every project and is never tied to a plan. An agent that is already working ends what it has. Messages that were already read by an agent stay in its chat.
- Turn off notices and Start with Windows in settings. Turn off Save usage for affected accounts before disconnecting them. Clear notification and clipboard history in Windows if needed.
- Sign out of any dedicated profiles through the official apps. Close the dashboard and related apps. Check whether other users or projects rely on the same mailbox or profiles.
- To clear dashboard preferences, remove the dedicated window folder. To reset account settings, remove both the active accounts file and its backup. Save any project or profile data you need before removing the entire dashboard folder.
- For a separate mailbox, remove only records or folders you control. Coordinate deletion with anyone sharing it. Check synchronized copies, backups and the Recycle Bin. A project’s working directory may contain independent work files.
- If you no longer use agent-post, disconnect its plugin and remove only its dedicated configuration, links and skill folders that you no longer need. Preserve unrelated app settings. Review any remaining Codex configuration backup separately before removing it.
- Use the provider’s own controls for provider chat history, cloud data and account deletion. Removing local files does not cancel subscriptions or erase copies already received by others.

For help with access, correction or deletion, contact mbottan@outlook.com. Include the app version and a description of the request. Do not send passwords, session keys or private transcripts.
