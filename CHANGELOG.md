# Luma Desktop changelog

The first three Alpha numbers retrospectively identify the three builds retained on January 2, 2027. Dates use UTC. Each heading identifies a package build. Promotion preserves its binaries and version.

[Stable packages](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-stable) · [Development packages](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-testing) · [Release process](packaging/deb/updates.md#release-procedure)

## Unreleased

- Software Update asks before adding Ubuntu packages on a system without the Ubuntu index, shows why an update failed beside the button and keeps the details in a log. It shows download and installation progress and offers Restart Luma at the end. The Luma menu keeps working between an update and the next login.

- Wallpaper and Fluir now include Magnolia at Dusk, Pastel Eclipse and Indigo Glass alongside the original Luma design.

- System Settings → Screen Saver adds Fluir. Choose Gentle or Abstract motion, adjust the speed, intensity and idle delay, and preview the current wallpaper full screen. Changing the wallpaper here also updates the desktop.

- Software Update asks before adding Ubuntu packages on a system without the Ubuntu index, shows why an update failed beside the button and keeps the details in a log. The Luma menu keeps working between an update and the next login.

- The [print sheet](docs/luma-pdf.md) shows pages beside the settings and detects supported options on the selected local CUPS queue.

- [Print integration](https://github.com/gitlares/Luma-Desktop/commit/3778cae) adds CUPS job previews, XDG layout options, printer settings and modal dialogs for exported Wayland windows after the Alpha 5 cut.

## 0.1 Alpha 5 · 2027-01-02

Development only. [Source](https://github.com/gitlares/Luma-Desktop/commit/b43baf4) · `0.1.0+git202701020806.alpha5`

| Package | SHA-256 |
| --- | --- |
| luma-desktop | `a4dbb2a11a88c44316ec682bd0c226802819d6e38cbbd51940fc923e3ddf4469` |
| luma-os | `0e9bfb84a65360961d0d50e8c734e28da08a6ea03818b2c60a5027177be1bc7c` |

- Drag applications to the desktop or Dock. Downloads and Trash appear at the end of the Dock.
- [Luma PDF](docs/luma-pdf.md) adds Trazo export, an on-demand Files preview and a shared Save as PDF dialog for the local CUPS destination and XDG Print portal. XDG Print users can preview pages and zoom before saving. Trazo also gains an in-window Open and Save As chooser.

- Login screen, Users & Groups, user switching and Lock Screen settings landed after the Alpha 4 source snapshot. See [ce657a9](https://github.com/gitlares/Luma-Desktop/commit/ce657a9).

The update may request additional Ubuntu dependencies for accounts, fonts and printing. In a disposable Ubuntu 26.04 container, both packages upgraded from Alpha 4, retained Development and restored offline in both directions. The local PDF queue test passed. Physical login and desktop behavior remain unverified for this build.

## 0.1 Alpha 4 · 2027-01-02

Development only. [Source](https://github.com/gitlares/Luma-Desktop/commit/2c489dd) · `0.1.0+git202701020725.alpha4`

[Settings verification](docs/screenshots/alpha4/verification.md) · SHA-256 for the signed index entries

| Package | SHA-256 |
| --- | --- |
| luma-desktop | `e62e6ce05cee5137d53e22e5a9b3aa55d2e2bf109a93bc7998c46a626c5b3d0e` |
| luma-os | `9ee1418276216abd3f93a961acd2a140dd199f7def6e43a0c94c00fd1f8a0633` |

- Software Update uses short Alpha numbers for installation, available updates and restore. APT continues to use exact package versions.
- Updated Trazo artwork and window corners.
- Notes saves locally and displays a confirmation. Wait for it before quitting. See [a1db706](https://github.com/gitlares/Luma-Desktop/commit/a1db706).
- Trazo can ignore case or match whole words in Find and Replace. See [6a27126](https://github.com/gitlares/Luma-Desktop/commit/6a27126).

## 0.1 Alpha 3 · `0.1.0+git202701020632.0b798ed` · 2027-01-02

Released to Development and Stable. [Source](https://github.com/gitlares/Luma-Desktop/tree/0b798ed)

- Read release notes, switch channels, update and restore an available previous version in [System Settings](docs/screenshots/0b798ed/native.png).
- Browse Files in four views, preview items, follow copy progress and recover items from Trash.
- Reopening an application can focus its existing main window instead of creating a duplicate.
- Notes is still temporary in this build. Save important text elsewhere.

## 0.1 Alpha 2 · `0.1.0+git202701020611.c170632` · 2027-01-02

Development. [Source](https://github.com/gitlares/Luma-Desktop/tree/c170632)

- Open and edit UTF-8 text and basic RTF documents in Trazo.
- Explore folders in Files with tabs, search and keyboard shortcuts.
- Review update instructions and actions in [Settings](docs/screenshots/c170632/update.png).

## 0.1 Alpha 1 · `0.1.0+git202701020506.28bd8c2` · 2027-01-02

Development. [Source](https://github.com/gitlares/Luma-Desktop/tree/28bd8c2)

- Press Control+Command+Q to [lock all displays](docs/screenshots/28bd8c2/lock.png). Unlock with your account password through PAM. Automatic locking and crash recovery still need validation.
- Paste with Command+V in Brave and keep a size-limited Wayland clipboard selection after the source app closes.
