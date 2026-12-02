#!/bin/sh
# Lecteur de sons des essais : note « fichier volume » au lieu de jouer, puis dure comme
# une respiration de ronron. Le Shell de test le donne au chat (tests/shell/run.sh).
echo "$(basename "$1") $2" >> "${CHAT_MEME_TEST_OUT:-/tmp}/sons.log"
sleep 0.9
