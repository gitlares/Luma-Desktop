# Sourced by the launchers from experiments/compositor. Originals stay unchanged.
luma_prepare_wallpaper() {
    case "$2" in
        1280x800|1920x1080|2560x1440|3840x2160) ;;
        *) echo 'Unsupported wallpaper size' >&2; return 1 ;;
    esac
    unset LUMA_BACKGROUND_RGBA LUMA_WALLPAPER
    case "${LUMA_WALLPAPER_NAME:-default}" in
        default) wall_file= ;;
        magnolia|eclipse|indigo) wall_file="$PWD/../../assets/wallpapers/$LUMA_WALLPAPER_NAME.png" ;;
        *) echo 'Unknown wallpaper' >&2; return 1 ;;
    esac
    if [ -n "$wall_file" ] && [ ! -r "$wall_file" ]; then
        echo "Local wallpaper unavailable $LUMA_WALLPAPER_NAME" >&2
        return 1
    fi
    if [ -z "$wall_file" ]; then
        wall_file="$1/wall.png"
        GIO_USE_VFS=local rsvg-convert -w "${2%x*}" -h "${2#*x}" ../extensions/wallpaper.svg -o "$wall_file"
    fi
    if [ "${LUMA_WALLPAPER_MODE:-auto}" != gpui ] && command -v magick >/dev/null &&
       magick "$wall_file" -filter Lanczos -resize "$2^" -gravity center -extent "$2" -alpha off -depth 8 "rgba:$1/wall.rgba" &&
       [ "$(wc -c <"$1/wall.rgba")" -eq "$((${2%x*} * ${2#*x} * 4))" ]; then
        export LUMA_BACKGROUND_RGBA="$1/wall.rgba"
    else
        export LUMA_WALLPAPER="$wall_file"
    fi
}
