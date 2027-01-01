set -g status off
set -g pane-border-style fg=black
set -g pane-active-border-style fg=black
set -g default-terminal screen-256color
set -g history-limit 20000
# Shift and Page Up read back through the report.
bind -n S-PageUp copy-mode -u
bind -n PageUp copy-mode -u
