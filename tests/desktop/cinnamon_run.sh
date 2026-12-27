#!/bin/bash
# Inside the root: a private bus, Xvfb and Cinnamon, then the given command.
export XDG_RUNTIME_DIR=/tmp/run-$$ XDG_CURRENT_DESKTOP=X-Cinnamon XDG_SESSION_TYPE=x11 LIBGL_ALWAYS_SOFTWARE=1 GSK_RENDERER=cairo GDK_BACKEND=x11 NO_AT_BRIDGE=1 GTK_A11Y=none CINNAMON=1
export HOME=/tmp/home-$$; export XDG_DATA_HOME=$HOME/.local/share XDG_CONFIG_HOME=$HOME/.config PATH=/work/tests/desktop/bin:$PATH
U=window-shelf@maxthemiracle.github.io
mkdir -p $XDG_DATA_HOME/cinnamon/extensions $XDG_DATA_HOME/dbus-1/services $XDG_DATA_HOME/applications $XDG_CONFIG_HOME $XDG_RUNTIME_DIR; chmod 700 $XDG_RUNTIME_DIR
if [ -z "$INSTALLED" ]; then
  mv /tmp/extension $XDG_DATA_HOME/cinnamon/extensions/$U
  printf '[D-BUS Service]\nName=io.github.MaxTheMiracle.WindowShelf\nExec=/work/%s/window-shelf daemon\n' $BIN > $XDG_DATA_HOME/dbus-1/services/io.github.MaxTheMiracle.WindowShelf.service
fi
for a in "mail #20a040 mail-unread" "notes #c0a020 accessories-text-editor" "music #8040c0 multimedia-player" "photos #2080c0 image-x-generic" "code #404860 utilities-terminal"; do set -- $a "|" "$@"
  printf '[Desktop Entry]\nType=Application\nName=%s app\nIcon=%s\nExec=gjs -m /work/tests/desktop/app.js test.%s %s\nActions=second;\n[Desktop Action second]\nName=Second action\nExec=touch /tmp/second-action\n' $1 $3 $1 $2 > $XDG_DATA_HOME/applications/test.$1.desktop; shift 4; done
exec dbus-run-session -- bash -c '
export DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS
D=$((100 + $$ % 9000)); export DISPLAY=:$D
if [ -n "$TWO" ]; then  # two monitors, which Xvfb cannot have; it listens only to a socket in this private folder
  Xvnc :$D -geometry 2304x800 -depth 24 -rfbport -1 -rfbunixpath $XDG_RUNTIME_DIR/vnc -SecurityTypes None +extension GLX > /dev/null 2>&1 & X=$!
  sleep 1; python3 /work/tests/desktop/two_screens.py $XDG_RUNTIME_DIR/vnc
elif [ -n "$VNC" ]; then  # Xvfb of some systems says that its screen has no mode
  Xvnc :$D -geometry 1280x800 -depth 24 -rfbport -1 -rfbunixpath $XDG_RUNTIME_DIR/vnc -SecurityTypes None +extension GLX > /dev/null 2>&1 & X=$!
else Xvfb :$D -screen 0 1280x800x24 +extension GLX +extension XTEST +extension RANDR > /dev/null 2>&1 & X=$!; fi
[ -n "$INSTALLED" ] || gsettings set org.cinnamon enabled-extensions "[\"'$U'\"]"
gsettings set org.cinnamon hotcorner-layout "[\"expo:false:0\", \"scale:false:0\", \"scale:false:0\", \"desktop:false:0\"]"
dbus-update-activation-environment DISPLAY GDK_BACKEND XDG_SESSION_TYPE XDG_CURRENT_DESKTOP
sleep 1; if [ -n "$GDB" ]; then WRAP="gdb -q -batch -ex run -ex bt -ex quit --args"; fi; $WRAP cinnamon > /work/out/shell-$TAG.log 2>&1 & S=$!
"$@"; R=$?
kill $S $X; wait $S 2>/dev/null; rm -rf $HOME $XDG_RUNTIME_DIR; exit $R' _ "$@"
