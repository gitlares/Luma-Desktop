# Trazo and Notes · January 2, 2027

Magnolia, private virtual Luma Wayland session, 1920 × 1080, synthetic documents, temporary XDG directories and the actual Trazo desktop entry and scalable SVG. Captures are unedited. Local builds based on 6c7e423 before the Files fast-forward. The initial Trazo preview also contains experimental search controls. These images demonstrate window geometry, independently of search features.

| Scene at 1× | Before | After |
| --- | --- | --- |
| Filtered application grid and idle Dock | [Generic image](zoom-before.png) | [Native artwork](zoom-after.png) |
| Magnification | [Generic image](dock-zoom-old.png) | [Native artwork](dock-zoom-new.png) |
| Floating editor | [Square top corners](trazo-old.png) | [All four rounded](trazo-new.png) |

At 1.5× check the [grid and idle Dock](grid-frac.png), [search bar](trazo-frac.png) and [resized window](trazo-resized.png). Run the following on the original RGBA frames from the preview before lossless PNG encoding. The old 1× window failed the top-left check. All three new windows passed.

```sh
python3 tools/check_window_corners.py trazo-new.rgba 1920 42 70 740 510 13
python3 tools/check_window_corners.py trazo-frac.rgba 1920 63 105 1110 765 20
python3 tools/check_window_corners.py trazo-resized.rgba 1920 63 105 1230 813 20
```

Notes at 1× started with a [blank profile](notes-title.png) and received two New commands before typing. Editing an earlier note [moved it to the top](notes-order.png). A [blocked write](notes-failure.png) preserved the previous on-disk text. After retry, the two notes [reopened in English](notes-restart-final.png) after SIGKILL. No physical logout or power loss was tested.

Stripped executable SHA-256 values

- Shell before `550dd68bb936e4a9ea7277939539ad632d14ae4c3e1178e0112cce776e912b3f`
- Shell after `0f05026a0dffdc78f494750dddddfc4689e34f130f6db8b925ad635f014ba95f`
- Editor before `9a74a070438f54f857c4622251ebcd9aed0fec780886f47409495d38ad3c232a`
- Editor after `b0bc383defc5f91dad4805be9e34373bf2620f155ddef9a9746a907add8fb501`
