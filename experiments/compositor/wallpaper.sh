# Sourced by both launchers. Settings calls the same renderer on a worker.
luma_source() {
    case "$1" in
        default) wall_file="$XDG_RUNTIME_DIR/wall.png" ;;
        magnolia|eclipse|indigo)
            wall_file="${XDG_DATA_HOME:-$HOME/.local/share}/luma/wallpapers/$1.png"
            [ -r "$wall_file" ] || wall_file="$LUMA_WALLPAPER_DIR/$1.png" ;;
        hello-grey)
            wall_file="${XDG_DATA_HOME:-$HOME/.local/share}/luma/wallpapers/hello-grey.png"
            [ -r "$wall_file" ] || wall_file="${wall_file%.png}.heic" ;;
        *) return 1 ;;
    esac
    test -r "$wall_file"
}

luma_render() {
    luma_source "$1" &&
        magick "${wall_file}[0]" -filter Lanczos -resize "$2^" -gravity center -extent "$2" -alpha off -depth 8 "rgba:$3" &&
        [ "$(wc -c <"$3")" -eq "$((${2%x*} * ${2#*x} * 4))" ]
}

luma_prepare_wallpaper() {
    printf '%s\n' "$2" | LC_ALL=C grep -Eq '^[1-9][0-9]{0,4}x[1-9][0-9]{0,4}$' || return 1
    [ "${2%x*}" -le 16384 ] && [ "${2#*x}" -le 16384 ] &&
        [ "$((${2%x*} * ${2#*x}))" -le 40000000 ] || return 1
    unset LUMA_BACKGROUND_RGBA LUMA_WALLPAPER LUMA_WALLPAPER_TOOL
    export LUMA_WALLPAPER_DIR="$PWD/../../assets/wallpapers"
    export LUMA_WALLPAPER_SIZE="$2"
    name=${LUMA_WALLPAPER_NAME:-}
    if [ -z "$name" ]; then
        saved="${XDG_CONFIG_HOME:-$HOME/.config}/luma/wallpaper"
        if [ -f "$saved" ]; then
            IFS= read -r name <"$saved" || name=default
        fi
        name=${name:-default}
    fi
    GIO_USE_VFS=local rsvg-convert -w "${2%x*}" -h "${2#*x}" ../extensions/wallpaper.svg -o "$1/wall.png" || return 1
    if ! luma_source "$name"; then
        if [ -n "${LUMA_WALLPAPER_NAME:-}" ]; then
            echo 'Unknown or unavailable wallpaper' >&2
            return 1
        fi
        name=default
        luma_source "$name" || return 1
    fi
    if [ "${LUMA_WALLPAPER_MODE:-auto}" != gpui ] && command -v magick >/dev/null &&
       luma_render "$name" "$2" "$1/wall.rgba"; then
        export LUMA_BACKGROUND_RGBA="$1/wall.rgba" LUMA_WALLPAPER_TOOL="$PWD/wallpaper.sh"
        printf '%s\n' "$name" > "$1/wall-active"
        # The compositor removes wall.rgba once loaded. The menu bar picks its text color from these rows.
        head -c "$((${2%x*} * 32 * 4))" "$1/wall.rgba" > "$1/wall-top.raw"
    else
        export LUMA_WALLPAPER="$wall_file"
    fi
}

case "${1:-}" in
    --luma-preview)
        set -eu
        luma_source "$2"
        tmp="$XDG_RUNTIME_DIR/preview-$2-$$.png"
        magick "${wall_file}[0]" -thumbnail '512x288^' -gravity center -extent 512x288 -strip "$tmp"
        mv "$tmp" "$XDG_RUNTIME_DIR/preview-$2.png"
        ;;
    --luma-prepare)
        set -eu
        # The compositor keeps the current size here.
        size=$LUMA_WALLPAPER_SIZE
        if [ -s "$XDG_RUNTIME_DIR/output-size" ]; then size=$(cat "$XDG_RUNTIME_DIR/output-size"); fi
        luma_render "$2" "$size" "$XDG_RUNTIME_DIR/next-$2.rgba"
        ;;
    --luma-resize)
        set -eu
        if [ "$2" = default ]; then
            # Draw the vector again instead of enlarging its pixels.
            tmp="$XDG_RUNTIME_DIR/sized-$3.png"
            GIO_USE_VFS=local rsvg-convert -w "${3%x*}" -h "${3#*x}" \
                "$(dirname "$0")/../extensions/wallpaper.svg" -o "$tmp"
            mv "$tmp" "$XDG_RUNTIME_DIR/wall.png"
        fi
        luma_render "$2" "$3" "$XDG_RUNTIME_DIR/sized-$3.rgba"
        ;;
esac
