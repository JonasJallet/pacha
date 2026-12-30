#!/bin/sh
echo "$(basename "$1") $2" >> "$PACHA_TEST_SOUNDS"
case "$1" in
    *purr*) sleep 4 ;;
    *) sleep 0.9 ;;
esac
