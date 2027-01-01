# Hand the system keyboard layout to libxkbcommon. Values already in the environment win.
# Debian, Ubuntu and systemd store it under the same names. Without a file the layout is US.
luma_keyboard() {
    local file names
    [ -z "${XKB_DEFAULT_LAYOUT:-}" ] || return 0
    for file in "$@"; do
        [ -r "$file" ] || continue
        names=$(
            unset XKBMODEL XKBLAYOUT XKBVARIANT XKBOPTIONS
            . "$file" >/dev/null 2>&1 || exit 0
            printf '%s|%s|%s|%s' "${XKBMODEL:-}" "${XKBLAYOUT:-}" "${XKBVARIANT:-}" "${XKBOPTIONS:-}"
        ) || continue
        IFS='|' read -r XKB_DEFAULT_MODEL XKB_DEFAULT_LAYOUT XKB_DEFAULT_VARIANT XKB_DEFAULT_OPTIONS <<<"$names"
        if [ -n "$XKB_DEFAULT_LAYOUT" ]; then
            export XKB_DEFAULT_MODEL XKB_DEFAULT_LAYOUT XKB_DEFAULT_VARIANT XKB_DEFAULT_OPTIONS
            return 0
        fi
        unset XKB_DEFAULT_MODEL XKB_DEFAULT_LAYOUT XKB_DEFAULT_VARIANT XKB_DEFAULT_OPTIONS
    done
}
