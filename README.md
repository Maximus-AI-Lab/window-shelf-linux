# Window Shelf for Linux

**Keep your windows out of the way and one touch from coming back.**

Window Shelf hides the apps you choose at the edges of the screen when you stop using them. Touch the edge with the pointer and the window slides back. Great for chat, music and notes.

![A chat window slides out through the left edge of the screen, with a golden light around it](images/linux-2-slide.png)

Free and complete, with no ads and no account. If it helps you, [a coffee on Ko-fi](https://ko-fi.com/maxthemiracle) helps me keep improving it. Thank you!

## What works where

| | Ubuntu 24.04, 26.04 and 26.10, and Debian 13 (GNOME) | Pop!_OS 26.04 (COSMIC) |
|---|---|---|
| Hide at any edge and slide back | Yes | Yes, at the speed COSMIC uses |
| Keyboard shortcuts | In the settings | You paste a command in COSMIC Settings |
| Light at the edge | Yes | Yes |
| Twelve looks for the settings window | Yes | Yes |
| Shelf Bar with your apps, files and folders | Yes | No |
| Ten lights for moving windows | Yes | No |
| Previews and a strip that stays visible | Yes | No |

It needs a 64-bit Intel or AMD PC and the default desktop of those systems. **This is an early version.** So far it has only been tested with automatic tests, in separate virtual desktops. Nobody has used it day to day yet. Please [tell me](../../issues) how it goes on yours.

## Install

1. Download the `.deb` file from [Releases](../../releases/latest).
2. Open a terminal in the folder where you saved it and run:

   ```sh
   sudo apt install ./window-shelf_0.5.0_amd64.deb
   ```
3. Log out and log back in.
4. Open **Window Shelf** from your apps. Open the app you want to hide, choose **Add an app** and pick its edge.

The window hides after 10 seconds without use. A hidden window is a minimized one, so the dock and Alt+Tab bring it back too.

To remove it, run `sudo apt remove window-shelf`. Your settings stay in `~/.config/window-shelf`.

## Pictures

![The Shelf Bar at the bottom of the screen, with a carbon fiber background](images/linux-1-shelf-bar.png)

![The settings window with the Carbon gold look](images/linux-3-looks.png)

The windows in these pictures are invented examples.

## If something goes wrong

Open an [issue](../../issues) with your system and its version, what you did, and the result of this command. Read it first and remove anything you don't want to share.

```sh
journalctl --user -b | grep -i "window shelf"
```

## Build it yourself

You need Rust, `python3` and `dpkg`.

```sh
rustup target add x86_64-unknown-linux-musl
cargo test
scripts/build.sh
```

The package is left in `dist/`. The part that decides when to hide and show is in Rust (`src/`). The part that moves the windows on GNOME is a GNOME Shell extension (`extension/`).

## Also by MaxTheMiracle

- [Window Shelf for Windows](https://apps.microsoft.com/detail/9PJBD2CFQPGG)
- [Surround Expansion](https://apps.microsoft.com/detail/9NZ7S6JX2BJ4)

## License

[GNU General Public License, version 3 or later](LICENSE). The libraries inside the program keep their own licenses, and the package includes their texts.
