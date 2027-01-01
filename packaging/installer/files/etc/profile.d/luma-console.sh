# Live media only: the first text console opens the large-type console once per login.
if [ "$(tty)" = /dev/tty1 ] && [ -z "${TMUX:-}" ] && grep -q boot=casper /proc/cmdline; then
    luma-console
fi
