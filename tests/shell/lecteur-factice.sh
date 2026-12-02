#!/bin/sh
echo "$(basename "$1") $2" >> "${CHAT_MEME_TEST_OUT:-/tmp}/sons.log"
sleep 0.9
