# Manual lock and session recovery

**Experimental on Ubuntu 26.04.** Sign in with a local account whose password you know. Save your work before trying this build. After updating, log out and back in to start the new compositor. Press **Control + Command + Q** (Control + Super + Q on PC keyboards). Wait for the clock, account and password field. Type your password and press Return. Backspace removes one character, Escape clears the field. A rejected attempt has a short cooldown.

![Clock, account and password field over the Luma wallpaper](screenshots/aa2b544/lock.png)

[Spanish capture](screenshots/aa2b544/lock-es.png) · Both images show a disposable account in a virtual machine.

## What survives

| Event | Expected result |
| --- | --- |
| Manual lock and unlock | Applications stay connected. Keyboard focus returns to the front window after authentication. |
| Authentication helper exits unexpectedly | The compositor stays locked. A fresh attempt starts on the next key after the cooldown. |
| Panel exits | The supervisor can restart it independently. It has no unlock authority. |
| Physical compositor crashes | Its Wayland connections end. The supervisor starts a replacement locked and can reopen Notes, Finder and Settings. Early crashes skip reopening applications. |
| More than three successive recovery attempts | The session ends and returns to the configured login manager. Failed recovery skips the interactive rollback prompt. |

Reopening a program does not guarantee preservation of documents, terminals, external applications or workspaces. The current login manager still decides who can start a new session. With automatic login enabled, a reboot can open a new desktop without a password.

## Trust boundary

The production GLES compositor renders the clock, account and masked password field independently on each output, including mirrors. It excludes desktop surfaces and blocks desktop commands while locked. The pointer only reaches the Switch User button, which opens a login screen on another console and unlocks nothing. Only physical keyboard events go to a one-attempt helper over a private socket. The virtual lab permits synthetic keys and captures for testing. Never enter a real password in the lab.

The helper resolves the real UID, uses the configured XKB layout and checks the local Linux-PAM service in `/etc/pam.d/luma-lock`. Both [authentication](https://man7.org/linux/man-pages/man3/pam_authenticate.3.html) and [account policy](https://man7.org/linux/man-pages/man3/pam_acct_mgmt.3.html) must succeed. The compositor requires a success message and the expected exit status. No password is sent through the panel, command line, environment or log. A missing service file, blank password or unsupported conversation fails closed. This implementation supports one hidden password prompt. Avoid accounts requiring multiple challenges, a password reset or hardware-only credentials.

The target is a person at the keyboard. Compromised user processes, root access, boot security and disk protection require separate defenses. The lock also starts after the displays turn off when idle and when changing users, as chosen in Settings, Lock Screen. There is no lock on sleep or lid close, because Luma does not suspend yet. An account with an empty or disabled password is never locked. Keep using test data until physical suspend, wake, output changes, keyboard layouts and recovery have been reviewed.

## Reproduce

Run `./probe-lock.sh` from `experiments/compositor` with an unprivileged Ubuntu lab account, a release compositor, Bubblewrap and OpenSSL. The script overlays disposable passwd, shadow and PAM files in a private mount namespace. It exercises both the shortcut and recovery entry on two virtual displays, creates a second Wayland window, kills the helper, rejects an incorrect password and checks keyboard isolation before accepting the test password. Use `LUMA_LANGUAGE=es` for Spanish and `LUMA_LOCK_CAPTURE=/absolute/path/frame.rgba` for the 1920 × 1080 frame. The test utilities are outside the desktop package.

Run `python3 -B probe-recovery.py` separately with the panel built to check restart bounds and supported app reopening in the virtual lab. The ordinary virtual supervisor does not request authentication. The lock probe sets the same recovery flag used by the physical launcher.
