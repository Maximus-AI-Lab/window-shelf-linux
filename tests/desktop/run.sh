#!/bin/bash
# Inside the rootfs: a private bus, a headless GNOME with one virtual monitor, then the given command.
export XDG_RUNTIME_DIR=/tmp/run-$$ XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland LIBGL_ALWAYS_SOFTWARE=1 GSK_RENDERER=cairo GDK_BACKEND=wayland NO_AT_BRIDGE=1 GTK_A11Y=none
[ -n "$GPU" ] && unset LIBGL_ALWAYS_SOFTWARE GSK_RENDERER
export HOME=/tmp/home-$$; mkdir -p $HOME/.local/share/gnome-shell/extensions $HOME/.local/share/dbus-1/services $HOME/.config $XDG_RUNTIME_DIR; chmod 700 $XDG_RUNTIME_DIR
export XDG_DATA_HOME=$HOME/.local/share XDG_CONFIG_HOME=$HOME/.config
export PATH=/work/tests/desktop/bin:$PATH GLYCIN_DISABLE_SANDBOX=1
U=window-shelf@maxthemiracle.github.io
[ -n "$INSTALLED" ] || cp -r /work/extension $HOME/.local/share/gnome-shell/extensions/$U
[ -n "$INSTALLED" ] || printf '[D-BUS Service]\nName=io.github.MaxTheMiracle.WindowShelf\nExec=/work/bin/window-shelf daemon\n' > $HOME/.local/share/dbus-1/services/io.github.MaxTheMiracle.WindowShelf.service
mkdir -p $XDG_DATA_HOME/applications
for a in "mail #20a040 mail-unread" "notes #c0a020 accessories-text-editor" "music #8040c0 multimedia-player" "photos #2080c0 image-x-generic" "code #404860 utilities-terminal"; do set -- $a "|" "$@"
  printf '[Desktop Entry]\nType=Application\nName=%s app\nIcon=%s\nExec=gjs -m /work/tests/desktop/app.js test.%s %s\nActions=second;\n[Desktop Action second]\nName=Second action\nExec=touch /tmp/second-action\n' $1 $3 $1 $2 > $XDG_DATA_HOME/applications/test.$1.desktop; shift 4; done
export MONITORS="${MONITORS:---virtual-monitor 1280x800@60}"
exec dbus-run-session -- bash -c '
export DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS
[ -n "$INSTALLED" ] || gsettings set org.gnome.shell enabled-extensions "[\"'$U'\"${DOCK:+, \"$(ls /usr/share/gnome-shell/extensions | grep -m1 dock)\"}]"
gsettings set org.gnome.shell welcome-dialog-last-shown-version "99" 2>/dev/null
gsettings set org.gnome.desktop.interface enable-hot-corners false
if [ -n "$X11" ]; then
  D=$((100 + $$ % 9000)); export DISPLAY=:$D GDK_BACKEND=x11 XDG_SESSION_TYPE=x11
  Xvfb :$D -screen 0 1280x800x24 +extension GLX +extension XTEST > /dev/null 2>&1 & X=$!
  dbus-update-activation-environment DISPLAY GDK_BACKEND XDG_SESSION_TYPE
  sleep 1; gnome-shell --x11 --unsafe-mode > /work/out/shell-$TAG.log 2>&1 & S=$!
else
  gnome-shell --headless --unsafe-mode --wayland-display ws-test '"$MONITORS"' > /work/out/shell-$TAG.log 2>&1 & S=$!
  export WAYLAND_DISPLAY=ws-test; [ "$1" = bash ] || dbus-update-activation-environment WAYLAND_DISPLAY
fi
"$@"; R=$?
kill $S $X; wait $S 2>/dev/null; rm -rf $HOME $XDG_RUNTIME_DIR; exit $R' _ "$@"
