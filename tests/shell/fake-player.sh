#!/bin/sh
echo "$(basename "$1") $2" >> "${PACHA_TEST_OUT:-/tmp}/sounds.log"
sleep 0.9
