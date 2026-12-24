#!/bin/bash
# Runs inside the private bus of run.sh: the real COSMIC compositor in a window of the headless GNOME, then the given command.
# GNOME is only the "screen and mouse" here; Window Shelf talks to COSMIC and to nothing else.
mkdir -p $XDG_CONFIG_HOME; export RUST_LOG=${RUST_LOG:-warn} LANG=C.UTF-8
for i in $(seq 300); do [ -S $XDG_RUNTIME_DIR/ws-test ] && gdbus call --session -d org.gnome.Shell -o /org/gnome/Shell -m org.gnome.Shell.Eval 'Main.layoutManager._startingUp' 2>/dev/null | grep -q false && break; sleep .1; done
XDG_CURRENT_DESKTOP=COSMIC COSMIC_BACKEND=${COSMIC_BACKEND:-winit} cosmic-comp > /work/out/comp-$TAG.log 2>&1 &
C=$!
"$@"; R=$?
kill $C 2>/dev/null; wait $C 2>/dev/null; exit $R
